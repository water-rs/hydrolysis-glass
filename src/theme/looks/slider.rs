//! The glass slider look (specification §8.3): a flat capsule track filled
//! to the value, a flat white knob with a soft shadow, and the knob a glass
//! lens while a touch drags it.
//!
//! The geometry, colours and springs are [`super::super::slider`]'s tables;
//! this builds the [`SliderLook`] from them. The look draws left to right:
//! Hydrolysis mirrors it in a right-to-left layout.

use cherenkov_record::kurbo::{Rect, Size, Stroke, Vec2};
use cherenkov_record::{
    BlendSpace, Draw as _, Group, Live, MaterialEffect, Paint, Shadow, ShapeData, WorkingColor,
};
use hydrolysis_style::theme::{
    Custom, DragMapping, Driven, DrivenSet, HitRegion, Inputs, Knob, Motion, SliderDrag,
    SliderLayout, SliderLook, SliderSpec, Transition, ValueIndicator, ValueMotion,
};
use waterui_animation::animation::Animation;
use waterui_controls::theme::Tint;
use waterui_core::Environment;
use waterui_interaction::interaction::InteractionState;
use waterui_text::font::{Font, Footnote};

use super::super::Glass;
use super::super::PRESS_DURATION;
use super::super::button::MIN_HIT_SIDE;
use super::super::chrome::{FOCUS_RING_GAP, FOCUS_RING_WIDTH};
use super::super::materials::{self, GLASS_SHADER};
use super::super::palette::{alpha, working};
use super::super::slider::{
    self, DISABLED_OPACITY, HEIGHT, KNOB_HEIGHT, KNOB_WIDTH, LABEL_GAP, LABEL_SPACING, MIN_TRAVEL,
    SHADOW_ALPHA, SHADOW_OFFSET, SHADOW_SIGMA, TRAVEL_INSET,
};
use super::super::surfaces;
use super::super::switch::{self, KNOB_FILL};
use super::{
    focus_ring_paint, held, is_disabled, overscroll_rect, paint, rubber_band, spring_animation,
    stretch_along_axis,
};
use crate::dynamics;
use crate::material::geometry::{CornerCurve, Element, Shape};
use crate::material::recipe::{Family, Recipe};

/// The slider's motion: eased hover and focus, button press/release springs
/// for the lens, jelly drag release, and `SLIDER_VALUE` for external value
/// changes (§6).
fn motion() -> Motion {
    let eased = Transition::symmetric(Animation::ease_out(PRESS_DURATION));
    Motion {
        hover: eased.clone(),
        focus: eased,
        press: Transition::new(
            spring_animation(dynamics::Spring::BUTTON_PRESS),
            spring_animation(dynamics::Spring::BUTTON_RELEASE),
        ),
        drag: Transition::new(
            spring_animation(dynamics::Spring::JELLY_DRAG_ACTIVE),
            spring_animation(dynamics::Spring::JELLY_DRAG_RELEASE),
        ),
        value: ValueMotion::Own(spring_animation(dynamics::Spring::SLIDER_VALUE)),
    }
}

/// The press progress a state drives toward: 1 held, 0 otherwise.
fn press_target(state: InteractionState) -> f32 {
    f32::from(u8::from(held(state)))
}

/// The look of a slider in `spec`.
pub(in super::super) fn look(glass: &Glass, spec: &SliderSpec, env: &Environment) -> SliderLook {
    let layout = SliderLayout {
        row_height: HEIGHT,
        track_inset: TRAVEL_INSET,
        label_inset: 0.0,
        label_gap: LABEL_GAP,
        minimum_track: MIN_TRAVEL,
        label_spacing: Some(LABEL_SPACING),
    };
    // The touch target is the knob extended to 44 pt each way, and a drag
    // never cancels: it follows the touch wherever it goes (§8.3).
    let hit = HitRegion::NONE.minimum(Size::new(f64::from(MIN_HIT_SIDE), f64::from(MIN_HIT_SIDE)));
    let knob = Knob {
        size: Size::new(f64::from(KNOB_WIDTH), f64::from(KNOB_HEIGHT)),
        hit,
    };
    // Touch drags only from the knob and moves the value by its offset from
    // where it began; mouse and pen click anywhere on the track to seek
    // directly while grabbing the knob itself stays relative (§8.3, Touch).
    let drag = SliderDrag {
        touch: DragMapping::Relative { knob_only: true },
        mouse: DragMapping::SeekOnTrack,
        pen: DragMapping::SeekOnTrack,
    };
    // A disabled slider is the enabled one composited at opacity 0.5 in
    // encoded space (§8.3, States).
    let mut look = SliderLook::new(layout, knob, drag, motion())
        .group_opacity(Driven::new(|inputs: &Inputs<'_, ()>| {
            if is_disabled(inputs.state) {
                DISABLED_OPACITY
            } else {
                1.0
            }
        }))
        .group_blend_space(BlendSpace::SrgbEncoded)
        .part(track(glass, spec, env))
        .part(knob_lens(glass))
        .part(knob_fill())
        .part(focus_ring(glass));
    if spec.has_value_indicator() {
        look = look.value_indicator(value_indicator(glass));
    }
    look
}

/// Maximum rubber-band lens overscroll past either end of the slider travel, pt.
const KNOB_OVERSCROLL_LIMIT: f64 = 14.0;
/// Maximum rubber-band track shift past either end of the slider travel, pt.
const TRACK_OVERSCROLL_LIMIT: f64 = 4.5;

/// Track rectangle shifted and subtly stretched by elastic drag overscroll.
fn elastic_track_rect(travel: Rect, overscroll_x: f64) -> Rect {
    let base = slider::track_rect(travel);
    let shift = rubber_band(overscroll_x, TRACK_OVERSCROLL_LIMIT);
    if shift.abs() <= 1e-6 {
        return base;
    }
    let ratio = (shift.abs() / TRACK_OVERSCROLL_LIMIT).min(1.0);
    let stretch = 0.015 * ratio;
    let mut center = base.center();
    center.x += shift;
    Rect::from_center_size(
        center,
        Size::new(
            base.width() * (1.0 + stretch),
            base.height() / 0.5f64.mul_add(stretch, 1.0),
        ),
    )
}

/// Filled portion of the elastic track up to the knob's overscrolled centre.
fn elastic_fill_rect(travel: Rect, value: f64, overscroll_x: f64) -> Rect {
    let track = elastic_track_rect(travel, overscroll_x);
    let knob_x =
        slider::knob_center(travel, value).x + rubber_band(overscroll_x, KNOB_OVERSCROLL_LIMIT);
    Rect::new(
        track.x0,
        track.y0,
        knob_x.clamp(track.x0, track.x1),
        track.y1,
    )
}

/// The knob at the slider's value, grown about its centre by the press,
/// stretched horizontally with drag velocity, and rubber-banded on overscroll.
fn knob_shape() -> Driven<ShapeData, f64> {
    Driven::new(|inputs: &Inputs<'_, f64>| {
        let rect = slider::knob_rect(
            inputs.frame,
            *inputs.value,
            f64::from(press_target(inputs.state)),
        );
        let stretched = stretch_along_axis(rect, inputs.velocity, false);
        switch::capsule(overscroll_rect(
            stretched,
            inputs.overscroll,
            KNOB_OVERSCROLL_LIMIT,
            false,
        ))
    })
}

/// The track, the part the value has filled and the knob's shadow, which are
/// one layer composited in encoded space (§8.3, Colours).
fn track(
    glass: &Glass,
    spec: &SliderSpec,
    env: &Environment,
) -> Custom<f64, impl DrivenSet<f64> + use<>> {
    let appearance = glass.palette.appearance;
    let tinted = Tint::inherited(env).is_some();
    let tint = spec.tint().resolve(env);
    let default_tint = working(glass.palette.accent);

    let whole = Driven::new(|inputs: &Inputs<'_, f64>| {
        switch::capsule(elastic_track_rect(inputs.frame, inputs.overscroll.x))
    });
    let unfilled = Driven::<Paint, f64>::constant(paint(slider::unfilled_track(appearance)));
    let filled = Driven::new(|inputs: &Inputs<'_, f64>| {
        switch::capsule(elastic_fill_rect(
            inputs.frame,
            *inputs.value,
            inputs.overscroll.x,
        ))
    });
    let fill = Driven::follow(
        tint,
        move |tint: &WorkingColor, _inputs: &Inputs<'_, f64>| {
            Paint::from(if tinted { *tint } else { default_tint })
        },
    );
    // The shadow fades along smoothstep(0.05, 0.55) as the lens takes over.
    let shadow = Driven::new(|inputs: &Inputs<'_, f64>| {
        let flat = 1.0 - press_target(inputs.state);
        Shadow::new(SHADOW_SIGMA, working([0.0, 0.0, 0.0, SHADOW_ALPHA * flat]))
            .offset(Vec2::new(0.0, SHADOW_OFFSET))
    })
    .smoothstep_window(0.05, 0.55);
    Custom::new(
        (whole, unfilled, filled, fill, knob_shape(), shadow),
        |recorder, _frame, (whole, unfilled, filled, fill, knob, shadow)| {
            recorder.group(
                Group::new().blend_space(BlendSpace::SrgbEncoded),
                |recorder| {
                    recorder.fill(whole, unfilled);
                    recorder.fill(filled, fill);
                    recorder.shadow(knob, shadow);
                },
            );
        },
    )
}

/// The knob: the glass lens a touch makes of it, over which the white fill
/// is drawn at the opacity the lens leaves it (§8.3, Touch).
///
/// The lens is the switch's (§8.2): the clear family's recipe at the knob's
/// size, which both controls give the same numbers.
fn knob_lens(glass: &Glass) -> Custom<f64, impl DrivenSet<f64> + use<>> {
    let (appearance, translucency) = (glass.palette.appearance, glass.translucency);
    let capture =
        materials::capture_class(false, switch::lens_capture_scale(appearance, translucency));
    let effect = Driven::new(move |inputs: &Inputs<'_, f64>| -> MaterialEffect {
        switch::lens_effect(appearance, translucency, held(inputs.state))
    });
    Custom::new(
        (knob_shape(), effect),
        move |recorder, _frame, (shape, effect): (Live<ShapeData>, Live<MaterialEffect>)| {
            recorder.backdrop_material(shape, GLASS_SHADER, capture, effect);
        },
    )
    .opacity(
        Driven::new(|inputs: &Inputs<'_, f64>| press_target(inputs.state))
            .smoothstep_window(0.05, 0.55),
    )
}

/// The knob's white fill, which the lens clears along smoothstep(0.05, 0.55).
fn knob_fill() -> Custom<f64, impl DrivenSet<f64> + use<>> {
    let white = Driven::new(|inputs: &Inputs<'_, f64>| {
        paint(alpha(KNOB_FILL, 1.0 - press_target(inputs.state)))
    })
    .smoothstep_window(0.05, 0.55);
    Custom::new((knob_shape(), white), |recorder, _frame, (shape, white)| {
        recorder.group(Group::new().blend_space(BlendSpace::Linear), |recorder| {
            recorder.fill(shape, white);
        });
    })
}

/// The focus ring around the knob, visible while the slider has keyboard
/// focus. The specification leaves focus unobserved (§8.3, States); the ring
/// is the theme's, as every control's.
fn focus_ring(glass: &Glass) -> Custom<f64, impl DrivenSet<f64> + use<>> {
    let accent = glass.palette.accent;
    let reach = f64::from(FOCUS_RING_WIDTH).mul_add(0.5, f64::from(FOCUS_RING_GAP));
    let ring = Driven::new(move |inputs: &Inputs<'_, f64>| {
        let knob = overscroll_rect(
            stretch_along_axis(
                slider::knob_rect(
                    inputs.frame,
                    *inputs.value,
                    f64::from(press_target(inputs.state)),
                ),
                inputs.velocity,
                false,
            ),
            inputs.overscroll,
            KNOB_OVERSCROLL_LIMIT,
            false,
        );
        switch::capsule(knob.inflate(reach, reach))
    });
    Custom::new(
        (ring, focus_ring_paint(accent)),
        |recorder, _frame, (ring, ring_paint)| {
            recorder.stroke(ring, Stroke::new(f64::from(FOCUS_RING_WIDTH)), ring_paint);
        },
    )
}

/// The bubble a drag shows above the knob: a continuous-corner Regular Glass
/// capsule with the foreground label in the footnote font.
fn value_indicator(glass: &Glass) -> ValueIndicator {
    let (appearance, translucency) = (glass.palette.appearance, glass.translucency);
    ValueIndicator::new(
        Font::from(Footnote),
        Glass::color(glass.palette.foreground),
        Custom::<f64, _>::new((), move |recorder, frame, ()| {
            let rect = surfaces::rect(frame);
            if rect.w <= 0.0 || rect.h <= 0.0 {
                return;
            }
            let element = Element {
                shape: Shape::rounded_rect(rect, rect.w.min(rect.h) * 0.5, CornerCurve::Continuous),
                recipe: Recipe::for_element(
                    rect.w,
                    rect.h,
                    Family::Regular,
                    appearance,
                    translucency,
                ),
            };
            materials::record(recorder, &element, false);
        }),
    )
    .padding(10.0, 6.0)
    .minimum_size(Size::new(36.0, 28.0))
    .gap(8.0)
}
