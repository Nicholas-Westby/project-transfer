//! Starts logging, the core and the window.

// A release build on Windows opens no console window next to the app.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use anyhow::Context;
use eframe::egui;
use project_transfer::core::{AppCore, StartOptions};
use project_transfer::dock::Dock;
use project_transfer::nap::NoNap;
use project_transfer::single_copy::{self, Claim};
use project_transfer::store::{self, Store};
use project_transfer::ui::{App, NativePicker, theme};
use std::sync::Arc;

/// What Linux desktops know the window by. They match it to the launcher of
/// the same name, `project-transfer.desktop` from `xtask/src/linux.rs`, for
/// its icon and its place in the dock, and X11 shows it as the window class.
const APP_ID: &str = "project-transfer";

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = project_transfer::cli::run(&args, store::chosen_root().as_deref()) {
        std::process::exit(code);
    }
    // Before anything is read, written or sent: the data home, its lock
    // and the word to its other copy to show its window.
    project_transfer::agent_start::check()?;
    let store = Store::open_default()?;
    // Keeping the guard alive keeps the log file writer flushing.
    let _log = project_transfer::logging::init(&store.logs_dir())?;
    // Before the token, the identity key or a recovery copy is written.
    store.keep_private();
    let home = store.root().display().to_string();
    let claim = single_copy::claim(store.root())
        .with_context(|| format!("could not check whether {home} is in use"))?;
    let only = match claim {
        Claim::Only(guard) => guard,
        Claim::Taken => {
            tracing::info!(
                "Project Transfer is already open with the data folder {home}, so that copy was \
                 asked to show its window"
            );
            return Ok(());
        }
    };
    // Kept here, not in the window's closure, so it lasts as long as the app.
    let only = &only;
    // After the claim, so a second click on the launcher brings up no
    // second dialog, and before anything uses the crypto.
    project_transfer::processor::check()?;
    project_transfer::missing_library::check()?;
    // Other computers call at any time, also while the window is hidden.
    let _no_nap = NoNap::hold();
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .map_err(|e| anyhow::anyhow!("the built-in icon is not a valid PNG: {e}"))?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Project Transfer")
            .with_decorations(cfg!(target_os = "macos"))
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false)
            .with_app_id(APP_ID)
            .with_icon(icon)
            .with_inner_size([1240.0, 800.0])
            .with_min_inner_size([900.0, 600.0]),
        // Text the app's own fonts lack, such as a name in another script,
        // is drawn with a font the system has.
        system_font_fallback: true,
        // Off, as it was before eframe had it. On, Windows runs the due
        // timers of every window on the thread before each repaint: that
        // smooths a touchpad flick, and has not been tried with this app.
        dispatch_timers_before_paint: false,
        ..Default::default()
    };
    eframe::run_native(
        "Project Transfer",
        options,
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx);
            // As it was started: an update puts another one in its place.
            let program = std::env::current_exe().ok();
            let options = StartOptions {
                program: program.clone(),
                ..Default::default()
            };
            let first_open = !store.root().join("instance.json").exists();
            let core = AppCore::start_with(store, Some(cc.egui_ctx.clone()), options)?;
            only.answer_requests(&cc.egui_ctx, core.closes_when_asked());
            #[cfg(unix)]
            core.quit_when_told();
            // The window is open, so winit's app delegate, which the menu
            // is added to, is in place.
            let dock = Dock::install(&cc.egui_ctx);
            let mut app = App::new(Arc::new(core), Box::new(NativePicker))
                .with_dock(dock)
                .with_narration();
            if first_open {
                app.offer_highlights();
            }
            app.view.program = program;
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| anyhow::anyhow!("the window could not open: {e}"))
}
