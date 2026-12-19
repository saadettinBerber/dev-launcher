use gpui_kit::{Context, Div, IntoElement, ParentElement, Styled, div, px};
use launcher_catalog::ToolSpec;

use crate::app::LauncherApp;
use crate::state::{ToolBadgeKind, ToolRuntime, display_description, tool_kind_label};
use crate::theme::ThemePalette;
use crate::widgets::{
    BadgePopover, ButtonKind, action_button_sized, action_button_sized_with_tooltip,
    indeterminate_bar, industrial_switch, status_badge_popover, tool_icon_badge, tool_more_menu,
};

const GRID_PADDING_X: f32 = 48.0;
const GRID_GAP: f32 = 16.0;
const MIN_CARD_WIDTH: f32 = 360.0;
const MAX_GRID_COLUMNS: usize = 4;

pub fn grid_column_count(viewport_width: f32) -> usize {
    let available = (viewport_width - GRID_PADDING_X).max(0.0);
    let cols = ((available + GRID_GAP) / (MIN_CARD_WIDTH + GRID_GAP)).floor() as usize;
    cols.clamp(1, MAX_GRID_COLUMNS)
}

pub fn render_tools_grid(
    tools: &[ToolSpec],
    app: &LauncherApp,
    palette: &ThemePalette,
    columns: usize,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let cols = columns.max(1);
    let mut grid = div()
        .w_full()
        .px(px(24.0))
        .pb(px(24.0))
        .flex()
        .flex_col()
        .gap(px(16.0));

    if tools.is_empty() {
        return grid.child(
            div()
                .w_full()
                .p(px(28.0))
                .rounded(px(4.0))
                .bg(palette.surface_card)
                .border_1()
                .border_color(palette.border_subtle)
                .text_size(px(13.0))
                .text_color(palette.text_secondary)
                .child("Bu filtreye veya aramaya uyan araç bulunamadı."),
        );
    }

    let mut idx = 0;
    while idx < tools.len() {
        let end = (idx + cols).min(tools.len());
        let mut row = div().w_full().flex().flex_row().gap(px(GRID_GAP));

        for spec in &tools[idx..end] {
            row = row.child(render_tool_card(spec, app, palette, cx));
        }

        let filled = end - idx;
        if end == tools.len() && filled < cols {
            for _ in filled..cols {
                row = row.child(div().flex_1().min_w(px(0.0)));
            }
        }

        grid = grid.child(row);
        idx = end;
    }

    grid
}

fn render_tool_card(
    spec: &ToolSpec,
    app: &LauncherApp,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let runtime = app.runtime_for(spec.id());
    let badge_kind = runtime.badge();
    let badge_color = runtime.badge_color(palette);
    let action_kind = runtime.action_button_kind();
    let auto_update = app.settings().is_auto_update(spec.id());
    let (commit_text, highlight_commit) = runtime.card_commit_line(spec);

    let card_border = if runtime.has_update() || badge_kind == ToolBadgeKind::Building {
        palette.accent_fill
    } else {
        palette.border_subtle
    };

    let commit_color = if badge_kind == ToolBadgeKind::MissingPrereq {
        palette.status_error
    } else if highlight_commit && badge_kind == ToolBadgeKind::Building {
        palette.accent_text
    } else if highlight_commit {
        palette.status_warning
    } else if runtime.has_external_up_to_date() {
        palette.status_success
    } else if badge_kind == ToolBadgeKind::External {
        palette.status_info
    } else if runtime.is_installed() {
        palette.status_success
    } else {
        palette.text_secondary
    };

    let id_toggle = spec.id().to_owned();
    let id_action = spec.id().to_owned();
    let id_cancel = spec.id().to_owned();
    let e_toggle = cx.entity().clone();
    let e_action = cx.entity().clone();
    let e_menu = cx.entity().clone();
    let e_cancel = cx.entity().clone();

    let header = div()
        .w_full()
        .flex()
        .items_start()
        .justify_between()
        .gap(px(14.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_start()
                .gap(px(14.0))
                .child(tool_icon_badge(
                    &spec.effective_monogram(),
                    spec.kind(),
                    app.icon_path_for(spec),
                    56.0,
                    palette,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(15.5))
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(palette.text_primary)
                                .child(spec.name().to_owned()),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(palette.text_secondary)
                                .child(display_description(spec).to_owned()),
                        )
                        .child(
                            div()
                                .mt(px(2.0))
                                .text_size(px(10.5))
                                .text_color(palette.text_secondary)
                                .child(format!(
                                    "{}  ·  {}",
                                    tool_kind_label(spec.kind()),
                                    spec.id()
                                )),
                        ),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .flex_col()
                .items_end()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(status_badge_popover(
                            BadgePopover {
                                id: gpui_kit::ElementId::Name(
                                    format!("card-badge-{}", spec.id()).into(),
                                ),
                                label: badge_kind.label(),
                                color: badge_color,
                                detail: runtime.badge_detail(spec),
                            },
                            palette,
                        ))
                        .child(tool_more_menu(
                            gpui_kit::ElementId::Name(format!("card-more-{}", spec.id()).into()),
                            spec,
                            runtime,
                            e_menu,
                            24.0,
                        )),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(commit_color)
                        .whitespace_nowrap()
                        .child(commit_text),
                ),
        );

    let mut card = div()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(184.0))
        .p(px(18.0))
        .rounded(px(4.0))
        .bg(palette.surface_card)
        .border_1()
        .border_color(card_border)
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(12.0))
        .child(header);

    if runtime.building {
        let stage = runtime
            .stage_line
            .clone()
            .unwrap_or_else(|| "İşlem yürütülüyor…".to_owned());
        card = card.child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(palette.accent_text)
                        .child(stage),
                )
                .child(indeterminate_bar(palette)),
        );
    } else if let Some(issue) = inline_issue_text(runtime) {
        card = card.child(
            div()
                .w_full()
                .px(px(12.0))
                .py(px(8.0))
                .rounded(px(4.0))
                .bg(palette.surface_inset)
                .border_1()
                .border_color(palette.status_error)
                .text_size(px(11.5))
                .text_color(palette.status_error)
                .child(issue),
        );
    }

    let mut actions =
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(action_button_sized_with_tooltip(
                gpui_kit::ElementId::Name(format!("card-act-{}", spec.id()).into()),
                runtime.primary_action_label(spec.kind()),
                action_kind,
                Some(if runtime.building { 112.0 } else { 148.0 }),
                34.0,
                Some(runtime.primary_action_tooltip(spec.kind()).to_owned()),
                palette,
                move |_, cx| {
                    e_action.update(cx, |this, cx| {
                        this.handle_primary_tool_action(&id_action, cx);
                    });
                },
            ));

    if runtime.building {
        actions = actions.child(action_button_sized(
            gpui_kit::ElementId::Name(format!("card-cancel-{}", spec.id()).into()),
            "İptal",
            ButtonKind::Ghost,
            None,
            34.0,
            palette,
            move |_, cx| {
                e_cancel.update(cx, |this, cx| this.cancel_tool(&id_cancel, cx));
            },
        ));
    }

    let footer = div()
        .w_full()
        .pt(px(12.0))
        .border_t_1()
        .border_color(palette.border_subtle)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(industrial_switch(
                    gpui_kit::ElementId::Name(format!("card-auto-{}", spec.id()).into()),
                    auto_update,
                    palette,
                    move |_, cx| {
                        e_toggle.update(cx, |this, cx| this.toggle_auto_update(&id_toggle, cx));
                    },
                ))
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(palette.text_secondary)
                        .child("Oto güncel"),
                ),
        )
        .child(actions);

    card.child(footer)
}

fn inline_issue_text(runtime: &ToolRuntime) -> Option<String> {
    if let Some(err) = &runtime.last_error {
        return Some(err.clone());
    }
    if let Some(missing) = &runtime.missing_prereq {
        return Some(format!(
            "{missing} komutu PATH içinde bulunamadı. Kurduktan sonra yeniden tara."
        ));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::grid_column_count;

    #[test]
    fn grid_column_count_scales_from_one_to_four_columns() {
        assert_eq!(grid_column_count(720.0), 1);
        assert_eq!(grid_column_count(960.0), 2);
        assert_eq!(grid_column_count(1240.0), 3);
        assert_eq!(grid_column_count(1680.0), 4);
        assert_eq!(grid_column_count(2560.0), 4);
    }
}
