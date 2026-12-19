use gpui_kit::{Context, Div, IntoElement, ParentElement, Styled, div, px};
use launcher_catalog::ToolSpec;

use crate::app::LauncherApp;
use crate::state::{ToolBadgeKind, ToolRuntime, tool_detail_line, tool_kind_label};
use crate::theme::ThemePalette;
use crate::widgets::{ButtonKind, action_button, indeterminate_bar, status_badge};

pub fn render_tools_grid(
    tools: &[ToolSpec],
    this_view: &LauncherApp,
    palette: &ThemePalette,
    columns: usize,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let mut rows: Vec<Div> = Vec::new();
    let cols = columns.max(1);
    let mut idx = 0;

    while idx < tools.len() {
        let end = (idx + cols).min(tools.len());
        let mut row = div().w_full().flex().flex_row();

        for (col_pos, spec) in tools[idx..end].iter().enumerate() {
            let tool_number = this_view.tool_index(spec.id()) + 1;
            let card = render_tool_card(tool_number, spec, this_view, palette, cx);
            let framed = if col_pos > 0 {
                card.border_l_1().border_color(palette.border_subtle)
            } else {
                card
            };
            row = row.child(framed);
        }

        let filled = end - idx;
        if end == tools.len() && filled < cols {
            let span = cols - filled;
            let system_card = render_system_status_cell(this_view, palette, cx)
                .border_l_1()
                .border_color(palette.border_subtle);
            row = row.child(if span >= 2 {
                system_card.flex_grow(span as f32).flex_basis(px(0.0))
            } else {
                system_card
            });
        }

        rows.push(row.border_b_1().border_color(palette.border_subtle));
        idx = end;
    }

    if tools.is_empty() {
        rows.push(
            div()
                .w_full()
                .p(px(28.0))
                .border_b_1()
                .border_color(palette.border_subtle)
                .text_size(px(13.0))
                .text_color(palette.text_secondary)
                .child("Bu filtreye uyan araç bulunamadı."),
        );
    } else if tools.len().is_multiple_of(cols) {
        rows.push(
            div()
                .w_full()
                .border_b_1()
                .border_color(palette.border_subtle)
                .child(render_system_status_cell(this_view, palette, cx)),
        );
    }

    let mut container = div().w_full().flex().flex_col();
    for row in rows {
        container = container.child(row);
    }
    container
}

fn render_tool_card(
    index_one_based: usize,
    spec: &ToolSpec,
    app: &LauncherApp,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let runtime = app.runtime_for(spec.id());
    let badge_kind = runtime.badge();
    let badge_color = match badge_kind {
        ToolBadgeKind::UpToDate => palette.status_success,
        ToolBadgeKind::UpdateAvailable => palette.status_warning,
        ToolBadgeKind::Building => palette.accent_text,
        ToolBadgeKind::NotInstalled => palette.text_secondary,
        ToolBadgeKind::MissingPrereq | ToolBadgeKind::Error => palette.status_error,
    };

    let auto_update = app.settings().is_auto_update(spec.id());
    let tool_id_toggle = spec.id().to_owned();
    let tool_id_action = spec.id().to_owned();
    let tool_id_cancel = spec.id().to_owned();
    let entity_toggle = cx.entity().clone();
    let entity_action = cx.entity().clone();
    let entity_cancel = cx.entity().clone();

    let commit_color = if runtime.has_update() {
        palette.status_warning
    } else {
        palette.text_primary
    };

    let action_kind = match badge_kind {
        ToolBadgeKind::UpdateAvailable | ToolBadgeKind::NotInstalled => ButtonKind::Solid,
        ToolBadgeKind::Error => ButtonKind::DangerOutline,
        ToolBadgeKind::Building | ToolBadgeKind::UpToDate | ToolBadgeKind::MissingPrereq => {
            ButtonKind::Outline
        }
    };

    let top_accent_color = if runtime.building {
        palette.accent_fill
    } else {
        palette.border_subtle.opacity(0.0)
    };

    let mut body = div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(palette.text_secondary)
                        .child(format!(
                            "{index_one_based:02}  ·  {}",
                            tool_kind_label(spec.kind())
                        )),
                )
                .child(status_badge(badge_kind.label(), badge_color, palette)),
        )
        .child(
            div()
                .mt(px(4.0))
                .text_size(px(16.0))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(palette.text_primary)
                .child(spec.name().to_owned()),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(palette.text_secondary)
                .child(spec.repo().to_owned()),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(palette.text_secondary)
                .child(tool_detail_line(spec)),
        );

    if runtime.building {
        let stage = runtime
            .stage_line
            .clone()
            .unwrap_or_else(|| "İşlem yürütülüyor…".to_owned());
        body = body.child(
            div()
                .mt(px(6.0))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(palette.accent_text)
                        .child(stage),
                )
                .child(indeterminate_bar(palette)),
        );
    }

    if let Some(reason) = inline_issue_text(runtime) {
        body = body.child(
            div()
                .mt(px(8.0))
                .p(px(10.0))
                .bg(palette.surface_inner)
                .border_1()
                .border_color(palette.status_error)
                .rounded(px(2.0))
                .text_size(px(11.0))
                .text_color(palette.status_error)
                .child(reason),
        );
    }

    body = body.child(
        div()
            .mt(px(8.0))
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(10.0))
                    .text_color(palette.text_secondary)
                    .child("COMMIT"),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(commit_color)
                    .child(runtime.commit_summary()),
            ),
    );

    let mut actions = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(action_button(
            gpui_kit::ElementId::Name(format!("card-act-{}", spec.id()).into()),
            runtime.primary_action_label(spec.kind()),
            action_kind,
            palette,
            move |_, cx| {
                entity_action.update(cx, |this, cx| {
                    this.handle_primary_tool_action(&tool_id_action, cx);
                });
            },
        ));

    if runtime.building {
        actions = actions.child(action_button(
            gpui_kit::ElementId::Name(format!("card-cancel-{}", spec.id()).into()),
            "İptal",
            ButtonKind::Ghost,
            palette,
            move |_, cx| {
                entity_cancel.update(cx, |this, cx| this.cancel_tool(&tool_id_cancel, cx));
            },
        ));
    }

    let footer = div()
        .mt(px(16.0))
        .pt(px(12.0))
        .border_t_1()
        .border_color(palette.border_subtle)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(crate::widgets::industrial_switch(
                    gpui_kit::ElementId::Name(format!("card-auto-{}", spec.id()).into()),
                    auto_update,
                    palette,
                    move |_, cx| {
                        entity_toggle.update(cx, |this, cx| {
                            this.toggle_auto_update(&tool_id_toggle, cx);
                        });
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

    div()
        .flex_1()
        .min_w(px(280.0))
        .bg(palette.surface_main)
        .border_t_2()
        .border_color(top_accent_color)
        .p(px(18.0))
        .flex()
        .flex_col()
        .justify_between()
        .child(body)
        .child(footer)
}

fn render_system_status_cell(
    app: &LauncherApp,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let mut prereq_row = div().w_full().flex().flex_wrap().gap(px(10.0));
    for status in app.prerequisites() {
        let ok = status.is_available();
        let color = if ok {
            palette.status_success
        } else {
            palette.status_error
        };
        let label = if ok { "HAZIR" } else { "EKSİK" };
        let detail = if ok {
            status.version().unwrap_or("kurulu").to_owned()
        } else {
            "bulunamadı".to_owned()
        };
        prereq_row = prereq_row.child(
            div()
                .flex_1()
                .min_w(px(120.0))
                .p(px(10.0))
                .bg(palette.surface_inner)
                .border_1()
                .border_color(palette.border_subtle)
                .rounded(px(2.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(palette.text_primary)
                                .child(status.name().to_owned()),
                        )
                        .child(status_badge(label, color, palette)),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(palette.text_secondary)
                        .child(detail),
                ),
        );
    }

    let settings_entity = cx.entity().clone();
    let mode_label = if palette.is_dark { "Koyu" } else { "Açık" };

    div()
        .flex_1()
        .min_w(px(300.0))
        .bg(palette.surface_main)
        .p(px(18.0))
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(14.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(palette.text_secondary)
                        .child("SİSTEM DURUMU VE YAPILANDIRMA"),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(palette.text_primary)
                        .child("Önkoşullar"),
                )
                .child(prereq_row)
                .child(
                    div()
                        .mt(px(4.0))
                        .text_size(px(10.0))
                        .text_color(palette.text_secondary)
                        .child("KAYNAK DİZİNİ (SOURCES)"),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(palette.text_primary)
                        .child(app.paths().sources_dir().display().to_string()),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(palette.text_secondary)
                                .child(format!(
                                    "Tema: {mode_label}  ·  Vurgu rengi: {}",
                                    palette.accent_label
                                )),
                        )
                        .child(
                            div()
                                .w(px(10.0))
                                .h(px(10.0))
                                .rounded(px(1.0))
                                .bg(palette.accent_fill),
                        ),
                )
                .child(action_button(
                    "btn-appearance-settings",
                    "Görünüm ve Renk Ayarları…",
                    ButtonKind::Outline,
                    palette,
                    move |window, cx| {
                        settings_entity.update(cx, |this, cx| this.open_settings(window, cx));
                    },
                )),
        )
}

fn inline_issue_text(runtime: &ToolRuntime) -> Option<String> {
    if let Some(err) = &runtime.last_error {
        return Some(err.clone());
    }
    if let Some(missing) = &runtime.missing_prereq {
        return Some(format!(
            "{missing} komutu PATH içinde bulunamadı. Kurduktan sonra önkoşulları yeniden tara."
        ));
    }
    None
}
