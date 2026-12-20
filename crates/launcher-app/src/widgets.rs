use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

use gpui_kit::{
    Anchor, AnyElement, App, Div, ElementId, Entity, Hsla, Image, ImageFormat, InteractiveElement,
    IntoElement, ObjectFit, ParentElement, RenderOnce, StatefulInteractiveElement, Styled,
    StyledImage, Window,
    component::{
        Selectable,
        button::Button,
        menu::{DropdownMenu, PopupMenuItem},
        popover::Popover,
        tooltip::Tooltip,
    },
    div, img, px,
};
use launcher_catalog::{ToolKind, ToolSpec};

use crate::app::LauncherApp;
use crate::state::{BadgeDetail, BadgeDetailRow, ToolRuntime};
use crate::theme::{ThemePalette, ToolMonogramColors};

static APP_ICON: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!("../assets/app-icon-256.png").to_vec(),
    ))
});

static APP_ICON_SMALL: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!("../assets/app-icon-64.png").to_vec(),
    ))
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Solid,
    Inset,
    Outline,
    DangerOutline,
    AccentOutline,
    Ghost,
}

fn icon_corner_radius(size: f32) -> f32 {
    (size * 0.22).round().max(6.0)
}

pub fn app_emblem(size: f32) -> Div {
    let icon = if size <= 36.0 {
        APP_ICON_SMALL.clone()
    } else {
        APP_ICON.clone()
    };
    div()
        .w(px(size))
        .h(px(size))
        .flex_shrink_0()
        .child(img(icon).w_full().h_full().object_fit(ObjectFit::Contain))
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
    let radius = icon_corner_radius(size);

    match icon_path {
        Some(path) => div()
            .w(px(size))
            .h(px(size))
            .flex_shrink_0()
            .rounded(px(radius))
            .overflow_hidden()
            .bg(palette.surface_inset)
            .border_1()
            .border_color(palette.border_subtle.opacity(0.45))
            .child(
                img(path)
                    .w_full()
                    .h_full()
                    .object_fit(ObjectFit::Cover)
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
    let radius = icon_corner_radius(size);
    div()
        .w(px(size))
        .h(px(size))
        .flex_shrink_0()
        .rounded(px(radius))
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

#[derive(IntoElement)]
struct StatusBadgeTrigger {
    id: ElementId,
    label: String,
    color: Hsla,
    palette: ThemePalette,
    selected: bool,
    open: bool,
}

impl Selectable for StatusBadgeTrigger {
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.selected
    }

    fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    fn is_open(&self) -> bool {
        self.open
    }
}

impl RenderOnce for StatusBadgeTrigger {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let is_dark = self.palette.is_dark;
        let hover_bg = self.color.opacity(if is_dark { 0.18 } else { 0.10 });
        let open_bg = self.color.opacity(if is_dark { 0.24 } else { 0.15 });
        let bg = if self.open {
            open_bg
        } else {
            self.palette.surface_card
        };
        let badge = div()
            .id(self.id)
            .px(px(8.0))
            .py(px(3.0))
            .rounded(px(2.0))
            .bg(bg)
            .border_1()
            .border_color(self.color)
            .text_size(px(10.0))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .text_color(self.color)
            .whitespace_nowrap()
            .hover(move |style| style.bg(hover_bg))
            .child(self.label);

        if self.open {
            badge.border_color(self.color).shadow_sm()
        } else {
            badge
        }
    }
}

pub struct BadgePopover<'a> {
    pub id: ElementId,
    pub label: &'a str,
    pub color: Hsla,
    pub detail: BadgeDetail,
}

pub fn status_badge_popover(props: BadgePopover<'_>, palette: &ThemePalette) -> AnyElement {
    let trigger_id = ElementId::Name(format!("{}-trigger", props.id).into());
    let palette_copy = *palette;
    let color = props.color;
    let detail = props.detail;

    Popover::new(props.id)
        .anchor(Anchor::BottomRight)
        .offset(px(2.0))
        .arrow(true)
        .overlay_closable(true)
        .bg(palette.surface_popover)
        .border_color(palette.border_popover)
        .rounded(px(6.0))
        .trigger(StatusBadgeTrigger {
            id: trigger_id,
            label: props.label.to_owned(),
            color,
            palette: palette_copy,
            selected: false,
            open: false,
        })
        .content(move |_, _, _| render_badge_detail_content(&detail, color, &palette_copy))
        .into_any_element()
}

fn render_badge_detail_content(detail: &BadgeDetail, color: Hsla, palette: &ThemePalette) -> Div {
    let mut body = div()
        .w(px(288.0))
        .flex()
        .flex_col()
        .gap(px(9.0))
        .child(badge_detail_header(&detail.title, color, palette))
        .child(div().w_full().h(px(1.0)).bg(palette.border_popover))
        .child(badge_detail_rows(&detail.rows, palette));

    if let Some(hint) = &detail.hint {
        body = body
            .child(div().w_full().h(px(1.0)).bg(palette.border_subtle))
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(palette.text_secondary)
                    .child(hint.clone()),
            );
    }

    body
}

fn badge_detail_header(title: &str, color: Hsla, palette: &ThemePalette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .w(px(8.0))
                .h(px(8.0))
                .flex_shrink_0()
                .rounded_full()
                .bg(color),
        )
        .child(
            div()
                .text_size(px(12.0))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(palette.text_primary)
                .child(title.to_owned()),
        )
}

fn badge_detail_rows(rows: &[BadgeDetailRow], palette: &ThemePalette) -> Div {
    rows.iter()
        .fold(div().flex().flex_col().gap(px(6.0)), |col, row| {
            col.child(badge_detail_row(row, palette))
        })
}

fn badge_detail_row(row: &BadgeDetailRow, palette: &ThemePalette) -> Div {
    let base = div()
        .flex_1()
        .min_w_0()
        .text_color(row.tone.color(palette))
        .child(row.value.clone());
    let value_el = if row.monospace {
        base.text_size(px(10.5))
            .font_weight(gpui_kit::FontWeight::MEDIUM)
    } else {
        base.text_size(px(11.0))
    };

    div()
        .w_full()
        .flex()
        .items_start()
        .gap(px(8.0))
        .child(
            div()
                .w(px(58.0))
                .flex_shrink_0()
                .text_size(px(10.5))
                .text_color(palette.text_secondary)
                .child(row.label),
        )
        .child(value_el)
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

fn button_colors(kind: ButtonKind, palette: &ThemePalette) -> (Hsla, Hsla, Hsla) {
    match kind {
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
    }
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
    action_button_sized_with_tooltip(id, label, kind, min_width, height, None, palette, on_click)
}

#[allow(clippy::too_many_arguments)]
pub fn action_button_sized_with_tooltip<F>(
    id: impl Into<ElementId>,
    label: impl Into<String>,
    kind: ButtonKind,
    min_width: Option<f32>,
    height: f32,
    tooltip: Option<String>,
    palette: &ThemePalette,
    on_click: F,
) -> AnyElement
where
    F: Fn(&mut Window, &mut App) + 'static,
{
    let text = label.into();
    let (bg, fg, border) = button_colors(kind, palette);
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

    if let Some(tip) = tooltip {
        btn = btn.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx));
    }

    btn.into_any_element()
}

pub fn tool_more_menu(
    id: impl Into<ElementId>,
    spec: &ToolSpec,
    runtime: &ToolRuntime,
    entity: Entity<LauncherApp>,
    height: f32,
) -> AnyElement {
    let detail_lines = runtime.menu_detail_lines(spec);
    let building = runtime.building;
    let can_take_over = runtime.is_external_git_updatable() && !building;
    let tool_id = spec.id().to_owned();
    let label = format!("{} seçenekleri", spec.name());

    Button::new(id)
        .label("···")
        .outline()
        .compact()
        .accessibility_label(label)
        .min_w(px(30.0))
        .h(px(height))
        .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, _, _| {
            for line in &detail_lines {
                menu = menu.item(PopupMenuItem::label(line.clone()));
            }
            menu = menu.separator();

            let id_settings = tool_id.clone();
            let e_settings = entity.clone();
            menu = menu.item(
                PopupMenuItem::new("Ayarlara git").on_click(move |_, window, cx| {
                    e_settings.update(cx, |this, cx| {
                        this.open_tool_in_settings(&id_settings, window, cx);
                    });
                }),
            );

            let id_log = tool_id.clone();
            let e_log = entity.clone();
            menu = menu.item(
                PopupMenuItem::new("Logu görüntüle").on_click(move |_, _, cx| {
                    e_log.update(cx, |this, cx| {
                        this.open_log_for_tool(&id_log, cx);
                    });
                }),
            );

            if can_take_over {
                let id_take_over = tool_id.clone();
                let e_take_over = entity.clone();
                menu = menu.item(PopupMenuItem::new("Yönetime al (sources/)").on_click(
                    move |_, _, cx| {
                        e_take_over.update(cx, |this, cx| {
                            this.take_over_external_tool(&id_take_over, cx);
                        });
                    },
                ));
            }

            if building {
                let id_cancel = tool_id.clone();
                let e_cancel = entity.clone();
                menu = menu
                    .separator()
                    .item(
                        PopupMenuItem::new("İşlemi iptal et").on_click(move |_, _, cx| {
                            e_cancel.update(cx, |this, cx| {
                                this.cancel_tool(&id_cancel, cx);
                            });
                        }),
                    );
            }

            menu
        })
        .into_any_element()
}

pub fn disabled_action_button(
    label: impl Into<String>,
    kind: ButtonKind,
    palette: &ThemePalette,
) -> AnyElement {
    let (bg, fg, border) = button_colors(kind, palette);
    div()
        .px(px(14.0))
        .h(px(32.0))
        .rounded(px(4.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .opacity(0.55)
        .text_size(px(12.0))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(fg)
        .flex()
        .items_center()
        .justify_center()
        .whitespace_nowrap()
        .child(label.into())
        .into_any_element()
}

trait ConditionalStyle: Sized {
    fn when(self, condition: bool, apply: impl FnOnce(Self) -> Self) -> Self {
        if condition { apply(self) } else { self }
    }
}

impl ConditionalStyle for gpui_kit::Stateful<Div> {}

#[cfg(test)]
mod tests {
    use super::icon_corner_radius;

    #[test]
    fn icon_corner_radius_matches_squircle_ratio() {
        assert_eq!(icon_corner_radius(56.0), 12.0);
        assert_eq!(icon_corner_radius(28.0), 6.0);
    }
}
