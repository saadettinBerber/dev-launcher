#[cfg(target_os = "linux")]
use gpui_kit::Subscription;
use gpui_kit::{
    App, Context, Decorations, ElementId, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Render, StatefulInteractiveElement, Styled, Window, WindowButton,
    WindowButtonLayout, WindowControlArea, WindowControls,
    component::{Icon, IconName, InteractiveElementExt as _, Sizable, input::Input},
    div, px,
};
use launcher_catalog::ViewMode;

use crate::app::LauncherApp;
use crate::state::{ActiveScreen, FilterCounts, SettingsSection, ToolFilter};
use crate::theme::ThemePalette;
use crate::widgets::{ButtonKind, action_button, app_emblem};

const HEADER_HEIGHT: f32 = 54.0;
const WINDOW_CONTROL_SIZE: f32 = 30.0;
const WINDOW_CONTROLS_REST_OPACITY: f32 = 0.35;

struct HeaderWindowState {
    should_move: bool,
    hovered: bool,
    #[cfg(target_os = "linux")]
    _button_layout_subscription: Subscription,
}

impl Render for HeaderWindowState {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

pub fn render_global_header(
    app: &LauncherApp,
    active_screen: ActiveScreen,
    log_open: bool,
    palette: &ThemePalette,
    window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement + use<> {
    let custom_titlebar = !cfg!(target_os = "macos");
    let is_linux = cfg!(target_os = "linux");
    let is_windows = cfg!(target_os = "windows");
    let is_client_decorated = matches!(window.window_decorations(), Decorations::Client { .. });
    let show_window_controls = custom_titlebar && (!is_linux || is_client_decorated);
    let header_state = window.use_state(cx, |_window, _state_cx| HeaderWindowState {
        should_move: false,
        hovered: false,
        #[cfg(target_os = "linux")]
        _button_layout_subscription: _state_cx
            .observe_button_layout_changed(_window, |_, _, cx| cx.notify()),
    });
    let header_hovered = header_state.read(cx).hovered;
    let button_layout = resolve_window_button_layout(cx);
    let supported_controls = window.window_controls();
    let is_maximized = window.is_maximized();
    let left_controls = filter_supported_buttons(button_layout.left, supported_controls);
    let right_controls = filter_supported_buttons(button_layout.right, supported_controls);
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
        .min_w(px(120.0))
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
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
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
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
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

    let mut right_actions = div().flex().flex_shrink_0().items_center().gap(px(10.0));
    if let Some(label) = app.self_update_state().header_pill_label() {
        right_actions = right_actions.child(self_update_pill(label, palette, cx));
    }
    right_actions = right_actions.child(prereq_button).child(
        div()
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .child(action_button(
                "header-live-log",
                "Canlı Log",
                log_kind,
                palette,
                move |_, cx| {
                    e_log.update(cx, |this, cx| this.toggle_log_drawer(cx));
                },
            )),
    );
    if show_window_controls && !right_controls.is_empty() {
        right_actions = right_actions.child(render_window_controls(
            "window-controls-end",
            &right_controls,
            is_maximized,
            header_hovered,
            true,
            palette,
        ));
    }

    let mut left_group = div()
        .h_full()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(20.0));
    if show_window_controls && is_linux && !left_controls.is_empty() {
        left_group = left_group.child(render_window_controls(
            "window-controls-start",
            &left_controls,
            is_maximized,
            header_hovered,
            false,
            palette,
        ));
    }
    let mut brand = div()
        .id("header-brand")
        .h_full()
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(app_emblem(32.0))
        .child(
            div()
                .text_size(px(14.0))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(palette.text_primary)
                .whitespace_nowrap()
                .child("dev-launcher"),
        );
    if is_windows {
        brand = brand.window_control_area(WindowControlArea::Drag);
    }
    left_group = left_group.child(brand).child(tabs);

    let mut header = div()
        .id("global-header")
        .w_full()
        .h(px(HEADER_HEIGHT))
        .px(px(20.0))
        .bg(palette.surface_card)
        .border_b_1()
        .border_color(palette.border_subtle)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .on_hover(
            window.listener_for(&header_state, |state, hovered: &bool, _, cx| {
                if state.hovered != *hovered {
                    state.hovered = *hovered;
                    cx.notify();
                }
            }),
        );

    if is_windows {
        // Native drag regions receive title-bar input, so only mark the brand
        // and the empty space between interactive groups as draggable.
        let drag_spacer = || {
            div()
                .h_full()
                .w(px(16.0))
                .flex_grow(1.0)
                .flex_shrink_0()
                .window_control_area(WindowControlArea::Drag)
        };
        return header
            .gap(px(0.0))
            .child(left_group)
            .child(drag_spacer())
            .child(search_box.flex_grow(0.0).flex_basis(px(420.0)))
            .child(drag_spacer())
            .child(right_actions);
    }

    if custom_titlebar {
        header = header
            .window_control_area(WindowControlArea::Drag)
            .on_double_click(|_, window, _| window.zoom_window())
            .on_mouse_down_out(window.listener_for(&header_state, |state, _, _, _| {
                state.should_move = false;
            }))
            .on_mouse_down(
                MouseButton::Left,
                window.listener_for(&header_state, |state, _, window, _| {
                    state.should_move = !window.default_prevented();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                window.listener_for(&header_state, |state, _, _, _| {
                    state.should_move = false;
                }),
            )
            .on_mouse_move(window.listener_for(
                &header_state,
                |state, event: &gpui_kit::MouseMoveEvent, window, cx| {
                    if event.pressed_button != Some(MouseButton::Left) {
                        state.should_move = false;
                        return;
                    }
                    if state.should_move {
                        state.should_move = false;
                        cx.stop_active_drag(window);
                        window.start_window_move();
                    }
                },
            ));
    }

    if is_linux && is_client_decorated {
        header = header.on_mouse_down(MouseButton::Right, |ev, window, _| {
            window.show_window_menu(ev.position);
        });
    }

    header
        .child(left_group)
        .child(search_box)
        .child(right_actions)
}

fn resolve_window_button_layout(_cx: &App) -> WindowButtonLayout {
    #[cfg(target_os = "linux")]
    {
        _cx.button_layout()
            .unwrap_or_else(WindowButtonLayout::linux_default)
    }

    #[cfg(not(target_os = "linux"))]
    {
        WindowButtonLayout {
            left: [None; gpui_kit::MAX_BUTTONS_PER_SIDE],
            right: [
                Some(WindowButton::Minimize),
                Some(WindowButton::Maximize),
                Some(WindowButton::Close),
            ],
        }
    }
}

fn filter_supported_buttons(
    buttons: [Option<WindowButton>; gpui_kit::MAX_BUTTONS_PER_SIDE],
    supported: WindowControls,
) -> Vec<WindowButton> {
    buttons
        .into_iter()
        .flatten()
        .filter(|button| match button {
            WindowButton::Minimize => supported.minimize,
            WindowButton::Maximize => supported.maximize,
            WindowButton::Close => true,
        })
        .collect()
}

fn render_window_controls(
    id: &'static str,
    buttons: &[WindowButton],
    is_maximized: bool,
    header_hovered: bool,
    leading_divider: bool,
    palette: &ThemePalette,
) -> impl IntoElement + use<> {
    let mut strip = div()
        .flex()
        .items_center()
        .gap(px(2.0))
        .p(px(2.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(if header_hovered {
            palette.border_subtle
        } else {
            palette.surface_card
        })
        .bg(if header_hovered {
            palette.surface_inset
        } else {
            palette.surface_card
        })
        .opacity(if header_hovered {
            1.0
        } else {
            WINDOW_CONTROLS_REST_OPACITY
        });

    for button in buttons {
        strip = strip.child(render_window_control_button(*button, is_maximized, palette));
    }

    let mut wrapper = div()
        .id(id)
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(10.0));

    // The Windows backend records native caption button presses after GPUI dispatch.
    if !cfg!(target_os = "windows") {
        wrapper = wrapper.on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        });
    }

    let divider = div()
        .w(px(1.0))
        .h(px(20.0))
        .bg(palette.border_subtle)
        .flex_shrink_0();

    if leading_divider {
        wrapper = wrapper.child(divider).child(strip);
    } else {
        wrapper = wrapper.child(strip).child(divider);
    }

    wrapper
}

fn render_window_control_button(
    button: WindowButton,
    is_maximized: bool,
    palette: &ThemePalette,
) -> impl IntoElement + use<> {
    let (id, icon_name, control_area, is_close) = match button {
        WindowButton::Minimize => (
            "win-ctrl-minimize",
            IconName::WindowMinimize,
            WindowControlArea::Min,
            false,
        ),
        WindowButton::Maximize if is_maximized => (
            "win-ctrl-restore",
            IconName::WindowRestore,
            WindowControlArea::Max,
            false,
        ),
        WindowButton::Maximize => (
            "win-ctrl-maximize",
            IconName::WindowMaximize,
            WindowControlArea::Max,
            false,
        ),
        WindowButton::Close => (
            "win-ctrl-close",
            IconName::WindowClose,
            WindowControlArea::Close,
            true,
        ),
    };

    let hover_bg = if is_close {
        palette.status_error
    } else {
        palette.surface_hover
    };
    let hover_fg = if is_close {
        palette.btn_primary_fg
    } else {
        palette.text_primary
    };

    let mut btn = div()
        .id(ElementId::Name(id.into()))
        .cursor_pointer()
        .w(px(WINDOW_CONTROL_SIZE))
        .h(px(WINDOW_CONTROL_SIZE))
        .rounded(px(3.0))
        .flex()
        .items_center()
        .justify_center()
        .text_color(palette.text_secondary)
        .hover(move |style| style.bg(hover_bg).text_color(hover_fg))
        .child(Icon::new(icon_name).small());

    if cfg!(target_os = "windows") {
        btn = btn.window_control_area(control_area);
    } else {
        btn = btn
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                match button {
                    WindowButton::Minimize => window.minimize_window(),
                    WindowButton::Maximize => window.zoom_window(),
                    WindowButton::Close => {
                        if cx.windows().len() <= 1 {
                            cx.quit();
                        } else {
                            window.remove_window();
                        }
                    }
                }
            });
    }

    btn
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
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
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
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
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

#[cfg(test)]
mod tests {
    use super::filter_supported_buttons;
    use gpui_kit::{WindowButton, WindowControls};

    #[test]
    fn filters_window_controls_by_compositor_capabilities() {
        let buttons = [
            Some(WindowButton::Minimize),
            Some(WindowButton::Maximize),
            Some(WindowButton::Close),
        ];
        let tiling = WindowControls {
            fullscreen: true,
            maximize: false,
            minimize: false,
            window_menu: true,
        };
        let full = WindowControls {
            fullscreen: true,
            maximize: true,
            minimize: true,
            window_menu: true,
        };

        assert_eq!(
            filter_supported_buttons(buttons, tiling),
            vec![WindowButton::Close]
        );
        assert_eq!(
            filter_supported_buttons(buttons, full),
            vec![
                WindowButton::Minimize,
                WindowButton::Maximize,
                WindowButton::Close
            ]
        );
    }
}
