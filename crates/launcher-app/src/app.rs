use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui_kit::{
    App, AppContext, ClipboardItem, Context, Entity, InteractiveElement, IntoElement, KeyBinding,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Render,
    StatefulInteractiveElement, Styled, Subscription, Task, Window, WindowAppearance, actions,
    component::input::{InputEvent, InputState},
    div,
};
use launcher_catalog::{
    Catalog, GitLsRemoteLookup, InstalledState, LauncherSettings, ThemePreference, ToolKind,
    ToolSpec, ToolStatus, ViewMode, evaluate_catalog,
};
use launcher_installer::{InstallError, Installer, SystemCommandRunner, SystemPrerequisiteChecker};
use launcher_platform::{LauncherPaths, PrerequisiteStatus, check_prerequisites};

use crate::state::{
    ActiveScreen, LogEntry, LogLevel, SettingsSection, ToolBadgeKind, ToolFilter, ToolRuntime,
    classify_log_line, compute_counts, initial_runtimes, matches_search,
};
use crate::theme::{
    AccentPreset, ThemePalette, apply_to_gpui_theme, format_hex_color, parse_hex_color,
};
use crate::views::{
    log_drawer::{render_log_drawer, render_status_bar},
    settings_view::render_settings_view,
    toolbar::{render_global_header, render_tools_subbar},
    tools_grid::render_tools_grid,
    tools_table::render_tools_table,
};

actions!(launcher_app, [DismissTopOverlay, FocusSearch, QuitApp]);

const CORE_PREREQUISITES: &[&str] = &["git", "cargo", "node", "dsh"];
const LOG_POLL_INTERVAL: Duration = Duration::from_millis(80);
const MAX_LOG_ENTRIES: usize = 500;
pub const LOG_HEIGHT_DEFAULT: f32 = 220.0;
pub const LOG_HEIGHT_EXPANDED: f32 = 440.0;
pub const LOG_HEIGHT_MIN: f32 = 120.0;
pub const LOG_HEIGHT_MAX: f32 = 540.0;

pub fn clamp_log_height(height: f32) -> f32 {
    height.clamp(LOG_HEIGHT_MIN, LOG_HEIGHT_MAX)
}

pub fn bind_global_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", DismissTopOverlay, None),
        KeyBinding::new("cmd-k", FocusSearch, None),
        KeyBinding::new("ctrl-k", FocusSearch, None),
        KeyBinding::new("cmd-q", QuitApp, None),
        KeyBinding::new("ctrl-q", QuitApp, None),
    ]);
    cx.on_action(|_: &QuitApp, cx| cx.quit());
}

pub struct LauncherApp {
    catalog: Catalog,
    paths: LauncherPaths,
    installed: InstalledState,
    settings: LauncherSettings,
    prerequisites: Vec<PrerequisiteStatus>,
    runtimes: BTreeMap<String, ToolRuntime>,
    active_filter: ToolFilter,
    active_screen: ActiveScreen,
    settings_section: SettingsSection,
    log_open: bool,
    log_height: f32,
    resizing_log: Option<(f32, f32)>,
    selected_log_tool: Option<String>,
    logs: Vec<LogEntry>,
    checking: bool,
    last_check_label: String,
    cancel_flags: BTreeMap<String, Arc<AtomicBool>>,
    search_input: Entity<InputState>,
    hex_input: Entity<InputState>,
    sources_input: Entity<InputState>,
    hex_error: Option<String>,
    _search_subscription: Subscription,
    _timer_task: Option<Task<()>>,
}

impl LauncherApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let catalog = Catalog::bundled().expect("bundled catalog.toml should parse");
        let default_paths = LauncherPaths::detect(None).expect("system directories should exist");
        let settings =
            LauncherSettings::load_or_default(default_paths.settings_file()).unwrap_or_default();
        let paths = LauncherPaths::detect(settings.sources_dir_override().map(PathBuf::from))
            .unwrap_or(default_paths);
        let installed = InstalledState::load_or_default(paths.installed_file()).unwrap_or_default();
        let prerequisites = check_prerequisites(CORE_PREREQUISITES);
        let mut runtimes = initial_runtimes(catalog.tools(), &installed);
        apply_prereq_warnings(catalog.tools(), &prerequisites, &mut runtimes);

        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder("Araç ara…"));
        let search_subscription = cx.subscribe(&search_input, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let initial_hex = AccentPreset::from_key(settings.accent())
            .map(|preset| format_hex_color(preset.fill_hex()))
            .unwrap_or_else(|| settings.accent().to_owned());
        let hex_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(initial_hex)
                .placeholder("#2D81FF")
        });
        let sources_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(paths.sources_dir().display().to_string())
                .placeholder("~/Library/Application Support/dev-launcher/sources")
        });

        let system_dark = is_system_dark(window);
        let palette = ThemePalette::resolve(settings.theme(), settings.accent(), system_dark);
        apply_to_gpui_theme(&palette, cx);

        let mut app = Self {
            catalog,
            paths,
            installed,
            settings,
            prerequisites,
            runtimes,
            active_filter: ToolFilter::All,
            active_screen: ActiveScreen::Tools,
            settings_section: SettingsSection::Appearance,
            log_open: false,
            log_height: LOG_HEIGHT_DEFAULT,
            resizing_log: None,
            selected_log_tool: None,
            logs: Vec::new(),
            checking: false,
            last_check_label: "–".to_owned(),
            cancel_flags: BTreeMap::new(),
            search_input,
            hex_input,
            sources_input,
            hex_error: None,
            _search_subscription: search_subscription,
            _timer_task: None,
        };

        app.check_all_tools(cx);
        app.restart_periodic_check(cx);
        app
    }

    pub fn paths(&self) -> &LauncherPaths {
        &self.paths
    }

    pub fn settings(&self) -> &LauncherSettings {
        &self.settings
    }

    pub fn prerequisites(&self) -> &[PrerequisiteStatus] {
        &self.prerequisites
    }

    pub fn settings_section(&self) -> SettingsSection {
        self.settings_section
    }

    pub fn search_input(&self) -> &Entity<InputState> {
        &self.search_input
    }

    pub fn hex_input(&self) -> &Entity<InputState> {
        &self.hex_input
    }

    pub fn sources_input(&self) -> &Entity<InputState> {
        &self.sources_input
    }

    pub fn hex_error(&self) -> Option<&str> {
        self.hex_error.as_deref()
    }

    pub fn runtime_for(&self, tool_id: &str) -> &ToolRuntime {
        static FALLBACK: std::sync::OnceLock<ToolRuntime> = std::sync::OnceLock::new();
        self.runtimes
            .get(tool_id)
            .unwrap_or_else(|| FALLBACK.get_or_init(ToolRuntime::default))
    }

    pub fn set_filter(&mut self, filter: ToolFilter, cx: &mut Context<Self>) {
        self.active_filter = filter;
        cx.notify();
    }

    pub fn set_view_mode(&mut self, mode: ViewMode, cx: &mut Context<Self>) {
        self.settings.set_view_mode(mode);
        self.persist_settings();
        cx.notify();
    }

    pub fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_settings_section(self.settings_section, window, cx);
    }

    pub fn open_settings_section(
        &mut self,
        section: SettingsSection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current_sources = self.paths.sources_dir().display().to_string();
        self.sources_input
            .update(cx, |input, cx| input.set_value(current_sources, window, cx));
        self.settings_section = section;
        self.active_screen = ActiveScreen::Settings;
        self.hex_error = None;
        cx.notify();
    }

    pub fn close_settings(&mut self, cx: &mut Context<Self>) {
        self.active_screen = ActiveScreen::Tools;
        cx.notify();
    }

    pub fn set_settings_section(&mut self, section: SettingsSection, cx: &mut Context<Self>) {
        self.settings_section = section;
        cx.notify();
    }

    pub fn toggle_log_drawer(&mut self, cx: &mut Context<Self>) {
        self.log_open = !self.log_open;
        if !self.log_open {
            self.resizing_log = None;
        }
        cx.notify();
    }

    pub fn is_log_expanded(&self) -> bool {
        self.log_height >= LOG_HEIGHT_EXPANDED - 20.0
    }

    pub fn toggle_log_expanded(&mut self, cx: &mut Context<Self>) {
        self.log_height = if self.is_log_expanded() {
            LOG_HEIGHT_DEFAULT
        } else {
            LOG_HEIGHT_EXPANDED
        };
        cx.notify();
    }

    pub fn start_log_resize(&mut self, event: &MouseDownEvent) {
        let start_y: f32 = event.position.y.into();
        self.resizing_log = Some((start_y, self.log_height));
    }

    pub fn update_log_resize(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some((start_y, start_height)) = self.resizing_log else {
            return;
        };
        let current_y: f32 = event.position.y.into();
        let next = clamp_log_height(start_height + (start_y - current_y));
        if (next - self.log_height).abs() >= 1.0 {
            self.log_height = next;
            cx.notify();
        }
    }

    pub fn end_log_resize(&mut self, _: &MouseUpEvent) {
        self.resizing_log = None;
    }

    pub fn open_log_for_tool(&mut self, tool_id: &str, cx: &mut Context<Self>) {
        self.selected_log_tool = Some(tool_id.to_owned());
        self.log_open = true;
        cx.notify();
    }

    pub fn clear_logs(&mut self, cx: &mut Context<Self>) {
        self.logs.clear();
        cx.notify();
    }

    pub fn copy_logs(&mut self, cx: &mut Context<Self>) {
        let text = self
            .logs
            .iter()
            .map(|entry| {
                format!(
                    "{} {} {}: {}",
                    entry.timestamp,
                    entry.level.tag(),
                    entry.tool_id,
                    entry.message
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }

    pub fn toggle_auto_update(&mut self, tool_id: &str, cx: &mut Context<Self>) {
        let next = !self.settings.is_auto_update(tool_id);
        self.settings.set_auto_update(tool_id, next);
        self.persist_settings();
        cx.notify();
    }

    pub fn toggle_clean_target(&mut self, cx: &mut Context<Self>) {
        let next = !self.settings.clean_target_after_build();
        self.settings.set_clean_target_after_build(next);
        self.persist_settings();
        cx.notify();
    }

    pub fn set_check_interval(&mut self, minutes: u32, cx: &mut Context<Self>) {
        self.settings.set_check_interval_minutes(minutes);
        self.persist_settings();
        self.restart_periodic_check(cx);
        cx.notify();
    }

    pub fn set_theme_preference(&mut self, pref: ThemePreference, cx: &mut Context<Self>) {
        self.settings.set_theme(pref);
        self.persist_settings();
        let palette = ThemePalette::resolve(pref, self.settings.accent(), true);
        apply_to_gpui_theme(&palette, cx);
        cx.notify();
    }

    pub fn set_accent(
        &mut self,
        accent: &str,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        self.settings.set_accent(accent);
        self.hex_error = None;
        if let (Some(preset), Some(win)) = (AccentPreset::from_key(accent), window) {
            let hex = format_hex_color(preset.fill_hex());
            self.hex_input
                .update(cx, |input, cx| input.set_value(hex, win, cx));
        }
        self.persist_settings();
        let palette = ThemePalette::resolve(self.settings.theme(), self.settings.accent(), true);
        apply_to_gpui_theme(&palette, cx);
        cx.notify();
    }

    pub fn apply_custom_hex(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.hex_input.read(cx).value().to_string();
        match parse_hex_color(&raw) {
            Some(color) => {
                let normalized = format_hex_color(color);
                self.hex_input.update(cx, |input, cx| {
                    input.set_value(normalized.clone(), window, cx)
                });
                self.set_accent(&normalized, None, cx);
            }
            None => {
                self.hex_error =
                    Some("Geçerli bir 6 haneli hex rengi girin (ör. #2D81FF).".to_owned());
                cx.notify();
            }
        }
    }

    pub fn save_sources_override(&mut self, cx: &mut Context<Self>) {
        let raw = self.sources_input.read(cx).value().to_string();
        let trimmed = raw.trim();
        let override_path = if trimmed.is_empty() {
            None
        } else {
            Some(PathBuf::from(trimmed))
        };
        if let Ok(paths) = LauncherPaths::detect(override_path.clone()) {
            self.paths = paths;
            self.settings.set_sources_dir_override(override_path);
            self.persist_settings();
        }
        cx.notify();
    }

    pub fn reset_sources_override(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Ok(paths) = LauncherPaths::detect(None) {
            let display = paths.sources_dir().display().to_string();
            self.paths = paths;
            self.settings.set_sources_dir_override(None);
            self.sources_input
                .update(cx, |input, cx| input.set_value(display, window, cx));
            self.persist_settings();
        }
        cx.notify();
    }

    pub fn rescan_prerequisites(&mut self, cx: &mut Context<Self>) {
        self.prerequisites = check_prerequisites(CORE_PREREQUISITES);
        apply_prereq_warnings(
            self.catalog.tools(),
            &self.prerequisites,
            &mut self.runtimes,
        );
        self.push_log("sistem", LogLevel::Info, "Önkoşullar yeniden tarandı.");
        cx.notify();
    }

    pub fn check_all_tools(&mut self, cx: &mut Context<Self>) {
        if self.checking {
            return;
        }
        self.checking = true;
        cx.notify();

        let catalog = self.catalog.clone();
        let installed = self.installed.clone();
        let work = cx.background_spawn(async move {
            evaluate_catalog(&catalog, &installed, &GitLsRemoteLookup)
        });

        let weak = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let results = work.await;
            let _ = weak.update(cx, |this, cx| {
                this.checking = false;
                this.last_check_label = current_clock_label();
                let mut auto_targets = Vec::new();
                for (id, status) in results {
                    let is_update = matches!(status, ToolStatus::UpdateAvailable { .. });
                    if let Some(rt) = this.runtimes.get_mut(&id)
                        && !rt.building
                    {
                        rt.status = status;
                    }
                    if is_update && this.settings.is_auto_update(&id) {
                        auto_targets.push(id);
                    }
                }
                apply_prereq_warnings(
                    this.catalog.tools(),
                    &this.prerequisites,
                    &mut this.runtimes,
                );
                this.push_log(
                    "sistem",
                    LogLevel::Info,
                    "Uzak commit SHA kontrolü tamamlandı.",
                );
                for target in auto_targets {
                    this.start_install_tool(&target, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn update_all_outdated(&mut self, cx: &mut Context<Self>) {
        let targets: Vec<String> = self
            .catalog
            .tools()
            .iter()
            .filter(|spec| {
                self.runtime_for(spec.id()).has_update() && !self.runtime_for(spec.id()).building
            })
            .map(|spec| spec.id().to_owned())
            .collect();
        for tool_id in targets {
            self.start_install_tool(&tool_id, cx);
        }
    }

    pub fn handle_primary_tool_action(&mut self, tool_id: &str, cx: &mut Context<Self>) {
        let Some(spec) = self.catalog.find(tool_id) else {
            return;
        };
        match self.runtime_for(tool_id).badge() {
            ToolBadgeKind::Building => self.open_log_for_tool(tool_id, cx),
            ToolBadgeKind::MissingPrereq => self.rescan_prerequisites(cx),
            _ => {
                let id = spec.id().to_owned();
                self.start_install_tool(&id, cx);
            }
        }
    }

    pub fn cancel_tool(&mut self, tool_id: &str, cx: &mut Context<Self>) {
        if let Some(flag) = self.cancel_flags.get(tool_id) {
            flag.store(true, Ordering::Relaxed);
            self.push_log(tool_id, LogLevel::Warn, "İptal istendi…");
            cx.notify();
        }
    }

    fn start_install_tool(&mut self, tool_id: &str, cx: &mut Context<Self>) {
        let Some(spec) = self.catalog.find(tool_id).cloned() else {
            return;
        };
        if self.runtime_for(tool_id).building {
            return;
        }

        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel_flags.insert(tool_id.to_owned(), cancel.clone());
        if let Some(rt) = self.runtimes.get_mut(tool_id) {
            rt.building = true;
            rt.last_error = None;
            rt.stage_line = Some("Hazırlanıyor…".to_owned());
        }
        self.selected_log_tool = Some(tool_id.to_owned());
        self.push_log(tool_id, LogLevel::Info, "Kurulum/güncelleme başlatıldı.");
        cx.notify();

        let paths = self.paths.clone();
        let mut installed_copy = self.installed.clone();
        let clean_override = Some(self.settings.clean_target_after_build());
        let (log_tx, log_rx) = mpsc::channel::<String>();
        let tid = tool_id.to_owned();

        let work = cx.background_spawn(async move {
            let installer =
                Installer::new(&paths, &SystemCommandRunner, &SystemPrerequisiteChecker);
            let res = installer.install_tool_cancellable(
                &spec,
                &mut installed_copy,
                &cancel,
                clean_override,
                &mut |line| {
                    let _ = log_tx.send(line.to_owned());
                },
            );
            (res, installed_copy)
        });

        let weak_logs = cx.entity().downgrade();
        let tid_logs = tid.clone();
        cx.spawn(async move |_, cx| {
            loop {
                cx.background_executor().timer(LOG_POLL_INTERVAL).await;
                let mut batch = Vec::new();
                while let Ok(line) = log_rx.try_recv() {
                    batch.push(line);
                }
                if !batch.is_empty() {
                    let _ = weak_logs.update(cx, |this, cx| {
                        for line in batch {
                            let level = classify_log_line(&line);
                            if let Some(rt) = this.runtimes.get_mut(&tid_logs)
                                && rt.building
                            {
                                rt.stage_line = Some(line.clone());
                            }
                            this.push_log(&tid_logs, level, &line);
                        }
                        cx.notify();
                    });
                } else if weak_logs
                    .update(cx, |this, _| !this.runtime_for(&tid_logs).building)
                    .unwrap_or(true)
                {
                    break;
                }
            }
        })
        .detach();

        let weak = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let (result, updated_installed) = work.await;
            let _ = weak.update(cx, |this, cx| {
                this.cancel_flags.remove(&tid);
                if let Some(rt) = this.runtimes.get_mut(&tid) {
                    rt.building = false;
                    rt.stage_line = None;
                }

                match result {
                    Ok(done) => {
                        this.installed = updated_installed;
                        let _ = this.installed.save(this.paths.installed_file());
                        if let Some(rt) = this.runtimes.get_mut(&tid) {
                            rt.status = ToolStatus::UpToDate {
                                commit_sha: done.commit_sha().to_owned(),
                            };
                            rt.last_error = None;
                        }
                        this.push_log(
                            &tid,
                            LogLevel::Success,
                            &format!("Tamamlandı ({})", &done.commit_sha()[..7]),
                        );
                    }
                    Err(InstallError::Cancelled { .. }) => {
                        this.push_log(
                            &tid,
                            LogLevel::Warn,
                            "İşlem kullanıcı tarafından iptal edildi.",
                        );
                    }
                    Err(err) => {
                        let msg = err.to_string();
                        if let Some(rt) = this.runtimes.get_mut(&tid) {
                            rt.last_error = Some(msg.clone());
                        }
                        this.push_log(&tid, LogLevel::Error, &msg);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn restart_periodic_check(&mut self, cx: &mut Context<Self>) {
        let minutes = self.settings.check_interval_minutes();
        if minutes == 0 {
            self._timer_task = None;
            return;
        }
        let interval = Duration::from_secs(u64::from(minutes) * 60);
        let weak = cx.entity().downgrade();
        self._timer_task = Some(cx.spawn(async move |_, cx| {
            loop {
                cx.background_executor().timer(interval).await;
                let keep_going = weak
                    .update(cx, |this, cx| {
                        this.check_all_tools(cx);
                    })
                    .is_ok();
                if !keep_going {
                    break;
                }
            }
        }));
    }

    fn persist_settings(&self) {
        let _ = self.settings.save(self.paths.settings_file());
    }

    fn push_log(&mut self, tool_id: &str, level: LogLevel, message: &str) {
        self.logs.push(LogEntry {
            timestamp: current_clock_label(),
            tool_id: tool_id.to_owned(),
            level,
            message: message.to_owned(),
        });
        if self.logs.len() > MAX_LOG_ENTRIES {
            let overflow = self.logs.len() - MAX_LOG_ENTRIES;
            self.logs.drain(0..overflow);
        }
    }

    fn handle_escape(&mut self, _: &DismissTopOverlay, _: &mut Window, cx: &mut Context<Self>) {
        if self.log_open {
            self.log_open = false;
            cx.notify();
        } else if self.active_screen == ActiveScreen::Settings {
            self.close_settings(cx);
        }
    }

    fn handle_focus_search(
        &mut self,
        _: &FocusSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.search_input
            .update(cx, |input, cx| input.focus(window, cx));
    }
}

impl Render for LauncherApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let system_dark = is_system_dark(window);
        let palette =
            ThemePalette::resolve(self.settings.theme(), self.settings.accent(), system_dark);
        let counts = compute_counts(self.catalog.tools(), &self.runtimes);

        let header = render_global_header(self, self.active_screen, self.log_open, &palette, cx);

        let mut body = div().flex_1().min_h_0().w_full().flex().flex_col();
        match self.active_screen {
            ActiveScreen::Settings => {
                body = body.child(render_settings_view(self, &palette, cx));
            }
            ActiveScreen::Tools => {
                let query = self.search_input.read(cx).value().to_string();
                let visible_tools: Vec<ToolSpec> = self
                    .catalog
                    .tools()
                    .iter()
                    .filter(|spec| {
                        self.runtime_for(spec.id())
                            .matches_filter(self.active_filter)
                            && matches_search(spec, &query)
                    })
                    .cloned()
                    .collect();

                let viewport_width: f32 = window.viewport_size().width.into();
                let columns = if viewport_width >= 860.0 { 2 } else { 1 };

                let main_list = match self.settings.view_mode() {
                    ViewMode::Grid => div().w_full().child(render_tools_grid(
                        &visible_tools,
                        self,
                        &palette,
                        columns,
                        cx,
                    )),
                    ViewMode::Table => {
                        div()
                            .w_full()
                            .child(render_tools_table(&visible_tools, self, &palette, cx))
                    }
                };

                body = body
                    .child(render_tools_subbar(
                        counts,
                        self.active_filter,
                        self.settings.view_mode(),
                        self.checking,
                        &palette,
                        cx,
                    ))
                    .child(
                        div()
                            .id("tools-scroll-body")
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .overflow_y_scroll()
                            .child(main_list),
                    );
            }
        }

        if self.log_open {
            let selected_building = self
                .selected_log_tool
                .as_deref()
                .is_some_and(|id| self.runtime_for(id).building);
            body = body.child(render_log_drawer(
                &self.logs,
                self.selected_log_tool.as_deref(),
                selected_building,
                self.log_height,
                self.is_log_expanded(),
                &palette,
                cx,
            ));
        }

        div()
            .id("launcher-root")
            .w_full()
            .h_full()
            .bg(palette.surface_canvas)
            .text_color(palette.text_primary)
            .flex()
            .flex_col()
            .on_action(cx.listener(Self::handle_escape))
            .on_action(cx.listener(Self::handle_focus_search))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                this.update_log_resize(event, cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, _, _| {
                    this.end_log_resize(event);
                }),
            )
            .child(header)
            .child(body)
            .child(render_status_bar(
                &self.last_check_label,
                counts,
                self.log_open,
                &palette,
                cx,
            ))
    }
}

fn is_system_dark(window: &Window) -> bool {
    matches!(
        window.appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

fn apply_prereq_warnings(
    tools: &[ToolSpec],
    prereqs: &[PrerequisiteStatus],
    runtimes: &mut BTreeMap<String, ToolRuntime>,
) {
    for spec in tools {
        let missing = match spec.kind() {
            ToolKind::CargoBin => find_missing(prereqs, &["git", "cargo"]),
            ToolKind::KnowledgeRepo => find_missing(prereqs, &["git"]),
            ToolKind::ScriptTool => {
                let mut required = vec!["git"];
                required.extend(spec.requires().iter().map(String::as_str));
                find_missing(prereqs, &required)
            }
        };
        if let Some(rt) = runtimes.get_mut(spec.id()) {
            rt.missing_prereq = missing;
        }
    }
}

fn find_missing(prereqs: &[PrerequisiteStatus], required: &[&str]) -> Option<String> {
    for name in required {
        let available = prereqs
            .iter()
            .find(|status| status.name() == *name)
            .is_some_and(PrerequisiteStatus::is_available);
        if !available {
            return Some((*name).to_owned());
        }
    }
    None
}

fn current_clock_label() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let hours = (secs / 3600) % 24;
    let minutes = (secs / 60) % 60;
    format!("{hours:02}:{minutes:02}")
}

#[cfg(test)]
mod tests {
    use super::{LOG_HEIGHT_MAX, LOG_HEIGHT_MIN, clamp_log_height};

    #[test]
    fn clamps_log_drawer_height_within_bounds() {
        assert_eq!(clamp_log_height(40.0), LOG_HEIGHT_MIN);
        assert_eq!(clamp_log_height(280.0), 280.0);
        assert_eq!(clamp_log_height(900.0), LOG_HEIGHT_MAX);
    }
}
