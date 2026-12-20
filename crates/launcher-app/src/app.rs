use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui_kit::{
    App, AppContext, ClipboardItem, Context, Entity, ImageSource, InteractiveElement, IntoElement,
    KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement,
    PathPromptOptions, Render, StatefulInteractiveElement, Styled, Subscription, Task, Window,
    WindowAppearance, actions,
    component::input::{InputEvent, InputState},
    div,
};
use launcher_catalog::{
    Catalog, ExternalSource, ExternalVersionState, GitLocalCommitLookup, GitLsRemoteLookup,
    LauncherSettings, SelfUpdateChannelPreference, ThemePreference, ToolIcon, ToolKind, ToolOrigin,
    ToolSpec, ToolStatus, ViewMode, evaluate_tool_status_with_external_and_local, slugify_tool_id,
    validate_icon_source,
};
use launcher_installer::{
    InstallError, Installer, LauncherWorkspace, SystemCommandRunner, SystemPrerequisiteChecker,
};
use launcher_platform::{
    CliInstallTarget, LauncherPaths, PrerequisiteStatus, missing_prerequisites,
    resolve_cli_install_target,
};
use launcher_self_update::{
    ApplyRequest, BuildInfo, CLI_BINARY_BASENAME, PathInstallRequest, SelfUpdateConfig,
    SelfUpdateError, SelfUpdateOutcome, SelfUpdateStatus, SelfUpdater, SelfUpdaterDeps,
    SystemBinaryInstaller, SystemBinaryReplacer, SystemProcessRestarter, UpToDateChannel,
    UpdateChannel, UpdateCheckStrategy, UpdateComponent, UreqHttpClient, probe_cli_build_info,
};

use crate::editor::ToolEditorState;
use crate::guide::{
    GUIDE_ENTRIES, GuideCategory, count_guide_category, default_expanded_ids,
    filtered_guide_entries,
};
use crate::state::{
    ActiveScreen, BUILD_SHA, BUILD_VERSION, CLI_SELF_UPDATE_TOOL_ID, CliSelfUpdateUiState,
    LogEntry, LogLevel, SELF_UPDATE_TOOL_ID, SelfUpdateUiState, SettingsSection, ToolBadgeKind,
    ToolFilter, ToolRuntime, classify_log_line, compute_counts, initial_runtimes,
    is_log_tool_active, matches_search, matching_settings_sections, short_sha,
};
use crate::theme::{
    AccentPreset, ThemePalette, apply_to_gpui_theme, format_hex_color, parse_hex_color,
};
use crate::views::{
    guide_view::render_guide_view,
    log_drawer::{render_log_drawer, render_status_bar, render_status_bar_with_summary},
    settings_view::render_settings_view,
    toolbar::{render_global_header, render_tools_subbar},
    tools_grid::{grid_column_count, render_tools_grid},
    tools_table::render_tools_table,
};

actions!(launcher_app, [DismissTopOverlay, FocusSearch, QuitApp]);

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
    workspace: LauncherWorkspace,
    prerequisites: Vec<PrerequisiteStatus>,
    runtimes: BTreeMap<String, ToolRuntime>,
    active_filter: ToolFilter,
    active_screen: ActiveScreen,
    settings_section: SettingsSection,
    guide_category: GuideCategory,
    guide_expanded: BTreeSet<&'static str>,
    log_open: bool,
    log_height: f32,
    resizing_log: Option<(f32, f32)>,
    selected_log_tool: Option<String>,
    logs: Vec<LogEntry>,
    checking: bool,
    last_check_label: String,
    self_update: SelfUpdateUiState,
    self_update_stage: Option<String>,
    cli_self_update: CliSelfUpdateUiState,
    cli_self_update_target: Option<CliInstallTarget>,
    cli_installed_build: Option<BuildInfo>,
    cli_self_update_stage: Option<String>,
    pending_desktop_after_cli: bool,
    cancel_flags: BTreeMap<String, Arc<AtomicBool>>,
    search_input: Entity<InputState>,
    settings_search_input: Entity<InputState>,
    guide_search_input: Entity<InputState>,
    hex_input: Entity<InputState>,
    sources_input: Entity<InputState>,
    discovery_dir_input: Entity<InputState>,
    discovery_error: Option<String>,
    hex_error: Option<String>,
    editor: ToolEditorState,
    editor_loaded: bool,
    _search_subscription: Subscription,
    _settings_search_subscription: Subscription,
    _guide_search_subscription: Subscription,
    _name_subscription: Subscription,
    _id_subscription: Subscription,
    _timer_task: Option<Task<()>>,
}

impl LauncherApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let workspace = LauncherWorkspace::open_tolerant(None, None)
            .expect("system directories and bundled catalog should load");
        let prerequisites = workspace.check_prerequisites();
        let external = workspace.detect_all_external_tools();
        let mut runtimes = initial_runtimes(
            workspace.catalog().tools(),
            workspace.installed(),
            &external,
        );
        apply_prereq_warnings(workspace.catalog().tools(), &prerequisites, &mut runtimes);

        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder("Araç ara…"));
        let search_subscription = cx.subscribe(&search_input, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let settings_search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Ayarlarda ara…"));
        let settings_search_subscription =
            cx.subscribe(&settings_search_input, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            });
        let guide_search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Soru veya kavram ara…"));
        let guide_search_subscription =
            cx.subscribe(&guide_search_input, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            });
        let initial_hex = AccentPreset::from_key(workspace.settings().accent())
            .map(|preset| format_hex_color(preset.fill_hex()))
            .unwrap_or_else(|| workspace.settings().accent().to_owned());
        let hex_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(initial_hex)
                .placeholder("#2D81FF")
        });
        let sources_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(workspace.paths().sources_dir().display().to_string())
                .placeholder("~/Library/Application Support/dev-launcher/sources")
        });
        let discovery_dir_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("/Users/.../dev-workflow"));

        let editor = ToolEditorState::new(window, cx);
        let name_subscription = cx.subscribe_in(
            &editor.name_input,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if !matches!(event, InputEvent::Change)
                    || this.editor.syncing_inputs
                    || !this.editor.mode.is_creating()
                    || this.editor.id_manually_edited
                {
                    return;
                }
                let slug = slugify_tool_id(&this.editor.name_input.read(cx).value());
                this.editor.syncing_inputs = true;
                this.editor
                    .id_input
                    .update(cx, |input, cx| input.set_value(slug, window, cx));
                this.editor.syncing_inputs = false;
                cx.notify();
            },
        );
        let id_subscription = cx.subscribe(&editor.id_input, |this, _, event: &InputEvent, _| {
            if matches!(event, InputEvent::Change)
                && !this.editor.syncing_inputs
                && this.editor.mode.is_creating()
            {
                this.editor.id_manually_edited = true;
            }
        });

        let system_dark = is_system_dark(window);
        let palette = ThemePalette::resolve(
            workspace.settings().theme(),
            workspace.settings().accent(),
            system_dark,
        );
        apply_to_gpui_theme(&palette, cx);

        let load_warnings = workspace.load_warnings().to_vec();
        let mut app = Self {
            workspace,
            prerequisites,
            runtimes,
            active_filter: ToolFilter::All,
            active_screen: ActiveScreen::Tools,
            settings_section: SettingsSection::Appearance,
            guide_category: GuideCategory::All,
            guide_expanded: default_expanded_ids().into_iter().collect(),
            log_open: false,
            log_height: LOG_HEIGHT_DEFAULT,
            resizing_log: None,
            selected_log_tool: None,
            logs: Vec::new(),
            checking: false,
            last_check_label: "–".to_owned(),
            self_update: SelfUpdateUiState::Idle,
            self_update_stage: None,
            cli_self_update: CliSelfUpdateUiState::Idle,
            cli_self_update_target: None,
            cli_installed_build: None,
            cli_self_update_stage: None,
            pending_desktop_after_cli: false,
            cancel_flags: BTreeMap::new(),
            search_input,
            settings_search_input,
            guide_search_input,
            hex_input,
            sources_input,
            discovery_dir_input,
            discovery_error: None,
            hex_error: None,
            editor,
            editor_loaded: false,
            _search_subscription: search_subscription,
            _settings_search_subscription: settings_search_subscription,
            _guide_search_subscription: guide_search_subscription,
            _name_subscription: name_subscription,
            _id_subscription: id_subscription,
            _timer_task: None,
        };

        for warning in load_warnings {
            app.push_log("sistem", LogLevel::Warn, &warning);
        }

        app.check_all_tools(cx);
        app.check_self_update(cx);
        app.check_cli_self_update(cx);
        app.restart_periodic_check(cx);
        app
    }

    pub fn catalog(&self) -> &Catalog {
        self.workspace.catalog()
    }

    pub fn editor(&self) -> &ToolEditorState {
        &self.editor
    }

    pub fn user_catalog_load_error(&self) -> Option<&str> {
        self.workspace.user_catalog_error()
    }

    pub fn icon_path_for(&self, spec: &ToolSpec) -> Option<PathBuf> {
        self.workspace.icon_path_for(spec)
    }

    pub fn paths(&self) -> &LauncherPaths {
        self.workspace.paths()
    }

    pub fn settings(&self) -> &LauncherSettings {
        self.workspace.settings()
    }

    pub fn prerequisites(&self) -> &[PrerequisiteStatus] {
        &self.prerequisites
    }

    pub fn settings_section(&self) -> SettingsSection {
        self.settings_section
    }

    pub fn self_update_state(&self) -> &SelfUpdateUiState {
        &self.self_update
    }

    pub fn self_update_stage(&self) -> Option<&str> {
        self.self_update_stage.as_deref()
    }

    pub fn cli_self_update_state(&self) -> &CliSelfUpdateUiState {
        &self.cli_self_update
    }

    pub fn cli_self_update_target(&self) -> Option<&CliInstallTarget> {
        self.cli_self_update_target.as_ref()
    }

    pub fn cli_installed_build(&self) -> Option<&BuildInfo> {
        self.cli_installed_build.as_ref()
    }

    pub fn cli_self_update_stage(&self) -> Option<&str> {
        self.cli_self_update_stage.as_deref()
    }

    pub fn is_any_self_update_applying(&self) -> bool {
        self.self_update.is_updating() || self.cli_self_update.is_applying()
    }

    pub fn can_update_both(&self) -> bool {
        !self.is_any_self_update_applying()
            && self.self_update.available_channel().is_some()
            && self.cli_self_update.has_update_available()
    }

    pub fn set_self_update_channel(
        &mut self,
        channel: SelfUpdateChannelPreference,
        cx: &mut Context<Self>,
    ) {
        if self.is_any_self_update_applying()
            || self.workspace.settings().self_update_channel() == channel
        {
            return;
        }
        self.workspace
            .settings_mut()
            .set_self_update_channel(channel);
        self.persist_settings();
        if !self.self_update.is_busy() {
            self.check_self_update(cx);
        }
        if !self.cli_self_update.is_busy() {
            self.check_cli_self_update(cx);
        }
        cx.notify();
    }

    pub fn check_self_update(&mut self, cx: &mut Context<Self>) {
        if self.self_update.is_busy() {
            return;
        }
        self.self_update = SelfUpdateUiState::Checking;
        cx.notify();

        let paths = self.workspace.paths().clone();
        let clean_target = self.workspace.settings().clean_target_after_build();
        let channel = self.workspace.settings().self_update_channel();
        let work = cx
            .background_spawn(async move { run_self_update_check(&paths, clean_target, channel) });
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let status = work.await;
            weak.update(cx, |this, cx| {
                this.apply_self_update_check_result(status);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn apply_self_update_check_result(&mut self, status: SelfUpdateStatus) {
        self.self_update = match status {
            SelfUpdateStatus::NotInstalled { channel }
            | SelfUpdateStatus::UpdateAvailable { channel, .. } => {
                SelfUpdateUiState::Available(channel)
            }
            SelfUpdateStatus::UpToDate { channel, .. } => SelfUpdateUiState::UpToDate(channel),
            SelfUpdateStatus::CheckFailed { reason } => {
                self.push_log(SELF_UPDATE_TOOL_ID, LogLevel::Warn, &reason);
                SelfUpdateUiState::Error(reason)
            }
        };
    }

    pub fn cancel_self_update(&mut self, cx: &mut Context<Self>) {
        self.cancel_tool(SELF_UPDATE_TOOL_ID, cx);
    }

    pub fn start_self_update(&mut self, cx: &mut Context<Self>) {
        if self.is_any_self_update_applying() {
            return;
        }
        let Some(channel) = self.self_update.available_channel().cloned() else {
            return;
        };
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel_flags
            .insert(SELF_UPDATE_TOOL_ID.to_owned(), Arc::clone(&cancel));
        self.self_update = SelfUpdateUiState::Updating(channel.clone());
        self.self_update_stage = Some("Güncelleme başlatılıyor…".to_owned());
        self.selected_log_tool = Some(SELF_UPDATE_TOOL_ID.to_owned());
        self.log_open = true;
        cx.notify();

        let (log_tx, log_rx) = mpsc::channel::<String>();
        let paths = self.workspace.paths().clone();
        let clean_target = self.workspace.settings().clean_target_after_build();
        let ch_worker = channel.clone();
        let work = cx.background_spawn(async move {
            let req = SelfUpdateApplyJob {
                paths: &paths,
                clean_target,
                channel: &ch_worker,
                cancel: &cancel,
                log_tx: &log_tx,
            };
            run_self_update_apply(&req)
        });
        self.spawn_self_update_log_poller(log_rx, cx);
        self.spawn_self_update_completion((work, channel), cx);
    }

    fn spawn_self_update_log_poller(&self, log_rx: mpsc::Receiver<String>, cx: &mut Context<Self>) {
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            loop {
                cx.background_executor().timer(LOG_POLL_INTERVAL).await;
                let (batch, disconnected) = drain_log_receiver(&log_rx);
                if !batch.is_empty() {
                    weak.update(cx, |this, cx| {
                        this.ingest_self_update_logs(batch);
                        cx.notify();
                    })
                    .ok();
                }
                if disconnected {
                    break;
                }
            }
        })
        .detach();
    }

    fn ingest_self_update_logs(&mut self, batch: Vec<String>) {
        for line in batch {
            let level = classify_log_line(&line);
            if self.self_update.is_updating() {
                self.self_update_stage = Some(line.clone());
            }
            self.push_log(SELF_UPDATE_TOOL_ID, level, &line);
        }
    }

    fn spawn_self_update_completion(
        &self,
        job: (
            Task<Result<SelfUpdateOutcome, SelfUpdateError>>,
            UpdateChannel,
        ),
        cx: &mut Context<Self>,
    ) {
        let (work, channel) = job;
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let result = work.await;
            let should_quit = weak
                .update(cx, |this, cx| {
                    let quit = this.finish_self_update(result, channel);
                    cx.notify();
                    quit
                })
                .unwrap_or(false);
            if should_quit {
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
    }

    fn finish_self_update(
        &mut self,
        result: Result<SelfUpdateOutcome, SelfUpdateError>,
        channel: UpdateChannel,
    ) -> bool {
        self.cancel_flags.remove(SELF_UPDATE_TOOL_ID);
        self.self_update_stage = None;
        match result {
            Ok(_) => self.record_self_update_success(),
            Err(SelfUpdateError::Cancelled) => self.record_self_update_cancelled(channel),
            Err(err) => self.record_self_update_error(err),
        }
    }

    fn record_self_update_success(&mut self) -> bool {
        self.push_log(
            SELF_UPDATE_TOOL_ID,
            LogLevel::Success,
            "Güncelleme tamamlandı; uygulama yeniden başlatılıyor.",
        );
        true
    }

    fn record_self_update_cancelled(&mut self, channel: UpdateChannel) -> bool {
        self.self_update = SelfUpdateUiState::Available(channel);
        self.push_log(
            SELF_UPDATE_TOOL_ID,
            LogLevel::Warn,
            "Öz-güncelleme kullanıcı tarafından iptal edildi.",
        );
        false
    }

    fn record_self_update_error(&mut self, err: SelfUpdateError) -> bool {
        let msg = err.to_string();
        self.self_update = SelfUpdateUiState::Error(msg.clone());
        self.push_log(SELF_UPDATE_TOOL_ID, LogLevel::Error, &msg);
        false
    }

    pub fn check_cli_self_update(&mut self, cx: &mut Context<Self>) {
        if self.cli_self_update.is_busy() {
            return;
        }
        self.cli_self_update = CliSelfUpdateUiState::Checking;
        cx.notify();

        let paths = self.workspace.paths().clone();
        let clean_target = self.workspace.settings().clean_target_after_build();
        let channel = self.workspace.settings().self_update_channel();
        let work =
            cx.background_spawn(
                async move { run_cli_self_update_check(&paths, clean_target, channel) },
            );
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let snapshot = work.await;
            weak.update(cx, |this, cx| {
                this.apply_cli_self_update_check_result(snapshot);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn apply_cli_self_update_check_result(&mut self, snapshot: CliCheckSnapshot) {
        self.cli_self_update_target = Some(snapshot.target);
        self.cli_installed_build = snapshot.installed_build;
        self.cli_self_update = match snapshot.status {
            SelfUpdateStatus::NotInstalled { channel } => {
                CliSelfUpdateUiState::NotInstalled(channel)
            }
            SelfUpdateStatus::UpToDate { channel, .. } => CliSelfUpdateUiState::UpToDate(channel),
            SelfUpdateStatus::UpdateAvailable { channel, .. } => {
                CliSelfUpdateUiState::Available(channel)
            }
            SelfUpdateStatus::CheckFailed { reason } => {
                self.push_log(CLI_SELF_UPDATE_TOOL_ID, LogLevel::Warn, &reason);
                CliSelfUpdateUiState::Error(reason)
            }
        };
    }

    pub fn cancel_cli_self_update(&mut self, cx: &mut Context<Self>) {
        self.pending_desktop_after_cli = false;
        self.cancel_tool(CLI_SELF_UPDATE_TOOL_ID, cx);
    }

    pub fn start_update_both(&mut self, cx: &mut Context<Self>) {
        if !self.can_update_both() {
            return;
        }
        self.pending_desktop_after_cli = true;
        self.start_cli_self_update(cx);
    }

    pub fn start_cli_self_update(&mut self, cx: &mut Context<Self>) {
        if self.is_any_self_update_applying() {
            return;
        }
        let Some(channel) = self.cli_self_update.action_channel().cloned() else {
            return;
        };
        let was_missing = matches!(self.cli_self_update, CliSelfUpdateUiState::NotInstalled(_));
        let dest = self
            .cli_self_update_target
            .as_ref()
            .map(|target| target.target_path.clone())
            .unwrap_or_else(|| {
                resolve_cli_install_target(self.workspace.paths(), CLI_BINARY_BASENAME).target_path
            });

        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel_flags
            .insert(CLI_SELF_UPDATE_TOOL_ID.to_owned(), Arc::clone(&cancel));
        self.cli_self_update = if was_missing {
            CliSelfUpdateUiState::Installing(channel.clone())
        } else {
            CliSelfUpdateUiState::Updating(channel.clone())
        };
        self.cli_self_update_stage = Some(if was_missing {
            "CLI kurulumu başlatılıyor…".to_owned()
        } else {
            "CLI güncellemesi başlatılıyor…".to_owned()
        });
        self.selected_log_tool = Some(CLI_SELF_UPDATE_TOOL_ID.to_owned());
        self.log_open = true;
        cx.notify();

        let (log_tx, log_rx) = mpsc::channel::<String>();
        let paths = self.workspace.paths().clone();
        let clean_target = self.workspace.settings().clean_target_after_build();
        let build_snapshot = self.cli_installed_build.clone();
        let ch_worker = channel.clone();
        let work = cx.background_spawn(async move {
            let req = CliSelfUpdateApplyJob {
                paths: &paths,
                clean_target,
                current_build: build_snapshot,
                channel: &ch_worker,
                dest: &dest,
                cancel: &cancel,
                log_tx: &log_tx,
            };
            run_cli_self_update_apply(&req)
        });
        self.spawn_cli_self_update_log_poller(log_rx, cx);
        self.spawn_cli_self_update_completion((work, channel, was_missing), cx);
    }

    fn spawn_cli_self_update_log_poller(
        &self,
        log_rx: mpsc::Receiver<String>,
        cx: &mut Context<Self>,
    ) {
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            loop {
                cx.background_executor().timer(LOG_POLL_INTERVAL).await;
                let (batch, disconnected) = drain_log_receiver(&log_rx);
                if !batch.is_empty() {
                    weak.update(cx, |this, cx| {
                        this.ingest_cli_self_update_logs(batch);
                        cx.notify();
                    })
                    .ok();
                }
                if disconnected {
                    break;
                }
            }
        })
        .detach();
    }

    fn ingest_cli_self_update_logs(&mut self, batch: Vec<String>) {
        for line in batch {
            let level = classify_log_line(&line);
            if self.cli_self_update.is_applying() {
                self.cli_self_update_stage = Some(line.clone());
            }
            self.push_log(CLI_SELF_UPDATE_TOOL_ID, level, &line);
        }
    }

    fn spawn_cli_self_update_completion(
        &self,
        job: (
            Task<Result<CliApplySnapshot, SelfUpdateError>>,
            UpdateChannel,
            bool,
        ),
        cx: &mut Context<Self>,
    ) {
        let (work, channel, was_missing) = job;
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let result = work.await;
            weak.update(cx, |this, cx| {
                this.finish_cli_self_update(
                    CliFinishJob {
                        result,
                        channel,
                        was_missing,
                    },
                    cx,
                );
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn finish_cli_self_update(&mut self, job: CliFinishJob, cx: &mut Context<Self>) {
        self.cancel_flags.remove(CLI_SELF_UPDATE_TOOL_ID);
        self.cli_self_update_stage = None;
        let chain_desktop = self.pending_desktop_after_cli;
        self.pending_desktop_after_cli = false;
        match job.result {
            Ok(snapshot) => {
                self.record_cli_apply_success(snapshot, (job.was_missing, chain_desktop), cx)
            }
            Err(SelfUpdateError::Cancelled) => {
                self.cli_self_update = if job.was_missing {
                    CliSelfUpdateUiState::NotInstalled(job.channel)
                } else {
                    CliSelfUpdateUiState::Available(job.channel)
                };
                self.push_log(
                    CLI_SELF_UPDATE_TOOL_ID,
                    LogLevel::Warn,
                    "dev-launcher-cli işlemi kullanıcı tarafından iptal edildi.",
                );
            }
            Err(err) => {
                let msg = err.to_string();
                self.cli_self_update = CliSelfUpdateUiState::Error(msg.clone());
                self.push_log(CLI_SELF_UPDATE_TOOL_ID, LogLevel::Error, &msg);
            }
        }
    }

    fn record_cli_apply_success(
        &mut self,
        snapshot: CliApplySnapshot,
        meta: (bool, bool),
        cx: &mut Context<Self>,
    ) {
        let (was_missing, chain_desktop) = meta;
        let applied_channel = match snapshot.outcome.applied_channel {
            UpdateChannel::Release(_) => UpToDateChannel::Release,
            UpdateChannel::SourceBuild { .. } => UpToDateChannel::SourceBuild,
        };
        self.cli_self_update_target = Some(snapshot.target);
        self.cli_installed_build = snapshot.installed_build;
        self.cli_self_update = CliSelfUpdateUiState::UpToDate(applied_channel);
        let msg = if was_missing {
            "dev-launcher-cli kuruldu."
        } else {
            "dev-launcher-cli güncellendi."
        };
        self.push_log(CLI_SELF_UPDATE_TOOL_ID, LogLevel::Success, msg);
        if chain_desktop {
            self.push_log(
                SELF_UPDATE_TOOL_ID,
                LogLevel::Info,
                "CLI güncellendi; masaüstü uygulaması güncellemesi başlatılıyor…",
            );
            self.start_self_update(cx);
        }
    }

    pub fn search_input(&self) -> &Entity<InputState> {
        &self.search_input
    }

    pub fn settings_search_input(&self) -> &Entity<InputState> {
        &self.settings_search_input
    }

    pub fn clear_settings_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings_search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    pub fn guide_search_input(&self) -> &Entity<InputState> {
        &self.guide_search_input
    }

    pub fn guide_category(&self) -> GuideCategory {
        self.guide_category
    }

    pub fn is_guide_entry_expanded(&self, id: &str) -> bool {
        self.guide_expanded.contains(id)
    }

    pub fn open_guide(&mut self, cx: &mut Context<Self>) {
        self.editor.confirming_delete = false;
        self.active_screen = ActiveScreen::Guide;
        cx.notify();
    }

    pub fn set_guide_category(&mut self, category: GuideCategory, cx: &mut Context<Self>) {
        self.guide_category = category;
        cx.notify();
    }

    pub fn toggle_guide_entry(&mut self, id: &'static str, cx: &mut Context<Self>) {
        if !self.guide_expanded.remove(id) {
            self.guide_expanded.insert(id);
        }
        cx.notify();
    }

    pub fn toggle_all_guide_entries(&mut self, cx: &mut Context<Self>) {
        let query = self.guide_search_input.read(cx).value().to_string();
        let visible = filtered_guide_entries(self.guide_category, &query);
        let all_open = visible
            .iter()
            .all(|entry| self.guide_expanded.contains(entry.id));
        if all_open {
            for entry in visible {
                self.guide_expanded.remove(entry.id);
            }
        } else {
            for entry in visible {
                self.guide_expanded.insert(entry.id);
            }
        }
        cx.notify();
    }

    pub fn clear_guide_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.guide_search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    pub fn hex_input(&self) -> &Entity<InputState> {
        &self.hex_input
    }

    pub fn sources_input(&self) -> &Entity<InputState> {
        &self.sources_input
    }

    pub fn discovery_dir_input(&self) -> &Entity<InputState> {
        &self.discovery_dir_input
    }

    pub fn discovery_error(&self) -> Option<&str> {
        self.discovery_error.as_deref()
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
        self.workspace.settings_mut().set_view_mode(mode);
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
        let current_sources = self.workspace.paths().sources_dir().display().to_string();
        self.sources_input
            .update(cx, |input, cx| input.set_value(current_sources, window, cx));
        self.settings_section = section;
        self.active_screen = ActiveScreen::Settings;
        self.hex_error = None;
        self.discovery_error = None;
        if section == SettingsSection::Tools && !self.editor_loaded {
            self.load_first_tool_into_editor(window, cx);
        }
        cx.notify();
    }

    pub fn open_tool_in_settings(
        &mut self,
        tool_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.workspace.catalog().find(tool_id).is_none() {
            return;
        }
        self.select_editor_tool(tool_id, window, cx);
        self.open_settings_section(SettingsSection::Tools, window, cx);
    }

    pub fn close_settings(&mut self, cx: &mut Context<Self>) {
        self.editor.confirming_delete = false;
        self.active_screen = ActiveScreen::Tools;
        cx.notify();
    }

    pub fn set_settings_section(
        &mut self,
        section: SettingsSection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settings_section = section;
        if section == SettingsSection::Tools && !self.editor_loaded {
            self.load_first_tool_into_editor(window, cx);
        }
        cx.notify();
    }

    fn load_first_tool_into_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(first) = self.workspace.catalog().tools().first().cloned() {
            let origin = self
                .workspace
                .catalog()
                .origin(first.id())
                .unwrap_or(ToolOrigin::Bundled);
            let local_path = self.workspace.settings().tool_local_path(first.id());
            self.editor
                .load_tool(&first, origin, local_path, window, cx);
            self.editor_loaded = true;
        } else {
            self.editor.start_new(window, cx);
            self.editor_loaded = true;
        }
    }

    pub fn select_editor_tool(
        &mut self,
        tool_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(spec) = self.workspace.catalog().find(tool_id).cloned() else {
            return;
        };
        let origin = self
            .workspace
            .catalog()
            .origin(tool_id)
            .unwrap_or(ToolOrigin::Bundled);
        let local_path = self.workspace.settings().tool_local_path(tool_id);
        self.editor.load_tool(&spec, origin, local_path, window, cx);
        self.editor_loaded = true;
        cx.notify();
    }

    pub fn start_new_tool(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editor.start_new(window, cx);
        self.editor_loaded = true;
        cx.notify();
    }

    pub fn revert_editor_changes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.editor.mode.editing_tool_id().map(str::to_owned) {
            Some(tool_id) => self.select_editor_tool(&tool_id, window, cx),
            None => self.load_first_tool_into_editor(window, cx),
        }
    }

    pub fn set_editor_kind(&mut self, kind: ToolKind, cx: &mut Context<Self>) {
        self.editor.kind = kind;
        self.editor.error = None;
        self.editor.notice = None;
        cx.notify();
    }

    pub fn toggle_editor_clean_target(&mut self, cx: &mut Context<Self>) {
        self.editor.clean_target = !self.editor.clean_target;
        cx.notify();
    }

    pub fn pick_editor_icon(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Simge görseli seç".into()),
        });
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = weak.update(cx, |this, cx| {
                    match validate_icon_source(&path) {
                        Ok(_) => {
                            this.editor.pending_icon_source = Some(path);
                            this.editor.icon_removed = false;
                            this.editor.error = None;
                            this.editor.notice = None;
                        }
                        Err(err) => {
                            this.editor.error = Some(err.to_string());
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn clear_editor_icon(&mut self, cx: &mut Context<Self>) {
        self.editor.pending_icon_source = None;
        self.editor.icon_file_name = None;
        self.editor.icon_removed = true;
        self.editor.notice = None;
        cx.notify();
    }

    pub fn pick_editor_local_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: true,
            multiple: false,
            prompt: Some("Yerel kurulum yolu seç".into()),
        });
        cx.spawn_in(window, async move |weak, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(path) = paths.into_iter().next()
            {
                weak.update_in(cx, |this, window, cx| {
                    this.editor.set_local_path_override(Some(&path), window, cx);
                    this.editor.error = None;
                    this.editor.notice = None;
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    pub fn clear_editor_local_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editor.set_local_path_override(None, window, cx);
        self.editor.notice = None;
        cx.notify();
    }

    pub fn save_editor_tool(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editing_id) = self.editor.mode.editing_tool_id()
            && self.runtime_for(editing_id).building
        {
            self.editor.error = Some("Araç derlenirken düzenleme kaydedilemez.".to_owned());
            cx.notify();
            return;
        }

        let icon_source = self.editor.pending_icon_source.clone();
        let fallback_icon = if icon_source.is_some() {
            None
        } else if !self.editor.icon_removed
            && let Some(existing) = self.editor.icon_file_name.clone()
        {
            Some(ToolIcon::Image {
                file_name: existing,
            })
        } else {
            let mono = self.editor.monogram_input.read(cx).value().to_string();
            let trimmed = mono.trim();
            (!trimmed.is_empty()).then(|| ToolIcon::Monogram {
                text: trimmed.to_owned(),
            })
        };

        let draft = self.editor.build_draft(fallback_icon, cx);
        let result = if self.editor.mode.is_creating() {
            self.workspace
                .add_custom_tool(draft, icon_source.as_deref())
        } else {
            self.workspace.update_tool(draft, icon_source.as_deref())
        };

        let outcome = match result {
            Ok(outcome) => outcome,
            Err(err) => {
                self.editor.error = Some(err.to_string());
                cx.notify();
                return;
            }
        };

        if let Some(old_file) = outcome.stale_icon_file {
            self.cleanup_stale_icon(&old_file, cx);
        }

        let saved_id = outcome.spec.id().to_owned();
        let local_path_override = self.editor.local_path_override(cx);
        let prev_local_path = self
            .workspace
            .settings()
            .tool_local_path(&saved_id)
            .map(Path::to_path_buf);
        let local_path_changed = prev_local_path != local_path_override;
        if local_path_changed
            && let Err(err) = self
                .workspace
                .set_tool_local_path(&saved_id, local_path_override)
        {
            self.editor.error = Some(err.to_string());
            cx.notify();
            return;
        }

        self.sync_runtimes_to_catalog();
        if local_path_changed {
            self.refresh_external_detections();
        }
        if (outcome.repo_or_branch_changed || local_path_changed)
            && let Some(rt) = self.runtimes.get_mut(&saved_id)
            && !rt.building
        {
            rt.last_error = None;
        }

        let current_local_path = self.workspace.settings().tool_local_path(&saved_id);
        self.editor.load_tool(
            &outcome.spec,
            outcome.origin,
            current_local_path,
            window,
            cx,
        );
        self.editor.notice = Some("Kaydedildi.".to_owned());
        self.rescan_prerequisites(cx);
        if outcome.repo_or_branch_changed || local_path_changed {
            self.check_all_tools(cx);
        }
        self.push_log(&saved_id, LogLevel::Success, "Araç tanımı kaydedildi.");
        cx.notify();
    }

    pub fn reset_editor_builtin_tool(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tool_id) = self.editor.mode.editing_tool_id().map(str::to_owned) else {
            return;
        };
        if self.runtime_for(&tool_id).building {
            self.editor.error = Some("Araç derlenirken varsayılana dönülemez.".to_owned());
            cx.notify();
            return;
        }

        let outcome = match self.workspace.reset_bundled_tool(&tool_id) {
            Ok(outcome) => outcome,
            Err(err) => {
                self.editor.error = Some(format!("Katalog kaydedilemedi: {err}"));
                cx.notify();
                return;
            }
        };

        if let Some(old_file) = outcome.stale_icon_file {
            self.cleanup_stale_icon(&old_file, cx);
        }

        self.sync_runtimes_to_catalog();
        let origin = self
            .workspace
            .catalog()
            .origin(&tool_id)
            .unwrap_or(ToolOrigin::Bundled);
        let local_path = self.workspace.settings().tool_local_path(&tool_id);
        self.editor
            .load_tool(&outcome.spec, origin, local_path, window, cx);
        self.editor.notice = Some("Varsayılan ayarlara dönüldü.".to_owned());
        self.rescan_prerequisites(cx);
        self.check_all_tools(cx);
        self.push_log(
            &tool_id,
            LogLevel::Info,
            "Gömülü araç varsayılana sıfırlandı.",
        );
        cx.notify();
    }

    pub fn request_delete_editor_tool(&mut self, cx: &mut Context<Self>) {
        let Some(tool_id) = self.editor.mode.editing_tool_id() else {
            return;
        };
        if self.runtime_for(tool_id).building {
            self.editor.error = Some("Araç derlenirken silinemez.".to_owned());
            cx.notify();
            return;
        }
        self.editor.confirming_delete = true;
        cx.notify();
    }

    pub fn cancel_delete_editor_tool(&mut self, cx: &mut Context<Self>) {
        self.editor.confirming_delete = false;
        cx.notify();
    }

    pub fn confirm_delete_editor_tool(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tool_id) = self.editor.mode.editing_tool_id().map(str::to_owned) else {
            return;
        };
        if self.runtime_for(&tool_id).building {
            self.editor.confirming_delete = false;
            self.editor.error = Some("Araç derlenirken silinemez.".to_owned());
            cx.notify();
            return;
        }

        let outcome = match self.workspace.delete_custom_tool(&tool_id) {
            Ok(outcome) => outcome,
            Err(err) => {
                self.editor.confirming_delete = false;
                self.editor.error = Some(err.to_string());
                cx.notify();
                return;
            }
        };

        self.runtimes.remove(&tool_id);
        if self.selected_log_tool.as_deref() == Some(tool_id.as_str()) {
            self.selected_log_tool = None;
        }
        if let Some(old_file) = outcome.stale_icon_file {
            self.cleanup_stale_icon(&old_file, cx);
        }

        self.sync_runtimes_to_catalog();
        self.load_first_tool_into_editor(window, cx);
        self.editor.notice = Some(format!(
            "\"{}\" katalogdan silindi.",
            outcome.removed.name()
        ));
        self.rescan_prerequisites(cx);
        self.push_log(&tool_id, LogLevel::Warn, "Özel araç katalogdan silindi.");
        cx.notify();
    }

    fn sync_runtimes_to_catalog(&mut self) {
        let has_new_tool = self
            .workspace
            .catalog()
            .tools()
            .iter()
            .any(|spec| !self.runtimes.contains_key(spec.id()));
        let external = if has_new_tool {
            self.workspace.detect_all_external_tools()
        } else {
            BTreeMap::new()
        };
        let fresh = initial_runtimes(
            self.workspace.catalog().tools(),
            self.workspace.installed(),
            &external,
        );
        let mut next_runtimes = BTreeMap::new();
        for spec in self.workspace.catalog().tools() {
            let id = spec.id();
            if let Some(existing) = self.runtimes.remove(id) {
                next_runtimes.insert(id.to_owned(), existing);
            } else if let Some(init) = fresh.get(id) {
                next_runtimes.insert(id.to_owned(), init.clone());
            }
        }
        self.runtimes = next_runtimes;
        apply_prereq_warnings(
            self.workspace.catalog().tools(),
            &self.prerequisites,
            &mut self.runtimes,
        );
    }

    fn refresh_external_detections(&mut self) {
        let external = self.workspace.detect_all_external_tools();
        for spec in self.workspace.catalog().tools() {
            let id = spec.id();
            if self.workspace.installed().get(id).is_some() {
                continue;
            }
            if let Some(rt) = self.runtimes.get_mut(id)
                && !rt.building
            {
                let next_status = match external.get(id) {
                    None => ToolStatus::NotInstalled,
                    Some(ext) => match &rt.status {
                        ToolStatus::External {
                            path,
                            source,
                            version,
                        } if *path == ext.path && *source == ext.source => ToolStatus::External {
                            path: path.clone(),
                            source: *source,
                            version: version.clone(),
                        },
                        _ => ext.to_tool_status(),
                    },
                };
                if rt.status != next_status {
                    rt.last_error = None;
                    rt.status = next_status;
                }
            }
        }
    }

    fn cleanup_stale_icon(&self, file_name: &str, cx: &mut Context<Self>) {
        let path = self.workspace.paths().tool_icon_path(file_name);
        ImageSource::from(path).remove_asset(cx);
        self.workspace.remove_unused_icon_file(file_name);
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
        let next = !self.workspace.settings().is_auto_update(tool_id);
        self.workspace.settings_mut().set_auto_update(tool_id, next);
        self.persist_settings();
        cx.notify();
    }

    pub fn toggle_clean_target(&mut self, cx: &mut Context<Self>) {
        let next = !self.workspace.settings().clean_target_after_build();
        self.workspace
            .settings_mut()
            .set_clean_target_after_build(next);
        self.persist_settings();
        cx.notify();
    }

    pub fn set_check_interval(&mut self, minutes: u32, cx: &mut Context<Self>) {
        self.workspace
            .settings_mut()
            .set_check_interval_minutes(minutes);
        self.persist_settings();
        self.restart_periodic_check(cx);
        cx.notify();
    }

    pub fn set_theme_preference(&mut self, pref: ThemePreference, cx: &mut Context<Self>) {
        self.workspace.settings_mut().set_theme(pref);
        self.persist_settings();
        let palette = ThemePalette::resolve(pref, self.workspace.settings().accent(), true);
        apply_to_gpui_theme(&palette, cx);
        cx.notify();
    }

    pub fn set_accent(
        &mut self,
        accent: &str,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        self.workspace.settings_mut().set_accent(accent);
        self.hex_error = None;
        if let (Some(preset), Some(win)) = (AccentPreset::from_key(accent), window) {
            let hex = format_hex_color(preset.fill_hex());
            self.hex_input
                .update(cx, |input, cx| input.set_value(hex, win, cx));
        }
        self.persist_settings();
        let palette = ThemePalette::resolve(
            self.workspace.settings().theme(),
            self.workspace.settings().accent(),
            true,
        );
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
        let override_path = (!trimmed.is_empty()).then(|| PathBuf::from(trimmed));
        let _ = self.workspace.set_sources_dir_override(override_path);
        cx.notify();
    }

    pub fn reset_sources_override(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.workspace.set_sources_dir_override(None).is_ok() {
            let display = self.workspace.paths().sources_dir().display().to_string();
            self.sources_input
                .update(cx, |input, cx| input.set_value(display, window, cx));
        }
        cx.notify();
    }

    pub fn toggle_auto_discovery(&mut self, cx: &mut Context<Self>) {
        let next = !self.workspace.settings().auto_discovery();
        match self.workspace.set_auto_discovery(next) {
            Ok(()) => {
                self.discovery_error = None;
                self.refresh_external_detections();
                self.push_log(
                    "sistem",
                    LogLevel::Info,
                    if next {
                        "Otomatik keşif etkinleştirildi."
                    } else {
                        "Otomatik keşif devre dışı bırakıldı."
                    },
                );
                self.check_all_tools(cx);
            }
            Err(err) => {
                let message = err.to_string();
                self.discovery_error = Some(message.clone());
                self.push_log("sistem", LogLevel::Error, &message);
            }
        }
        cx.notify();
    }

    pub fn add_discovery_dir_from_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.discovery_dir_input.read(cx).value().to_string();
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            self.discovery_error = Some("Tarama klasörü yolu boş olamaz.".to_owned());
            cx.notify();
            return;
        }
        self.add_discovery_dir(PathBuf::from(trimmed), Some(window), cx);
    }

    pub fn pick_discovery_dir(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Tarama klasörü seç".into()),
        });
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(path) = paths.into_iter().next()
            {
                weak.update(cx, |this, cx| {
                    this.add_discovery_dir(path, None, cx);
                })
                .ok();
            }
        })
        .detach();
    }

    fn add_discovery_dir(
        &mut self,
        dir: PathBuf,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        let display = dir.display().to_string();
        match self.workspace.add_discovery_dir(dir) {
            Ok(added) => {
                self.discovery_error = None;
                if let Some(win) = window {
                    self.discovery_dir_input
                        .update(cx, |input, cx| input.set_value("", win, cx));
                }
                if added {
                    self.refresh_external_detections();
                    self.push_log(
                        "sistem",
                        LogLevel::Info,
                        &format!("Tarama klasörü eklendi: {display}"),
                    );
                    self.check_all_tools(cx);
                }
            }
            Err(err) => {
                let message = err.to_string();
                self.discovery_error = Some(message.clone());
                self.push_log("sistem", LogLevel::Error, &message);
            }
        }
        cx.notify();
    }

    pub fn remove_discovery_dir(&mut self, dir: &Path, cx: &mut Context<Self>) {
        let display = dir.display().to_string();
        match self.workspace.remove_discovery_dir(dir) {
            Ok(removed) => {
                self.discovery_error = None;
                if removed {
                    self.refresh_external_detections();
                    self.push_log(
                        "sistem",
                        LogLevel::Info,
                        &format!("Tarama klasörü kaldırıldı: {display}"),
                    );
                    self.check_all_tools(cx);
                }
            }
            Err(err) => {
                let message = err.to_string();
                self.discovery_error = Some(message.clone());
                self.push_log("sistem", LogLevel::Error, &message);
            }
        }
        cx.notify();
    }

    pub fn rescan_prerequisites(&mut self, cx: &mut Context<Self>) {
        self.prerequisites = self.workspace.check_prerequisites();
        apply_prereq_warnings(
            self.workspace.catalog().tools(),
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

        let catalog = self.workspace.catalog().clone();
        let installed = self.workspace.installed().clone();
        let external = self.workspace.detect_all_external_tools();
        let work = cx.background_spawn(async move {
            catalog
                .tools()
                .iter()
                .map(|spec| {
                    let status = evaluate_tool_status_with_external_and_local(
                        spec,
                        &installed,
                        external.get(spec.id()),
                        &GitLsRemoteLookup,
                        &GitLocalCommitLookup,
                    );
                    (spec.id().to_owned(), status)
                })
                .collect::<Vec<_>>()
        });

        let weak = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let results = work.await;
            let _ = weak.update(cx, |this, cx| {
                this.checking = false;
                this.last_check_label = current_clock_label();
                let mut auto_targets = Vec::new();
                for (id, status) in results {
                    if this.workspace.catalog().find(&id).is_none() {
                        continue;
                    }
                    let is_managed = this.workspace.installed().get(&id).is_some();
                    if !is_managed && !matches!(status, ToolStatus::External { .. }) {
                        continue;
                    }
                    let is_update = matches!(
                        status,
                        ToolStatus::UpdateAvailable { .. }
                            | ToolStatus::External {
                                version: ExternalVersionState::UpdateAvailable { .. },
                                ..
                            }
                    );
                    if let Some(rt) = this.runtimes.get_mut(&id)
                        && !rt.building
                    {
                        rt.status = status;
                    }
                    if is_update && this.workspace.settings().is_auto_update(&id) {
                        auto_targets.push(id);
                    }
                }
                this.refresh_external_detections();
                apply_prereq_warnings(
                    this.workspace.catalog().tools(),
                    &this.prerequisites,
                    &mut this.runtimes,
                );
                this.push_log(
                    "sistem",
                    LogLevel::Info,
                    "Uzak commit SHA kontrolü tamamlandı.",
                );
                for target in auto_targets {
                    this.start_update_tool(&target, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn update_all_outdated(&mut self, cx: &mut Context<Self>) {
        let targets: Vec<String> = self
            .workspace
            .catalog()
            .tools()
            .iter()
            .filter(|spec| {
                self.runtime_for(spec.id()).has_update() && !self.runtime_for(spec.id()).building
            })
            .map(|spec| spec.id().to_owned())
            .collect();
        for tool_id in targets {
            self.start_update_tool(&tool_id, cx);
        }
    }

    pub fn handle_primary_tool_action(&mut self, tool_id: &str, cx: &mut Context<Self>) {
        let Some(spec) = self.workspace.catalog().find(tool_id) else {
            return;
        };
        match self.runtime_for(tool_id).badge() {
            ToolBadgeKind::Building => self.open_log_for_tool(tool_id, cx),
            ToolBadgeKind::MissingPrereq => self.rescan_prerequisites(cx),
            _ => {
                let id = spec.id().to_owned();
                self.start_update_tool(&id, cx);
            }
        }
    }

    pub fn take_over_external_tool(&mut self, tool_id: &str, cx: &mut Context<Self>) {
        self.start_install_tool(tool_id, cx);
    }

    fn start_update_tool(&mut self, tool_id: &str, cx: &mut Context<Self>) {
        if let Some((path, source)) = self.runtime_for(tool_id).external_git_target() {
            let external_path = path.to_path_buf();
            self.start_update_external_tool(tool_id, external_path, source, cx);
        } else {
            self.start_install_tool(tool_id, cx);
        }
    }

    fn start_update_external_tool(
        &mut self,
        tool_id: &str,
        external_path: PathBuf,
        external_source: ExternalSource,
        cx: &mut Context<Self>,
    ) {
        let Some(spec) = self.workspace.catalog().find(tool_id).cloned() else {
            return;
        };
        if self.runtime_for(tool_id).building {
            return;
        }

        let action_log = self
            .runtime_for(tool_id)
            .action_log_start_message(spec.kind());
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel_flags.insert(tool_id.to_owned(), cancel.clone());
        if let Some(rt) = self.runtimes.get_mut(tool_id) {
            rt.building = true;
            rt.last_error = None;
            rt.stage_line = Some("Harici depo kontrol ediliyor…".to_owned());
        }
        self.selected_log_tool = Some(tool_id.to_owned());
        self.push_log(
            tool_id,
            LogLevel::Info,
            &format!("{action_log} ({})", external_path.display()),
        );
        cx.notify();

        let paths = self.workspace.paths().clone();
        let ext_for_worker = external_path.clone();
        let (log_tx, log_rx) = mpsc::channel::<String>();
        let tid = tool_id.to_owned();

        let work = cx.background_spawn(async move {
            let installer =
                Installer::new(&paths, &SystemCommandRunner, &SystemPrerequisiteChecker);
            installer.update_external_tool_cancellable(
                &spec,
                &ext_for_worker,
                &cancel,
                &mut |line| {
                    log_tx.send(line.to_owned()).ok();
                },
            )
        });

        self.spawn_tool_log_poller(tid.clone(), log_rx, cx);

        let weak = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let result = work.await;
            weak.update(cx, |this, cx| {
                this.cancel_flags.remove(&tid);
                if let Some(rt) = this.runtimes.get_mut(&tid) {
                    rt.building = false;
                    rt.stage_line = None;
                }

                match result {
                    Ok(done) => {
                        if let Some(rt) = this.runtimes.get_mut(&tid) {
                            rt.status = ToolStatus::External {
                                path: external_path,
                                source: external_source,
                                version: ExternalVersionState::UpToDate {
                                    local_sha: done.commit_sha().to_owned(),
                                },
                            };
                            rt.last_error = None;
                        }
                        this.push_log(
                            &tid,
                            LogLevel::Success,
                            &format!(
                                "Harici dizinde güncellendi ({})",
                                short_sha(done.commit_sha())
                            ),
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
            })
            .ok();
        })
        .detach();
    }

    fn spawn_tool_log_poller(
        &self,
        tid_logs: String,
        log_rx: mpsc::Receiver<String>,
        cx: &mut Context<Self>,
    ) {
        let weak_logs = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            loop {
                cx.background_executor().timer(LOG_POLL_INTERVAL).await;
                let mut batch = Vec::new();
                while let Ok(line) = log_rx.try_recv() {
                    batch.push(line);
                }
                if !batch.is_empty() {
                    weak_logs
                        .update(cx, |this, cx| {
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
                        })
                        .ok();
                } else if weak_logs
                    .update(cx, |this, _| !this.runtime_for(&tid_logs).building)
                    .unwrap_or(true)
                {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn cancel_tool(&mut self, tool_id: &str, cx: &mut Context<Self>) {
        if let Some(flag) = self.cancel_flags.get(tool_id) {
            flag.store(true, Ordering::Relaxed);
            self.push_log(tool_id, LogLevel::Warn, "İptal istendi…");
            cx.notify();
        }
    }

    fn start_install_tool(&mut self, tool_id: &str, cx: &mut Context<Self>) {
        let Some(spec) = self.workspace.catalog().find(tool_id).cloned() else {
            return;
        };
        if self.runtime_for(tool_id).building {
            return;
        }

        let action_log = self
            .runtime_for(tool_id)
            .action_log_start_message(spec.kind());
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel_flags.insert(tool_id.to_owned(), cancel.clone());
        if let Some(rt) = self.runtimes.get_mut(tool_id) {
            rt.building = true;
            rt.last_error = None;
            rt.stage_line = Some("Hazırlanıyor…".to_owned());
        }
        self.selected_log_tool = Some(tool_id.to_owned());
        self.push_log(tool_id, LogLevel::Info, action_log);
        cx.notify();

        let paths = self.workspace.paths().clone();
        let mut installed_copy = self.workspace.installed().clone();
        let clean_override = Some(self.workspace.settings().clean_target_after_build());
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
                    log_tx.send(line.to_owned()).ok();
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
                    weak_logs
                        .update(cx, |this, cx| {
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
                        })
                        .ok();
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
                        if let Some(record) = updated_installed.get(&tid).cloned() {
                            this.workspace.installed_mut().record(&tid, record);
                            let _ = this.workspace.save_installed();
                        }
                        if let Some(rt) = this.runtimes.get_mut(&tid) {
                            rt.status = ToolStatus::UpToDate {
                                commit_sha: done.commit_sha().to_owned(),
                            };
                            rt.last_error = None;
                        }
                        this.push_log(
                            &tid,
                            LogLevel::Success,
                            &format!("Tamamlandı ({})", short_sha(done.commit_sha())),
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
        let minutes = self.workspace.settings().check_interval_minutes();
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
                        this.check_self_update(cx);
                        this.check_cli_self_update(cx);
                    })
                    .is_ok();
                if !keep_going {
                    break;
                }
            }
        }));
    }

    fn persist_settings(&self) {
        let _ = self.workspace.save_settings();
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

    fn handle_escape(
        &mut self,
        _: &DismissTopOverlay,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editor.confirming_delete {
            self.editor.confirming_delete = false;
            cx.notify();
        } else if self.log_open {
            self.log_open = false;
            cx.notify();
        } else if self.active_screen == ActiveScreen::Guide
            && !self.guide_search_input.read(cx).value().trim().is_empty()
        {
            self.clear_guide_search(window, cx);
        } else if self.active_screen == ActiveScreen::Settings
            && !self
                .settings_search_input
                .read(cx)
                .value()
                .trim()
                .is_empty()
        {
            self.clear_settings_search(window, cx);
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
        let target = match self.active_screen {
            ActiveScreen::Tools => &self.search_input,
            ActiveScreen::Settings => &self.settings_search_input,
            ActiveScreen::Guide => &self.guide_search_input,
        };
        target.update(cx, |input, cx| input.focus(window, cx));
    }
}

impl Render for LauncherApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let system_dark = is_system_dark(window);
        let palette = ThemePalette::resolve(
            self.workspace.settings().theme(),
            self.workspace.settings().accent(),
            system_dark,
        );
        let counts = compute_counts(self.workspace.catalog().tools(), &self.runtimes);

        let header = render_global_header(
            self,
            self.active_screen,
            self.log_open,
            &palette,
            window,
            cx,
        );

        let mut body = div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .flex()
            .flex_col();
        match self.active_screen {
            ActiveScreen::Settings => {
                let query = self.settings_search_input.read(cx).value().to_string();
                body = body.child(render_settings_view(self, &query, &palette, cx));
            }
            ActiveScreen::Guide => {
                let query = self.guide_search_input.read(cx).value().to_string();
                body = body.child(render_guide_view(self, &query, &palette, cx));
            }
            ActiveScreen::Tools => {
                let query = self.search_input.read(cx).value().to_string();
                let visible_tools: Vec<ToolSpec> = self
                    .workspace
                    .catalog()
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
                let columns = grid_column_count(viewport_width);

                let main_list = match self.workspace.settings().view_mode() {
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
                        self.workspace.settings().view_mode(),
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
            let selected_building = is_log_tool_active(
                self.selected_log_tool.as_deref(),
                &self.runtimes,
                (&self.self_update, &self.cli_self_update),
            );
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

        let status_bar = if self.active_screen == ActiveScreen::Guide {
            let query = self.guide_search_input.read(cx).value().to_string();
            let trimmed = query.trim();
            let summary = if trimmed.is_empty() {
                format!(
                    "{} BAŞLIK  ·  {} KATEGORİ  ·  ÇEVRİMDIŞI REHBER  ·  v{BUILD_VERSION}",
                    GUIDE_ENTRIES.len(),
                    GuideCategory::ALL.len(),
                )
            } else {
                let matches = count_guide_category(GuideCategory::All, trimmed);
                format!(
                    "{matches} / {} EŞLEŞME  ·  FİLTRE: \"{trimmed}\"  ·  ESC: ARAMAYI TEMİZLE",
                    GUIDE_ENTRIES.len()
                )
            };
            render_status_bar_with_summary(summary, self.log_open, &palette, cx).into_any_element()
        } else if self.active_screen == ActiveScreen::Settings {
            let query = self.settings_search_input.read(cx).value().to_string();
            let trimmed = query.trim();
            if trimmed.is_empty() {
                render_status_bar(&self.last_check_label, counts, self.log_open, &palette, cx)
                    .into_any_element()
            } else {
                let matches = matching_settings_sections(
                    trimmed,
                    self.workspace.catalog().tools(),
                    &self.prerequisites,
                )
                .len();
                let summary = format!(
                    "{matches} / {} BÖLÜM EŞLEŞTİ  ·  FİLTRE: \"{trimmed}\"  ·  ESC: ARAMAYI TEMİZLE",
                    SettingsSection::ALL.len()
                );
                render_status_bar_with_summary(summary, self.log_open, &palette, cx)
                    .into_any_element()
            }
        } else {
            render_status_bar(&self.last_check_label, counts, self.log_open, &palette, cx)
                .into_any_element()
        };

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
            .child(status_bar)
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
        let required = spec.effective_prerequisites();
        let missing = missing_prerequisites(prereqs, &required).into_iter().next();
        if let Some(rt) = runtimes.get_mut(spec.id()) {
            rt.missing_prereq = missing;
        }
    }
}

struct SelfUpdateApplyJob<'a> {
    paths: &'a LauncherPaths,
    clean_target: bool,
    channel: &'a UpdateChannel,
    cancel: &'a AtomicBool,
    log_tx: &'a mpsc::Sender<String>,
}

struct CliCheckSnapshot {
    target: CliInstallTarget,
    installed_build: Option<BuildInfo>,
    status: SelfUpdateStatus,
}

struct CliSelfUpdateApplyJob<'a> {
    paths: &'a LauncherPaths,
    clean_target: bool,
    current_build: Option<BuildInfo>,
    channel: &'a UpdateChannel,
    dest: &'a Path,
    cancel: &'a AtomicBool,
    log_tx: &'a mpsc::Sender<String>,
}

struct CliApplySnapshot {
    outcome: SelfUpdateOutcome,
    target: CliInstallTarget,
    installed_build: Option<BuildInfo>,
}

struct CliFinishJob {
    result: Result<CliApplySnapshot, SelfUpdateError>,
    channel: UpdateChannel,
    was_missing: bool,
}

fn self_update_strategy(channel: SelfUpdateChannelPreference) -> UpdateCheckStrategy {
    match channel {
        SelfUpdateChannelPreference::Release => UpdateCheckStrategy::ReleaseWithSourceFallback,
        SelfUpdateChannelPreference::Main => UpdateCheckStrategy::SourceBranchOnly,
    }
}

fn run_self_update_check(
    paths: &LauncherPaths,
    clean_target: bool,
    channel: SelfUpdateChannelPreference,
) -> SelfUpdateStatus {
    let build = match BuildInfo::from_compile_env(BUILD_VERSION, BUILD_SHA, cfg!(debug_assertions))
    {
        Ok(info) => info,
        Err(err) => {
            return SelfUpdateStatus::CheckFailed {
                reason: err.to_string(),
            };
        }
    };
    let config = SelfUpdateConfig::default()
        .with_clean_target(clean_target)
        .with_strategy(self_update_strategy(channel));
    let http = UreqHttpClient::new();
    let deps = SelfUpdaterDeps {
        paths,
        http: &http,
        remote_lookup: &GitLsRemoteLookup,
        runner: &SystemCommandRunner,
        prereqs: &SystemPrerequisiteChecker,
        replacer: &SystemBinaryReplacer,
        restarter: &SystemProcessRestarter,
    };
    SelfUpdater::new(build, config, deps).check_for_update()
}

fn run_cli_self_update_check(
    paths: &LauncherPaths,
    clean_target: bool,
    channel: SelfUpdateChannelPreference,
) -> CliCheckSnapshot {
    let target = resolve_cli_install_target(paths, CLI_BINARY_BASENAME);
    let installed_build = target
        .already_installed
        .then(|| probe_cli_build_info(&target.target_path))
        .flatten();
    let config = SelfUpdateConfig::default()
        .with_clean_target(clean_target)
        .with_strategy(self_update_strategy(channel))
        .with_component(UpdateComponent::Cli);
    let http = UreqHttpClient::new();
    let deps = SelfUpdaterDeps {
        paths,
        http: &http,
        remote_lookup: &GitLsRemoteLookup,
        runner: &SystemCommandRunner,
        prereqs: &SystemPrerequisiteChecker,
        replacer: &SystemBinaryReplacer,
        restarter: &SystemProcessRestarter,
    };
    let status =
        SelfUpdater::for_optional_build(installed_build.clone(), config, deps).check_for_update();
    CliCheckSnapshot {
        target,
        installed_build,
        status,
    }
}

fn run_self_update_apply(
    job: &SelfUpdateApplyJob<'_>,
) -> Result<SelfUpdateOutcome, SelfUpdateError> {
    let build = BuildInfo::from_compile_env(BUILD_VERSION, BUILD_SHA, cfg!(debug_assertions))?;
    let config = SelfUpdateConfig::default().with_clean_target(job.clean_target);
    let http = UreqHttpClient::new();
    let deps = SelfUpdaterDeps {
        paths: job.paths,
        http: &http,
        remote_lookup: &GitLsRemoteLookup,
        runner: &SystemCommandRunner,
        prereqs: &SystemPrerequisiteChecker,
        replacer: &SystemBinaryReplacer,
        restarter: &SystemProcessRestarter,
    };
    let req = ApplyRequest {
        channel: job.channel,
        cancel: job.cancel,
    };
    SelfUpdater::new(build, config, deps).apply_update(&req, &mut |line| {
        job.log_tx.send(line.to_owned()).ok();
    })
}

fn run_cli_self_update_apply(
    job: &CliSelfUpdateApplyJob<'_>,
) -> Result<CliApplySnapshot, SelfUpdateError> {
    let config = SelfUpdateConfig::default()
        .with_clean_target(job.clean_target)
        .with_component(UpdateComponent::Cli);
    let http = UreqHttpClient::new();
    let deps = SelfUpdaterDeps {
        paths: job.paths,
        http: &http,
        remote_lookup: &GitLsRemoteLookup,
        runner: &SystemCommandRunner,
        prereqs: &SystemPrerequisiteChecker,
        replacer: &SystemBinaryReplacer,
        restarter: &SystemProcessRestarter,
    };
    let apply_req = ApplyRequest {
        channel: job.channel,
        cancel: job.cancel,
    };
    let install_req = PathInstallRequest {
        apply: &apply_req,
        dest: job.dest,
        installer: &SystemBinaryInstaller,
    };
    let outcome = SelfUpdater::for_optional_build(job.current_build.clone(), config, deps)
        .apply_to_path(&install_req, &mut |line| {
            job.log_tx.send(line.to_owned()).ok();
        })?;
    let target = resolve_cli_install_target(job.paths, CLI_BINARY_BASENAME);
    let installed_build = target
        .already_installed
        .then(|| probe_cli_build_info(&target.target_path))
        .flatten();
    Ok(CliApplySnapshot {
        outcome,
        target,
        installed_build,
    })
}

fn drain_log_receiver(rx: &mpsc::Receiver<String>) -> (Vec<String>, bool) {
    let mut batch = Vec::new();
    loop {
        match rx.try_recv() {
            Ok(line) => batch.push(line),
            Err(mpsc::TryRecvError::Empty) => return (batch, false),
            Err(mpsc::TryRecvError::Disconnected) => return (batch, true),
        }
    }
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
    use crate::state::BUILD_SHA;

    #[test]
    fn clamps_log_drawer_height_within_bounds() {
        assert_eq!(clamp_log_height(40.0), LOG_HEIGHT_MIN);
        assert_eq!(clamp_log_height(280.0), 280.0);
        assert_eq!(clamp_log_height(900.0), LOG_HEIGHT_MAX);
    }

    #[test]
    fn embedded_build_sha_is_valid_hex_when_present() {
        if let Some(sha) = BUILD_SHA {
            assert!((7..=40).contains(&sha.len()));
            assert!(sha.bytes().all(|byte| byte.is_ascii_hexdigit()));
        }
    }
}
