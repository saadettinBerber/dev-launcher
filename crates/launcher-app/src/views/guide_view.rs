use gpui_kit::{
    Context, Div, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, div, px,
};

use crate::app::LauncherApp;
use crate::guide::{
    GUIDE_CONCEPTS, GUIDE_ENTRIES, GuideCategory, GuideChip, GuideChipTone, GuideConcept,
    GuideEntry, count_guide_category, filtered_guide_entries,
};
use crate::theme::ThemePalette;
use crate::widgets::{ButtonKind, action_button, tool_icon_badge};

pub fn render_guide_view(
    app: &LauncherApp,
    query: &str,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let active_category = app.guide_category();
    let trimmed_query = query.trim();
    let is_searching = !trimmed_query.is_empty();
    let visible_entries = filtered_guide_entries(active_category, trimmed_query);
    let total_matches = count_guide_category(GuideCategory::All, trimmed_query);
    let open_count = visible_entries
        .iter()
        .filter(|entry| app.is_guide_entry_expanded(entry.id))
        .count();

    let sidebar = render_guide_sidebar(active_category, trimmed_query, palette, cx);

    let mut content = div()
        .id("guide-scroll-body")
        .flex_1()
        .h_full()
        .overflow_y_scroll()
        .bg(palette.surface_canvas)
        .p(px(24.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(render_header_card(
            trimmed_query,
            total_matches,
            visible_entries.len(),
            open_count,
            palette,
            cx,
        ));

    if !is_searching
        && matches!(
            active_category,
            GuideCategory::All | GuideCategory::ToolKinds
        )
    {
        content = content.child(render_concepts_card(palette));
    }

    content = content.child(render_faq_card(
        &visible_entries,
        app,
        trimmed_query,
        open_count,
        palette,
        cx,
    ));

    div()
        .w_full()
        .h_full()
        .flex()
        .flex_row()
        .child(sidebar)
        .child(content)
}

fn render_guide_sidebar(
    active_category: GuideCategory,
    query: &str,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let mut sidebar = div()
        .w(px(220.0))
        .h_full()
        .flex_shrink_0()
        .bg(palette.surface_canvas)
        .border_r_1()
        .border_color(palette.border_subtle)
        .p(px(18.0))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .mb(px(8.0))
                .px(px(10.0))
                .text_size(px(10.0))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(palette.text_secondary)
                .child("REHBER"),
        );

    for category in GuideCategory::ALL {
        let cat = *category;
        let selected = cat == active_category;
        let count = count_guide_category(cat, query);
        let hover_bg = palette.surface_hover;
        let item = div()
            .id(gpui_kit::ElementId::Name(
                format!("guide-cat-{}", cat.label()).into(),
            ))
            .cursor_pointer()
            .px(px(12.0))
            .h(px(34.0))
            .rounded(px(4.0))
            .bg(if selected {
                palette.surface_card
            } else {
                palette.surface_canvas
            })
            .border_1()
            .border_color(if selected {
                palette.border_subtle
            } else {
                palette.surface_canvas
            })
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .hover(
                move |style| {
                    if selected { style } else { style.bg(hover_bg) }
                },
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set_guide_category(cat, cx);
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(12.5))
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
                    .child(cat.label()),
            )
            .child(
                div()
                    .text_size(px(10.5))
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
                    .child(count.to_string()),
            );

        sidebar = sidebar.child(item);
    }

    sidebar.child(render_shortcut_tips_card(palette))
}

fn render_shortcut_tips_card(palette: &ThemePalette) -> Div {
    div()
        .mt(px(20.0))
        .p(px(12.0))
        .rounded(px(4.0))
        .bg(palette.surface_card)
        .border_1()
        .border_color(palette.border_subtle)
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .text_size(px(9.5))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(palette.text_secondary)
                .child("KISAYOLLAR"),
        )
        .child(shortcut_row("Cmd+K", "Rehberde ara", palette))
        .child(shortcut_row("Esc", "Log / filtre kapat", palette))
}

fn shortcut_row(key: &'static str, label: &'static str, palette: &ThemePalette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .w(px(48.0))
                .h(px(20.0))
                .flex_shrink_0()
                .rounded(px(3.0))
                .bg(palette.surface_inset)
                .border_1()
                .border_color(palette.border_subtle)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(10.0))
                .text_color(palette.text_primary)
                .child(key),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(11.5))
                .text_color(palette.text_secondary)
                .whitespace_nowrap()
                .child(label),
        )
}

fn render_header_card(
    query: &str,
    total_matches: usize,
    visible_count: usize,
    open_count: usize,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let is_searching = !query.is_empty();
    let title = if is_searching {
        format!("Arama: \"{query}\"")
    } else {
        "Rehber ve Sıkça Sorulan Sorular".to_owned()
    };
    let subtitle = if is_searching {
        format!(
            "{} başlıktan {total_matches} eşleşme gösteriliyor. Tüm başlıkları görmek için aramayı temizle.",
            GUIDE_ENTRIES.len()
        )
    } else {
        "dev-launcher içindeki kavramlar, dizin kuralları ve güncelleme davranışlarının kısa özeti."
            .to_owned()
    };

    let e_action = cx.entity().clone();
    let mut actions = div().flex().items_center().gap(px(10.0));

    if is_searching {
        actions = actions
            .child(
                div()
                    .px(px(10.0))
                    .h(px(24.0))
                    .rounded(px(3.0))
                    .bg(palette.surface_hover)
                    .border_1()
                    .border_color(palette.accent_fill)
                    .flex()
                    .items_center()
                    .text_size(px(10.0))
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(palette.accent_text)
                    .whitespace_nowrap()
                    .child(format!("{total_matches} / {} SONUÇ", GUIDE_ENTRIES.len())),
            )
            .child(action_button(
                "guide-clear-search",
                "Aramayı Temizle",
                ButtonKind::Inset,
                palette,
                move |window, cx| {
                    e_action.update(cx, |this, cx| this.clear_guide_search(window, cx));
                },
            ));
    } else if visible_count > 0 {
        let all_open = open_count == visible_count;
        let label = if all_open {
            "Tümünü Daralt"
        } else {
            "Tümünü Genişlet"
        };
        actions = actions.child(action_button(
            "guide-toggle-all",
            label,
            ButtonKind::Inset,
            palette,
            move |_, cx| {
                e_action.update(cx, |this, cx| this.toggle_all_guide_entries(cx));
            },
        ));
    }

    div()
        .w_full()
        .px(px(20.0))
        .py(px(16.0))
        .rounded(px(4.0))
        .bg(palette.surface_card)
        .border_1()
        .border_color(palette.border_subtle)
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(14.0))
        .child(
            div()
                .flex_1()
                .min_w(px(260.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(17.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(palette.text_primary)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(palette.text_secondary)
                        .child(subtitle),
                ),
        )
        .child(actions)
}

fn render_concepts_card(palette: &ThemePalette) -> Div {
    let mut grid = div().w_full().flex().flex_wrap().gap(px(12.0));
    for concept in GUIDE_CONCEPTS {
        grid = grid.child(render_concept_tile(concept, palette));
    }

    div()
        .w_full()
        .p(px(20.0))
        .rounded(px(4.0))
        .bg(palette.surface_card)
        .border_1()
        .border_color(palette.border_subtle)
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .text_size(px(9.5))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(palette.text_secondary)
                .child("ARAÇ TÜRLERİ — KART ETİKETLERİ"),
        )
        .child(grid)
}

fn render_concept_tile(concept: &GuideConcept, palette: &ThemePalette) -> Div {
    div()
        .flex_1()
        .min_w(px(180.0))
        .p(px(12.0))
        .rounded(px(4.0))
        .bg(palette.surface_inset)
        .border_1()
        .border_color(palette.border_subtle)
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(tool_icon_badge(
            concept.monogram,
            concept.kind,
            None,
            36.0,
            palette,
        ))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(
                    div()
                        .text_size(px(10.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(palette.text_primary)
                        .child(concept.title),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(palette.text_secondary)
                        .child(concept.description),
                ),
        )
}

fn render_faq_card(
    entries: &[&'static GuideEntry],
    app: &LauncherApp,
    query: &str,
    open_count: usize,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let is_searching = !query.is_empty();
    let header_title = if is_searching {
        "EŞLEŞEN SORU VE KAVRAMLAR"
    } else {
        "SIKÇA SORULAN SORULAR"
    };
    let right_counter = if is_searching {
        format!(
            "{open_count} / {} AÇIK  ·  FİLTRE: \"{query}\"",
            entries.len()
        )
    } else {
        format!(
            "{open_count} / {} AÇIK  ·  {} TOPLAM",
            entries.len(),
            GUIDE_ENTRIES.len()
        )
    };

    let mut card = div()
        .w_full()
        .rounded(px(4.0))
        .overflow_hidden()
        .bg(palette.surface_card)
        .border_1()
        .border_color(palette.border_subtle)
        .flex()
        .flex_col()
        .child(
            div()
                .w_full()
                .h(px(40.0))
                .px(px(20.0))
                .border_b_1()
                .border_color(palette.border_subtle)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .text_size(px(9.5))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(palette.text_secondary)
                        .child(header_title),
                )
                .child(
                    div()
                        .text_size(px(9.5))
                        .text_color(palette.text_secondary)
                        .whitespace_nowrap()
                        .child(right_counter),
                ),
        );

    if entries.is_empty() {
        let e_clear = cx.entity().clone();
        return card.child(
            div()
                .w_full()
                .p(px(28.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(palette.text_secondary)
                        .child("Bu aramaya veya kategoriye uyan soru/kavram bulunamadı."),
                )
                .child(action_button(
                    "guide-empty-clear",
                    "Aramayı Temizle",
                    ButtonKind::Inset,
                    palette,
                    move |window, cx| {
                        e_clear.update(cx, |this, cx| this.clear_guide_search(window, cx));
                    },
                )),
        );
    }

    for (idx, entry) in entries.iter().enumerate() {
        if idx > 0 {
            card = card.child(div().w_full().h(px(1.0)).bg(palette.border_subtle));
        }
        let expanded = app.is_guide_entry_expanded(entry.id);
        card = card.child(render_faq_row(entry, expanded, palette, cx));
    }

    card
}

fn render_faq_row(
    entry: &'static GuideEntry,
    expanded: bool,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let entry_id = entry.id;
    let hover_bg = palette.surface_hover;
    let chevron = if expanded { "▾" } else { "▸" };
    let chevron_color = if expanded {
        palette.accent_text
    } else {
        palette.text_secondary
    };

    let tag_badge = div()
        .px(px(8.0))
        .h(px(20.0))
        .flex_shrink_0()
        .rounded(px(3.0))
        .bg(if expanded {
            palette.surface_card
        } else {
            palette.surface_inset
        })
        .border_1()
        .border_color(if expanded {
            palette.accent_fill
        } else {
            palette.border_subtle
        })
        .flex()
        .items_center()
        .text_size(px(9.0))
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(if expanded {
            palette.accent_text
        } else {
            palette.text_secondary
        })
        .whitespace_nowrap()
        .child(entry.tag);

    let header_row = div()
        .id(gpui_kit::ElementId::Name(
            format!("guide-row-{}", entry.id).into(),
        ))
        .cursor_pointer()
        .w_full()
        .px(px(20.0))
        .py(px(13.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .hover(move |style| style.bg(hover_bg))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.toggle_guide_entry(entry_id, cx);
        }))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .w(px(12.0))
                        .flex_shrink_0()
                        .text_size(px(12.0))
                        .text_color(chevron_color)
                        .child(chevron),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.0))
                        .font_weight(if expanded {
                            gpui_kit::FontWeight::SEMIBOLD
                        } else {
                            gpui_kit::FontWeight::NORMAL
                        })
                        .text_color(palette.text_primary)
                        .child(entry.question),
                ),
        )
        .child(tag_badge);

    let mut container = div().w_full().flex().flex_col().bg(if expanded {
        palette.surface_hover
    } else {
        palette.surface_card
    });

    if expanded {
        container = container
            .border_l_3()
            .border_color(palette.accent_fill)
            .child(header_row)
            .child(render_faq_answer_body(entry, palette));
    } else {
        container = container.child(header_row);
    }

    container
}

fn render_faq_answer_body(entry: &GuideEntry, palette: &ThemePalette) -> Div {
    let mut body = div()
        .w_full()
        .pl(px(42.0))
        .pr(px(24.0))
        .pb(px(16.0))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(palette.text_secondary)
                .child(entry.answer),
        );

    if !entry.chips.is_empty() {
        let mut chips = div().flex().flex_wrap().items_center().gap(px(8.0));
        for chip in entry.chips {
            chips = chips.child(render_guide_chip(chip, palette));
        }
        body = body.child(chips);
    }

    body
}

fn render_guide_chip(chip: &GuideChip, palette: &ThemePalette) -> Div {
    let (text_color, border_color) = match chip.tone {
        GuideChipTone::Neutral => (palette.text_primary, palette.border_subtle),
        GuideChipTone::Success => (palette.status_success, palette.status_success),
        GuideChipTone::Warning => (palette.status_warning, palette.status_warning),
        GuideChipTone::Error => (palette.status_error, palette.status_error),
    };

    div()
        .px(px(8.0))
        .h(px(21.0))
        .rounded(px(3.0))
        .bg(palette.surface_card)
        .border_1()
        .border_color(border_color)
        .flex()
        .items_center()
        .text_size(px(9.5))
        .text_color(text_color)
        .whitespace_nowrap()
        .child(chip.text)
}
