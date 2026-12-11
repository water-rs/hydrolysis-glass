//! The tabs look (specification §8.7): the bar a standalone glass capsule
//! with no separator, each item a capsule state layer with a focus ring,
//! and one shared bar-level selection pill gliding across tab items that
//! becomes a clear refractive lens (`1 + 0.12·p`) while pressed or dragged.

use core::time::Duration;

use cherenkov_record::kurbo::{Rect, RoundedRectRadii, Size};
use cherenkov_record::{BlendSpace, ContinuousRect, Draw as _, Group, ShapeData};
use hydrolysis_style::theme::{
    Chrome, CornerShape, Custom, Driven, DrivenSet, FocusIndicator, HitRegion, Inputs,
    PressFeedback, StateLayer, Surface as ChromeSurface, TabBarWidth, TabsDrag, TabsLook,
    TabsMetrics, TabsSpec, TabsValue, Transition, ValueMotion,
};
use waterui_core::Environment;
use waterui_interaction::interaction::InteractionState;
use waterui_navigation::tab::TabStyle;
use waterui_text::font::{Caption, Font, FontWeight};

use crate::dynamics;
use crate::material::geometry::{CornerCurve, Element, Rect as ElementRect, Shape};
use crate::material::recipe::{Appearance, Family, Recipe};

use super::super::button::{CANCEL_DISTANCE, MIN_HIT_SIDE};
use super::super::chrome::{FOCUS_RING_GAP, FOCUS_RING_WIDTH, HOVER_ALPHA};
use super::super::materials::{self, CONTINUOUS_SMOOTHING, GLASS_SHADER};
use super::super::{Glass, record_standalone};
use super::{
    control_motion, is_disabled, overscroll_rect, paint, spring_animation, stretch_along_axis,
};

/// The measures of compact vertical items: a 62 pt bar, items at least
/// 64 pt wide with their labels inset 12 pt, 1.5 pt vertical box spacing
/// between a 23 pt icon and its label (§8.7, Geometry).
const VERTICAL_METRICS: TabsMetrics = TabsMetrics {
    bar_height: 62.0,
    button_min_width: 64.0,
    button_horizontal_inset: 12.0,
    icon_label_spacing: 1.5,
    icon_size: 23.0,
};
/// Width threshold where bottom bar items switch to horizontal layout, pt
/// (§8.7, Geometry).
const HORIZONTAL_BREAKPOINT: f32 = 600.0;
/// The measures of wide horizontal items: a 48 pt bar, items at least
/// 64 pt wide with their labels inset 16 pt, and 8 pt between an 18 pt inline
/// icon and its label (§8.7, Geometry).
const HORIZONTAL_METRICS: TabsMetrics = TabsMetrics {
    bar_height: 48.0,
    button_min_width: 64.0,
    button_horizontal_inset: 16.0,
    icon_label_spacing: 8.0,
    icon_size: 18.0,
};
/// Minimum slot width per item in a compact floating bottom tab pill, pt
/// (§8.7, Geometry: `4 × 90 = 360 pt` inside a `402 pt` viewport with `21 pt`
/// floating margins).
const COMPACT_ITEM_MIN_WIDTH: f32 = 90.0;
/// Outer floating clearance from the bottom viewport edge, pt (§8.7, Geometry).
const FLOATING_MARGIN: f32 = 21.0;
/// Tab item label font size, pt (§8.7, Geometry).
const LABEL_FONT_SIZE: f32 = 10.0;
/// Inset of the selected highlight capsule inside the bar's edges, pt
/// (§8.7, Geometry).
const HIGHLIGHT_INSET: f64 = 4.0;
/// Extra horizontal span added to each tab slot width for the resting pill so
/// a 4-tab `360 × 62 pt` bar yields a `95 × 54 pt` capsule flush `4 pt` from
/// the outer bar edges (§8.7, Geometry).
const REST_PILL_EXTRA_WIDTH: f64 = 5.0;
/// Resting selection pill black-overlay alpha (§8.7, Colours):
/// - Light (`BlendSpace::SrgbEncoded`, `0.075`): maps Light `(253, 253, 253)`
///   to `(234, 234, 234)` while staying translucent over vivid backdrops.
/// - Dark (`BlendSpace::Linear`, `0.45`): maps Dark grey `134` to `101`
///   (target `99`), vivid green `183` to `139` (target `136`), and Dark black
///   `32` to a recessed `22` well without crushing vivid backdrops to opaque
///   black.
const REST_PILL_ALPHA_LIGHT: f32 = 0.075;
const REST_PILL_ALPHA_DARK: f32 = 0.45;
/// Active glass lens expansion over the `95 × 54 pt` resting pill (§1.4:
/// `+22%` width and `+33%` height → `~116 × 72 pt`, overhanging the `62 pt`
/// bar top and bottom).
const LENS_GROWTH_X: f64 = 0.22;
const LENS_GROWTH_Y: f64 = 0.33;
/// Maximum rubber-band lens overscroll past outer bar edges, pt.
const LENS_OVERSCROLL_LIMIT: f64 = 14.0;
/// Duration of the one-shot lifted glass lens pulse during a tap switch.
const TAP_GLIDE_PULSE: Duration = Duration::from_millis(320);

/// Whether the bar-level tab pill should show the active refractive lens.
const fn active_lens(state: InteractionState) -> bool {
    state.intersects(InteractionState::PRESSED.union(InteractionState::DRAGGED))
        && !is_disabled(state)
}

/// Continuous capsule shape filling `rect`.
fn capsule(rect: Rect) -> ShapeData {
    let radius = rect.height().min(rect.width()) * 0.5;
    ShapeData::Continuous(
        ContinuousRect::new(rect, RoundedRectRadii::from_single_radius(radius))
            .with_smoothing(CONTINUOUS_SMOOTHING),
    )
}

/// Whether the tab bar is laid out vertically as a sidebar.
fn is_sidebar(inputs: &Inputs<'_, TabsValue>, vertical: bool) -> bool {
    inputs
        .value
        .items
        .first()
        .map_or(vertical, |item| item.placement == TabStyle::Sidebar)
}

/// Resting selection pill bounds: `54 pt` tall (`4 pt` vertical inset) and
/// `bounds.width() + 5 pt` wide clamped inside the bar's `4 pt` inner frame.
fn rest_pill_rect(inputs: &Inputs<'_, TabsValue>, vertical: bool) -> Option<Rect> {
    let bounds = inputs.value.indicator_bounds()?;
    if is_sidebar(inputs, vertical) {
        return Some(bounds.inset(-HIGHLIGHT_INSET));
    }
    let bar_inner = inputs.frame.inset(-HIGHLIGHT_INSET);
    let target_w = (bounds.width() + REST_PILL_EXTRA_WIDTH).min(bar_inner.width().max(0.0));
    let half_w = target_w * 0.5;
    let cx = bounds.center().x.clamp(
        bar_inner.x0 + half_w,
        (bar_inner.x1 - half_w).max(bar_inner.x0 + half_w),
    );
    let y0 = bounds.y0 + HIGHLIGHT_INSET;
    let y1 = (bounds.y1 - HIGHLIGHT_INSET).max(y0);
    Some(Rect::new(cx - half_w, y0, cx + half_w, y1))
}

/// Exact grown, stretched, and rubber-banded lens bounds for `inputs`.
///
/// Even when `active_lens` is false (so the lens layer is hidden at rest with
/// `opacity = 0`), the lens shape holds the lifted tap-glide size (`+18 %` W,
/// `+26 %` H) so a one-shot `value_change_pulse` on `lens_opacity` reveals an
/// overhanging glass lens mid-flight without keying a clip shape track.
fn lens_rect(inputs: &Inputs<'_, TabsValue>, vertical: bool) -> Rect {
    let Some(rest) = rest_pill_rect(inputs, vertical) else {
        return Rect::ZERO;
    };
    let held = active_lens(inputs.state);
    let sidebar = is_sidebar(inputs, vertical);
    let (gx, gy) = match (held, sidebar) {
        (true, false) => (LENS_GROWTH_X, LENS_GROWTH_Y),
        (true, true) => (LENS_GROWTH_Y, LENS_GROWTH_X),
        (false, false) => (0.18, 0.26),
        (false, true) => (0.26, 0.18),
    };
    let size = rest.size();
    let grown = Rect::from_center_size(
        rest.center(),
        Size::new(size.width * (1.0 + gx), size.height * (1.0 + gy)),
    );
    let stretched = stretch_along_axis(grown, inputs.velocity, sidebar);
    overscroll_rect(stretched, inputs.overscroll, LENS_OVERSCROLL_LIMIT, sidebar)
}

/// Shared selection pill recorded beneath the tab labels at rest, composited
/// with pure-black `Normal` blending (`BlendSpace::Linear` in Dark,
/// `BlendSpace::SrgbEncoded` in Light) so both appearances remain translucent
/// across isolated layers over neutral and vivid backdrops alike, fading out
/// during tap-glide pulses and active drags.
fn rest_selection_indicator(
    glass: &Glass,
    vertical: bool,
) -> Custom<TabsValue, impl DrivenSet<TabsValue> + use<>> {
    let (rest_alpha, blend_space) = match glass.palette.appearance {
        Appearance::Dark => (REST_PILL_ALPHA_DARK, BlendSpace::Linear),
        Appearance::Light => (REST_PILL_ALPHA_LIGHT, BlendSpace::SrgbEncoded),
    };
    let rest_pill = Driven::new(move |inputs: &Inputs<'_, TabsValue>| {
        capsule(rest_pill_rect(inputs, vertical).unwrap_or(Rect::ZERO))
    });
    let rest_paint = Driven::new(move |inputs: &Inputs<'_, TabsValue>| {
        let visible = inputs.value.indicator_bounds().is_some() && !active_lens(inputs.state);
        paint([0.0, 0.0, 0.0, if visible { rest_alpha } else { 0.0 }])
    })
    .smoothstep_window(0.05, 0.55)
    .value_change_pulse(TAP_GLIDE_PULSE, |_, _, _| paint([0.0, 0.0, 0.0, 0.0]));
    Custom::new(
        (rest_pill, rest_paint),
        move |recorder, _frame, (shape, paint)| {
            recorder.group(Group::new().blend_space(blend_space), |recorder| {
                recorder.fill(shape, paint);
            });
        },
    )
}

/// Builds a clear refractive lens material effect for `rect`.
fn build_lens_effect(
    rect: Rect,
    appearance: Appearance,
    translucency: crate::material::recipe::Translucency,
) -> cherenkov_record::MaterialEffect {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a tab pill is tens to hundreds of points across, far inside f32"
    )]
    let (x, y, w, h) = (
        rect.x0 as f32,
        rect.y0 as f32,
        (rect.width() as f32).max(1.0),
        (rect.height() as f32).max(1.0),
    );
    let recipe = Recipe::for_element(w, h, Family::Clear, appearance, translucency);
    let shape = Shape::rounded_rect(
        ElementRect::new(x, y, w, h),
        w.min(h) * 0.5,
        CornerCurve::Continuous,
    );
    materials::effect(&Element { shape, recipe })
}

/// Shared clear refractive glass pill recorded over the tab labels while
/// pressed, dragged, or gliding between tabs on tap, with elastic velocity
/// stretch-squash and rubber-band overscroll (§1.4).
fn lens_selection_indicator(
    glass: &Glass,
    vertical: bool,
) -> Custom<TabsValue, impl DrivenSet<TabsValue> + use<>> {
    let (appearance, translucency) = (glass.palette.appearance, glass.translucency);
    let capture = materials::capture_class(
        false,
        Recipe::for_element(40.0, 40.0, Family::Clear, appearance, translucency).capture_scale,
    );
    let lens_shape =
        Driven::new(move |inputs: &Inputs<'_, TabsValue>| capsule(lens_rect(inputs, vertical)));
    let lens_effect = Driven::new(move |inputs: &Inputs<'_, TabsValue>| {
        build_lens_effect(lens_rect(inputs, vertical), appearance, translucency)
    });
    let lens_opacity = Driven::new(|inputs: &Inputs<'_, TabsValue>| {
        let active = inputs.value.indicator_bounds().is_some() && active_lens(inputs.state);
        f32::from(u8::from(active))
    })
    .smoothstep_window(0.05, 0.55)
    .value_change_pulse(TAP_GLIDE_PULSE, |_, _, inputs| {
        f32::from(u8::from(inputs.value.indicator_bounds().is_some()))
    });
    Custom::new(
        (lens_shape, lens_effect),
        move |recorder, _frame, (shape, effect)| {
            recorder.backdrop_material(shape, GLASS_SHADER, capture, effect);
        },
    )
    .opacity(lens_opacity)
}

/// The look of a tab container in `spec` (§8.7).
///
/// One shared bar-level pill glides across items on the [`SEGMENTED_PILL`]
/// spring (`T_r = 0.400 s, ζ = 0.850`); when pressed or dragged, it scales by
/// `1 + 0.12·p` with elastic axis stretch and activates a clear refractive lens
/// over the tab labels via `smoothstep(0.05, 0.55)`.
pub(in super::super) fn look(glass: &Glass, spec: TabsSpec, _env: &Environment) -> TabsLook {
    let tab_bar = glass.clone();
    let bar = Custom::<(), _>::new((), move |recorder, frame, ()| {
        record_standalone(recorder, &tab_bar.tab_bar_surface(frame));
    });
    // A standalone glass capsule uses its rim highlight and cast shadow to
    // separate from content, so no hairline divider protrudes past the
    // capsule shoulders (§8.7, Colours).
    let divider = Custom::<(), _>::new((), |_recorder, _frame, ()| {});
    let vertical = spec.placement() == TabStyle::Sidebar;
    let mut motion = control_motion();
    motion.drag = Transition::new(
        spring_animation(dynamics::Spring::JELLY_DRAG_ACTIVE),
        spring_animation(dynamics::Spring::JELLY_DRAG_RELEASE),
    );
    motion.value = ValueMotion::Always(spring_animation(dynamics::Spring::SEGMENTED_PILL));
    let hit = HitRegion::NONE
        .minimum(Size::new(0.0, f64::from(MIN_HIT_SIDE)))
        .cancel_distance(CANCEL_DISTANCE);
    let items = glass.clone();

    TabsLook::new(
        VERTICAL_METRICS,
        bar,
        divider,
        motion,
        move |item, _selected| {
            let size = item.geometry.bounds.size();
            let pill = Size::new(
                HIGHLIGHT_INSET.mul_add(-2.0, size.width).max(0.0),
                HIGHLIGHT_INSET.mul_add(-2.0, size.height).max(0.0),
            );
            Chrome::new(
                ChromeSurface::clear(CornerShape::full().smoothing(CONTINUOUS_SMOOTHING)),
                StateLayer::new(Glass::color(items.palette.state_layer)).opacities(
                    0.0,
                    HOVER_ALPHA,
                    0.0,
                    0.0,
                ),
                PressFeedback::new(),
                FocusIndicator::Ring {
                    width: FOCUS_RING_WIDTH,
                    offset: FOCUS_RING_GAP,
                    color: Glass::color(items.palette.accent),
                },
                control_motion(),
            )
            .centered(pill)
            .hit(hit)
        },
    )
    .horizontal(HORIZONTAL_BREAKPOINT, HORIZONTAL_METRICS)
    .bar_width(TabBarWidth::Compact {
        item_min_width: COMPACT_ITEM_MIN_WIDTH,
        max_width: None,
        horizontal_padding: 0.0,
    })
    .floating_margin(FLOATING_MARGIN)
    .label_font(
        Font::from(Caption)
            .font_size(LABEL_FONT_SIZE)
            .weight(FontWeight::Medium),
    )
    .selected_foreground(Glass::color(glass.palette.accent))
    .unselected_foreground(Glass::color(glass.palette.foreground))
    .drag(TabsDrag::new())
    .selection_indicator(rest_selection_indicator(glass, vertical))
    .selection_indicator_over_labels(lens_selection_indicator(glass, vertical))
}
