#![cfg_attr(all(target_os = "windows", not(test)), windows_subsystem = "windows")]

mod app;
mod editor;
mod guide;
mod state;
mod theme;
mod views;
mod widgets;

use gpui_kit::{
    App, AppContext, Bounds, Size, TitlebarOptions, WindowBounds, WindowDecorations, WindowOptions,
    px, size,
};

const APP_ID: &str = "launcher-app";
const APP_TITLE: &str = "Dev Launcher";
const INITIAL_WINDOW_WIDTH: f32 = 1240.0;
const INITIAL_WINDOW_HEIGHT: f32 = 820.0;
const MIN_WINDOW_WIDTH: f32 = 760.0;
const MIN_WINDOW_HEIGHT: f32 = 520.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReopenAction {
    OpenWindow,
    ActivateExisting,
}

fn main() {
    let application = gpui_kit::application().with_assets(gpui_kit::assets::Assets);
    application.on_reopen(reopen_main_window);
    application.run(|cx| {
        gpui_kit::init(cx);
        app::bind_global_keys(cx);
        open_main_window(cx);
    });
}

fn reopen_main_window(cx: &mut App) {
    let windows = cx.windows();
    match decide_reopen_action(windows.len()) {
        ReopenAction::OpenWindow => open_main_window(cx),
        ReopenAction::ActivateExisting => {
            let activated = windows.into_iter().next().is_some_and(|window| {
                window
                    .update(cx, |_, window, _| window.activate_window())
                    .is_ok()
            });
            if !activated {
                open_main_window(cx);
                return;
            }
            cx.activate(true);
        }
    }
}

fn decide_reopen_action(open_window_count: usize) -> ReopenAction {
    if open_window_count == 0 {
        ReopenAction::OpenWindow
    } else {
        ReopenAction::ActivateExisting
    }
}

fn open_main_window(cx: &mut App) {
    let bounds = Bounds::centered(
        None,
        size(px(INITIAL_WINDOW_WIDTH), px(INITIAL_WINDOW_HEIGHT)),
        cx,
    );
    let options = build_window_options(bounds);

    if let Err(err) = gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| app::LauncherApp::new(window, cx))
    }) {
        eprintln!("failed to open dev-launcher window: {err}");
        cx.quit();
        return;
    }
    cx.activate(true);
}

fn build_window_options(bounds: Bounds<gpui_kit::Pixels>) -> WindowOptions {
    let custom_titlebar = !cfg!(target_os = "macos");
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(Size {
            width: px(MIN_WINDOW_WIDTH),
            height: px(MIN_WINDOW_HEIGHT),
        }),
        titlebar: Some(TitlebarOptions {
            title: Some(APP_TITLE.into()),
            appears_transparent: custom_titlebar,
            traffic_light_position: None,
        }),
        app_id: Some(APP_ID.to_owned()),
        app_owns_titlebar_drag: custom_titlebar,
        window_decorations: custom_titlebar.then_some(WindowDecorations::Client),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, WindowBounds, WindowDecorations, point, px, size};

    use super::{
        APP_ID, APP_TITLE, INITIAL_WINDOW_HEIGHT, INITIAL_WINDOW_WIDTH, MIN_WINDOW_HEIGHT,
        MIN_WINDOW_WIDTH, ReopenAction, build_window_options, decide_reopen_action,
    };

    #[test]
    fn reopen_opens_new_window_when_none_are_open() {
        assert_eq!(decide_reopen_action(0), ReopenAction::OpenWindow);
    }

    #[test]
    fn reopen_activates_existing_window_instead_of_duplicating() {
        assert_eq!(decide_reopen_action(1), ReopenAction::ActivateExisting);
        assert_eq!(decide_reopen_action(3), ReopenAction::ActivateExisting);
    }

    #[test]
    fn window_options_keep_initial_bounds_above_minimum_size() {
        let bounds = Bounds::new(
            point(px(0.0), px(0.0)),
            size(px(INITIAL_WINDOW_WIDTH), px(INITIAL_WINDOW_HEIGHT)),
        );

        let options = build_window_options(bounds);

        assert_eq!(options.window_bounds, Some(WindowBounds::Windowed(bounds)));
        let Some(min_size) = options.window_min_size else {
            panic!("min size must be set");
        };
        assert_eq!(min_size.width, px(MIN_WINDOW_WIDTH));
        assert_eq!(min_size.height, px(MIN_WINDOW_HEIGHT));
        assert!(bounds.size.width >= min_size.width);
        assert!(bounds.size.height >= min_size.height);
        assert_eq!(options.app_id.as_deref(), Some(APP_ID));
        let titlebar = options.titlebar.expect("titlebar metadata must be set");
        assert_eq!(titlebar.title.as_deref(), Some(APP_TITLE));
        if cfg!(target_os = "macos") {
            assert!(!titlebar.appears_transparent);
            assert!(!options.app_owns_titlebar_drag);
            assert_eq!(options.window_decorations, None);
        } else {
            assert!(titlebar.appears_transparent);
            assert!(options.app_owns_titlebar_drag);
            assert_eq!(options.window_decorations, Some(WindowDecorations::Client));
        }
    }
}
