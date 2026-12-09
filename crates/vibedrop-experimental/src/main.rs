//! VibeDrop entry point: prepares data, makes sure only one instance runs, then opens the egui window.

// No console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;

use crate::app::{Startup, VibeDropApp};
use crossbeam_channel::unbounded;
use std::sync::{Arc, Mutex};
use vibedrop::downloader;
use vibedrop::fsutil::LoadStatus;
use vibedrop::library::Library;
use vibedrop::music::MusicLibrary;
use vibedrop::paths::AppPaths;
use vibedrop::protocol::find_uri_arg;
use vibedrop::settings::Settings;
use vibedrop::system::{self, Instance, WakeHook};

fn init_logging(paths: &AppPaths) {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("vibedrop=info"));
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(paths.logs_dir.join("vibedrop.log"));
    let result = match file {
        Ok(f) => tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_ansi(false)
            .with_writer(Mutex::new(f))
            .try_init(),
        Err(_) => tracing_subscriber::fmt().with_env_filter(filter).try_init(),
    };
    if let Err(e) = result {
        eprintln!("logging was already initialized: {e}");
    }
}

/// Fluent look on Windows: Mica backdrop + dark title bar + rounded corners.
/// eframe 0.29 has no window-effects API, so this applies DwmSetWindowAttribute on the
/// window found by title from a short-lived watcher thread. Windows only; a no-op (via
/// cfg) everywhere else.
#[cfg(windows)]
fn apply_windows_chrome(title_str: &'static str) {
    std::thread::spawn(|| unsafe {
        use std::os::raw::{c_int, c_void};
        #[link(name = "user32")]
        extern "system" {
            fn FindWindowW(class: *const u16, title: *const u16) -> isize;
        }
        #[link(name = "dwmapi")]
        extern "system" {
            fn DwmSetWindowAttribute(hwnd: isize, attr: u32, data: *const c_void, size: u32) -> i32;
        }
        const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
        const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
        const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
        let title: Vec<u16> = title_str.encode_utf16().chain(std::iter::once(0)).collect();
        let mut hwnd: isize = 0;
        for _ in 0..200 {
            hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
            if hwnd != 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        if hwnd == 0 {
            return;
        }
        let dark: c_int = 1;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const c_int as *const c_void,
            std::mem::size_of::<c_int>() as u32,
        );
        let mica: c_int = 2; // DWMSBT_MAINWINDOW
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &mica as *const c_int as *const c_void,
            std::mem::size_of::<c_int>() as u32,
        );
        let round: c_int = 2; // DWMWCP_ROUND
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &round as *const c_int as *const c_void,
            std::mem::size_of::<c_int>() as u32,
        );
    });
}

fn main() -> eframe::Result<()> {
    #[cfg(windows)]
    apply_windows_chrome("Vibedrop Experimental");
    let mut notices: Vec<String> = Vec::new();

    let edition = vibedrop::edition::Edition::Experimental;
    let title = edition.title();

    let paths = match AppPaths::discover_for_edition(edition) {
        Some(p) => p,
        None => {
            notices.push("Could not find the per-user data folder; using a temporary folder instead.".to_string());
            AppPaths::from_root_edition(std::env::temp_dir().join("VibeDrop"), edition)
        }
    };
    if let Err(e) = paths.ensure_dirs() {
        notices.push(format!("Could not create {}: {e}", paths.root().display()));
    }
    // Non-destructive one-time migration from pre-2.0 data; nothing is discarded.
    if let Err(e) = paths.migrate() {
        notices.push(format!("data migration check failed (data left untouched): {e}"));
    }
    init_logging(&paths);

    // A browser starts a new process for every soundpad:// link: hand it to the running instance.
    let initial_uri = find_uri_arg(std::env::args_os().skip(1));
    let listener = match system::acquire_instance_edition(edition, initial_uri.as_deref()) {
        Instance::Forwarded => return Ok(()),
        Instance::Primary { listener } => listener,
    };
    // Only the primary instance may clean up, otherwise it could delete another instance's download.
    downloader::cleanup_partials(&paths.sounds_dir);

    let settings = match Settings::load(&paths.settings_file) {
        Ok((s, status)) => {
            if let LoadStatus::Recovered { reason, backup } = status {
                let kept = backup
                    .map(|b| format!(" A copy was kept at {}.", b.display()))
                    .unwrap_or_default();
                notices.push(format!(
                    "settings.json had a problem and defaults were used ({reason}).{kept}"
                ));
            }
            s
        }
        Err(e) => {
            notices.push(e.to_string());
            Settings::default()
        }
    };
    let library = match Library::load(&paths.library_file) {
        Ok((l, status)) => {
            if let LoadStatus::Recovered { reason, backup } = status {
                let kept = backup
                    .map(|b| format!(" The unreadable data was kept at {}.", b.display()))
                    .unwrap_or_default();
                notices.push(format!("library.json had a problem ({reason}).{kept}"));
            }
            l
        }
        Err(e) => {
            notices.push(e.to_string());
            Library::default()
        }
    };
    let mut music = match MusicLibrary::load(&paths.music_file) {
        Ok((m, status)) => {
            if let LoadStatus::Recovered { reason, backup } = status {
                let kept = backup
                    .map(|b| format!(" The unreadable data was kept at {}.", b.display()))
                    .unwrap_or_default();
                notices.push(format!("music.json had a problem ({reason}).{kept}"));
            }
            m
        }
        Err(e) => {
            notices.push(e.to_string());
            MusicLibrary::default()
        }
    };
    music.refresh();

    let wake: WakeHook = Arc::new(Mutex::new(None));
    let (ipc_tx, ipc_rx) = unbounded::<String>();
    if let Some(listener) = listener {
        system::start_listener(listener, ipc_tx, Arc::clone(&wake));
    }

    let startup = Startup {
        paths,
        settings,
        library,
        music,
        notices,
        initial_uri,
        ipc_rx,
        wake,
    };

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([1040.0, 640.0])
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon.png"))
                    .expect("icon.png is a valid PNG"),
            ),
        ..Default::default()
    };
    eframe::run_native(
        title,
        options,
        Box::new(move |cc| {
            egui_extras::install_image_loaders(&cc.egui_ctx);
            Ok(Box::new(VibeDropApp::new(cc, startup)))
        }),
    )
}
