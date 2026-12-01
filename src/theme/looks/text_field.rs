//! The text field look (specification §8.6): a borderless, transparent
//! container under the theme's state layer, with an accent outline just
//! inside its edge and an outer focus ring while focused, an inside label
//! at body size that floats above the value, and an accent caret and
//! selection.
//!
//! [`menu_picker`](super::menu_picker) reuses the soft `10` pt track container
//! helper [`container`] from here.

use core::time::Duration;

use cherenkov_record::Draw as _;
use cherenkov_record::kurbo::{RoundedRect, Stroke};
use hydrolysis_style::theme::{
    Caret, Chrome, CornerShape, Custom, Driven, FloatingLabel, InputFieldMetrics, Inputs, Label,
    Surface as ChromeSurface, TextCaretMotion, TextFieldLook, TextFieldSpec, ValueMotion,
};
use waterui_animation::animation::Animation;
use waterui_controls::ControlSize;
use waterui_core::Environment;
use waterui_graphics::color::Color;
use waterui_text::font::{Body, Font, FontWeight};

use super::super::Glass;
use super::super::PRESS_DURATION;
use super::super::palette::{Rgba, alpha};
use super::{faded, focus_ring_paint, is_disabled, paint, state_chrome};

/// The picker container's corner radius, pt (§8.6, Geometry).
const CORNER_RADIUS: f32 = 10.0;
/// The width of the accent outline a focused field draws inside its
/// container edge, pt (§8.6, Geometry).
const OUTLINE_WIDTH: f64 = 1.5;
/// The floated label's size relative to its resting size (§8.6, Geometry).
const FLOAT_SCALE: f64 = 1.0;
/// The alpha of the accent the selection is painted in (§8.6, Colours).
const SELECTION_ALPHA: f32 = 0.3;
/// Disabled opacity applied to fill, label, value and placeholder (§8.6, States).
pub(super) const DISABLED_OPACITY: f32 = 0.5;
/// The caret's blink: a full fade to nothing and back each second, redrawn
/// every 16 ms (§8.6, Motion).
const CARET_BLINK: TextCaretMotion = TextCaretMotion {
    fade_cycle_duration: Duration::from_millis(1_000),
    frame_interval: Duration::from_millis(16),
    min_opacity: 0.0,
};

/// Control-size metrics and typography for a glass text field (§8.6, Geometry).
#[derive(Clone, Copy)]
struct FieldSizeMetrics {
    metrics: InputFieldMetrics,
    text_size: f32,
    line_height: f32,
    float_top: f32,
    corner_radius: f32,
}

/// Resolves the text-field metrics and typography for `size` (§8.6, Geometry).
const fn metrics_for(size: ControlSize) -> FieldSizeMetrics {
    match size {
        ControlSize::ExtraSmall => FieldSizeMetrics {
            metrics: InputFieldMetrics::new(20.0, 96.0, 28.0, 0.0, 4.0),
            text_size: 14.0,
            line_height: 17.0,
            float_top: 4.0,
            corner_radius: 8.0,
        },
        ControlSize::Medium => FieldSizeMetrics {
            metrics: InputFieldMetrics::new(27.0, 140.0, 40.0, 0.0, 7.0),
            text_size: 18.0,
            line_height: 22.0,
            float_top: 7.0,
            corner_radius: 11.0,
        },
        ControlSize::Large => FieldSizeMetrics {
            metrics: InputFieldMetrics::new(30.0, 164.0, 46.0, 0.0, 8.0),
            text_size: 19.0,
            line_height: 24.0,
            float_top: 8.0,
            corner_radius: 12.0,
        },
        ControlSize::ExtraLarge => FieldSizeMetrics {
            metrics: InputFieldMetrics::new(33.0, 188.0, 52.0, 0.0, 9.0),
            text_size: 21.0,
            line_height: 26.0,
            float_top: 9.0,
            corner_radius: 14.0,
        },
        // `ControlSize::Small` (the measured default text-field size) and any future variants.
        _ => FieldSizeMetrics {
            metrics: InputFieldMetrics::new(25.0, 120.0, 36.0, 0.0, 6.0),
            text_size: 17.0,
            line_height: 20.33,
            float_top: 6.0,
            corner_radius: CORNER_RADIUS,
        },
    }
}

/// `base` dimmed to [`DISABLED_OPACITY`] while disabled (§8.6, States).
pub(super) fn state_color(base: Rgba) -> Driven<Color> {
    Driven::new(move |inputs: &Inputs<'_, ()>| {
        Glass::color(faded(
            base,
            if is_disabled(inputs.state) {
                DISABLED_OPACITY
            } else {
                1.0
            },
        ))
    })
}

/// The look of a text field, a secure field, or a navigation search field in
/// `spec` (§8.6).
///
/// The label floats with the focus response's ease whenever the field gains
/// or loses focus or content, however the change was made; the placeholder
/// takes the muted foreground, the value and label take the foreground, and
/// all three dim while disabled.
pub(in super::super) fn look(
    glass: &Glass,
    spec: &TextFieldSpec,
    _env: &Environment,
) -> TextFieldLook {
    let palette = glass.palette;
    let sized = metrics_for(spec.size());
    let field_font = Font::from(Body)
        .font_size(sized.text_size)
        .weight(FontWeight::Normal)
        .line_height(sized.line_height);
    TextFieldLook::new(
        field_container(glass, sized.corner_radius),
        sized.metrics,
        FloatingLabel::new(
            Label::new()
                .font(field_font.clone())
                .color(state_color(palette.foreground)),
            ValueMotion::Always(Animation::ease_out(PRESS_DURATION)),
        )
        .scale(FLOAT_SCALE)
        .top(sized.float_top),
        Caret::new(paint(palette.accent), CARET_BLINK),
        paint(alpha(palette.accent, SELECTION_ALPHA)),
    )
    .placeholder(
        Label::new()
            .font(field_font.clone())
            .color(state_color(palette.muted_foreground)),
    )
    .value(
        Label::new()
            .font(field_font)
            .color(state_color(palette.foreground)),
    )
}

/// The text field's resting container: a borderless, transparent container
/// carrying the shared state layer, focus ring, and an inner accent outline
/// while focused (§8.6).
fn field_container(glass: &Glass, corner_radius: f32) -> Chrome {
    let palette = glass.palette;
    let outline = Custom::<(), _>::new(
        (focus_ring_paint(palette.accent),),
        move |recorder, frame, (outline,)| {
            let inset = OUTLINE_WIDTH * 0.5;
            recorder.stroke(
                RoundedRect::from_rect(
                    frame.inset(-inset),
                    (f64::from(corner_radius) - inset).max(0.0),
                ),
                Stroke::new(OUTLINE_WIDTH),
                outline,
            );
        },
    );
    state_chrome(
        glass,
        ChromeSurface::clear(CornerShape::radius(corner_radius)),
    )
    .custom(outline)
}

/// The field's container: the track colour, at half its alpha while
/// disabled, in a rounded rectangle under the theme's state layer and focus
/// ring, with an accent outline just inside its edge while focused (§8.6).
pub(super) fn container(glass: &Glass) -> Chrome {
    let palette = glass.palette;
    let fill = Driven::new(move |inputs: &Inputs<'_, ()>| {
        paint(faded(
            palette.track,
            if is_disabled(inputs.state) {
                DISABLED_OPACITY
            } else {
                1.0
            },
        ))
    });
    let outline = Custom::<(), _>::new(
        (focus_ring_paint(palette.accent),),
        |recorder, frame, (outline,)| {
            let inset = OUTLINE_WIDTH * 0.5;
            recorder.stroke(
                RoundedRect::from_rect(
                    frame.inset(-inset),
                    (f64::from(CORNER_RADIUS) - inset).max(0.0),
                ),
                Stroke::new(OUTLINE_WIDTH),
                outline,
            );
        },
    );
    state_chrome(
        glass,
        ChromeSurface::new(CornerShape::radius(CORNER_RADIUS), fill),
    )
    .custom(outline)
}
