//! The glass wheel picker look (specification §8.13): a regular-family
//! continuous-corner glass drum surface (`Fill::Backdrop` over `GLASS_SHADER`
//! with `GLASS_CONTENT_SHADER`), a subtle rounded selection highlight band,
//! and [`ControlSize`]-scaled row metrics and typography.

use hydrolysis_style::theme::{
    Backdrop, Chrome, ContentEffect, CornerShape, Driven, FocusIndicator, HitRegion, Inputs, Label,
    PickerSpec, PressFeedback, StateLayer, Surface as ChromeSurface, WheelPickerLayout,
    WheelPickerLook,
};
use waterui_controls::ControlSize;
use waterui_core::Environment;
use waterui_graphics::color::Color;
use waterui_text::font::{Body, Font, FontWeight};

use crate::material::recipe::{Appearance, Family, Recipe};

use super::super::Glass;
use super::super::chrome::{FOCUS_RING_GAP, FOCUS_RING_WIDTH};
use super::super::materials::{self, CONTINUOUS_SMOOTHING, GLASS_CONTENT_SHADER, GLASS_SHADER};
use super::super::palette::{Rgba, alpha};
use super::super::surfaces;
use super::{control_motion, faded, is_disabled, paint};

/// Number of visible rows in the wheel drum (odd so one row centres, §8.13).
const VISIBLE_ROWS: usize = 5;

/// Disabled opacity applied to the selection highlight band (§8.13).
const DISABLED_OPACITY: f32 = 0.5;

/// Subtle rounded highlight band centred over the selected row (§8.13, Colours).
const fn selection_band_fill(glass: &Glass) -> Rgba {
    match glass.palette.appearance {
        Appearance::Light => alpha(glass.palette.track, 0.14),
        Appearance::Dark => [1.0, 1.0, 1.0, 0.14],
    }
}

/// Size-scaled wheel layout metrics, continuous corner radii, and row
/// typography (§8.13, Geometry).
#[derive(Clone, Copy)]
struct WheelMetrics {
    layout: WheelPickerLayout,
    drum_radius: f32,
    band_radius: f32,
    selected_text_size: f32,
    unselected_text_size: f32,
}

/// Resolves the glass wheel picker metrics for `size` (§8.13, Geometry).
const fn metrics_for(size: ControlSize) -> WheelMetrics {
    match size {
        ControlSize::ExtraSmall => WheelMetrics {
            layout: WheelPickerLayout {
                min_width: 124.0,
                row_height: 26.0,
                visible_rows: VISIBLE_ROWS,
                horizontal_inset: 12.0,
                label_spacing: 6.0,
                highlight_inset: 6.0,
            },
            drum_radius: 12.0,
            band_radius: 8.0,
            selected_text_size: 14.0,
            unselected_text_size: 13.0,
        },
        ControlSize::Medium => WheelMetrics {
            layout: WheelPickerLayout {
                min_width: 180.0,
                row_height: 36.0,
                visible_rows: VISIBLE_ROWS,
                horizontal_inset: 18.0,
                label_spacing: 8.0,
                highlight_inset: 8.0,
            },
            drum_radius: 18.0,
            band_radius: 12.0,
            selected_text_size: 19.0,
            unselected_text_size: 17.0,
        },
        ControlSize::Large => WheelMetrics {
            layout: WheelPickerLayout {
                min_width: 204.0,
                row_height: 40.0,
                visible_rows: VISIBLE_ROWS,
                horizontal_inset: 20.0,
                label_spacing: 10.0,
                highlight_inset: 10.0,
            },
            drum_radius: 20.0,
            band_radius: 14.0,
            selected_text_size: 21.0,
            unselected_text_size: 19.0,
        },
        ControlSize::ExtraLarge => WheelMetrics {
            layout: WheelPickerLayout {
                min_width: 228.0,
                row_height: 44.0,
                visible_rows: VISIBLE_ROWS,
                horizontal_inset: 22.0,
                label_spacing: 10.0,
                highlight_inset: 10.0,
            },
            drum_radius: 22.0,
            band_radius: 16.0,
            selected_text_size: 23.0,
            unselected_text_size: 21.0,
        },
        // `ControlSize::Small` (the default picker size) and any future variants.
        _ => WheelMetrics {
            layout: WheelPickerLayout {
                min_width: 156.0,
                row_height: 32.0,
                visible_rows: VISIBLE_ROWS,
                horizontal_inset: 16.0,
                label_spacing: 8.0,
                highlight_inset: 8.0,
            },
            drum_radius: 16.0,
            band_radius: 10.0,
            selected_text_size: 17.0,
            unselected_text_size: 16.0,
        },
    }
}

/// The look of a wheel picker drum in `spec` (§8.13).
pub(in super::super) fn look(
    glass: &Glass,
    spec: &PickerSpec,
    _env: &Environment,
) -> WheelPickerLook {
    let metrics = metrics_for(spec.size());
    let (palette, translucency) = (glass.palette, glass.translucency);

    let effect = Driven::new(move |inputs: &Inputs<'_, ()>| {
        let recipe = surfaces::background_recipe(
            &palette,
            inputs.frame,
            Family::Regular,
            None,
            translucency,
        );
        materials::pack(&recipe, surfaces::rect(inputs.frame))
    });
    let content = Driven::new(move |inputs: &Inputs<'_, ()>| {
        let recipe = surfaces::background_recipe(
            &palette,
            inputs.frame,
            Family::Regular,
            None,
            translucency,
        );
        materials::content_effect(&recipe)
    });
    let capture =
        Recipe::for_size(0.0, Family::Regular, palette.appearance, translucency).capture_scale;
    let drum_surface = ChromeSurface::new(
        CornerShape::radius(metrics.drum_radius).smoothing(CONTINUOUS_SMOOTHING),
        Backdrop::new(
            GLASS_SHADER,
            materials::capture_class(false, capture),
            effect,
        ),
    )
    .content_effect(ContentEffect::new(GLASS_CONTENT_SHADER, content));

    let drum = Chrome::new(
        drum_surface,
        StateLayer::new(Glass::color(palette.state_layer)),
        PressFeedback::new(),
        FocusIndicator::Ring {
            width: FOCUS_RING_WIDTH,
            offset: FOCUS_RING_GAP,
            color: spec.tint(),
        },
        control_motion(),
    )
    .hit(HitRegion::NONE.slop(4.0));

    let band_base = selection_band_fill(glass);
    let band_fill = Driven::new(move |inputs: &Inputs<'_, ()>| {
        paint(faded(
            band_base,
            if is_disabled(inputs.state) {
                DISABLED_OPACITY
            } else {
                1.0
            },
        ))
    });
    let selection_band = Chrome::new(
        ChromeSurface::new(
            CornerShape::radius(metrics.band_radius).smoothing(CONTINUOUS_SMOOTHING),
            band_fill,
        ),
        StateLayer::new(Color::transparent()),
        PressFeedback::new(),
        FocusIndicator::Tint,
        control_motion(),
    )
    .pointer_only();

    WheelPickerLook::new(drum, selection_band, metrics.layout)
        .selected_label(
            Label::new()
                .font(
                    Font::from(Body)
                        .font_size(metrics.selected_text_size)
                        .weight(FontWeight::Medium),
                )
                .color(Glass::color(palette.foreground)),
        )
        .unselected_label(
            Label::new()
                .font(
                    Font::from(Body)
                        .font_size(metrics.unselected_text_size)
                        .weight(FontWeight::Normal),
                )
                .color(Glass::color(palette.muted_foreground)),
        )
}
