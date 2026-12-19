use gpui_kit::{
    Context, Div, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, component::input::Input, div, px, rgb,
};
use launcher_catalog::ThemePreference;

use crate::app::LauncherApp;
use crate::state::SettingsSection;
use crate::theme::{AccentPreset, ThemePalette};
use crate::widgets::{
    ButtonKind, action_button, app_emblem, indeterminate_bar, industrial_switch, status_badge,
};

pub fn render_settings_view(
    app: &LauncherApp,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let header = div()
        .w_full()
        .h(px(54.0))
        .px(px(16.0))
        .bg(palette.surface_main)
        .border_b_1()
        .border_color(palette.border_subtle)
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(action_button(
                    "settings-back",
                    "← Araçlar",
                    ButtonKind::Outline,
                    palette,
                    {
                        let entity = cx.entity().clone();
                        move |_, cx| {
                            entity.update(cx, |this, cx| this.close_settings(cx));
                        }
                    },
                ))
                .child(app_emblem(palette, 24.0))
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(palette.text_primary)
                        .child("dev-launcher / Ayarlar"),
                ),
        )
        .child(
            div()
                .text_size(px(10.0))
                .text_color(palette.text_secondary)
                .child("DEĞİŞİKLİKLER ANINDA KAYDEDİLİR"),
        );

    let mut sidebar = div()
        .w(px(230.0))
        .h_full()
        .bg(palette.surface_inner)
        .border_r_1()
        .border_color(palette.border_subtle)
        .p(px(16.0))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .mb(px(8.0))
                .text_size(px(10.0))
                .text_color(palette.text_secondary)
                .child("AYARLAR"),
        );

    let active_section = app.settings_section();
    for section in SettingsSection::ALL {
        let selected = *section == active_section;
        let sec = *section;
        sidebar = sidebar.child(
            div()
                .id(gpui_kit::ElementId::Name(
                    format!("sec-{}", sec.label()).into(),
                ))
                .cursor_pointer()
                .px(px(12.0))
                .h(px(34.0))
                .rounded(px(2.0))
                .bg(if selected {
                    palette.surface_hover
                } else {
                    palette.surface_inner
                })
                .border_1()
                .border_color(if selected {
                    palette.border_subtle
                } else {
                    palette.surface_inner
                })
                .flex()
                .items_center()
                .text_size(px(13.0))
                .text_color(if selected {
                    palette.text_primary
                } else {
                    palette.text_secondary
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_settings_section(sec, cx);
                }))
                .child(sec.label()),
        );
    }

    let content = div()
        .id("settings-scroll-body")
        .flex_1()
        .h_full()
        .overflow_y_scroll()
        .bg(palette.surface_main)
        .p(px(28.0))
        .flex()
        .flex_col()
        .gap(px(24.0))
        .child(render_appearance_section(app, palette, cx))
        .child(section_divider(palette))
        .child(render_sources_section(app, palette, cx))
        .child(section_divider(palette))
        .child(render_auto_update_section(app, palette, cx))
        .child(section_divider(palette))
        .child(render_prerequisites_section(app, palette, cx))
        .child(section_divider(palette))
        .child(render_about_section(app, palette));

    div()
        .w_full()
        .h_full()
        .flex()
        .flex_col()
        .child(header)
        .child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .flex_row()
                .child(sidebar)
                .child(content),
        )
}

fn section_divider(palette: &ThemePalette) -> Div {
    div().w_full().h(px(1.0)).bg(palette.border_subtle)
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
        .rounded(px(2.0))
        .bg(palette.surface_inner);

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
                palette.surface_inner
            })
            .text_size(px(12.0))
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
                .rounded(px(2.0))
                .bg(palette.surface_inner)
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
                        .rounded(px(1.0))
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
        .bg(palette.surface_inner)
        .border_1()
        .border_color(palette.border_subtle)
        .rounded(px(2.0))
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
                .rounded(px(2.0))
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
                .text_size(px(18.0))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(palette.text_primary)
                .child("Görünüm ve Vurgu Rengi"),
        )
        .child(
            div()
                .text_size(px(13.0))
                .text_color(palette.text_secondary)
                .child(
                    "Uygulama genelindeki vurgu rengi, odak çizgisi ve ilerleme çubuğu buradan tek yerden değiştirilir.",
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
                        .bg(palette.surface_inner)
                        .border_1()
                        .border_color(palette.border_subtle)
                        .rounded(px(2.0))
                        .child(Input::new(app.hex_input()).appearance(false)),
                )
                .child(action_button(
                    "btn-apply-hex",
                    "Uygula",
                    ButtonKind::Outline,
                    palette,
                    move |window, cx| {
                        apply_entity.update(cx, |this, cx| this.apply_custom_hex(window, cx));
                    },
                ))
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(palette.text_secondary)
                        .child("Kontrast otomatik doğrulanır (hedef ≥ 4,5:1)."),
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
                    "Klonlanan araç repoları bu klasörde tutulur. Kendi geliştirme klasörlerinize dokunulmaz.",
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
                        .bg(palette.surface_inner)
                        .border_1()
                        .border_color(palette.border_subtle)
                        .rounded(px(2.0))
                        .child(Input::new(app.sources_input()).appearance(false)),
                )
                .child(action_button(
                    "btn-save-sources",
                    "Kaydet",
                    ButtonKind::Outline,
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
        .rounded(px(2.0))
        .bg(palette.surface_inner);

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
                palette.surface_inner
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
            "PATH üzerinde yok".to_owned()
        };
        row = row.child(
            div()
                .flex_1()
                .min_w(px(160.0))
                .p(px(12.0))
                .bg(palette.surface_inner)
                .border_1()
                .border_color(palette.border_subtle)
                .rounded(px(2.0))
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
                    ButtonKind::Outline,
                    palette,
                    move |_, cx| {
                        e_rescan.update(cx, |this, cx| this.rescan_prerequisites(cx));
                    },
                )),
        )
        .child(row)
}

fn render_about_section(app: &LauncherApp, palette: &ThemePalette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .text_size(px(14.0))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(palette.text_primary)
                .child(format!("dev-launcher v{}", env!("CARGO_PKG_VERSION"))),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(palette.text_secondary)
                .child(format!(
                    "Ayar dosyası: {}",
                    app.paths().settings_file().display()
                )),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(palette.text_secondary)
                .child(format!(
                    "Kurulum kaydı: {}",
                    app.paths().installed_file().display()
                )),
        )
}
