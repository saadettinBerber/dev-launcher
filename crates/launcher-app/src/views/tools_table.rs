use gpui_kit::{Context, Div, IntoElement, ParentElement, Styled, div, px};
use launcher_catalog::ToolSpec;

use crate::app::LauncherApp;
use crate::state::{ToolBadgeKind, tool_kind_label};
use crate::theme::ThemePalette;
use crate::widgets::{
    BadgePopover, ButtonKind, action_button_sized, action_button_sized_with_tooltip,
    indeterminate_bar, industrial_switch, status_badge_popover, tool_icon_badge, tool_more_menu,
};

pub fn render_tools_table(
    tools: &[ToolSpec],
    app: &LauncherApp,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let header = div()
        .w_full()
        .px(px(18.0))
        .h(px(36.0))
        .bg(palette.surface_inset)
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

    let mut card = div()
        .w_full()
        .rounded(px(4.0))
        .overflow_hidden()
        .bg(palette.surface_card)
        .border_1()
        .border_color(palette.border_subtle)
        .flex()
        .flex_col()
        .child(header);

    for (idx, spec) in tools.iter().enumerate() {
        let is_last = idx + 1 == tools.len();
        card = card.child(render_table_row(spec, is_last, app, palette, cx));
    }

    if tools.is_empty() {
        card = card.child(
            div()
                .w_full()
                .p(px(24.0))
                .text_size(px(13.0))
                .text_color(palette.text_secondary)
                .child("Bu filtreye veya aramaya uyan araç bulunamadı."),
        );
    }

    div()
        .w_full()
        .px(px(24.0))
        .pb(px(20.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(card)
        .child(
            div()
                .px(px(2.0))
                .text_size(px(12.0))
                .text_color(palette.text_secondary)
                .child(
                    "Derleme sonrası her cargo_bin aracının target/ klasörü cargo clean ile otomatik temizlenir. Önkoşul detayları üst çubuktaki göstergeden açılır.",
                ),
        )
}

fn render_table_row(
    spec: &ToolSpec,
    is_last: bool,
    app: &LauncherApp,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let runtime = app.runtime_for(spec.id());
    let badge_kind = runtime.badge();
    let badge_color = runtime.badge_color(palette);
    let action_kind = runtime.action_button_kind();
    let commit_color = if runtime.has_update() {
        palette.status_warning
    } else if runtime.has_external_up_to_date() {
        palette.status_success
    } else if badge_kind == ToolBadgeKind::External {
        palette.status_info
    } else {
        palette.text_primary
    };

    let auto_update = app.settings().is_auto_update(spec.id());
    let id_toggle = spec.id().to_owned();
    let id_act = spec.id().to_owned();
    let id_cancel = spec.id().to_owned();
    let e_toggle = cx.entity().clone();
    let e_act = cx.entity().clone();
    let e_menu = cx.entity().clone();
    let e_cancel = cx.entity().clone();

    let mut name_col = div()
        .w(px(290.0))
        .pr(px(12.0))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(tool_icon_badge(
                    &spec.effective_monogram(),
                    spec.kind(),
                    app.icon_path_for(spec),
                    28.0,
                    palette,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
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
                                .overflow_hidden()
                                .child(spec.repo().to_owned()),
                        ),
                ),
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

    let mut action_col =
        div()
            .flex_1()
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(action_button_sized_with_tooltip(
                gpui_kit::ElementId::Name(format!("tbl-act-{}", spec.id()).into()),
                runtime.primary_action_label(spec.kind()),
                action_kind,
                Some(112.0),
                30.0,
                Some(runtime.primary_action_tooltip(spec.kind()).to_owned()),
                palette,
                move |_, cx| {
                    e_act.update(cx, |this, cx| this.handle_primary_tool_action(&id_act, cx));
                },
            ));

    if runtime.building {
        action_col = action_col.child(action_button_sized(
            gpui_kit::ElementId::Name(format!("tbl-cancel-{}", spec.id()).into()),
            "İptal",
            ButtonKind::Ghost,
            None,
            30.0,
            palette,
            move |_, cx| {
                e_cancel.update(cx, |this, cx| this.cancel_tool(&id_cancel, cx));
            },
        ));
    } else {
        action_col = action_col.child(tool_more_menu(
            gpui_kit::ElementId::Name(format!("tbl-more-{}", spec.id()).into()),
            spec,
            runtime,
            e_menu,
            30.0,
        ));
    }

    let row = div()
        .w_full()
        .px(px(18.0))
        .py(px(14.0))
        .bg(if runtime.has_update() {
            palette.surface_hover
        } else {
            palette.surface_card
        })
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
        .child(div().w(px(160.0)).flex().child(status_badge_popover(
            BadgePopover {
                id: gpui_kit::ElementId::Name(format!("tbl-badge-{}", spec.id()).into()),
                label: badge_kind.label(),
                color: badge_color,
                detail: runtime.badge_detail(spec),
            },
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
        .child(action_col);

    if is_last {
        row
    } else {
        row.border_b_1().border_color(palette.border_subtle)
    }
}
