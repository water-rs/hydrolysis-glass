//! The menu look (specification §8.9): one opaque elevated panel for the
//! picker popup, the text context menu and a menu button's popup, its rows
//! split by hairlines and a picker popup's selected row on a soft accent
//! container.

use cherenkov_record::Shadow;
use cherenkov_record::kurbo::Vec2;
use hydrolysis_style::theme::{
    Border, CornerShape, Custom, Elevation, MenuLayout, MenuLook, MenuPresentationMotion, MenuSpec,
    Surface,
};
use waterui_core::Environment;

use crate::dynamics::{POPOVER_TARGET_RADIUS, Spring};
use crate::material::geometry::{CornerCurve, Element, Shape};
use crate::material::recipe::{Family, Recipe};

use super::super::Glass;
use super::super::chrome::{
    self, HAIRLINE, MENU_CORNER_RADIUS, POPUP_SHADOW_ALPHA, POPUP_SHADOW_BLUR, POPUP_SHADOW_OFFSET,
};
use super::super::materials::{self, CONTINUOUS_SMOOTHING};
use super::super::palette::working;
use super::super::surfaces;
use super::spring_animation;

/// The measures of a menu: rows 45 pt tall, padded 20 by 8, 250 to 280 pt
/// wide at 8 pt a character before text layout, with inset hairline
/// separators aligned to the row text.
const LAYOUT: MenuLayout = MenuLayout {
    row_height: 45.0,
    horizontal_padding: 20.0,
    vertical_padding: 8.0,
    min_width: 250.0,
    max_width: 280.0,
    width_per_char: 8.0,
    separator_horizontal_inset: 20.0,
    separator_thickness: HAIRLINE,
};

/// Initial Gaussian blur radius for menu content reveal, pt.
const CONTENT_BLUR_FROM: f32 = 15.0;

/// Cubic Hermite smoothstep on `[edge0, edge1]`.
fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    if edge1 <= edge0 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * 2.0_f64.mul_add(-t, 3.0)
}

/// The look of a menu in `spec`: a fallback opaque surface when no scene
/// backdrop is present, paired with animated popover presentation morphing
/// (`r_1 = 26.0 pt` continuous-corner regular glass) for anchored overlays.
pub(in super::super) fn look(glass: &Glass, _spec: MenuSpec, _env: &Environment) -> MenuLook {
    let (palette, translucency) = (glass.palette, glass.translucency);
    let appearance = palette.appearance;
    let panel = Surface::new(
        CornerShape::radius(MENU_CORNER_RADIUS).smoothing(CONTINUOUS_SMOOTHING),
        working(palette.surface),
    )
    .border(Border::new(HAIRLINE, working(palette.border)))
    .elevation(Elevation::new(
        Shadow::new(
            POPUP_SHADOW_BLUR,
            working([0.0, 0.0, 0.0, POPUP_SHADOW_ALPHA]),
        )
        .offset(Vec2::new(0.0, POPUP_SHADOW_OFFSET)),
        Elevation::NONE.ambient,
    ));
    let presentation_motion = MenuPresentationMotion::new(
        spring_animation(Spring::POPOVER_PRESENT),
        spring_animation(Spring::POPOVER_DISMISS),
    )
    .present_vertical(spring_animation(Spring::POPOVER_PRESENT_VERTICAL))
    .dismiss_vertical(spring_animation(Spring::POPOVER_DISMISS_VERTICAL))
    .trigger_chrome_opacity_window(0.0, 0.0)
    .trigger_opacity_window(0.55, 0.96)
    .dismiss_trigger_opacity_window(0.90, 1.0)
    .content_opacity_window(0.62, 0.98)
    .dismiss_content_opacity_window(0.55, 1.0)
    .content_scale_from(0.75)
    .content_scale_window(0.15, 0.92)
    .content_blur_from(CONTENT_BLUR_FROM)
    .content_blur_window(0.55, 0.98)
    .dismiss_content_blur_window(0.65, 1.0)
    .surface_corner_radius(POPOVER_TARGET_RADIUS)
    .cover_trigger(true);
    MenuLook::new(
        LAYOUT,
        panel,
        Custom::<(), _>::new((), move |recorder, frame, ()| {
            chrome::separator(&palette, recorder, frame);
        }),
    )
    .selected_row(Custom::<(), _>::new((), move |recorder, frame, ()| {
        chrome::selected_row(&palette, recorder, frame);
    }))
    .row_highlight(
        CornerShape::full().smoothing(CONTINUOUS_SMOOTHING),
        8.0,
        2.0,
    )
    .presentation_motion(presentation_motion)
    .presentation_panel(move |recorder, sample| {
        let rect = surfaces::rect(sample.surface);
        if rect.w <= 0.0 || rect.h <= 0.0 {
            return;
        }
        let max_r = 0.5 * sample.surface.width().min(sample.surface.height());
        let target_radius = f64::from(if sample.surface_corner_radius > 0.0 {
            sample.surface_corner_radius
        } else {
            POPOVER_TARGET_RADIUS
        });
        let q = sample
            .progress
            .clamp(0.0, 1.0)
            .min(sample.vertical_progress.clamp(0.0, 1.0));
        // Hold the soft capsule silhouette while expanding and ease down to the
        // target panel radius as the menu settles.
        let settle = smoothstep(0.35, 1.0, q);
        let morphed_radius = (target_radius - max_r).mul_add(settle, max_r);
        #[expect(clippy::cast_possible_truncation, reason = "corner radius fits in f32")]
        let radius = morphed_radius.clamp(0.0, max_r) as f32;
        let element = Element {
            shape: Shape::rounded_rect(rect, radius, CornerCurve::Continuous),
            recipe: Recipe::for_size(rect.m(), Family::Regular, appearance, translucency),
        };
        materials::record(recorder, &element, false);
    })
}
