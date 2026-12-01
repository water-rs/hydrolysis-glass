//! The glass list look (specification §8.14): theme-owned [`ListStyleMetrics`],
//! separator policy, backdrop, section-card, and selection-pill chrome for
//! `Plain` (`Automatic`), `Inset`, `Grouped`, `InsetGrouped`, and translucent
//! glass `Sidebar` presentation styles.

use cherenkov_record::kurbo::{Line, Point};
use cherenkov_record::{Draw as _, Live, Paint, ShapeData, Stroke};
use hydrolysis_style::theme::{
    CornerShape, Custom, Driven, Inputs, ListControls, ListDividerMetrics, ListGestures, ListLook,
    ListMetrics, ListRowMetrics, ListSectionMetrics, ListSeparatorMode, ListSpec, ListStyleMetrics,
    ListTrailingControlMetrics, Surface as ChromeSurface,
};
use waterui_animation::animation::Animation;
use waterui_controls::list::ListStyle;

use super::super::chrome;
use super::super::materials;
use super::super::palette::{alpha, working};
use super::super::surfaces;
use super::super::{Glass, PRESS_DURATION};
use super::{paint, state_chrome};

/// Resolves the [`ListMetrics`] for `style` (§8.14, Geometry).
const fn metrics_for(style: ListStyle) -> ListMetrics {
    match style {
        ListStyle::Inset => ListMetrics::new(
            ListRowMetrics::new(44.0, 16.0, 11.0),
            ListDividerMetrics::new(16.0, 16.0),
            ListTrailingControlMetrics::new(32.0, 32.0, 8.0, 6.0),
            ListSectionMetrics::new(32.0, 24.0),
        ),
        ListStyle::Grouped => ListMetrics::new(
            ListRowMetrics::new(44.0, 16.0, 11.0),
            ListDividerMetrics::new(16.0, 0.0),
            ListTrailingControlMetrics::new(32.0, 32.0, 8.0, 6.0),
            ListSectionMetrics::new(38.0, 30.0),
        ),
        ListStyle::InsetGrouped => ListMetrics::new(
            ListRowMetrics::new(44.0, 16.0, 11.0),
            ListDividerMetrics::new(16.0, 16.0),
            ListTrailingControlMetrics::new(32.0, 32.0, 8.0, 6.0),
            ListSectionMetrics::new(38.0, 30.0),
        ),
        ListStyle::Sidebar => ListMetrics::new(
            ListRowMetrics::new(36.0, 12.0, 8.0),
            ListDividerMetrics::new(12.0, 12.0),
            ListTrailingControlMetrics::new(28.0, 28.0, 6.0, 4.0),
            ListSectionMetrics::new(30.0, 20.0),
        ),
        // `ListStyle::Automatic`, `ListStyle::Plain`, and any future variants.
        _ => ListMetrics::new(
            ListRowMetrics::new(44.0, 16.0, 11.0),
            ListDividerMetrics::new(16.0, 0.0),
            ListTrailingControlMetrics::new(32.0, 32.0, 8.0, 6.0),
            ListSectionMetrics::new(36.0, 28.0),
        ),
    }
}

/// Resolves the [`ListStyleMetrics`] for `style` (§8.14, Geometry).
const fn style_metrics_for(style: ListStyle) -> ListStyleMetrics {
    match style {
        ListStyle::Inset => ListStyleMetrics {
            outer_horizontal_inset: 16.0,
            corner_radius: 6.0,
            inter_section_gap: 0.0,
            row_gap: 0.0,
            default_min_row_height: None,
            separators: ListSeparatorMode::WithinSection,
        },
        ListStyle::Grouped => ListStyleMetrics {
            outer_horizontal_inset: 0.0,
            corner_radius: 0.0,
            inter_section_gap: 12.0,
            row_gap: 0.0,
            default_min_row_height: None,
            separators: ListSeparatorMode::WithinSection,
        },
        ListStyle::InsetGrouped => ListStyleMetrics {
            outer_horizontal_inset: 16.0,
            corner_radius: 16.0,
            inter_section_gap: 14.0,
            row_gap: 0.0,
            default_min_row_height: None,
            separators: ListSeparatorMode::WithinSection,
        },
        ListStyle::Sidebar => ListStyleMetrics {
            outer_horizontal_inset: 8.0,
            corner_radius: 10.0,
            inter_section_gap: 10.0,
            row_gap: 2.0,
            default_min_row_height: Some(36.0),
            separators: ListSeparatorMode::None,
        },
        // `ListStyle::Automatic`, `ListStyle::Plain`, and any future variants.
        _ => ListStyleMetrics::plain(),
    }
}

/// Builds the move and delete row editing controls.
fn list_controls(glass: &Glass) -> ListControls {
    let palette = glass.palette;
    let move_control = || {
        state_chrome(glass, ChromeSurface::clear(CornerShape::circle())).custom(
            Custom::<(), _>::new((), move |recorder, frame, ()| {
                chrome::list_move_control(&palette, recorder, frame);
            }),
        )
    };
    let delete =
        state_chrome(glass, ChromeSurface::clear(CornerShape::circle())).custom(
            Custom::<(), _>::new((), move |recorder, frame, ()| {
                chrome::list_delete_control(&palette, recorder, frame);
            }),
        );
    ListControls {
        move_up: move_control(),
        move_down: move_control(),
        delete,
    }
}

/// Attaches style-specific backdrop, section-card, alternate-row, and
/// selection-pill parts to `look`.
fn apply_style_chrome(
    glass: &Glass,
    style: ListStyle,
    style_metrics: ListStyleMetrics,
    mut look: ListLook,
) -> ListLook {
    let (palette, translucency) = (glass.palette, glass.translucency);
    match style {
        ListStyle::Inset => {
            look = look.alternate_row(Custom::<(), _>::new((), move |recorder, frame, ()| {
                chrome::list_inset_row(&palette, recorder, frame, true);
            }));
        }
        ListStyle::Grouped => {
            look = look
                .backdrop(Custom::<(), _>::new((), move |recorder, frame, ()| {
                    chrome::list_grouped_backdrop(&palette, recorder, frame);
                }))
                .section_card(Custom::<(), _>::new((), move |recorder, frame, ()| {
                    chrome::list_grouped_section_card(&palette, recorder, frame);
                }));
        }
        ListStyle::InsetGrouped => {
            let corner_radius = f64::from(style_metrics.corner_radius);
            look = look
                .backdrop(Custom::<(), _>::new((), move |recorder, frame, ()| {
                    chrome::list_grouped_backdrop(&palette, recorder, frame);
                }))
                .section_card(Custom::<(), _>::new((), move |recorder, frame, ()| {
                    chrome::list_inset_grouped_section_card(
                        &palette,
                        recorder,
                        frame,
                        corner_radius,
                    );
                }));
        }
        ListStyle::Sidebar => {
            let corner_radius = f64::from(style_metrics.corner_radius);
            look = look
                .backdrop(Custom::<(), _>::new((), move |recorder, frame, ()| {
                    let surface = surfaces::container(&palette, frame, translucency);
                    materials::record(recorder, &surface.element, false);
                }))
                .selected_row(Custom::<(), _>::new((), move |recorder, frame, ()| {
                    chrome::list_sidebar_selected_row(&palette, recorder, frame, corner_radius);
                }));
        }
        _ => {
            look = look.alternate_row(Custom::<(), _>::new((), move |recorder, frame, ()| {
                chrome::list_row_background(&palette, recorder, frame, true);
            }));
        }
    }
    look
}

/// The look of a list and its row editing controls for `spec` (§8.14).
pub(in super::super) fn look(glass: &Glass, spec: ListSpec) -> ListLook {
    let palette = glass.palette;
    let style = spec.style();
    let style_metrics = style_metrics_for(style);

    let swipe_bg: Driven<Paint, f64> = Driven::new(move |inputs: &Inputs<'_, f64>| {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "progress is clamped to [0, 1] before cast"
        )]
        let t = inputs.value.abs().clamp(0.0, 1.0) as f32;
        paint(alpha(palette.error, 0.4f32.mul_add(t, 0.6)))
    });
    let swipe_icon: Driven<ShapeData, f64> = Driven::new(|inputs: &Inputs<'_, f64>| {
        let bounds = inputs.frame;
        let r = bounds.height().min(44.0) * 0.2;
        let x = if *inputs.value < 0.0 {
            bounds.x1 - 24.0
        } else {
            bounds.x0 + 24.0
        };
        let c = Point::new(x, bounds.center().y);
        ShapeData::Line(Line::new(
            Point::new(c.x - r, c.y),
            Point::new(c.x + r, c.y),
        ))
    });

    let row = Custom::<(), _>::new((), move |recorder, frame, ()| match style {
        ListStyle::Grouped | ListStyle::InsetGrouped | ListStyle::Sidebar => {}
        ListStyle::Inset => chrome::list_inset_row(&palette, recorder, frame, false),
        _ => chrome::list_row_background(&palette, recorder, frame, false),
    });

    let separator = Custom::<(), _>::new((), move |recorder, frame, ()| match style {
        ListStyle::Sidebar => chrome::list_sidebar_separator(&palette, recorder, frame),
        _ => chrome::separator(&palette, recorder, frame),
    });

    let look = ListLook::new(
        metrics_for(style),
        ListGestures {
            swipe_threshold: 0.5,
            reorder_threshold: 0.5,
            slop: 8.0,
            settle: Animation::ease_out(PRESS_DURATION),
        },
        row,
        separator,
        list_controls(glass),
    )
    .style_metrics(style_metrics)
    .lifted_row(Custom::<(), _>::new((), move |recorder, frame, ()| {
        if style == ListStyle::Sidebar {
            chrome::list_sidebar_row_lifted(&palette, recorder, frame, 8.0);
        } else {
            chrome::list_row_lifted(&palette, recorder, frame, 8.0);
        }
    }))
    .swipe_background(Custom::<f64, _>::new(
        (swipe_bg, swipe_icon),
        move |recorder, frame, (bg, icon): (Live<Paint>, Live<ShapeData>)| {
            recorder.fill(frame, bg);
            recorder.stroke(icon, Stroke::new(2.0), working(palette.error_foreground));
        },
    ));

    apply_style_chrome(glass, style, style_metrics, look)
}
