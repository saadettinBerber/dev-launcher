use gpui_kit::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    component::input::Input, div, px,
};
use launcher_catalog::ViewMode;

use crate::app::LauncherApp;
use crate::state::{ActiveScreen, FilterCounts, SettingsSection, ToolFilter};
use crate::theme::ThemePalette;
use crate::widgets::{ButtonKind, action_button, app_emblem};

pub fn render_global_header(
    app: &LauncherApp,
    active_screen: ActiveScreen,
    log_open: bool,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement + use<> {
    let total_prereqs = app.prerequisites().len();
    let ready_prereqs = app
        .prerequisites()
        .iter()
        .filter(|status| status.is_available())
        .count();
    let has_missing_prereq = ready_prereqs < total_prereqs;
    let prereq_dot = if has_missing_prereq {
        palette.status_error
    } else {
        palette.status_success
    };

    let e_tools = cx.entity().clone();
    let e_settings = cx.entity().clone();
    let e_guide = cx.entity().clone();
    let e_prereqs = cx.entity().clone();
    let e_log = cx.entity().clone();

    let tools_active = active_screen == ActiveScreen::Tools;
    let settings_active = active_screen == ActiveScreen::Settings;
    let guide_active = active_screen == ActiveScreen::Guide;

    let tabs = div()
        .h_full()
        .flex()
        .items_center()
        .gap(px(2.0))
        .child(header_tab(
            "nav-tools",
            "Araçlar",
            tools_active,
            palette,
            move |_, cx| e_tools.update(cx, |this, cx| this.close_settings(cx)),
        ))
        .child(header_tab(
            "nav-settings",
            "Ayarlar",
            settings_active,
            palette,
            move |window, cx| e_settings.update(cx, |this, cx| this.open_settings(window, cx)),
        ))
        .child(header_tab(
            "nav-guide",
            "Rehber",
            guide_active,
            palette,
            move |_, cx| e_guide.update(cx, |this, cx| this.open_guide(cx)),
        ));

    let active_search_input = match active_screen {
        ActiveScreen::Tools => app.search_input(),
        ActiveScreen::Settings => app.settings_search_input(),
        ActiveScreen::Guide => app.guide_search_input(),
    };
    let show_clear_search = (guide_active || settings_active)
        && !active_search_input.read(cx).value().trim().is_empty();
    let mut search_bar = div()
        .flex_1()
        .max_w(px(420.0))
        .min_w(px(180.0))
        .h(px(34.0))
        .px(px(12.0))
        .rounded(px(4.0))
        .bg(palette.surface_inset)
        .border_1()
        .border_color(if show_clear_search {
            palette.accent_fill
        } else {
            palette.border_subtle
        })
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(Input::new(active_search_input).appearance(false)),
        );

    if show_clear_search {
        let e_clear = cx.entity().clone();
        let clear_id = if settings_active {
            "settings-header-clear-search"
        } else {
            "guide-header-clear-search"
        };
        search_bar = search_bar.child(
            div()
                .id(clear_id)
                .cursor_pointer()
                .px(px(8.0))
                .h(px(20.0))
                .rounded(px(3.0))
                .bg(palette.surface_card)
                .border_1()
                .border_color(palette.border_subtle)
                .flex()
                .items_center()
                .text_size(px(10.5))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(palette.text_secondary)
                .hover({
                    let hover_bg = palette.surface_hover;
                    move |style| style.bg(hover_bg)
                })
                .on_click(move |_, window, cx| {
                    e_clear.update(cx, |this, cx| {
                        if settings_active {
                            this.clear_settings_search(window, cx);
                        } else {
                            this.clear_guide_search(window, cx);
                        }
                    });
                })
                .child("Sil"),
        );
    }

    let search_box = search_bar.child(
        div()
            .text_size(px(10.0))
            .text_color(palette.text_secondary)
            .whitespace_nowrap()
            .child("Cmd+K"),
    );

    let prereq_button = div()
        .id("header-prereqs")
        .cursor_pointer()
        .h(px(32.0))
        .px(px(12.0))
        .rounded(px(4.0))
        .bg(palette.surface_inset)
        .border_1()
        .border_color(palette.border_subtle)
        .flex()
        .items_center()
        .gap(px(8.0))
        .text_size(px(12.0))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(palette.text_primary)
        .whitespace_nowrap()
        .hover({
            let hover_bg = palette.surface_hover;
            move |style| style.bg(hover_bg)
        })
        .on_click(move |_, window, cx| {
            e_prereqs.update(cx, |this, cx| {
                this.open_settings_section(SettingsSection::Prerequisites, window, cx);
            });
        })
        .child(div().w(px(7.0)).h(px(7.0)).rounded(px(4.0)).bg(prereq_dot))
        .child(format!("Önkoşullar {ready_prereqs}/{total_prereqs}"));

    let log_kind = if log_open {
        ButtonKind::AccentOutline
    } else {
        ButtonKind::Inset
    };

    let mut right_actions = div().flex().items_center().gap(px(10.0));
    if let Some(label) = app.self_update_state().header_pill_label() {
        right_actions = right_actions.child(self_update_pill(label, palette, cx));
    }
    right_actions = right_actions.child(prereq_button).child(action_button(
        "header-live-log",
        "Canlı Log",
        log_kind,
        palette,
        move |_, cx| {
            e_log.update(cx, |this, cx| this.toggle_log_drawer(cx));
        },
    ));

    div()
        .w_full()
        .h(px(54.0))
        .px(px(20.0))
        .bg(palette.surface_card)
        .border_b_1()
        .border_color(palette.border_subtle)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .child(
            div()
                .h_full()
                .flex()
                .items_center()
                .gap(px(20.0))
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
                                .whitespace_nowrap()
                                .child("dev-launcher"),
                        ),
                )
                .child(tabs),
        )
        .child(search_box)
        .child(right_actions)
}

fn self_update_pill(
    label: &str,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement + use<> {
    let e_about = cx.entity().clone();
    let hover_bg = palette.surface_hover;
    let dot = div()
        .w(px(7.0))
        .h(px(7.0))
        .rounded(px(4.0))
        .bg(palette.status_warning);
    div()
        .id("header-self-update")
        .cursor_pointer()
        .h(px(32.0))
        .px(px(12.0))
        .rounded(px(4.0))
        .bg(palette.surface_inset)
        .border_1()
        .border_color(palette.status_warning)
        .flex()
        .items_center()
        .gap(px(7.0))
        .text_size(px(12.0))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(palette.text_primary)
        .whitespace_nowrap()
        .hover(move |style| style.bg(hover_bg))
        .on_click(move |_, window, cx| {
            e_about.update(cx, |this, cx| {
                this.open_settings_section(SettingsSection::About, window, cx)
            });
        })
        .child(dot)
        .child(label.to_owned())
}

fn header_tab<F>(
    id: &'static str,
    label: &'static str,
    active: bool,
    palette: &ThemePalette,
    on_click: F,
) -> impl IntoElement
where
    F: Fn(&mut gpui_kit::Window, &mut gpui_kit::App) + 'static,
{
    div()
        .id(id)
        .cursor_pointer()
        .h_full()
        .px(px(16.0))
        .bg(if active {
            palette.surface_hover
        } else {
            palette.surface_card
        })
        .border_b_2()
        .border_color(if active {
            palette.accent_fill
        } else {
            palette.surface_card
        })
        .flex()
        .items_center()
        .text_size(px(13.0))
        .font_weight(if active {
            gpui_kit::FontWeight::SEMIBOLD
        } else {
            gpui_kit::FontWeight::MEDIUM
        })
        .text_color(if active {
            palette.text_primary
        } else {
            palette.text_secondary
        })
        .hover({
            let hover_bg = palette.surface_hover;
            move |style| style.bg(hover_bg)
        })
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(label)
}

pub fn render_tools_subbar(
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
        .rounded(px(4.0))
        .overflow_hidden()
        .bg(palette.surface_card);

    for (idx, (filter, count)) in filters.into_iter().enumerate() {
        let selected = filter == active_filter;
        let item = div()
            .id(gpui_kit::ElementId::Name(format!("filter-{idx}").into()))
            .cursor_pointer()
            .px(px(14.0))
            .h(px(34.0))
            .flex()
            .items_center()
            .bg(if selected {
                palette.surface_hover
            } else {
                palette.surface_card
            })
            .border_b_2()
            .border_color(if selected {
                palette.accent_fill
            } else {
                palette.surface_card
            })
            .text_size(px(12.0))
            .font_weight(if selected {
                gpui_kit::FontWeight::SEMIBOLD
            } else {
                gpui_kit::FontWeight::NORMAL
            })
            .text_color(if selected {
                palette.text_primary
            } else {
                palette.text_secondary
            })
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
        .rounded(px(4.0))
        .overflow_hidden()
        .bg(palette.surface_card)
        .child(
            div()
                .id("view-grid")
                .cursor_pointer()
                .px(px(12.0))
                .h(px(32.0))
                .flex()
                .items_center()
                .text_size(px(12.0))
                .font_weight(if view_mode == ViewMode::Grid {
                    gpui_kit::FontWeight::SEMIBOLD
                } else {
                    gpui_kit::FontWeight::NORMAL
                })
                .bg(if view_mode == ViewMode::Grid {
                    palette.surface_inset
                } else {
                    palette.surface_card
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
                .px(px(12.0))
                .h(px(32.0))
                .border_l_1()
                .border_color(palette.border_subtle)
                .flex()
                .items_center()
                .text_size(px(12.0))
                .font_weight(if view_mode == ViewMode::Table {
                    gpui_kit::FontWeight::SEMIBOLD
                } else {
                    gpui_kit::FontWeight::NORMAL
                })
                .bg(if view_mode == ViewMode::Table {
                    palette.surface_inset
                } else {
                    palette.surface_card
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

    div()
        .w_full()
        .px(px(24.0))
        .pt(px(16.0))
        .pb(px(14.0))
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(filter_strip)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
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
                .child(mode_switch),
        )
}
