//! The glass modal dialog look (§8.15): a centred floating regular-glass alert
//! card with concentric outer corners, soft elevation shadows, generous
//! viewport margins, and equal-width capsule action slots.

use hydrolysis_style::theme::{DialogActionsLayout, DialogLook};
use waterui_controls::ButtonStyle;
use waterui_graphics::color::Color;
use waterui_layout::padding::EdgeInsets;
use waterui_shape::RoundedRectangle;
use waterui_shape::background::Glass as GlassBackground;

use super::super::Glass;

/// Minimum width of a modal alert dialog card, in logical points.
pub(in super::super) const MIN_WIDTH: f32 = 256.0;
/// Maximum width of a modal alert dialog card, in logical points.
pub(in super::super) const MAX_WIDTH: f32 = 300.0;
/// Outer corner radius of a modal alert dialog card, in logical points:
/// concentric with `BUTTON_MIN_HEIGHT / 2 + CONTENT_SIDE_PADDING` (`22 + 14`).
pub(in super::super) const CORNER_RADIUS: f32 = 36.0;
/// Horizontal viewport margin around a modal alert dialog card, in logical points.
pub(in super::super) const VIEWPORT_HORIZONTAL_PADDING: f32 = 32.0;
/// Vertical viewport margin around a modal alert dialog card, in logical points.
pub(in super::super) const VIEWPORT_VERTICAL_PADDING: f32 = 24.0;
/// Top padding inside a modal alert dialog card above the title, in logical points.
const CONTENT_TOP_PADDING: f32 = 22.0;
/// Side and bottom padding inside a modal alert dialog card around the action bar,
/// in logical points (`CORNER_RADIUS - CONTENT_SIDE_PADDING = 22 pt`, matching
/// half the `44 pt` capsule button height).
const CONTENT_SIDE_PADDING: f32 = 14.0;
/// Extra horizontal inset applied to the title and supporting message relative to
/// the action row so header copy sits cleanly inside the outer corners.
pub(in super::super) const HEADER_HORIZONTAL_INSET: f32 = 8.0;
/// Vertical spacing between dialog title, supporting message, and action area.
const CONTENT_SPACING: f32 = 8.0;
/// Extra vertical spacing inserted above the action row (`8 + 16 = 24 pt` total gap).
const ACTIONS_TOP_PADDING: f32 = 16.0;
/// Gap between adjacent capsule action buttons, in logical points.
const ACTIONS_SPACING: f32 = 10.0;
/// Maximum number of actions placed side by side before stacking vertically.
pub(in super::super) const MAX_HORIZONTAL_ACTIONS: usize = 2;
/// Minimum height of each capsule action button, in logical points.
pub(in super::super) const BUTTON_MIN_HEIGHT: f32 = 44.0;
/// Key elevation shadow blur radius, in logical points.
const SHADOW_RADIUS: f32 = 28.0;
/// Key elevation shadow vertical offset, in logical points.
const SHADOW_OFFSET_Y: f32 = 10.0;
/// Key elevation shadow opacity.
const SHADOW_OPACITY: f32 = 0.14;
/// Ambient elevation shadow blur radius, in logical points.
const AMBIENT_SHADOW_RADIUS: f32 = 6.0;
/// Ambient elevation shadow vertical offset, in logical points.
const AMBIENT_SHADOW_OFFSET_Y: f32 = 2.0;
/// Ambient elevation shadow opacity.
const AMBIENT_SHADOW_OPACITY: f32 = 0.05;

/// Floating regular-glass modal dialog look for the glass theme.
#[must_use]
pub(in super::super) fn look(glass: &Glass) -> DialogLook {
    let palette = glass.palette;
    DialogLook {
        container_color: Glass::color(palette.surface),
        background_glass: Some(
            GlassBackground::regular().shape(RoundedRectangle::new(CORNER_RADIUS)),
        ),
        title_color: Glass::color(palette.foreground),
        message_color: Glass::color(palette.foreground),
        primary_action_color: Glass::color(palette.accent_foreground),
        primary_action_style: ButtonStyle::BorderedProminent,
        destructive_action_color: Glass::color(palette.error),
        destructive_action_style: ButtonStyle::Bordered,
        default_action_color: Glass::color(palette.foreground),
        default_action_style: ButtonStyle::Bordered,
        emphasize_cancel_with_destructive: true,
        corner_radius: CORNER_RADIUS,
        content_padding: EdgeInsets::new(
            CONTENT_TOP_PADDING,
            CONTENT_SIDE_PADDING,
            CONTENT_SIDE_PADDING,
            CONTENT_SIDE_PADDING,
        ),
        viewport_padding: EdgeInsets::symmetric(
            VIEWPORT_VERTICAL_PADDING,
            VIEWPORT_HORIZONTAL_PADDING,
        ),
        header_horizontal_inset: HEADER_HORIZONTAL_INSET,
        min_width: MIN_WIDTH,
        max_width: MAX_WIDTH,
        content_spacing: CONTENT_SPACING,
        actions_top_padding: ACTIONS_TOP_PADDING,
        actions_spacing: ACTIONS_SPACING,
        actions_layout: DialogActionsLayout::EqualSlots {
            max_horizontal: MAX_HORIZONTAL_ACTIONS,
            button_min_height: BUTTON_MIN_HEIGHT,
        },
        shadow_color: Color::srgb(0, 0, 0).with_opacity(SHADOW_OPACITY),
        shadow_radius: SHADOW_RADIUS,
        shadow_offset_y: SHADOW_OFFSET_Y,
        ambient_shadow_color: Color::srgb(0, 0, 0).with_opacity(AMBIENT_SHADOW_OPACITY),
        ambient_shadow_radius: AMBIENT_SHADOW_RADIUS,
        ambient_shadow_offset_y: AMBIENT_SHADOW_OFFSET_Y,
    }
}
