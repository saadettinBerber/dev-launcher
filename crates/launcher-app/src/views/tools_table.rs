use gpui_kit::{Context, Div, IntoElement, ParentElement, Styled, div, px};
use launcher_catalog::ToolSpec;

use crate::app::LauncherApp;
use crate::state::{ToolBadgeKind, tool_kind_label};
use crate::theme::ThemePalette;
use crate::widgets::{
    ButtonKind, action_button, indeterminate_bar, industrial_switch, status_badge,
};

pub fn render_tools_table(
    tools: &[ToolSpec],
    app: &LauncherApp,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let header = div()
        .w_full()
        .px(px(16.0))
        .h(px(34.0))
        .bg(palette.surface_inner)
        .border_b_1()
        .border_color(palette.border_subtle)
        .flex()
        .items_center()
        .text_size(px(10.0))
        .text_color(palette.text_secondary)
        .child(div().w(px(290.0)).child("ARAÇ"))
        .child(div().w(px(140.0)).child("TÜR"))
        .child(div().w(px(160.0)).child("DURUM"))
        .child(div().w(px(180.0)).child("COMMIT"))
        .child(div().w(px(110.0)).child("OTO GÜNCEL"))
        .child(div().flex_1().child("EYLEM"));

    let mut table = div().w_full().flex().flex_col().child(header);

    for spec in tools {
        table = table.child(render_table_row(spec, app, palette, cx));
    }

    if tools.is_empty() {
        table = table.child(
            div()
                .w_full()
                .p(px(24.0))
                .border_b_1()
                .border_color(palette.border_subtle)
                .text_size(px(13.0))
                .text_color(palette.text_secondary)
                .child("Bu filtreye uyan araç bulunamadı."),
        );
    }

    table.child(render_table_footer(app, palette, cx))
}

fn render_table_row(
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
    let action_kind = match badge_kind {
        ToolBadgeKind::UpdateAvailable | ToolBadgeKind::NotInstalled => ButtonKind::Solid,
        ToolBadgeKind::Error => ButtonKind::DangerOutline,
        _ => ButtonKind::Outline,
    };
    let commit_color = if runtime.has_update() {
        palette.status_warning
    } else {
        palette.text_primary
    };

    let auto_update = app.settings().is_auto_update(spec.id());
    let id_toggle = spec.id().to_owned();
    let id_act = spec.id().to_owned();
    let id_log = spec.id().to_owned();
    let id_cancel = spec.id().to_owned();
    let e_toggle = cx.entity().clone();
    let e_act = cx.entity().clone();
    let e_log = cx.entity().clone();
    let e_cancel = cx.entity().clone();

    let mut name_col = div()
        .w(px(290.0))
        .pr(px(12.0))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(palette.text_primary)
                .child(spec.name().to_owned()),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(palette.text_secondary)
                .child(spec.repo().to_owned()),
        );

    if runtime.building {
        let stage = runtime
            .stage_line
            .clone()
            .unwrap_or_else(|| "İşlem sürüyor…".to_owned());
        name_col = name_col.child(
            div()
                .mt(px(4.0))
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(palette.accent_text)
                        .child(stage),
                )
                .child(indeterminate_bar(palette)),
        );
    } else if let Some(err) = &runtime.last_error {
        name_col = name_col.child(
            div()
                .mt(px(3.0))
                .text_size(px(11.0))
                .text_color(palette.status_error)
                .child(err.clone()),
        );
    } else if let Some(missing) = &runtime.missing_prereq {
        name_col = name_col.child(
            div()
                .mt(px(3.0))
                .text_size(px(11.0))
                .text_color(palette.status_error)
                .child(format!("{missing} komutu PATH içinde bulunamadı.")),
        );
    }

    let mut action_col = div()
        .flex_1()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(action_button(
            gpui_kit::ElementId::Name(format!("tbl-act-{}", spec.id()).into()),
            runtime.primary_action_label(spec.kind()),
            action_kind,
            palette,
            move |_, cx| {
                e_act.update(cx, |this, cx| this.handle_primary_tool_action(&id_act, cx));
            },
        ));

    if runtime.building {
        action_col = action_col.child(action_button(
            gpui_kit::ElementId::Name(format!("tbl-cancel-{}", spec.id()).into()),
            "İptal",
            ButtonKind::Ghost,
            palette,
            move |_, cx| {
                e_cancel.update(cx, |this, cx| this.cancel_tool(&id_cancel, cx));
            },
        ));
    } else {
        action_col = action_col.child(action_button(
            gpui_kit::ElementId::Name(format!("tbl-log-{}", spec.id()).into()),
            "Log",
            ButtonKind::Ghost,
            palette,
            move |_, cx| {
                e_log.update(cx, |this, cx| this.open_log_for_tool(&id_log, cx));
            },
        ));
    }

    div()
        .w_full()
        .px(px(16.0))
        .py(px(12.0))
        .bg(palette.surface_main)
        .border_b_1()
        .border_color(palette.border_subtle)
        .flex()
        .items_center()
        .child(name_col)
        .child(
            div()
                .w(px(140.0))
                .text_size(px(11.0))
                .text_color(palette.text_secondary)
                .child(tool_kind_label(spec.kind())),
        )
        .child(div().w(px(160.0)).flex().child(status_badge(
            badge_kind.label(),
            badge_color,
            palette,
        )))
        .child(
            div()
                .w(px(180.0))
                .text_size(px(12.0))
                .text_color(commit_color)
                .child(runtime.commit_summary()),
        )
        .child(div().w(px(110.0)).child(industrial_switch(
            gpui_kit::ElementId::Name(format!("tbl-auto-{}", spec.id()).into()),
            auto_update,
            palette,
            move |_, cx| {
                e_toggle.update(cx, |this, cx| this.toggle_auto_update(&id_toggle, cx));
            },
        )))
        .child(action_col)
}

fn render_table_footer(
    app: &LauncherApp,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let mut chips = div().flex().flex_wrap().items_center().gap(px(8.0));
    for status in app.prerequisites() {
        let color = if status.is_available() {
            palette.status_success
        } else {
            palette.status_error
        };
        let label = format!(
            "{} {}",
            status.name().to_ascii_uppercase(),
            if status.is_available() {
                "HAZIR"
            } else {
                "EKSİK"
            }
        );
        chips = chips.child(status_badge(&label, color, palette));
    }

    let settings_entity = cx.entity().clone();
    div()
        .w_full()
        .p(px(18.0))
        .bg(palette.surface_main)
        .border_b_1()
        .border_color(palette.border_subtle)
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(14.0))
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(palette.text_secondary)
                                        .child("DİZİN İZOLASYONU"),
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
                                .gap(px(14.0))
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(palette.text_secondary)
                                        .child("ÖNKOŞULLAR"),
                                )
                                .child(chips),
                        ),
                )
                .child(action_button(
                    "tbl-appearance-btn",
                    "Görünüm ve Renk Ayarları…",
                    ButtonKind::Outline,
                    palette,
                    move |window, cx| {
                        settings_entity.update(cx, |this, cx| this.open_settings(window, cx));
                    },
                )),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(palette.text_secondary)
                .child(
                    "Derleme sonrası cargo_bin araçlarının target/ klasörü otomatik temizlenir.",
                ),
        )
}
