use gpui_kit::{
    Context, CursorStyle, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, StatefulInteractiveElement, Styled, div, px,
};

use crate::app::LauncherApp;
use crate::state::{FilterCounts, LogEntry, LogLevel};
use crate::theme::ThemePalette;
use crate::widgets::{ButtonKind, action_button_sized, status_badge};

pub fn render_log_drawer(
    entries: &[LogEntry],
    selected_tool: Option<&str>,
    is_building: bool,
    log_height: f32,
    is_expanded: bool,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let e_expand = cx.entity().clone();
    let e_copy = cx.entity().clone();
    let e_clear = cx.entity().clone();
    let e_close = cx.entity().clone();

    let title = match selected_tool {
        Some(id) => format!("CANLI LOG  ·  {id}"),
        None => "CANLI LOG".to_owned(),
    };

    let resize_handle = div()
        .id("log-resize-handle")
        .w_full()
        .h(px(7.0))
        .cursor(CursorStyle::ResizeUpDown)
        .bg(palette.surface_card)
        .flex()
        .items_center()
        .justify_center()
        .hover({
            let hover_bg = palette.surface_hover;
            move |style| style.bg(hover_bg)
        })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, event: &MouseDownEvent, _, _| {
                this.start_log_resize(event);
            }),
        )
        .child(
            div()
                .w(px(40.0))
                .h(px(2.0))
                .rounded(px(1.0))
                .bg(palette.border_subtle),
        );

    let header = div()
        .w_full()
        .h(px(40.0))
        .px(px(18.0))
        .bg(palette.surface_card)
        .border_b_1()
        .border_color(palette.border_subtle)
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(palette.text_primary)
                        .child(title),
                )
                .child(status_badge(
                    if is_building { "CANLI AKIŞ" } else { "HAZIR" },
                    if is_building {
                        palette.accent_text
                    } else {
                        palette.text_secondary
                    },
                    palette,
                )),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(action_button_sized(
                    "log-expand",
                    if is_expanded {
                        "Küçült"
                    } else {
                        "Genişlet"
                    },
                    ButtonKind::Inset,
                    None,
                    28.0,
                    palette,
                    move |_, cx| {
                        e_expand.update(cx, |this, cx| this.toggle_log_expanded(cx));
                    },
                ))
                .child(action_button_sized(
                    "log-copy",
                    "Kopyala",
                    ButtonKind::Inset,
                    None,
                    28.0,
                    palette,
                    move |_, cx| {
                        e_copy.update(cx, |this, cx| this.copy_logs(cx));
                    },
                ))
                .child(action_button_sized(
                    "log-clear",
                    "Temizle",
                    ButtonKind::Inset,
                    None,
                    28.0,
                    palette,
                    move |_, cx| {
                        e_clear.update(cx, |this, cx| this.clear_logs(cx));
                    },
                ))
                .child(action_button_sized(
                    "log-close",
                    "Kapat",
                    ButtonKind::Ghost,
                    None,
                    28.0,
                    palette,
                    move |_, cx| {
                        e_close.update(cx, |this, cx| this.toggle_log_drawer(cx));
                    },
                )),
        );

    let mut body = div()
        .id("log-scroll-body")
        .w_full()
        .h(px(log_height))
        .overflow_y_scroll()
        .bg(palette.surface_log_inner)
        .px(px(18.0))
        .py(px(12.0))
        .flex()
        .flex_col()
        .gap(px(4.0));

    if entries.is_empty() {
        body = body.child(
            div()
                .text_size(px(12.0))
                .text_color(palette.text_secondary)
                .child("Henüz işlem çıktısı yok."),
        );
    } else {
        for entry in entries.iter().rev().take(200).rev() {
            let color = match entry.level {
                LogLevel::Info | LogLevel::Git => palette.text_primary,
                LogLevel::Cargo => palette.accent_text,
                LogLevel::Success => palette.status_success,
                LogLevel::Warn => palette.status_warning,
                LogLevel::Error => palette.status_error,
            };
            body = body.child(
                div()
                    .flex()
                    .gap(px(12.0))
                    .text_size(px(12.0))
                    .child(
                        div()
                            .w(px(58.0))
                            .text_color(palette.text_secondary)
                            .child(entry.timestamp.clone()),
                    )
                    .child(div().w(px(68.0)).text_color(color).child(entry.level.tag()))
                    .child(
                        div()
                            .flex_1()
                            .text_color(color)
                            .child(format!("{}: {}", entry.tool_id, entry.message)),
                    ),
            );
        }
    }

    div().w_full().px(px(24.0)).pb(px(14.0)).child(
        div()
            .w_full()
            .rounded(px(4.0))
            .overflow_hidden()
            .border_1()
            .border_color(palette.border_subtle)
            .bg(palette.surface_card)
            .flex()
            .flex_col()
            .child(resize_handle)
            .child(header)
            .child(body),
    )
}

pub fn render_status_bar(
    last_check: &str,
    counts: FilterCounts,
    log_open: bool,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let summary = format!(
        "SON KONTROL {last_check}  ·  {} YÜKLÜ  ·  {} GÜNCELLEME  ·  {} İŞLEMDE  ·  {} EKSİK  ·  {} HATA",
        counts.installed, counts.updates, counts.building, counts.missing, counts.errors
    );
    render_status_bar_with_summary(summary, log_open, palette, cx)
}

pub fn render_status_bar_with_summary(
    summary: String,
    log_open: bool,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let arrow = if log_open { "▾" } else { "▴" };

    div()
        .w_full()
        .h(px(36.0))
        .px(px(24.0))
        .bg(palette.surface_card)
        .border_t_1()
        .border_color(palette.border_subtle)
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_size(px(10.5))
                .text_color(palette.text_secondary)
                .child(summary),
        )
        .child(
            div()
                .id("toggle-live-log")
                .cursor_pointer()
                .px(px(8.0))
                .py(px(4.0))
                .text_size(px(12.0))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(palette.text_primary)
                .on_click(cx.listener(|this, _, _, cx| this.toggle_log_drawer(cx)))
                .child(format!("Canlı Log {arrow}")),
        )
}
