//! VibeDrop entry point: prepares data, makes sure only one instance runs, then opens the egui window.

// No console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use crossbeam_channel::unbounded;
use std::ffi::OsString;
use std::sync::{Arc, Mutex};
use vibedrop::app::{Startup, VibeDropApp};
use vibedrop::downloader;
use vibedrop::fsutil::LoadStatus;
use vibedrop::library::Library;
use vibedrop::music::MusicLibrary;
use vibedrop::paths::AppPaths;
use vibedrop::protocol::{command_uri, find_uri_arg, ControlCommand};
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
fn apply_windows_chrome() {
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
        let title: Vec<u16> = "VibeDrop".encode_utf16().chain(std::iter::once(0)).collect();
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

/// Which renderer to start with.
///
/// `VIBEDROP_RENDERER` can force one of them (`glow` = OpenGL, `wgpu` = Direct3D 12/Metal/
/// Vulkan). Without it VibeDrop checks on Windows whether wgpu can create a device: the check
/// also succeeds on the built-in WARP software rasteriser, so a machine without a working
/// graphics card still starts. If wgpu cannot run at all (very old Windows, no DX12), the
/// OpenGL renderer is used instead.
fn choose_renderer() -> eframe::Renderer {
    match std::env::var("VIBEDROP_RENDERER")
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "glow" | "opengl" | "gpu" => {
            vibedrop::render::set_software(false);
            vibedrop::render::set_info("OpenGL (glow)".to_string());
            return eframe::Renderer::Glow;
        }
        "wgpu" | "dx12" | "software" => {
            // Still find out whether this is the software rasteriser, so the UI can pace
            // itself accordingly.
            #[cfg(windows)]
            let _ = wgpu_is_usable();
            return eframe::Renderer::Wgpu;
        }
        _ => {}
    }

    #[cfg(windows)]
    if wgpu_is_usable() {
        return eframe::Renderer::Wgpu;
    }

    vibedrop::render::set_software(false);
    vibedrop::render::set_info("OpenGL (glow)".to_string());
    eframe::Renderer::Glow
}

/// Asks wgpu for an adapter and a device, exactly like the renderer will do later.
///
/// A missing graphics card is not a failure: Windows ships WARP, a software rasteriser that
/// reports itself as a CPU device, and wgpu happily uses it. Only a system without any DX12
/// adapter (or with a broken driver that cannot create a device) makes this return `false`.
#[cfg(windows)]
fn wgpu_is_usable() -> bool {
    use eframe::wgpu;

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::DX12,
        ..Default::default()
    });
    let adapter = match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: false,
        compatible_surface: None,
    })) {
        Some(adapter) => adapter,
        None => {
            tracing::warn!("wgpu: no adapter found; using the OpenGL renderer");
            return false;
        }
    };
    let info = adapter.get_info();
    let software = info.device_type == wgpu::DeviceType::Cpu;
    let device = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("VibeDrop start-up check"),
            required_limits: wgpu::Limits {
                max_texture_dimension_2d: 8192,
                ..Default::default()
            },
            ..Default::default()
        },
        None,
    ));
    match device {
        Ok(_) => {
            vibedrop::render::set_software(software);
            vibedrop::render::set_info(format!(
                "wgpu · {} ({:?}, {})",
                info.name,
                info.backend,
                if software { "software" } else { "hardware" }
            ));
            tracing::info!(
                "wgpu: using {} ({:?}, {})",
                info.name,
                info.device_type,
                if software {
                    "software rasteriser, no graphics card needed"
                } else {
                    "hardware"
                }
            );
            true
        }
        Err(e) => {
            vibedrop::render::set_software(false);
            tracing::warn!("wgpu: cannot create a device ({e}); using the OpenGL renderer");
            false
        }
    }
}

/// Shows a native error box, because in a release build there is no console to print to.
#[cfg(windows)]
fn show_startup_error(message: &str) {
    use std::os::windows::ffi::OsStrExt;
    use winapi::um::winuser::{MessageBoxW, MB_ICONERROR, MB_OK};

    let wide: Vec<u16> = std::ffi::OsStr::new(message)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let title: Vec<u16> = std::ffi::OsStr::new("VibeDrop")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

/// Turn a simple command line (`vibedrop play "My sound"`, `vibedrop stop`, etc.) into the same
/// internal link that browser protocol handlers use, so both paths share one implementation.
fn cli_command(args: &[OsString]) -> Option<String> {
    let parts: Vec<String> = args
        .iter()
        .filter_map(|a| a.to_str().map(str::to_string))
        .filter(|a| !a.starts_with('-'))
        .collect();
    let verb = parts.first()?.to_ascii_lowercase();
    let rest = &parts[1..];
    let command = match verb.as_str() {
        "play" | "sound" => {
            let name = rest.join(" ");
            if name.trim().is_empty() {
                return None;
            }
            ControlCommand::PlaySound(name)
        }
        "stop" => ControlCommand::Stop,
        "next" => ControlCommand::Next,
        "prev" | "previous" => ControlCommand::Previous,
        "mic" => ControlCommand::ToggleMic,
        "volume" => {
            let value: u32 = rest.first()?.parse().ok()?;
            if value > 100 {
                return None;
            }
            ControlCommand::Volume(value)
        }
        _ => return None,
    };
    Some(command_uri(&command))
}

fn main() -> eframe::Result<()> {
    #[cfg(windows)]
    apply_windows_chrome();
    let mut notices: Vec<String> = Vec::new();
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();

    let paths = if AppPaths::has_portable_flag(args.iter().cloned()) {
        let exe = std::env::current_exe().unwrap_or_default();
        AppPaths::from_root(AppPaths::portable_root(&exe))
    } else {
        match AppPaths::discover() {
            Some(p) => p,
            None => {
                notices.push("Could not find the per-user data folder; using a temporary folder instead.".to_string());
                AppPaths::from_root(std::env::temp_dir().join("VibeDrop"))
            }
        }
    };
    if let Err(e) = paths.ensure_dirs() {
        notices.push(format!("Could not create {}: {e}", paths.root().display()));
    }
    init_logging(&paths);

    // A browser starts a new process for every soundpad:// link, and the command line works the
    // same way: both are handed to the already running VibeDrop (or executed by the first one).
    let initial_uri = cli_command(&args).or_else(|| find_uri_arg(args));
    let listener = match system::acquire_instance(initial_uri.as_deref()) {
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

    #[cfg(windows)]
    let russian = startup_language_is_russian(&settings);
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

    let renderer = choose_renderer();
    tracing::info!("renderer: {renderer}");
    let mut options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("VibeDrop")
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([1040.0, 640.0])
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
                    .expect("icon.png is a valid PNG"),
            ),
        renderer,
        ..Default::default()
    };
    if vibedrop::render::software() {
        // WARP presents by waiting for the monitor, and that wait is busy CPU time. The
        // picture is drawn on the CPU anyway, so skipping the wait costs nothing visually.
        options.wgpu_options.present_mode = eframe::wgpu::PresentMode::AutoNoVsync;
        options.wgpu_options.desired_maximum_frame_latency = Some(1);
    }
    let result = eframe::run_native(
        "VibeDrop",
        options,
        Box::new(move |cc| Ok(Box::new(VibeDropApp::new(cc, startup)))),
    );
    if let Err(e) = &result {
        tracing::error!("could not open the window: {e}");
        #[cfg(windows)]
        show_startup_error(if russian {
            "VibeDrop не смог запустить графическую систему.\n\nОбновите драйвер видеокарты или запустите VibeDrop с переменной окружения VIBEDROP_RENDERER=glow.\n\nПодробности записаны в журнал vibedrop.log."
        } else {
            "VibeDrop could not start the graphics system.\n\nUpdate the graphics driver, or start VibeDrop with the environment variable VIBEDROP_RENDERER=glow.\n\nDetails were written to vibedrop.log."
        });
    }
    result
}

/// The start-up error box is shown before the UI exists, so it has to pick the language itself.
#[cfg(windows)]
fn startup_language_is_russian(settings: &Settings) -> bool {
    settings.language.trim() == "ru"
}
