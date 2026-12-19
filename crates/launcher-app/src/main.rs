#![cfg_attr(all(target_os = "windows", not(test)), windows_subsystem = "windows")]

mod app;
mod editor;
mod guide;
mod state;
mod theme;
mod views;
mod widgets;

use gpui_kit::{AppContext, Bounds, Size, WindowBounds, WindowOptions, px, size};

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            app::bind_global_keys(cx);

            let bounds = Bounds::centered(None, size(px(1240.0), px(820.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(Size {
                    width: px(760.0),
                    height: px(520.0),
                }),
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| app::LauncherApp::new(window, cx))
            })
            .expect("failed to open dev-launcher window");
            cx.activate(true);
        });
}
