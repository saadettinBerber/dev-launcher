use gpui_kit::{
    AnyElement, App, Div, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::theme::ThemePalette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Solid,
    Outline,
    DangerOutline,
    AccentOutline,
    Ghost,
}

pub fn app_emblem(palette: &ThemePalette, size: f32) -> Div {
    let inner = (size * 0.62).round();
    div()
        .w(px(size))
        .h(px(size))
        .rounded(px((size * 0.18).round()))
        .bg(palette.surface_inner)
        .border_1()
        .border_color(palette.text_primary)
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .w(px(inner))
                .h(px(inner))
                .flex()
                .items_center()
                .justify_center()
                .text_color(palette.text_primary)
                .font_weight(gpui_kit::FontWeight::BOLD)
                .text_size(px((size * 0.48).round()))
                .child(">"),
        )
        .child(
            div()
                .w(px((size * 0.22).round().max(4.0)))
                .h(px((size * 0.09).round().max(2.0)))
                .mt(px((size * 0.26).round()))
                .ml(px(-3.0))
                .bg(palette.accent_fill),
        )
}

pub fn status_badge(label: &str, color: Hsla, palette: &ThemePalette) -> Div {
    div()
        .px(px(7.0))
        .py(px(2.0))
        .rounded(px(2.0))
        .bg(palette.surface_inner)
        .border_1()
        .border_color(color)
        .text_size(px(10.0))
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(color)
        .child(label.to_owned())
}

pub fn indeterminate_bar(palette: &ThemePalette) -> Div {
    div()
        .w_full()
        .h(px(3.0))
        .bg(palette.border_subtle)
        .overflow_hidden()
        .child(div().w(px(108.0)).h(px(3.0)).bg(palette.accent_fill))
}

pub fn industrial_switch<F>(
    id: impl Into<ElementId>,
    checked: bool,
    palette: &ThemePalette,
    on_toggle: F,
) -> AnyElement
where
    F: Fn(&mut Window, &mut App) + 'static,
{
    let track_bg = if checked {
        palette.accent_fill
    } else {
        palette.surface_inner
    };
    let track_border = if checked {
        palette.accent_fill
    } else {
        palette.border_subtle
    };

    div()
        .id(id.into())
        .cursor_pointer()
        .w(px(32.0))
        .h(px(18.0))
        .rounded(px(2.0))
        .bg(track_bg)
        .border_1()
        .border_color(track_border)
        .flex()
        .items_center()
        .when(checked, |this| this.justify_end())
        .when(!checked, |this| this.justify_start())
        .p(px(2.0))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_toggle(window, cx);
        })
        .child(
            div()
                .w(px(12.0))
                .h(px(12.0))
                .rounded(px(1.0))
                .bg(if checked {
                    gpui_kit::rgb(0xFFFFFF).into()
                } else {
                    palette.text_secondary
                }),
        )
        .into_any_element()
}

pub fn action_button<F>(
    id: impl Into<ElementId>,
    label: impl Into<String>,
    kind: ButtonKind,
    palette: &ThemePalette,
    on_click: F,
) -> AnyElement
where
    F: Fn(&mut Window, &mut App) + 'static,
{
    let text = label.into();
    let (bg, fg, border) = match kind {
        ButtonKind::Solid => (
            palette.btn_primary_bg,
            palette.btn_primary_fg,
            palette.btn_primary_bg,
        ),
        ButtonKind::Outline => (
            palette.surface_main,
            palette.text_primary,
            palette.border_subtle,
        ),
        ButtonKind::DangerOutline => (
            palette.surface_main,
            palette.status_error,
            palette.status_error,
        ),
        ButtonKind::AccentOutline => (
            palette.surface_main,
            palette.accent_text,
            palette.accent_fill,
        ),
        ButtonKind::Ghost => (
            palette.surface_main.opacity(0.0),
            palette.text_secondary,
            palette.border_subtle.opacity(0.0),
        ),
    };

    let hover_bg = match kind {
        ButtonKind::Solid => bg.opacity(0.9),
        ButtonKind::Ghost => palette.surface_hover,
        _ => palette.surface_hover,
    };

    div()
        .id(id.into())
        .cursor_pointer()
        .px(px(12.0))
        .h(px(30.0))
        .rounded(px(2.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_size(px(12.0))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(fg)
        .flex()
        .items_center()
        .justify_center()
        .whitespace_nowrap()
        .hover(move |style| style.bg(hover_bg))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_click(window, cx);
        })
        .child(text)
        .into_any_element()
}

trait ConditionalStyle: Sized {
    fn when(self, condition: bool, apply: impl FnOnce(Self) -> Self) -> Self {
        if condition { apply(self) } else { self }
    }
}

impl ConditionalStyle for gpui_kit::Stateful<Div> {}
