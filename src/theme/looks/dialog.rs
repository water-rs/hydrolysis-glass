//! The glass modal dialog look (§8.15): a centred floating regular-glass alert
//! card with concentric outer corners, soft elevation shadow, generous
//! viewport margins, and equal-width capsule action slots.

use hydrolysis_style::theme::{DialogActionsLayout, DialogLook};
use waterui_controls::ButtonStyle;
use waterui_layout::padding::EdgeInsets;
use waterui_shape::RoundedRectangle;
use waterui_shape::background::Glass as GlassBackground;
use waterui_text::font::{Body, Font, FontWeight, Headline, Subheadline};

use crate::material::recipe::Appearance;

use super::super::Glass;
use super::super::palette::alpha;

/// Minimum width of a modal alert dialog card, in logical points.
pub(in super::super) const MIN_WIDTH: f32 = 256.0;
/// Maximum width of a modal alert dialog card, in logical points (measured
/// `320.0 pt` across `390 pt` and `402 pt` phone viewports).
pub(in super::super) const MAX_WIDTH: f32 = 320.0;
/// Outer corner radius of a modal alert dialog card, in logical points
/// (measured circular-equivalent radius `33.2 pt` at 45°; `34.0 pt` on circular
/// `RoundedRectangle` corners yields `33.0 pt` at 45°).
pub(in super::super) const CORNER_RADIUS: f32 = 34.0;
/// Horizontal viewport margin around a modal alert dialog card, in logical points.
pub(in super::super) const VIEWPORT_HORIZONTAL_PADDING: f32 = 24.0;
/// Vertical viewport margin around a modal alert dialog card, in logical points.
pub(in super::super) const VIEWPORT_VERTICAL_PADDING: f32 = 24.0;
/// Top padding inside a modal alert dialog card above the title, in logical points
/// (measured `22.0 pt`).
const CONTENT_TOP_PADDING: f32 = 22.0;
/// Side and bottom padding inside a modal alert dialog card around the action bar,
/// in logical points (measured `16.0 pt`).
const CONTENT_SIDE_PADDING: f32 = 16.0;
/// Extra horizontal inset applied to the title and supporting message relative to
/// the action row (measured `x = 30.0 pt = 16.0 + 14.0 pt`).
pub(in super::super) const HEADER_HORIZONTAL_INSET: f32 = 14.0;
/// Vertical spacing between dialog title and supporting message (calibrated to
/// align the measured `15 pt` message baseline `27.3 pt` below the title line).
const CONTENT_SPACING: f32 = 5.0;
/// Extra vertical spacing inserted above the action row (`5.0 + 15.0 = 20.0 pt`
/// total gap between the header stack and action bar, matching the measured
/// `126 / 152 / 174 / 214 / 284 pt` card heights across all dialog layouts).
const ACTIONS_TOP_PADDING: f32 = 15.0;
/// Gap between adjacent capsule action buttons, both horizontally in a 2-button
/// row and vertically when stacked (measured `8.0 pt`).
const ACTIONS_SPACING: f32 = 8.0;
/// Maximum number of actions placed side by side before stacking vertically.
pub(in super::super) const MAX_HORIZONTAL_ACTIONS: usize = 2;
/// Minimum height of each capsule action button, in logical points (measured `48.0 pt`).
pub(in super::super) const BUTTON_MIN_HEIGHT: f32 = 48.0;
/// Title line height, in logical points (measured `22.0 pt`).
const TITLE_LINE_HEIGHT: f32 = 22.0;
/// Supporting message line height, in logical points (measured `20.0 pt`).
const MESSAGE_LINE_HEIGHT: f32 = 20.0;
/// Linear-canvas straight alpha for the light modal dialog scrim: composites
/// black over white to encoded `(204, 204, 204)` (`0.20` encoded darkening)
/// and over mid-gray `(128, 128, 128)` to `(102, 102, 102)`.
pub(in super::super) const LIGHT_SCRIM_LINEAR_ALPHA: f32 = 0.396;
/// Linear-canvas straight alpha for the dark modal dialog scrim: composites
/// black over mid-gray `(128, 128, 128)` to encoded `(67, 67, 67)` (`0.48`
/// encoded darkening).
pub(in super::super) const DARK_SCRIM_LINEAR_ALPHA: f32 = 0.74;
/// Linear-canvas straight alpha for light-appearance supporting message copy
/// (`(60, 60, 67)` over light glass `(239, 239, 239)` -> measured `(108, 108, 108)`).
const LIGHT_MESSAGE_LINEAR_ALPHA: f32 = 0.87;
/// Linear-canvas straight alpha for dark-appearance supporting message copy
/// (`(235, 235, 245)` over dark glass -> measured `(159, 159, 159)`).
const DARK_MESSAGE_LINEAR_ALPHA: f32 = 0.41;
/// Cast shadow blur radius fitted to the 3x backdrop profile (`16.7 pt` sigma).
const SHADOW_RADIUS: f32 = 16.5;
/// Cast shadow vertical offset fitted to the 3x backdrop profile (`7.8 pt`).
const SHADOW_OFFSET_Y: f32 = 8.0;
/// Cast shadow opacity calibrated alongside the glass material's own §4.10
/// cast shadow so the combined profile matches the measured `[-12, -9, -6, -2]`
/// below / `[-5, -3, -1, 0]` above / `[-8, -6, -3, -1]` left curve.
const SHADOW_OPACITY: f32 = 0.075;

/// Floating regular-glass modal dialog look for the glass theme.
#[must_use]
pub(in super::super) fn look(glass: &Glass) -> DialogLook {
    let palette = glass.palette;
    let (scrim_alpha, message_alpha) = match palette.appearance {
        Appearance::Light => (LIGHT_SCRIM_LINEAR_ALPHA, LIGHT_MESSAGE_LINEAR_ALPHA),
        Appearance::Dark => (DARK_SCRIM_LINEAR_ALPHA, DARK_MESSAGE_LINEAR_ALPHA),
    };
    DialogLook {
        scrim_color: Glass::color([0.0, 0.0, 0.0, scrim_alpha]),
        container_color: Glass::color(palette.surface),
        background_glass: Some(
            GlassBackground::regular().shape(RoundedRectangle::new(CORNER_RADIUS)),
        ),
        title_font: Font::from(Headline).line_height(TITLE_LINE_HEIGHT),
        title_only_font: Some(Font::from(Body).line_height(TITLE_LINE_HEIGHT)),
        message_font: Font::from(Subheadline).line_height(MESSAGE_LINE_HEIGHT),
        center_title_only: true,
        title_color: Glass::color(palette.foreground),
        message_color: Glass::color(alpha(palette.muted_foreground, message_alpha)),
        primary_action_color: Glass::color(palette.accent_foreground),
        primary_action_style: ButtonStyle::BorderedProminent,
        destructive_action_color: Glass::color(palette.error),
        destructive_action_style: ButtonStyle::Bordered,
        default_action_color: Glass::color(palette.foreground),
        default_action_style: ButtonStyle::Bordered,
        action_label_weight: FontWeight::Medium,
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
        shadow_color: Glass::color([0.0, 0.0, 0.0, SHADOW_OPACITY]),
        shadow_radius: SHADOW_RADIUS,
        shadow_offset_y: SHADOW_OFFSET_Y,
        ambient_shadow_color: Glass::color([0.0, 0.0, 0.0, 0.0]),
        ambient_shadow_radius: 0.0,
        ambient_shadow_offset_y: 0.0,
    }
}
