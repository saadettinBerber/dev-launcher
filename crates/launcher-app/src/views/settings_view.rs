use gpui_kit::{
    Context, Div, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, component::input::Input, div, px, rgb,
};
use launcher_catalog::{SelfUpdateChannelPreference, ThemePreference};

use crate::app::LauncherApp;
use crate::state::{
    BUILD_SHA, BUILD_VERSION, CLI_SELF_UPDATE_TOOL_ID, CliSelfUpdateUiState, SELF_UPDATE_TOOL_ID,
    SelfUpdateUiState, SettingsSection, effective_settings_section, format_build_version,
    format_candidate_summary_with_current, format_cli_build_version, format_up_to_date_source,
    format_update_source, matching_settings_sections,
};
use crate::theme::{AccentPreset, ThemePalette};
use crate::views::catalog_settings::render_tools_catalog_section;
use crate::widgets::{
    ButtonKind, action_button, app_emblem, disabled_action_button, indeterminate_bar,
    industrial_switch, status_badge,
};

pub fn render_settings_view(
    app: &LauncherApp,
    query: &str,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let mut sidebar = div()
        .w(px(220.0))
        .h_full()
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
                .text_color(palette.text_secondary)
                .child("AYARLAR"),
        );

    let matching = matching_settings_sections(query, app.catalog().tools(), app.prerequisites());
    let displayed = effective_settings_section(app.settings_section(), &matching);
    let has_self_update = app.self_update_state().header_pill_label().is_some()
        || app.cli_self_update_state().has_update_available();
    if matching.is_empty() {
        sidebar = sidebar.child(
            div()
                .px(px(10.0))
                .py(px(6.0))
                .text_size(px(12.0))
                .text_color(palette.text_secondary)
                .child("Eşleşme yok"),
        );
    } else {
        for section in &matching {
            let selected = Some(*section) == displayed;
            let sec = *section;
            let mut item = div()
                .id(gpui_kit::ElementId::Name(
                    format!("sec-{}", sec.label()).into(),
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
                .text_size(px(13.0))
                .font_weight(if selected {
                    gpui_kit::FontWeight::MEDIUM
                } else {
                    gpui_kit::FontWeight::NORMAL
                })
                .text_color(if selected {
                    palette.text_primary
                } else {
                    palette.text_secondary
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_settings_section(sec, window, cx);
                }))
                .child(sec.label());
            if sec == SettingsSection::About && has_self_update {
                item = item.child(
                    div()
                        .w(px(6.0))
                        .h(px(6.0))
                        .rounded(px(3.0))
                        .bg(palette.status_warning),
                );
            }
            sidebar = sidebar.child(item);
        }
    }

    let mut content = div()
        .id("settings-scroll-body")
        .flex_1()
        .h_full()
        .overflow_y_scroll()
        .bg(palette.surface_canvas)
        .p(px(24.0))
        .flex()
        .flex_col()
        .gap(px(16.0));

    if let Some(active_section) = displayed {
        let section_body = match active_section {
            SettingsSection::Appearance => render_appearance_section(app, palette, cx),
            SettingsSection::Tools => render_tools_catalog_section(app, query, palette, cx),
            SettingsSection::Sources => render_sources_section(app, palette, cx),
            SettingsSection::AutoUpdate => render_auto_update_section(app, palette, cx),
            SettingsSection::Prerequisites => render_prerequisites_section(app, palette, cx),
            SettingsSection::About => render_about_section(app, palette, cx),
        };
        content = content.child(settings_card(palette, section_body));

        if active_section == SettingsSection::Sources {
            content = content.child(settings_card(
                palette,
                render_discovery_section(app, palette, cx),
            ));
        }
    } else {
        let trimmed = query.trim();
        let e_clear = cx.entity().clone();
        content = content.child(settings_card(
            palette,
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap(px(12.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(palette.text_secondary)
                        .child(format!("\"{trimmed}\" ile eşleşen ayar bulunamadı.")),
                )
                .child(action_button(
                    "btn-clear-settings-search",
                    "Aramayı Temizle",
                    ButtonKind::Inset,
                    palette,
                    move |window, cx| {
                        e_clear.update(cx, |this, cx| this.clear_settings_search(window, cx));
                    },
                )),
        ));
    }

    div()
        .w_full()
        .h_full()
        .flex()
        .flex_row()
        .child(sidebar)
        .child(content)
}

fn settings_card(palette: &ThemePalette, body: Div) -> Div {
    div()
        .w_full()
        .p(px(20.0))
        .rounded(px(4.0))
        .bg(palette.surface_card)
        .border_1()
        .border_color(palette.border_subtle)
        .child(body)
}

fn render_appearance_section(
    app: &LauncherApp,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let modes = [
        (ThemePreference::System, "Sistem"),
        (ThemePreference::Dark, "Koyu"),
        (ThemePreference::Light, "Açık"),
    ];
    let current_theme = app.settings().theme();
    let mut mode_strip = div()
        .flex()
        .border_1()
        .border_color(palette.border_subtle)
        .rounded(px(4.0))
        .overflow_hidden()
        .bg(palette.surface_inset);

    for (idx, (pref, label)) in modes.into_iter().enumerate() {
        let selected = pref == current_theme;
        let item = div()
            .id(gpui_kit::ElementId::Name(
                format!("theme-mode-{idx}").into(),
            ))
            .cursor_pointer()
            .px(px(22.0))
            .h(px(34.0))
            .flex()
            .items_center()
            .bg(if selected {
                palette.surface_hover
            } else {
                palette.surface_inset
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
            .on_click(cx.listener(move |this, _, _, cx| this.set_theme_preference(pref, cx)))
            .child(label);
        mode_strip = mode_strip.child(if idx > 0 {
            item.border_l_1().border_color(palette.border_subtle)
        } else {
            item
        });
    }

    let current_accent = app.settings().accent().to_ascii_lowercase();
    let mut swatches = div().flex().flex_wrap().gap(px(10.0));
    for preset in AccentPreset::ALL {
        let selected = current_accent == preset.key();
        let key = preset.key();
        swatches = swatches.child(
            div()
                .id(gpui_kit::ElementId::Name(format!("accent-{key}").into()))
                .cursor_pointer()
                .px(px(12.0))
                .h(px(38.0))
                .rounded(px(4.0))
                .bg(palette.surface_inset)
                .border_1()
                .border_color(if selected {
                    palette.accent_fill
                } else {
                    palette.border_subtle
                })
                .flex()
                .items_center()
                .gap(px(8.0))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_accent(key, Some(window), cx);
                }))
                .child(
                    div()
                        .w(px(14.0))
                        .h(px(14.0))
                        .rounded(px(2.0))
                        .bg(rgb(preset.fill_hex())),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(palette.text_primary)
                        .child(preset.label()),
                ),
        );
    }

    let apply_entity = cx.entity().clone();
    let preview = div()
        .w_full()
        .p(px(14.0))
        .bg(palette.surface_inset)
        .border_1()
        .border_color(palette.border_subtle)
        .rounded(px(4.0))
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .text_size(px(10.0))
                .text_color(palette.text_secondary)
                .child("CANLI ÖNİZLEME"),
        )
        .child(status_badge("DERLENİYOR", palette.accent_text, palette))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(industrial_switch("preview-sw", true, palette, |_, _| {}))
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(palette.text_secondary)
                        .child("Oto güncel"),
                ),
        )
        .child(div().w(px(120.0)).child(indeterminate_bar(palette)))
        .child(action_button(
            "preview-focus",
            "Odak",
            ButtonKind::AccentOutline,
            palette,
            |_, _| {},
        ))
        .child(
            div()
                .px(px(14.0))
                .h(px(30.0))
                .rounded(px(4.0))
                .bg(palette.accent_fill)
                .text_size(px(12.0))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(rgb(0xFFFFFF))
                .flex()
                .items_center()
                .child("Güncelle"),
        );

    let mut section = div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .text_size(px(17.0))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(palette.text_primary)
                .child("Görünüm ve Vurgu Rengi"),
        )
        .child(
            div()
                .text_size(px(13.0))
                .text_color(palette.text_secondary)
                .child(
                    "Tüm uygulamadaki vurgu rengi, odak halkası ve ilerleme çubuğu buradan tek yerden değiştirilir.",
                ),
        )
        .child(
            div()
                .mt(px(4.0))
                .text_size(px(10.0))
                .text_color(palette.text_secondary)
                .child("TEMA MODU"),
        )
        .child(div().flex().child(mode_strip))
        .child(
            div()
                .mt(px(4.0))
                .text_size(px(10.0))
                .text_color(palette.text_secondary)
                .child("VURGU RENGİ"),
        )
        .child(swatches)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .w(px(200.0))
                        .px(px(8.0))
                        .bg(palette.surface_inset)
                        .border_1()
                        .border_color(palette.border_subtle)
                        .rounded(px(4.0))
                        .child(Input::new(app.hex_input()).appearance(false)),
                )
                .child(action_button(
                    "btn-apply-hex",
                    "Uygula",
                    ButtonKind::Inset,
                    palette,
                    move |window, cx| {
                        apply_entity.update(cx, |this, cx| this.apply_custom_hex(window, cx));
                    },
                ))
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(palette.text_secondary)
                        .child("Küçük etiket kontrastı otomatik doğrulanır (hedef ≥ 4,5:1)."),
                ),
        );

    if let Some(err) = app.hex_error() {
        section = section.child(
            div()
                .text_size(px(12.0))
                .text_color(palette.status_error)
                .child(err.to_owned()),
        );
    }

    section.child(preview)
}

fn render_sources_section(
    app: &LauncherApp,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let e_save = cx.entity().clone();
    let e_reset = cx.entity().clone();

    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(16.0))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(palette.text_primary)
                .child("Kaynak Dizini (sources/)"),
        )
        .child(
            div()
                .text_size(px(13.0))
                .text_color(palette.text_secondary)
                .child(
                    "Yönetilen araç repoları bu klasörde tutulur. Tanıtılan harici git depoları kendi dizinlerinde güvenli (fast-forward) güncellenir.",
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .flex_1()
                        .px(px(8.0))
                        .bg(palette.surface_inset)
                        .border_1()
                        .border_color(palette.border_subtle)
                        .rounded(px(4.0))
                        .child(Input::new(app.sources_input()).appearance(false)),
                )
                .child(action_button(
                    "btn-save-sources",
                    "Kaydet",
                    ButtonKind::Inset,
                    palette,
                    move |_, cx| {
                        e_save.update(cx, |this, cx| this.save_sources_override(cx));
                    },
                ))
                .child(action_button(
                    "btn-reset-sources",
                    "Varsayılana Dön",
                    ButtonKind::Ghost,
                    palette,
                    move |window, cx| {
                        e_reset.update(cx, |this, cx| this.reset_sources_override(window, cx));
                    },
                )),
        )
}

fn render_discovery_section(
    app: &LauncherApp,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let auto_discovery = app.settings().auto_discovery();
    let e_toggle = cx.entity().clone();
    let e_browse = cx.entity().clone();
    let e_add = cx.entity().clone();

    let mut dir_list = div().w_full().flex().flex_col().gap(px(6.0));
    let discovery_dirs = app.settings().discovery_dirs();
    if discovery_dirs.is_empty() {
        dir_list = dir_list.child(
            div()
                .w_full()
                .px(px(12.0))
                .py(px(10.0))
                .rounded(px(4.0))
                .bg(palette.surface_inset)
                .border_1()
                .border_color(palette.border_subtle)
                .text_size(px(12.0))
                .text_color(palette.text_secondary)
                .child("/Users/.../dev-workflow gibi proje köklerini ekleyebilirsin."),
        );
    } else {
        for (idx, dir) in discovery_dirs.iter().enumerate() {
            let dir_to_remove = dir.clone();
            let dir_display = dir.display().to_string();
            let e_remove = cx.entity().clone();
            dir_list = dir_list.child(
                div()
                    .w_full()
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(4.0))
                    .bg(palette.surface_inset)
                    .border_1()
                    .border_color(palette.border_subtle)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.0))
                            .text_color(palette.text_primary)
                            .overflow_hidden()
                            .child(dir_display),
                    )
                    .child(action_button(
                        gpui_kit::ElementId::Name(format!("btn-remove-discovery-{idx}").into()),
                        "Kaldır",
                        ButtonKind::Ghost,
                        palette,
                        move |_, cx| {
                            e_remove.update(cx, |this, cx| {
                                this.remove_discovery_dir(&dir_to_remove, cx);
                            });
                        },
                    )),
            );
        }
    }

    let mut section = div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .text_size(px(16.0))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(palette.text_primary)
                .child("Otomatik Keşif"),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(industrial_switch(
                    "switch-auto-discovery",
                    auto_discovery,
                    palette,
                    move |_, cx| {
                        e_toggle.update(cx, |this, cx| this.toggle_auto_discovery(cx));
                    },
                ))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(13.0))
                        .text_color(palette.text_secondary)
                        .child(
                            "Elle yol girilmemiş araçları bilinen yollarda ve aşağıdaki tarama klasörlerinde otomatik algıla.",
                        ),
                ),
        )
        .child(
            div()
                .mt(px(4.0))
                .text_size(px(10.0))
                .text_color(palette.text_secondary)
                .child("TARAMA KLASÖRLERİ"),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .px(px(8.0))
                        .bg(palette.surface_inset)
                        .border_1()
                        .border_color(palette.border_subtle)
                        .rounded(px(4.0))
                        .child(Input::new(app.discovery_dir_input()).appearance(false)),
                )
                .child(action_button(
                    "btn-browse-discovery",
                    "Gözat",
                    ButtonKind::Inset,
                    palette,
                    move |_, cx| {
                        e_browse.update(cx, |this, cx| this.pick_discovery_dir(cx));
                    },
                ))
                .child(action_button(
                    "btn-add-discovery",
                    "Ekle",
                    ButtonKind::Inset,
                    palette,
                    move |window, cx| {
                        e_add.update(cx, |this, cx| this.add_discovery_dir_from_input(window, cx));
                    },
                )),
        );

    if let Some(err) = app.discovery_error() {
        section = section.child(
            div()
                .text_size(px(12.0))
                .text_color(palette.status_error)
                .child(err.to_owned()),
        );
    }

    section.child(dir_list)
}

fn render_auto_update_section(
    app: &LauncherApp,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let intervals = [
        (15_u32, "15 dk"),
        (30, "30 dk"),
        (60, "60 dk"),
        (0, "Kapalı"),
    ];
    let current_interval = app.settings().check_interval_minutes();
    let mut strip = div()
        .flex()
        .border_1()
        .border_color(palette.border_subtle)
        .rounded(px(4.0))
        .overflow_hidden()
        .bg(palette.surface_inset);

    for (idx, (minutes, label)) in intervals.into_iter().enumerate() {
        let selected = minutes == current_interval;
        let item = div()
            .id(gpui_kit::ElementId::Name(
                format!("interval-{minutes}").into(),
            ))
            .cursor_pointer()
            .px(px(14.0))
            .h(px(30.0))
            .flex()
            .items_center()
            .bg(if selected {
                palette.surface_hover
            } else {
                palette.surface_inset
            })
            .text_size(px(12.0))
            .text_color(if selected {
                palette.text_primary
            } else {
                palette.text_secondary
            })
            .on_click(cx.listener(move |this, _, _, cx| this.set_check_interval(minutes, cx)))
            .child(label);
        strip = strip.child(if idx > 0 {
            item.border_l_1().border_color(palette.border_subtle)
        } else {
            item
        });
    }

    let clean_enabled = app.settings().clean_target_after_build();
    let e_clean = cx.entity().clone();

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .text_size(px(16.0))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(palette.text_primary)
                .child("Otomatik Güncelleme"),
        )
        .child(
            div()
                .text_size(px(13.0))
                .text_color(palette.text_secondary)
                .child(
                    "Uygulama açıkken uzak main dalı commit SHA değerlerini aralıklarla kontrol eder.",
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(20.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(palette.text_secondary)
                                .child("KONTROL ARALIĞI"),
                        )
                        .child(strip),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(industrial_switch(
                            "switch-clean-target",
                            clean_enabled,
                            palette,
                            move |_, cx| {
                                e_clean.update(cx, |this, cx| this.toggle_clean_target(cx));
                            },
                        ))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(palette.text_primary)
                                .child("Derleme sonrası target/ klasörünü temizle"),
                        ),
                ),
        )
}

fn render_prerequisites_section(
    app: &LauncherApp,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let e_rescan = cx.entity().clone();
    let mut row = div().w_full().flex().flex_wrap().gap(px(12.0));
    for status in app.prerequisites() {
        let ok = status.is_available();
        let color = if ok {
            palette.status_success
        } else {
            palette.status_error
        };
        let detail = if ok {
            status.version().unwrap_or("kurulu").to_owned()
        } else {
            "PATH'te yok".to_owned()
        };
        row = row.child(
            div()
                .flex_1()
                .min_w(px(160.0))
                .p(px(12.0))
                .bg(palette.surface_inset)
                .border_1()
                .border_color(palette.border_subtle)
                .rounded(px(4.0))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(palette.text_primary)
                                .child(status.name().to_owned()),
                        )
                        .child(status_badge(
                            if ok { "HAZIR" } else { "EKSİK" },
                            color,
                            palette,
                        )),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(palette.text_secondary)
                        .child(detail),
                ),
        );
    }

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(palette.text_primary)
                        .child("Sistem Önkoşulları"),
                )
                .child(action_button(
                    "btn-rescan-prereqs",
                    "Önkoşulları Tara",
                    ButtonKind::Inset,
                    palette,
                    move |_, cx| {
                        e_rescan.update(cx, |this, cx| this.rescan_prerequisites(cx));
                    },
                )),
        )
        .child(row)
}

fn render_about_section(
    app: &LauncherApp,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let state = app.self_update_state();
    let channel_pref = app.settings().self_update_channel();
    let any_applying = app.is_any_self_update_applying();
    let header = render_about_header(state, channel_pref, palette);
    let channel_section = render_update_channel_section((channel_pref, any_applying), palette, cx);
    let desktop_card = render_self_update_card(app, palette, cx);
    let cli_card = render_cli_self_update_card(app, palette, cx);
    let paths_block = render_about_paths(app, palette);
    let mut section = div()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(header)
        .child(div().w_full().h(px(1.0)).bg(palette.border_subtle))
        .child(channel_section);
    if app.can_update_both() {
        section = section.child(render_update_both_card(palette, cx));
    }
    section
        .child(desktop_card)
        .child(cli_card)
        .child(paths_block)
}

fn render_update_both_card(palette: &ThemePalette, cx: &mut Context<LauncherApp>) -> Div {
    let e_both = cx.entity().clone();
    div()
        .p(px(14.0))
        .bg(palette.surface_inset)
        .border_1()
        .border_color(palette.status_warning)
        .rounded(px(4.0))
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(palette.text_primary)
                        .child("Masaüstü ve CLI için güncelleme hazır"),
                )
                .child(muted_text(
                    "Önce dev-launcher-cli güncellenir, ardından masaüstü uygulaması güncellenip yeniden başlatılır.",
                    12.0,
                    palette,
                )),
        )
        .child(action_button(
            "btn-self-update-both",
            "İkisini Güncelle",
            ButtonKind::Solid,
            palette,
            move |_, cx| {
                e_both.update(cx, |this, cx| this.start_update_both(cx));
            },
        ))
}

fn render_about_header(
    state: &SelfUpdateUiState,
    channel_pref: SelfUpdateChannelPreference,
    palette: &ThemePalette,
) -> Div {
    let subtitle = match channel_pref {
        SelfUpdateChannelPreference::Release => "Kurulu sürüm  ·  Kararlı yayınlar izleniyor",
        SelfUpdateChannelPreference::Main => "Kurulu sürüm  ·  main dalı izleniyor",
    };
    let mut title_col = div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .text_size(px(16.0))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(palette.text_primary)
                .child(format_build_version(BUILD_VERSION, BUILD_SHA)),
        )
        .child(muted_text(subtitle, 12.0, palette));
    if cfg!(debug_assertions) {
        title_col = title_col.child(muted_text("Geliştirme derlemesi", 11.0, palette));
    }
    let left = div()
        .flex()
        .items_center()
        .gap(px(12.0))
        .child(app_emblem(palette, 48.0))
        .child(title_col);
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(left)
        .child(status_badge(
            state.badge_label(),
            state.badge_color(palette),
            palette,
        ))
}

fn render_update_channel_section(
    selection: (SelfUpdateChannelPreference, bool),
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let (active, locked) = selection;
    let options = [
        (SelfUpdateChannelPreference::Release, "Kararlı (Release)"),
        (SelfUpdateChannelPreference::Main, "Geliştirme (main)"),
    ];
    let mut strip = div()
        .flex()
        .border_1()
        .border_color(palette.border_subtle)
        .rounded(px(4.0))
        .overflow_hidden()
        .bg(palette.surface_inset);
    if locked {
        strip = strip.opacity(0.6);
    }

    for (idx, (pref, label)) in options.into_iter().enumerate() {
        let selected = pref == active;
        let mut item = div()
            .id(gpui_kit::ElementId::Name(
                format!("update-channel-{idx}").into(),
            ))
            .w(px(168.0))
            .h(px(36.0))
            .flex()
            .items_center()
            .justify_center()
            .bg(if selected {
                palette.surface_hover
            } else {
                palette.surface_inset
            })
            .border_b_2()
            .border_color(if selected {
                palette.accent_fill
            } else {
                palette.surface_inset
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
            .child(label);
        if !locked {
            item = item
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_self_update_channel(pref, cx);
                }));
        }
        strip = strip.child(if idx > 0 {
            item.border_l_1().border_color(palette.border_subtle)
        } else {
            item
        });
    }

    let helper = match active {
        SelfUpdateChannelPreference::Release => {
            "Yalnızca yeni vX.Y.Z GitHub Release yayınlarını bildirir; Release yoksa otomatik olarak main dalına düşer."
        }
        SelfUpdateChannelPreference::Main => {
            "main dalındaki yeni commit'leri git ls-remote ile izler ve kaynaktan (cargo build --release) derler."
        }
    };

    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .text_size(px(10.0))
                .text_color(palette.text_secondary)
                .child("GÜNCELLEME KANALI"),
        )
        .child(div().flex().child(strip))
        .child(muted_text(helper, 12.0, palette))
}

fn muted_text(text: impl Into<String>, size: f32, palette: &ThemePalette) -> Div {
    div()
        .text_size(px(size))
        .text_color(palette.text_secondary)
        .child(text.into())
}

fn render_self_update_card(
    app: &LauncherApp,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let state = app.self_update_state();
    let any_applying = app.is_any_self_update_applying();
    let title_row = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(palette.text_primary)
                        .child("Masaüstü Uygulaması"),
                )
                .child(muted_text(
                    format_build_version(BUILD_VERSION, BUILD_SHA),
                    12.0,
                    palette,
                )),
        )
        .child(status_badge(
            state.badge_label(),
            state.badge_color(palette),
            palette,
        ));
    let body = render_self_update_message(state, app.self_update_stage(), palette);
    let actions = render_self_update_actions((state, any_applying), palette, cx);
    div()
        .p(px(14.0))
        .bg(palette.surface_inset)
        .border_1()
        .border_color(palette.border_subtle)
        .rounded(px(4.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(title_row)
        .child(body)
        .child(actions)
}

fn render_self_update_message(
    state: &SelfUpdateUiState,
    stage: Option<&str>,
    palette: &ThemePalette,
) -> Div {
    let base = div().flex().flex_col().gap(px(6.0));
    match state {
        SelfUpdateUiState::Idle => base.child(muted_text(
            "Henüz güncelleme kontrolü yapılmadı.",
            12.0,
            palette,
        )),
        SelfUpdateUiState::Checking => base.child(indeterminate_bar(palette)).child(muted_text(
            "Yeni dev-launcher sürümü kontrol ediliyor…",
            12.0,
            palette,
        )),
        SelfUpdateUiState::UpToDate(ch) => base.child(colored_text(
            format!(
                "En güncel sürümü kullanıyorsunuz ({}).",
                format_up_to_date_source(*ch)
            ),
            palette.status_success,
        )),
        SelfUpdateUiState::Available(ch) => render_available_message(base, ch, palette),
        SelfUpdateUiState::Updating(_) => base.child(indeterminate_bar(palette)).child(muted_text(
            stage.unwrap_or("Güncelleme uygulanıyor…"),
            12.0,
            palette,
        )),
        SelfUpdateUiState::Error(msg) => {
            base.child(colored_text(msg.clone(), palette.status_error))
        }
    }
}

fn render_available_message(
    base: Div,
    channel: &launcher_self_update::UpdateChannel,
    palette: &ThemePalette,
) -> Div {
    let title = div()
        .text_size(px(13.0))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(palette.text_primary)
        .child(format_candidate_summary_with_current(channel, BUILD_SHA));
    let source_detail = match channel {
        launcher_self_update::UpdateChannel::Release(_) => {
            format!("Kaynak: {}", format_update_source(channel))
        }
        launcher_self_update::UpdateChannel::SourceBuild { .. } => format!(
            "Kaynak: {} (main)  ·  cargo build --release ile derlenir",
            format_update_source(channel)
        ),
    };
    base.child(title)
        .child(muted_text(source_detail, 12.0, palette))
}

fn colored_text(text: String, color: gpui_kit::Hsla) -> Div {
    div().text_size(px(12.0)).text_color(color).child(text)
}

fn render_self_update_actions(
    state_and_busy: (&SelfUpdateUiState, bool),
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let (state, any_applying) = state_and_busy;
    let e_check = cx.entity().clone();
    let check_btn = if state.can_check() {
        action_button(
            "btn-self-update-check",
            state.check_button_label(),
            ButtonKind::Inset,
            palette,
            move |_, cx| {
                e_check.update(cx, |this, cx| this.check_self_update(cx));
            },
        )
    } else {
        disabled_action_button(state.check_button_label(), ButtonKind::Inset, palette)
    };
    let mut row = div().flex().flex_wrap().gap(px(8.0));
    if matches!(state, SelfUpdateUiState::Available(_)) {
        if any_applying {
            row = row.child(disabled_action_button(
                state.update_button_label(),
                ButtonKind::Inset,
                palette,
            ));
        } else {
            let e_apply = cx.entity().clone();
            row = row.child(action_button(
                "btn-self-update-apply",
                state.update_button_label(),
                ButtonKind::Solid,
                palette,
                move |_, cx| {
                    e_apply.update(cx, |this, cx| this.start_self_update(cx));
                },
            ));
        }
    }
    row = row.child(check_btn);
    if state.is_updating() {
        row = append_updating_actions(row, (state, palette), cx);
    }
    row
}

fn render_cli_self_update_card(
    app: &LauncherApp,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let any_applying = app.is_any_self_update_applying();
    let state = app.cli_self_update_state();
    let target = app.cli_self_update_target();
    let installed_build = app.cli_installed_build();

    let mut meta_col = div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(palette.text_primary)
                .child("Komut Satırı Aracı (dev-launcher-cli)"),
        )
        .child(muted_text(
            format_cli_build_version(installed_build),
            12.0,
            palette,
        ));

    if let Some(info) = target {
        let label = if info.already_installed {
            "Konum"
        } else {
            "Hedef konum"
        };
        meta_col = meta_col.child(muted_text(
            format!("{label}: {}", info.target_path.display()),
            11.0,
            palette,
        ));
        if !info.in_path {
            meta_col = meta_col.child(colored_text(
                "Bu dizin PATH içinde görünmüyor; terminalden erişmek için PATH'e ekleyin."
                    .to_owned(),
                palette.status_warning,
            ));
        }
    }

    let title_row = div()
        .flex()
        .items_start()
        .justify_between()
        .gap(px(12.0))
        .child(meta_col)
        .child(status_badge(
            state.badge_label(),
            state.badge_color(palette),
            palette,
        ));

    let body = render_cli_self_update_message(
        state,
        (
            installed_build.and_then(|build| build.commit_sha.as_deref()),
            app.cli_self_update_stage(),
        ),
        palette,
    );
    let actions = render_cli_self_update_actions((state, any_applying), palette, cx);

    div()
        .p(px(14.0))
        .bg(palette.surface_inset)
        .border_1()
        .border_color(palette.border_subtle)
        .rounded(px(4.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(title_row)
        .child(body)
        .child(actions)
}

fn render_cli_self_update_message(
    state: &CliSelfUpdateUiState,
    detail: (Option<&str>, Option<&str>),
    palette: &ThemePalette,
) -> Div {
    let (current_sha, stage) = detail;
    let base = div().flex().flex_col().gap(px(6.0));
    match state {
        CliSelfUpdateUiState::Idle => base.child(muted_text(
            "Henüz CLI durum kontrolü yapılmadı.",
            12.0,
            palette,
        )),
        CliSelfUpdateUiState::Checking => base.child(indeterminate_bar(palette)).child(muted_text(
            "dev-launcher-cli durumu kontrol ediliyor…",
            12.0,
            palette,
        )),
        CliSelfUpdateUiState::NotInstalled(ch) => {
            render_cli_candidate_message(base, (ch, None, true), palette)
        }
        CliSelfUpdateUiState::UpToDate(ch) => base.child(colored_text(
            format!(
                "En güncel dev-launcher-cli sürümü kurulu ({}).",
                format_up_to_date_source(*ch)
            ),
            palette.status_success,
        )),
        CliSelfUpdateUiState::Available(ch) => {
            render_cli_candidate_message(base, (ch, current_sha, false), palette)
        }
        CliSelfUpdateUiState::Installing(_) => {
            base.child(indeterminate_bar(palette)).child(muted_text(
                stage.unwrap_or("dev-launcher-cli kuruluyor…"),
                12.0,
                palette,
            ))
        }
        CliSelfUpdateUiState::Updating(_) => {
            base.child(indeterminate_bar(palette)).child(muted_text(
                stage.unwrap_or("dev-launcher-cli güncelleniyor…"),
                12.0,
                palette,
            ))
        }
        CliSelfUpdateUiState::Error(msg) => {
            base.child(colored_text(msg.clone(), palette.status_error))
        }
    }
}

fn render_cli_candidate_message(
    base: Div,
    spec: (&launcher_self_update::UpdateChannel, Option<&str>, bool),
    palette: &ThemePalette,
) -> Div {
    let (channel, current_sha, missing) = spec;
    let heading = if missing {
        match channel {
            launcher_self_update::UpdateChannel::Release(info) => {
                format!("Kuruluma hazır: {}", info.tag)
            }
            launcher_self_update::UpdateChannel::SourceBuild { remote_sha, .. } => {
                format!("Kuruluma hazır: {}", crate::state::short_sha(remote_sha))
            }
        }
    } else {
        format_candidate_summary_with_current(channel, current_sha)
    };
    let source_detail = match channel {
        launcher_self_update::UpdateChannel::Release(_) => {
            format!("Kaynak: {}", format_update_source(channel))
        }
        launcher_self_update::UpdateChannel::SourceBuild { .. } => format!(
            "Kaynak: {} (main)  ·  cargo build --release -p launcher-cli ile derlenir",
            format_update_source(channel)
        ),
    };
    base.child(
        div()
            .text_size(px(13.0))
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .text_color(palette.text_primary)
            .child(heading),
    )
    .child(muted_text(source_detail, 12.0, palette))
}

fn render_cli_self_update_actions(
    state_and_busy: (&CliSelfUpdateUiState, bool),
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let (state, any_applying) = state_and_busy;
    let e_check = cx.entity().clone();
    let check_btn = if state.can_check() {
        action_button(
            "btn-cli-update-check",
            state.check_button_label(),
            ButtonKind::Inset,
            palette,
            move |_, cx| {
                e_check.update(cx, |this, cx| this.check_cli_self_update(cx));
            },
        )
    } else {
        disabled_action_button(state.check_button_label(), ButtonKind::Inset, palette)
    };
    let mut row = div().flex().flex_wrap().gap(px(8.0));
    if state.action_channel().is_some() {
        if any_applying {
            row = row.child(disabled_action_button(
                state.primary_button_label(),
                ButtonKind::Inset,
                palette,
            ));
        } else {
            let e_apply = cx.entity().clone();
            row = row.child(action_button(
                "btn-cli-update-apply",
                state.primary_button_label(),
                ButtonKind::Solid,
                palette,
                move |_, cx| {
                    e_apply.update(cx, |this, cx| this.start_cli_self_update(cx));
                },
            ));
        }
    }
    row = row.child(check_btn);
    if state.is_applying() {
        let e_log = cx.entity().clone();
        let e_cancel = cx.entity().clone();
        row = row
            .child(disabled_action_button(
                state.primary_button_label(),
                ButtonKind::Inset,
                palette,
            ))
            .child(action_button(
                "btn-cli-update-log",
                "Logu Gör",
                ButtonKind::Inset,
                palette,
                move |_, cx| {
                    e_log.update(cx, |this, cx| {
                        this.open_log_for_tool(CLI_SELF_UPDATE_TOOL_ID, cx)
                    });
                },
            ))
            .child(action_button(
                "btn-cli-update-cancel",
                "İptal",
                ButtonKind::DangerOutline,
                palette,
                move |_, cx| {
                    e_cancel.update(cx, |this, cx| this.cancel_cli_self_update(cx));
                },
            ));
    }
    row
}

fn append_updating_actions(
    row: Div,
    style: (&SelfUpdateUiState, &ThemePalette),
    cx: &mut Context<LauncherApp>,
) -> Div {
    let (state, palette) = style;
    let e_log = cx.entity().clone();
    let e_cancel = cx.entity().clone();
    row.child(disabled_action_button(
        state.update_button_label(),
        ButtonKind::Inset,
        palette,
    ))
    .child(action_button(
        "btn-self-update-log",
        "Logu Gör",
        ButtonKind::Inset,
        palette,
        move |_, cx| {
            e_log.update(cx, |this, cx| {
                this.open_log_for_tool(SELF_UPDATE_TOOL_ID, cx)
            });
        },
    ))
    .child(action_button(
        "btn-self-update-cancel",
        "İptal",
        ButtonKind::DangerOutline,
        palette,
        move |_, cx| {
            e_cancel.update(cx, |this, cx| this.cancel_self_update(cx));
        },
    ))
}

fn render_about_paths(app: &LauncherApp, palette: &ThemePalette) -> Div {
    div()
        .pt(px(12.0))
        .border_t_1()
        .border_color(palette.border_subtle)
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(about_path_line(
            "Ayar dosyası",
            &app.paths().settings_file().display().to_string(),
            palette,
        ))
        .child(about_path_line(
            "Kurulum kaydı",
            &app.paths().installed_file().display().to_string(),
            palette,
        ))
        .child(about_path_line(
            "Kullanıcı kataloğu",
            &app.paths().user_catalog_file().display().to_string(),
            palette,
        ))
}

fn about_path_line(label: &str, path: &str, palette: &ThemePalette) -> Div {
    muted_text(format!("{label}: {path}"), 12.0, palette)
}
