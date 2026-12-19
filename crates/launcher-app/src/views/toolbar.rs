use gpui_kit::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, px,
};
use launcher_catalog::ViewMode;

use crate::app::LauncherApp;
use crate::state::{FilterCounts, ToolFilter};
use crate::theme::ThemePalette;
use crate::widgets::{ButtonKind, action_button, app_emblem};

pub fn render_toolbar(
    counts: FilterCounts,
    active_filter: ToolFilter,
    view_mode: ViewMode,
    checking: bool,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let filters = [
        (ToolFilter::All, counts.all),
        (ToolFilter::Installed, counts.installed),
        (ToolFilter::Missing, counts.missing),
        (ToolFilter::Updates, counts.updates),
    ];

    let mut filter_strip = div()
        .flex()
        .items_center()
        .border_1()
        .border_color(palette.border_subtle)
        .rounded(px(2.0))
        .bg(palette.surface_inner);

    for (idx, (filter, count)) in filters.into_iter().enumerate() {
        let selected = filter == active_filter;
        let bg = if selected {
            palette.surface_hover
        } else {
            palette.surface_inner
        };
        let fg = if selected {
            palette.text_primary
        } else {
            palette.text_secondary
        };
        let id = format!("filter-{}", idx);
        let item = div()
            .id(gpui_kit::ElementId::Name(id.into()))
            .cursor_pointer()
            .px(px(10.0))
            .h(px(30.0))
            .flex()
            .items_center()
            .bg(bg)
            .text_size(px(12.0))
            .font_weight(if selected {
                gpui_kit::FontWeight::SEMIBOLD
            } else {
                gpui_kit::FontWeight::NORMAL
            })
            .text_color(fg)
            .whitespace_nowrap()
            .hover({
                let hover_bg = palette.surface_hover;
                move |style| style.bg(hover_bg)
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set_filter(filter, cx);
            }))
            .child(format!("{} {}", filter.label(), count));

        filter_strip = filter_strip.child(if idx > 0 {
            item.border_l_1().border_color(palette.border_subtle)
        } else {
            item
        });
    }

    let mode_switch = div()
        .flex()
        .items_center()
        .border_1()
        .border_color(palette.border_subtle)
        .rounded(px(2.0))
        .bg(palette.surface_inner)
        .child(
            div()
                .id("view-grid")
                .cursor_pointer()
                .px(px(10.0))
                .h(px(30.0))
                .flex()
                .items_center()
                .text_size(px(12.0))
                .bg(if view_mode == ViewMode::Grid {
                    palette.surface_hover
                } else {
                    palette.surface_inner
                })
                .text_color(if view_mode == ViewMode::Grid {
                    palette.text_primary
                } else {
                    palette.text_secondary
                })
                .on_click(cx.listener(|this, _, _, cx| this.set_view_mode(ViewMode::Grid, cx)))
                .child("Izgara"),
        )
        .child(
            div()
                .id("view-table")
                .cursor_pointer()
                .px(px(10.0))
                .h(px(30.0))
                .border_l_1()
                .border_color(palette.border_subtle)
                .flex()
                .items_center()
                .text_size(px(12.0))
                .bg(if view_mode == ViewMode::Table {
                    palette.surface_hover
                } else {
                    palette.surface_inner
                })
                .text_color(if view_mode == ViewMode::Table {
                    palette.text_primary
                } else {
                    palette.text_secondary
                })
                .on_click(cx.listener(|this, _, _, cx| this.set_view_mode(ViewMode::Table, cx)))
                .child("Tablo"),
        );

    let check_label = if checking {
        "Kontrol Ediliyor…"
    } else {
        "Kontrol Et"
    };
    let check_entity = cx.entity().clone();
    let update_all_entity = cx.entity().clone();
    let settings_entity = cx.entity().clone();

    div()
        .w_full()
        .min_h(px(54.0))
        .px(px(16.0))
        .py(px(10.0))
        .bg(palette.surface_main)
        .border_b_1()
        .border_color(palette.border_subtle)
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(app_emblem(palette, 26.0))
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(palette.text_primary)
                        .child("dev-launcher"),
                ),
        )
        .child(filter_strip)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(mode_switch)
                .child(action_button(
                    "btn-check-all",
                    check_label,
                    ButtonKind::Outline,
                    palette,
                    move |_, cx| {
                        check_entity.update(cx, |this, cx| this.check_all_tools(cx));
                    },
                ))
                .child(action_button(
                    "btn-update-all",
                    "Tümünü Güncelle",
                    ButtonKind::Solid,
                    palette,
                    move |_, cx| {
                        update_all_entity.update(cx, |this, cx| this.update_all_outdated(cx));
                    },
                ))
                .child(action_button(
                    "btn-open-settings",
                    "Ayarlar…",
                    ButtonKind::Outline,
                    palette,
                    move |window, cx| {
                        settings_entity.update(cx, |this, cx| this.open_settings(window, cx));
                    },
                )),
        )
}
