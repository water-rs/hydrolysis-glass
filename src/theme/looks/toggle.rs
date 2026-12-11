//! The glass switch (specification §8.2) and the checkbox looks.

use cherenkov_record::kurbo::{
    BezPath, Cap, Join, Point, Rect, RoundedRect, RoundedRectRadii, Size, Stroke,
};
use cherenkov_record::{
    BlendSpace, Draw as _, Fixed, Group, Live, MaterialEffect, Paint, ShapeData, WorkingColor,
};
use hydrolysis_style::theme::{
    Backdrop, CheckboxLook, Custom, Driven, HitRegion, Inputs, Motion, SwitchDrag, SwitchLook,
    ToggleBackdrop, ToggleControl, ToggleSpec, Transition, ValueMotion,
};
use waterui_controls::theme::Tint;
use waterui_core::Environment;
use waterui_interaction::interaction::InteractionState;

use super::super::Glass;
use super::super::chrome::{FOCUS_RING_GAP, FOCUS_RING_WIDTH};
use super::super::materials::{self, GLASS_SHADER};
use super::super::palette::{alpha, working};
use super::super::switch::{self, DISABLED_OPACITY, FRAME, KNOB_FILL, TRAVEL};
use super::{
    held, is_disabled, overscroll_rect, paint, spring_animation, state_layer_opacity,
    stretch_along_axis,
};
use crate::dynamics;

/// The toggle motion (§6): the switch knob spring drives hover/focus/value,
/// press/release springs hold the lens, and jelly drag springs govern drag.
fn motion() -> Motion {
    let toggle = Transition::symmetric(spring_animation(dynamics::Spring::SWITCH_KNOB));
    Motion {
        hover: toggle.clone(),
        focus: toggle,
        press: Transition::new(
            spring_animation(dynamics::Spring::BUTTON_PRESS),
            spring_animation(dynamics::Spring::BUTTON_RELEASE),
        ),
        drag: Transition::new(
            spring_animation(dynamics::Spring::JELLY_DRAG_ACTIVE),
            spring_animation(dynamics::Spring::JELLY_DRAG_RELEASE),
        ),
        value: ValueMotion::Own(spring_animation(dynamics::Spring::SWITCH_KNOB)),
    }
}

/// The switch's touch target: 44 pt at least, a 10 pt slop for a waiting
/// touch and a 70 pt cancel distance (§8.2).
const fn switch_hit() -> HitRegion {
    HitRegion::NONE
        .slop(10.0)
        .cancel_distance(70.0)
        .minimum(Size::new(44.0, 44.0))
}

/// The look of a switch in `spec`: a flat track and knob at rest, the knob a
/// glass lens while a touch holds it, the whole switch at half opacity while
/// disabled.
pub(in super::super) fn switch(glass: &Glass, spec: &ToggleSpec, env: &Environment) -> SwitchLook {
    let direction = spec.direction();
    let drag = SwitchDrag::new(TRAVEL, direction);
    let (appearance, translucency) = (glass.palette.appearance, glass.translucency);
    let tinted = Tint::inherited(env).is_some();
    let tint = spec.tint().resolve(env);
    let default_tint = working(switch::default_tint(appearance));

    // The on fill is drawn over the off fill at the track fade's opacity,
    // which turns on by a slower spring than it turns off by.
    let (fade_in, fade_out) = (
        ValueMotion::Own(spring_animation(dynamics::Spring::SWITCH_TRACK_ON)),
        ValueMotion::Own(spring_animation(dynamics::Spring::SWITCH_TRACK_OFF)),
    );
    let on = Driven::follow(
        tint,
        move |tint: &WorkingColor, inputs: &Inputs<'_, bool>| {
            let tint = if tinted { *tint } else { default_tint };
            #[expect(
                clippy::cast_possible_truncation,
                reason = "the progress is within 0..=1"
            )]
            let progress = drag.progress(*inputs.value, inputs.drag) as f32;
            Paint::from(tint.with_alpha(tint.components[3] * progress))
        },
    )
    .value_motion(move |on: &bool| {
        if *on {
            fade_in.clone()
        } else {
            fade_out.clone()
        }
    });
    let off = Driven::<Paint, bool>::constant(paint(switch::off_fill(appearance)));
    let track = Custom::<bool, _>::new((off, on), move |recorder, frame, (off, on)| {
        let track = switch::capsule(switch::track_rect(frame, direction));
        recorder.group(
            Group::new().blend_space(BlendSpace::SrgbEncoded),
            |recorder| {
                recorder.fill(Fixed(track.clone()), off);
                recorder.fill(Fixed(track), on);
            },
        );
    });

    // The knob at rest on the track, growing about its centre while held,
    // stretching horizontally with velocity, and rubber-banding past track ends.
    let knob = move || {
        Driven::new(move |inputs: &Inputs<'_, bool>| {
            let q = drag.progress(*inputs.value, inputs.drag);
            let active = f64::from(u8::from(held(inputs.state)));
            let track = switch::track_rect(inputs.frame, direction);
            let rect = switch::knob_rect(track, direction, q, active);
            let stretched = stretch_along_axis(rect, inputs.velocity, false);
            switch::capsule(overscroll_rect(stretched, inputs.overscroll, 9.0, false))
        })
    };
    let lens = Driven::new(move |inputs: &Inputs<'_, ()>| -> MaterialEffect {
        switch::toggle_lens_effect(appearance, translucency, held(inputs.state))
    });
    let backdrop = Backdrop::new(
        GLASS_SHADER,
        materials::capture_class(false, switch::lens_capture_scale(appearance, translucency)),
        lens,
    );
    // The knob's white is opaque at rest and clears along smoothstep(0.05, 0.55)
    // as the refractive lens takes over.
    let white = Driven::new(|inputs: &Inputs<'_, bool>| {
        let active = f32::from(u8::from(held(inputs.state)));
        paint(alpha(KNOB_FILL, 1.0 - active))
    })
    .smoothstep_window(0.05, 0.55);
    let fill = Custom::<bool, _>::new(
        (knob(), white),
        |recorder, _frame, (shape, white): (Live<ShapeData>, Live<Paint>)| {
            recorder.group(Group::new().blend_space(BlendSpace::Linear), |recorder| {
                recorder.fill(shape, white);
            });
        },
    );

    let control = ToggleControl::new(Size::new(FRAME[0], FRAME[1]), motion())
        .reach(16.0)
        .hit(switch_hit())
        // A disabled switch is the enabled one composited at opacity 0.5 in
        // encoded space (§8.2, States).
        .group_opacity(Driven::new(|inputs: &Inputs<'_, bool>| {
            if is_disabled(inputs.state) {
                DISABLED_OPACITY
            } else {
                1.0
            }
        }))
        .group_blend_space(BlendSpace::SrgbEncoded)
        .part(track)
        .backdrop(ToggleBackdrop::new(knob(), backdrop))
        .part(fill);
    SwitchLook::new(control, drag)
}

/// The checkbox's side, pt (§8.2, Checkbox).
const CHECKBOX_SIDE: f64 = 16.0;
/// The gap between a checkbox and its label, pt (§8.2, Checkbox).
const CHECKBOX_LABEL_SPACING: f32 = 10.0;
/// A checkbox's corner radius, in shares of its side (`3.5 / 16.0`, §8.2).
const CHECKBOX_RADIUS: f64 = 3.5 / CHECKBOX_SIDE;
/// The check mark's stroke width, in shares of the checkbox's side (`2.0 / 16.0`, §8.2).
const CHECK_STROKE: f64 = 0.125;

/// The mixed checkbox dash's horizontal inset, in shares of the checkbox's side (§8.2).
const MIXED_DASH_INSET: f64 = 0.24;

/// Builds a checkbox `ToggleControl` whose glyph is drawn by `draw_glyph`.
fn checkbox_control(
    glass: &Glass,
    spec: &ToggleSpec,
    env: &Environment,
    always_filled: bool,
    draw_glyph: fn(Rect) -> BezPath,
) -> ToggleControl {
    use crate::material::recipe::Appearance;

    let palette = glass.palette;
    let tint = spec.tint().resolve(env);
    let outline = Driven::new(move |inputs: &Inputs<'_, bool>| {
        paint(if is_disabled(inputs.state) {
            alpha(palette.border, palette.border[3] * 0.5)
        } else {
            palette.border
        })
    });
    let fill = Driven::follow(
        tint,
        move |tint: &WorkingColor, inputs: &Inputs<'_, bool>| {
            let active = if always_filled {
                1.0
            } else {
                f32::from(u8::from(*inputs.value))
            };
            let dimmed = if is_disabled(inputs.state) { 0.5 } else { 1.0 };
            Paint::from(tint.with_alpha(tint.components[3] * active * dimmed))
        },
    );
    // White mark in light appearance, black (canvas background cutout) in dark (§8.2).
    let mark_base = match palette.appearance {
        Appearance::Light => [1.0, 1.0, 1.0, 1.0],
        Appearance::Dark => [0.0, 0.0, 0.0, 1.0],
    };
    let mark_paint = Driven::new(move |inputs: &Inputs<'_, bool>| {
        let active = if always_filled {
            1.0
        } else {
            f32::from(u8::from(*inputs.value))
        };
        let dimmed = if is_disabled(inputs.state) { 0.5 } else { 1.0 };
        paint(alpha(mark_base, mark_base[3] * active * dimmed))
    });
    let layer = Driven::new(move |inputs: &Inputs<'_, bool>| {
        paint(alpha(
            palette.state_layer,
            state_layer_opacity(inputs.state),
        ))
    });
    let ring = Driven::new(move |inputs: &Inputs<'_, bool>| {
        let focused =
            inputs.state.contains(InteractionState::FOCUSED) && !is_disabled(inputs.state);
        paint(alpha(palette.accent, f32::from(u8::from(focused))))
    });
    let body = Custom::<bool, _>::new(
        (outline, fill, mark_paint, layer, ring),
        move |recorder, frame, (outline, fill, mark_paint, layer, ring)| {
            let radii = RoundedRectRadii::from_single_radius(
                frame.width().min(frame.height()) * CHECKBOX_RADIUS,
            );
            let rounded = |rect: Rect, grow: f64| {
                RoundedRect::from_rect(
                    rect,
                    RoundedRectRadii::new(
                        radii.top_left + grow,
                        radii.top_right + grow,
                        radii.bottom_right + grow,
                        radii.bottom_left + grow,
                    ),
                )
            };
            recorder.stroke(rounded(frame.inset(-0.75), 0.0), Stroke::new(1.5), outline);
            recorder.fill(rounded(frame, 0.0), fill);
            recorder.stroke(
                draw_glyph(frame),
                Stroke::new(frame.width() * CHECK_STROKE)
                    .with_caps(Cap::Round)
                    .with_join(Join::Round),
                mark_paint,
            );
            recorder.fill(rounded(frame, 0.0), layer);
            let ring_inset = f64::from(FOCUS_RING_WIDTH).mul_add(0.5, f64::from(FOCUS_RING_GAP));
            recorder.stroke(
                rounded(frame.inset(-ring_inset), ring_inset),
                Stroke::new(f64::from(FOCUS_RING_WIDTH)),
                ring,
            );
        },
    );
    ToggleControl::new(Size::new(CHECKBOX_SIDE, CHECKBOX_SIDE), motion())
        .label_spacing(CHECKBOX_LABEL_SPACING)
        .hit(switch_hit())
        .part(body)
}

/// The check-mark glyph inside `frame` (§8.2, Checkbox).
fn check_glyph(frame: Rect) -> BezPath {
    let (w, h) = (frame.width(), frame.height());
    let at = |x: f64, y: f64| Point::new(x.mul_add(w, frame.x0), y.mul_add(h, frame.y0));
    let mut mark = BezPath::new();
    mark.move_to(at(0.22, 0.50));
    mark.line_to(at(0.40, 0.72));
    mark.line_to(at(0.70, 0.25));
    mark
}

/// The centred horizontal dash glyph for an indeterminate checkbox (§8.2, Checkbox).
fn mixed_dash_glyph(frame: Rect) -> BezPath {
    let (w, h) = (frame.width(), frame.height());
    let at = |x: f64, y: f64| Point::new(x.mul_add(w, frame.x0), y.mul_add(h, frame.y0));
    let mut mark = BezPath::new();
    mark.move_to(at(MIXED_DASH_INSET, 0.50));
    mark.line_to(at(1.0 - MIXED_DASH_INSET, 0.50));
    mark
}

/// The look of a checkbox in `spec`: an outline, an accent fill that fades
/// in as the box checks with its check mark, an indeterminate accent-filled
/// box with a centred horizontal dash for mixed state, and a state layer
/// with a focus ring (§8.2, Checkbox).
pub(in super::super) fn checkbox(
    glass: &Glass,
    spec: &ToggleSpec,
    env: &Environment,
) -> CheckboxLook {
    let control = checkbox_control(glass, spec, env, false, check_glyph);
    let mixed = checkbox_control(glass, spec, env, true, mixed_dash_glyph);
    CheckboxLook::new(control).with_mixed(mixed)
}
