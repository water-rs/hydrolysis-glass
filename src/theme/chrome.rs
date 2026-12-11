//! Drawing for the parts of the theme that are not glass.
//!
//! Badges, lists, tables, dividers, scroll indicators and the parts of the
//! looks that are not glass — the opaque menu panels, the picker chevrons
//! and the back chevron — take ordinary fills recorded through the engine's
//! [`Recorder`]. Nothing here samples a backdrop, so nothing here is a
//! stand-in for the material.

use cherenkov_record::kurbo::{
    BezPath, Circle, Line, Point, Rect, RoundedRect, RoundedRectRadii, Stroke, Vec2,
};
use cherenkov_record::{Draw as _, Paint, Recorder, Shadow};
use waterui_graphics::WorkingColor;

use super::palette::{Palette, alpha, over, working};

/// Opaque menu and popup corner radius, pt.
pub const MENU_CORNER_RADIUS: f32 = 34.0;
/// Hairline thickness, pt.
pub const HAIRLINE: f32 = 0.5;
/// Elevation shadow blur of opaque popups, pt.
pub const POPUP_SHADOW_BLUR: f64 = 24.0;
/// Vertical displacement of the opaque popups' elevation shadow, pt.
pub const POPUP_SHADOW_OFFSET: f64 = 8.0;
/// Alpha of the popup elevation shadow.
pub const POPUP_SHADOW_ALPHA: f32 = 0.18;
/// Focus ring thickness, pt.
pub const FOCUS_RING_WIDTH: f32 = 2.0;
/// Focus ring gap from the control, pt.
pub const FOCUS_RING_GAP: f32 = 2.0;
/// Alpha of a hover state layer.
pub const HOVER_ALPHA: f32 = 0.06;
/// Alpha of a pressed state layer.
pub const PRESSED_ALPHA: f32 = 0.12;

const fn uniform(radius: f64) -> RoundedRectRadii {
    RoundedRectRadii::from_single_radius(radius)
}

fn capsule(rect: Rect) -> RoundedRectRadii {
    uniform(rect.height().min(rect.width()) * 0.5)
}

fn rounded(rect: Rect, radii: impl Into<RoundedRectRadii>) -> RoundedRect {
    RoundedRect::from_rect(rect, radii)
}

/// A hairline separator filling `bounds`.
pub fn separator(palette: &Palette, draw: &mut Recorder, bounds: Rect) {
    draw.fill(bounds, working(palette.border));
}

/// The chevron pair of a menu picker, stroked with `paint`.
pub fn picker_indicator_with(
    draw: &mut Recorder,
    bounds: Rect,
    paint: impl Into<<Recorder as cherenkov_record::Draw>::Value<Paint>>,
) {
    let c = bounds.center();
    let w = bounds.width().min(bounds.height()) * 0.18;
    let mut path = BezPath::new();
    path.move_to(Point::new(c.x - w, c.y - 1.5));
    path.line_to(Point::new(c.x, c.y - 1.5 - w));
    path.line_to(Point::new(c.x + w, c.y - 1.5));
    path.move_to(Point::new(c.x - w, c.y + 1.5));
    path.line_to(Point::new(c.x, c.y + 1.5 + w));
    path.line_to(Point::new(c.x + w, c.y + 1.5));
    draw.stroke(path, Stroke::new(1.8), paint);
}

/// The chevron pair of a menu picker.
pub fn picker_indicator(palette: &Palette, draw: &mut Recorder, bounds: Rect) {
    picker_indicator_with(draw, bounds, Paint::from(working(palette.muted_foreground)));
}

/// The selected row of a popup: an inset capsule container around the row.
pub fn selected_row(palette: &Palette, draw: &mut Recorder, row: Rect) {
    let inset = Rect::new(row.x0 + 8.0, row.y0 + 2.0, row.x1 - 8.0, row.y1 - 2.0);
    if inset.width() <= 0.0 || inset.height() <= 0.0 {
        return;
    }
    draw.fill(
        rounded(inset, capsule(inset)),
        working(alpha(palette.accent, 0.14)),
    );
}

/// A back chevron pointing left (`rtl = false`) or mirrored right (`rtl = true`).
pub fn back_button_directed(palette: &Palette, draw: &mut Recorder, bounds: Rect, rtl: bool) {
    let c = bounds.center();
    let h = bounds.height() * 0.22;
    let tip_x = if rtl {
        h.mul_add(0.5, c.x)
    } else {
        h.mul_add(-0.5, c.x)
    };
    let arm_x = if rtl {
        h.mul_add(-0.5, c.x)
    } else {
        h.mul_add(0.5, c.x)
    };
    let mut path = BezPath::new();
    path.move_to(Point::new(arm_x, c.y - h));
    path.line_to(Point::new(tip_x, c.y));
    path.line_to(Point::new(arm_x, c.y + h));
    draw.stroke(path, Stroke::new(2.5), working(palette.accent));
}

/// A back chevron pointing left.
pub fn back_button(palette: &Palette, draw: &mut Recorder, bounds: Rect) {
    back_button_directed(palette, draw, bounds, false);
}

/// A scroll indicator pill.
pub fn scroll_indicator(palette: &Palette, draw: &mut Recorder, bounds: Rect) {
    draw.fill(
        rounded(bounds, capsule(bounds)),
        working(alpha(palette.foreground, 0.35)),
    );
}

/// A small badge dot.
pub fn badge_small(palette: &Palette, draw: &mut Recorder, bounds: Rect) {
    draw.fill(
        Circle::new(bounds.center(), bounds.width().min(bounds.height()) * 0.5),
        working(palette.error),
    );
}

/// A large labelled badge capsule.
pub fn badge_large(palette: &Palette, draw: &mut Recorder, bounds: Rect) {
    draw.fill(rounded(bounds, capsule(bounds)), working(palette.error));
}

/// A list row background: alternate rows take a subtle state-layer wash.
pub fn list_row_background(palette: &Palette, draw: &mut Recorder, bounds: Rect, alternate: bool) {
    if alternate {
        draw.fill(bounds, working(alpha(palette.state_layer, 0.03)));
    }
}

/// An inset list row background: rounded alternate-row wash inside the inset bounds (§8.14).
pub fn list_inset_row(palette: &Palette, draw: &mut Recorder, bounds: Rect, alternate: bool) {
    if alternate {
        draw.fill(
            rounded(bounds, uniform(6.0)),
            working(alpha(palette.state_layer, 0.03)),
        );
    }
}

/// The canvas backdrop behind grouped and inset-grouped lists: `surface` in
/// light appearance and `background` in dark so section cards separate cleanly
/// in both appearances (§8.14).
pub fn list_grouped_backdrop(palette: &Palette, draw: &mut Recorder, bounds: Rect) {
    let fill = match palette.appearance {
        crate::material::recipe::Appearance::Light => palette.surface,
        crate::material::recipe::Appearance::Dark => palette.background,
    };
    draw.fill(bounds, working(fill));
}

/// The card fill for grouped and inset-grouped section surfaces (§8.14).
const fn grouped_card_fill(palette: &Palette) -> super::palette::Rgba {
    match palette.appearance {
        crate::material::recipe::Appearance::Light => palette.background,
        crate::material::recipe::Appearance::Dark => palette.surface,
    }
}

/// A full-width grouped list section band with top and bottom hairlines (§8.14).
pub fn list_grouped_section_card(palette: &Palette, draw: &mut Recorder, bounds: Rect) {
    draw.fill(bounds, working(grouped_card_fill(palette)));
    let h = f64::from(HAIRLINE);
    let border = working(palette.border);
    draw.fill(
        Rect::new(bounds.x0, bounds.y0, bounds.x1, bounds.y0 + h),
        border,
    );
    draw.fill(
        Rect::new(bounds.x0, bounds.y1 - h, bounds.x1, bounds.y1),
        border,
    );
}

/// A rounded inset-grouped section card with a hairline perimeter stroke (§8.14).
pub fn list_inset_grouped_section_card(
    palette: &Palette,
    draw: &mut Recorder,
    bounds: Rect,
    corner_radius: f64,
) {
    let card = rounded(bounds, uniform(corner_radius));
    draw.fill(card, working(grouped_card_fill(palette)));
    let half = f64::from(HAIRLINE) * 0.5;
    draw.stroke(
        rounded(
            bounds.inset(-half),
            uniform((corner_radius - half).max(0.0)),
        ),
        Stroke::new(f64::from(HAIRLINE)),
        working(palette.border),
    );
}

/// A selected sidebar row highlight pill: translucent state-layer wash (§8.14).
pub fn list_sidebar_selected_row(
    palette: &Palette,
    draw: &mut Recorder,
    bounds: Rect,
    corner_radius: f64,
) {
    let opacity = match palette.appearance {
        crate::material::recipe::Appearance::Light => 0.10,
        crate::material::recipe::Appearance::Dark => 0.16,
    };
    draw.fill(
        rounded(bounds, uniform(corner_radius)),
        working(alpha(palette.state_layer, opacity)),
    );
}

/// A sidebar list separator: translucent hairline (§8.14).
pub fn list_sidebar_separator(palette: &Palette, draw: &mut Recorder, bounds: Rect) {
    draw.fill(bounds, working(alpha(palette.border, 0.35)));
}

/// A sidebar list row lifted for reordering: translucent elevated pill (§8.14).
pub fn list_sidebar_row_lifted(
    palette: &Palette,
    draw: &mut Recorder,
    bounds: Rect,
    elevation: f64,
) {
    let radii = uniform(10.0);
    draw.shadow(
        rounded(bounds, radii),
        Shadow::new(elevation.max(1.0) * 2.0, working([0.0, 0.0, 0.0, 0.16]))
            .offset(Vec2::new(0.0, elevation.max(1.0) * 0.5)),
    );
    draw.fill(
        rounded(bounds, radii),
        working(alpha(palette.surface, 0.80)),
    );
}

/// The reorder grip: three short bars.
pub fn list_move_control(palette: &Palette, draw: &mut Recorder, bounds: Rect) {
    let c = bounds.center();
    let half = bounds.width().min(bounds.height()) * 0.25;
    for dy in [-5.0, 0.0, 5.0] {
        draw.stroke(
            Line::new(
                Point::new(c.x - half, c.y + dy),
                Point::new(c.x + half, c.y + dy),
            ),
            Stroke::new(1.5),
            working(palette.muted_foreground),
        );
    }
}

/// The delete affordance: a red disc with a minus.
pub fn list_delete_control(palette: &Palette, draw: &mut Recorder, bounds: Rect) {
    let c = bounds.center();
    let r = bounds.width().min(bounds.height()) * 0.5;
    draw.fill(Circle::new(c, r), working(palette.error));
    draw.stroke(
        Line::new(
            Point::new(r.mul_add(-0.5, c.x), c.y),
            Point::new(r.mul_add(0.5, c.x), c.y),
        ),
        Stroke::new(2.0),
        working(palette.error_foreground),
    );
}

/// The background revealed behind a swiping row.
#[allow(
    clippy::cast_possible_truncation,
    reason = "progress is clamped to [0, 1] before use"
)]
pub fn list_swipe_dismiss_background(
    palette: &Palette,
    draw: &mut Recorder,
    bounds: Rect,
    progress: f64,
    toward_start: bool,
) {
    let t = progress.clamp(0.0, 1.0) as f32;
    draw.fill(
        bounds,
        working(alpha(palette.error, 0.4f32.mul_add(t, 0.6))),
    );
    let r = bounds.height().min(44.0) * 0.2;
    let x = if toward_start {
        bounds.x1 - 24.0
    } else {
        bounds.x0 + 24.0
    };
    let c = Point::new(x, bounds.center().y);
    draw.stroke(
        Line::new(Point::new(c.x - r, c.y), Point::new(c.x + r, c.y)),
        Stroke::new(2.0),
        working(palette.error_foreground),
    );
}

/// A row lifted for reordering.
pub fn list_row_lifted(palette: &Palette, draw: &mut Recorder, bounds: Rect, elevation: f64) {
    let radii = uniform(12.0);
    draw.shadow(
        rounded(bounds, radii),
        Shadow::new(elevation.max(1.0) * 2.0, working([0.0, 0.0, 0.0, 0.2]))
            .offset(Vec2::new(0.0, elevation.max(1.0) * 0.5)),
    );
    draw.fill(rounded(bounds, radii), working(palette.surface));
}

/// The table background.
pub fn table_background(palette: &Palette, draw: &mut Recorder, bounds: Rect) {
    draw.fill(bounds, working(palette.surface));
}

/// The table header band.
pub fn table_header_background(palette: &Palette, draw: &mut Recorder, bounds: Rect) {
    draw.fill(bounds, working(palette.surface_variant));
}

/// A cell border hairline.
pub fn table_cell_border(palette: &Palette, draw: &mut Recorder, bounds: Rect) {
    draw.stroke(
        bounds,
        Stroke::new(f64::from(HAIRLINE)),
        working(palette.border),
    );
}

/// A column separator hairline.
pub fn table_column_separator(palette: &Palette, draw: &mut Recorder, from: Point, to: Point) {
    draw.stroke(
        Line::new(from, to),
        Stroke::new(f64::from(HAIRLINE)),
        working(palette.border),
    );
}

/// Disabled content colour: the foreground faded to `alpha` over the background.
#[must_use]
pub fn disabled_content(palette: &Palette, a: f32) -> WorkingColor {
    working(over(alpha(palette.foreground, a), palette.background))
}
