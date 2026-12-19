use gpui_kit::{
    Context, Div, ElementId, Entity, InteractiveElement, ParentElement, StatefulInteractiveElement,
    Styled,
    component::input::{Input, InputState},
    div, px,
};
use launcher_catalog::{ToolKind, ToolOrigin};

use crate::app::LauncherApp;
use crate::editor::ToolEditorMode;
use crate::state::matches_search;
use crate::theme::ThemePalette;
use crate::widgets::{ButtonKind, action_button, industrial_switch, tool_icon_badge};

const KIND_OPTIONS: &[(ToolKind, &str)] = &[
    (ToolKind::CargoBin, "Cargo CLI"),
    (ToolKind::KnowledgeRepo, "Bilgi Deposu"),
    (ToolKind::ScriptTool, "Betik Aracı"),
    (ToolKind::CustomCommand, "Özel Komut"),
];

pub fn render_tools_catalog_section(
    app: &LauncherApp,
    query: &str,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let e_new = cx.entity().clone();

    let header = div()
        .w_full()
        .flex()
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
                        .text_size(px(17.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(palette.text_primary)
                        .child("Araçlar ve Katalog"),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(palette.text_secondary)
                        .child(
                            "Tüm araçların ad, açıklama, simge/görsel, repo URL ve kurulum komutlarını düzenleyin veya kendi GitHub/Bitbucket/GitLab projenizi ekleyin.",
                        ),
                ),
        )
        .child(action_button(
            "btn-new-tool",
            "+ Yeni Araç",
            ButtonKind::Outline,
            palette,
            move |window, cx| {
                e_new.update(cx, |this, cx| this.start_new_tool(window, cx));
            },
        ));

    let mut body = div().w_full().flex().flex_col().gap(px(14.0)).child(header);

    if let Some(load_err) = app.user_catalog_load_error() {
        body = body.child(
            div()
                .w_full()
                .px(px(12.0))
                .py(px(8.0))
                .rounded(px(4.0))
                .bg(palette.surface_inset)
                .border_1()
                .border_color(palette.status_warning)
                .text_size(px(12.0))
                .text_color(palette.status_warning)
                .child(format!(
                    "{load_err}. Yeni kayıt yaptığınızda dosya güncellenir."
                )),
        );
    }

    let list_panel = render_tool_list_panel(app, query, palette, cx);
    let form_panel = render_tool_editor_form(app, palette, cx);

    body.child(
        div()
            .w_full()
            .flex()
            .flex_row()
            .items_start()
            .gap(px(16.0))
            .child(list_panel)
            .child(form_panel),
    )
}

fn render_tool_list_panel(
    app: &LauncherApp,
    query: &str,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let editor = app.editor();
    let selected_id = editor.mode.editing_tool_id();

    let mut list = div()
        .w(px(236.0))
        .flex_shrink_0()
        .p(px(8.0))
        .rounded(px(4.0))
        .bg(palette.surface_inset)
        .border_1()
        .border_color(palette.border_subtle)
        .flex()
        .flex_col()
        .gap(px(4.0));

    if editor.mode.is_creating() {
        list = list.child(
            div()
                .w_full()
                .px(px(10.0))
                .py(px(8.0))
                .rounded(px(4.0))
                .bg(palette.surface_hover)
                .border_1()
                .border_color(palette.accent_fill)
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(tool_icon_badge(
                    &editor.preview_monogram(cx),
                    editor.kind,
                    editor.preview_icon_path(app.paths().icons_dir()),
                    28.0,
                    palette,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(palette.text_primary)
                                .child("Yeni araç (taslak)"),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(palette.accent_text)
                                .child("Özel"),
                        ),
                ),
        );
    }

    let all_tools = app.catalog().tools();
    let trimmed = query.trim();
    let matched: Vec<_> = if trimmed.is_empty() {
        Vec::new()
    } else {
        all_tools
            .iter()
            .filter(|spec| matches_search(spec, trimmed))
            .collect()
    };
    let visible_tools: Vec<_> = if matched.is_empty() {
        all_tools.iter().collect()
    } else {
        matched
    };

    for spec in visible_tools {
        let id = spec.id().to_owned();
        let selected = selected_id == Some(spec.id());
        let origin = app
            .catalog()
            .origin(spec.id())
            .unwrap_or(ToolOrigin::Bundled);
        let origin_label = match origin {
            ToolOrigin::Bundled => "Gömülü",
            ToolOrigin::BundledOverridden => "Özelleştirilmiş",
            ToolOrigin::Custom => "Özel",
        };
        let e_select = cx.entity().clone();
        let click_id = id.clone();

        list = list.child(
            div()
                .id(ElementId::Name(format!("cat-tool-{id}").into()))
                .cursor_pointer()
                .w_full()
                .px(px(10.0))
                .py(px(8.0))
                .rounded(px(4.0))
                .bg(if selected {
                    palette.surface_hover
                } else {
                    palette.surface_inset
                })
                .border_1()
                .border_color(if selected {
                    palette.border_subtle
                } else {
                    palette.surface_inset
                })
                .flex()
                .items_center()
                .gap(px(10.0))
                .on_click(move |_, window, cx| {
                    e_select.update(cx, |this, cx| {
                        this.select_editor_tool(&click_id, window, cx)
                    });
                })
                .child(tool_icon_badge(
                    &spec.effective_monogram(),
                    spec.kind(),
                    app.icon_path_for(spec),
                    28.0,
                    palette,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(if selected {
                                    gpui_kit::FontWeight::SEMIBOLD
                                } else {
                                    gpui_kit::FontWeight::NORMAL
                                })
                                .text_color(palette.text_primary)
                                .overflow_hidden()
                                .child(spec.name().to_owned()),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(if origin == ToolOrigin::BundledOverridden {
                                    palette.accent_text
                                } else {
                                    palette.text_secondary
                                })
                                .child(format!("{} · {origin_label}", spec.id())),
                        ),
                ),
        );
    }

    list
}

fn render_tool_editor_form(
    app: &LauncherApp,
    palette: &ThemePalette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let editor = app.editor();
    let is_building = editor
        .mode
        .editing_tool_id()
        .is_some_and(|id| app.runtime_for(id).building);
    let preview_path = editor.preview_icon_path(app.paths().icons_dir());
    let has_preview_image = preview_path.is_some();

    let e_pick = cx.entity().clone();
    let e_clear = cx.entity().clone();
    let e_pick_local = cx.entity().clone();
    let e_clear_local = cx.entity().clone();
    let e_clean = cx.entity().clone();
    let e_save = cx.entity().clone();
    let e_revert = cx.entity().clone();
    let e_reset = cx.entity().clone();
    let e_req_del = cx.entity().clone();
    let e_cancel_del = cx.entity().clone();
    let e_confirm_del = cx.entity().clone();

    let icon_row = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(14.0))
        .pb(px(10.0))
        .border_b_1()
        .border_color(palette.border_subtle)
        .child(tool_icon_badge(
            &editor.preview_monogram(cx),
            editor.kind,
            preview_path,
            52.0,
            palette,
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(action_button(
                            "btn-pick-icon",
                            "Simge Seç…",
                            ButtonKind::Inset,
                            palette,
                            move |_, cx| {
                                e_pick.update(cx, |this, cx| this.pick_editor_icon(cx));
                            },
                        ))
                        .when_some(has_preview_image.then_some(()), |this, ()| {
                            this.child(action_button(
                                "btn-clear-icon",
                                "Görseli Kaldır",
                                ButtonKind::Ghost,
                                palette,
                                move |_, cx| {
                                    e_clear.update(cx, |this, cx| this.clear_editor_icon(cx));
                                },
                            ))
                        }),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(palette.text_secondary)
                        .child("PNG, JPG, WebP veya SVG (en fazla 5 MB)."),
                ),
        )
        .child(div().w(px(110.0)).child(field_box(
            "MONOGRAM",
            &editor.monogram_input,
            palette,
            false,
        )));

    let id_locked = !editor.mode.is_creating();
    let common_fields = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .gap(px(12.0))
                .child(div().w(px(190.0)).child(field_box(
                    "KİMLİK (ID)",
                    &editor.id_input,
                    palette,
                    id_locked,
                )))
                .child(div().flex_1().min_w_0().child(field_box(
                    "GÖRÜNEN AD",
                    &editor.name_input,
                    palette,
                    false,
                ))),
        )
        .child(field_box(
            "AÇIKLAMA",
            &editor.description_input,
            palette,
            false,
        ))
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .gap(px(12.0))
                .child(div().flex_1().min_w_0().child(field_box(
                    "GİT DEPOSU (OWNER/REPO, HTTPS VEYA SSH URL)",
                    &editor.repo_input,
                    palette,
                    false,
                )))
                .child(div().w(px(150.0)).child(field_box(
                    "DAL (BRANCH)",
                    &editor.branch_input,
                    palette,
                    false,
                ))),
        );

    let mut kind_strip = div()
        .flex()
        .flex_wrap()
        .border_1()
        .border_color(palette.border_subtle)
        .rounded(px(4.0))
        .overflow_hidden()
        .bg(palette.surface_inset);

    for (idx, (kind, label)) in KIND_OPTIONS.iter().enumerate() {
        let selected = *kind == editor.kind;
        let target_kind = *kind;
        let item = div()
            .id(ElementId::Name(format!("kind-opt-{idx}").into()))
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
            .on_click(cx.listener(move |this, _, _, cx| this.set_editor_kind(target_kind, cx)))
            .child(*label);
        kind_strip = kind_strip.child(if idx > 0 {
            item.border_l_1().border_color(palette.border_subtle)
        } else {
            item
        });
    }

    let kind_fields = match editor.kind {
        ToolKind::CargoBin => div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(px(12.0))
                    .child(div().flex_1().min_w_0().child(field_box(
                        "BINARY ADI (ZORUNLU)",
                        &editor.binary_input,
                        palette,
                        false,
                    )))
                    .child(div().flex_1().min_w_0().child(field_box(
                        "CRATE ALT YOLU (OPSİYONEL)",
                        &editor.crate_path_input,
                        palette,
                        false,
                    ))),
            )
            .child(field_box(
                "KURULUM SONRASI KOMUT (OPSİYONEL)",
                &editor.post_install_input,
                palette,
                false,
            ))
            .child(field_box(
                "EK ÖNKOŞULLAR (VİRGÜLLE, OPSİYONEL)",
                &editor.requires_input,
                palette,
                false,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(industrial_switch(
                        "editor-clean-target",
                        editor.clean_target,
                        palette,
                        move |_, cx| {
                            e_clean.update(cx, |this, cx| this.toggle_editor_clean_target(cx));
                        },
                    ))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(palette.text_primary)
                            .child("Derleme sonrası target/ klasörünü temizle"),
                    ),
            ),
        ToolKind::KnowledgeRepo => div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(field_box(
                "BAĞLANTI ALT YOLU (OPSİYONEL)",
                &editor.link_subpath_input,
                palette,
                false,
            )),
        ToolKind::ScriptTool => div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(field_box(
                "ÖNKOŞULLAR (VİRGÜLLE)",
                &editor.requires_input,
                palette,
                false,
            )),
        ToolKind::CustomCommand => div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(field_box(
                "KURULUM KOMUTU (ZORUNLU)",
                &editor.install_command_input,
                palette,
                false,
            ))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(px(12.0))
                    .child(div().flex_1().min_w_0().child(field_box(
                        "ÇALIŞMA ALT DİZİNİ (OPSİYONEL)",
                        &editor.working_dir_input,
                        palette,
                        false,
                    )))
                    .child(div().flex_1().min_w_0().child(field_box(
                        "BINARY ADI (OPSİYONEL)",
                        &editor.binary_input,
                        palette,
                        false,
                    ))),
            )
            .child(field_box(
                "ÖNKOŞULLAR (VİRGÜLLE, OPSİYONEL)",
                &editor.requires_input,
                palette,
                false,
            )),
    };

    let has_local_path = !editor.local_path_input.read(cx).value().trim().is_empty();
    let local_path_section = div()
        .w_full()
        .pt(px(8.0))
        .border_t_1()
        .border_color(palette.border_subtle)
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .text_size(px(10.0))
                .text_color(palette.text_secondary)
                .child("YEREL KURULUM YOLU (OPSİYONEL)"),
        )
        .child(
            div()
                .w_full()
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
                        .child(Input::new(&editor.local_path_input).appearance(false)),
                )
                .child(action_button(
                    "btn-pick-local-path",
                    "Gözat",
                    ButtonKind::Inset,
                    palette,
                    move |window, cx| {
                        e_pick_local.update(cx, |this, cx| this.pick_editor_local_path(window, cx));
                    },
                ))
                .when_some(has_local_path.then_some(()), |this, ()| {
                    this.child(action_button(
                        "btn-clear-local-path",
                        "Temizle",
                        ButtonKind::Ghost,
                        palette,
                        move |window, cx| {
                            e_clear_local
                                .update(cx, |this, cx| this.clear_editor_local_path(window, cx));
                        },
                    ))
                }),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(palette.text_secondary)
                .child("Doluysa otomatik keşif yerine doğrudan bu yol kullanılır."),
        );

    let mut form = div()
        .flex_1()
        .min_w_0()
        .p(px(16.0))
        .rounded(px(4.0))
        .bg(palette.surface_canvas)
        .border_1()
        .border_color(palette.border_subtle)
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(icon_row)
        .child(common_fields)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(palette.text_secondary)
                        .child("KURULUM TÜRÜ"),
                )
                .child(div().flex().child(kind_strip)),
        )
        .child(kind_fields)
        .child(local_path_section);

    if is_building {
        form = form.child(
            div()
                .text_size(px(12.0))
                .text_color(palette.status_warning)
                .child("Bu araç şu anda derleniyor; işlem bitene kadar düzenleme/silme kapalı."),
        );
    }

    if let Some(err) = &editor.error {
        form = form.child(
            div()
                .text_size(px(12.0))
                .text_color(palette.status_error)
                .child(err.clone()),
        );
    } else if let Some(notice) = &editor.notice {
        form = form.child(
            div()
                .text_size(px(12.0))
                .text_color(palette.status_success)
                .child(notice.clone()),
        );
    }

    let mut left_actions = div().flex().items_center().gap(px(8.0));
    match &editor.mode {
        ToolEditorMode::Editing {
            is_builtin: true,
            is_customized: true,
            ..
        } if !is_building => {
            left_actions = left_actions.child(action_button(
                "btn-reset-tool",
                "Varsayılana Dön",
                ButtonKind::Outline,
                palette,
                move |window, cx| {
                    e_reset.update(cx, |this, cx| this.reset_editor_builtin_tool(window, cx));
                },
            ));
        }
        ToolEditorMode::Editing {
            is_builtin: false, ..
        } if !is_building => {
            if editor.confirming_delete {
                let tool_name = editor.name_input.read(cx).value().to_string();
                left_actions = left_actions
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(palette.status_error)
                            .child(format!("\"{tool_name}\" aracını sil?")),
                    )
                    .child(action_button(
                        "btn-confirm-delete-tool",
                        "Sil",
                        ButtonKind::DangerOutline,
                        palette,
                        move |window, cx| {
                            e_confirm_del
                                .update(cx, |this, cx| this.confirm_delete_editor_tool(window, cx));
                        },
                    ))
                    .child(action_button(
                        "btn-cancel-delete-tool",
                        "İptal",
                        ButtonKind::Ghost,
                        palette,
                        move |_, cx| {
                            e_cancel_del.update(cx, |this, cx| this.cancel_delete_editor_tool(cx));
                        },
                    ));
            } else {
                left_actions = left_actions.child(action_button(
                    "btn-delete-tool",
                    "Aracı Sil",
                    ButtonKind::DangerOutline,
                    palette,
                    move |_, cx| {
                        e_req_del.update(cx, |this, cx| this.request_delete_editor_tool(cx));
                    },
                ));
            }
        }
        _ => {}
    }

    let save_label = if editor.mode.is_creating() {
        "Aracı Ekle"
    } else {
        "Kaydet"
    };

    let mut right_actions = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(action_button(
            "btn-revert-tool",
            "Vazgeç",
            ButtonKind::Ghost,
            palette,
            move |window, cx| {
                e_revert.update(cx, |this, cx| this.revert_editor_changes(window, cx));
            },
        ));

    if !is_building {
        right_actions = right_actions.child(action_button(
            "btn-save-tool",
            save_label,
            ButtonKind::Solid,
            palette,
            move |window, cx| {
                e_save.update(cx, |this, cx| this.save_editor_tool(window, cx));
            },
        ));
    }

    form.child(
        div()
            .pt(px(10.0))
            .border_t_1()
            .border_color(palette.border_subtle)
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(left_actions)
            .child(right_actions),
    )
}

fn field_box(label: &str, input: &Entity<InputState>, palette: &ThemePalette, locked: bool) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .text_size(px(10.0))
                .text_color(palette.text_secondary)
                .child(label.to_owned()),
        )
        .child(
            div()
                .w_full()
                .px(px(8.0))
                .bg(palette.surface_inset)
                .border_1()
                .border_color(palette.border_subtle)
                .rounded(px(4.0))
                .child(
                    Input::new(input)
                        .appearance(false)
                        .readonly(locked)
                        .disabled(locked),
                ),
        )
}

trait OptChild: Sized {
    fn when_some<T>(self, value: Option<T>, f: impl FnOnce(Self, T) -> Self) -> Self {
        match value {
            Some(v) => f(self, v),
            None => self,
        }
    }
}

impl OptChild for Div {}
