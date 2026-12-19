use std::path::PathBuf;

use gpui_kit::{
    AnyElement, App, Div, ElementId, Hsla, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, StatefulInteractiveElement, Styled, StyledImage, Window, div, img, px,
};
use launcher_catalog::ToolKind;

use crate::theme::{ThemePalette, ToolMonogramColors};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Solid,
    Inset,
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
        .bg(palette.surface_log_inner)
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

pub fn tool_icon_badge(
    monogram: &str,
    kind: ToolKind,
    icon_path: Option<PathBuf>,
    size: f32,
    palette: &ThemePalette,
) -> AnyElement {
    let colors = palette.monogram_colors(kind);
    let fallback_text = monogram.to_owned();

    match icon_path {
        Some(path) => div()
            .w(px(size))
            .h(px(size))
            .flex_shrink_0()
            .rounded(px(4.0))
            .overflow_hidden()
            .bg(palette.surface_inset)
            .border_1()
            .border_color(colors.border)
            .child(
                img(path)
                    .w_full()
                    .h_full()
                    .object_fit(ObjectFit::Contain)
                    .with_fallback(move || {
                        render_monogram_box(&fallback_text, colors, size).into_any_element()
                    }),
            )
            .into_any_element(),
        None => render_monogram_box(monogram, colors, size).into_any_element(),
    }
}

fn render_monogram_box(monogram: &str, colors: ToolMonogramColors, size: f32) -> Div {
    let font_size = (size * 0.29).round().max(10.0);
    div()
        .w(px(size))
        .h(px(size))
        .flex_shrink_0()
        .rounded(px(4.0))
        .bg(colors.bg)
        .border_1()
        .border_color(colors.border)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(font_size))
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(colors.text)
        .child(monogram.to_owned())
}

pub fn status_badge(label: &str, color: Hsla, palette: &ThemePalette) -> Div {
    div()
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(2.0))
        .bg(palette.surface_card)
        .border_1()
        .border_color(color)
        .text_size(px(10.0))
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(color)
        .whitespace_nowrap()
        .child(label.to_owned())
}

pub fn indeterminate_bar(palette: &ThemePalette) -> Div {
    div()
        .w_full()
        .h(px(3.0))
        .bg(palette.surface_inset)
        .overflow_hidden()
        .child(div().w(px(120.0)).h(px(3.0)).bg(palette.accent_fill))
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
        palette.surface_inset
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
    action_button_sized(id, label, kind, None, 32.0, palette, on_click)
}

pub fn action_button_sized<F>(
    id: impl Into<ElementId>,
    label: impl Into<String>,
    kind: ButtonKind,
    min_width: Option<f32>,
    height: f32,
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
        ButtonKind::Inset => (
            palette.surface_inset,
            palette.text_primary,
            palette.border_subtle,
        ),
        ButtonKind::Outline => (
            palette.surface_card,
            palette.text_primary,
            palette.border_subtle,
        ),
        ButtonKind::DangerOutline => (
            palette.surface_card,
            palette.status_error,
            palette.status_error,
        ),
        ButtonKind::AccentOutline => (
            palette.surface_card,
            palette.accent_text,
            palette.accent_fill,
        ),
        ButtonKind::Ghost => (
            palette.surface_card.opacity(0.0),
            palette.text_secondary,
            palette.border_subtle.opacity(0.0),
        ),
    };

    let hover_bg = match kind {
        ButtonKind::Solid => bg.opacity(0.9),
        _ => palette.surface_hover,
    };

    let mut btn = div()
        .id(id.into())
        .cursor_pointer()
        .px(px(14.0))
        .h(px(height))
        .rounded(px(4.0))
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
        .child(text);

    if let Some(width) = min_width {
        btn = btn.min_w(px(width));
    }

    btn.into_any_element()
}

trait ConditionalStyle: Sized {
    fn when(self, condition: bool, apply: impl FnOnce(Self) -> Self) -> Self {
        if condition { apply(self) } else { self }
    }
}

impl ConditionalStyle for gpui_kit::Stateful<Div> {}
