//! Which graphics device the window ended up on.
//!
//! When there is no usable graphics card, wgpu draws with WARP — the software rasteriser that
//! ships with Windows. Everything looks the same, but every frame costs far more CPU than on a
//! real GPU, so the UI asks this module whether it should slow its animation rate down a little.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

static SOFTWARE: AtomicBool = AtomicBool::new(false);
static INFO: Mutex<Option<String>> = Mutex::new(None);

/// Remembers that the window is drawn by a software rasteriser (no graphics card).
pub fn set_software(value: bool) {
    SOFTWARE.store(value, Ordering::Relaxed);
}

/// Whether the window is drawn by a software rasteriser.
pub fn software() -> bool {
    SOFTWARE.load(Ordering::Relaxed)
}

/// Remembers a short human-readable description of the graphics device for the About dialog.
pub fn set_info(text: String) {
    if let Ok(mut guard) = INFO.lock() {
        *guard = Some(text);
    }
}

/// Description of the renderer and graphics adapter (empty until start-up finishes).
pub fn info() -> String {
    INFO.lock().ok().and_then(|g| g.clone()).unwrap_or_default()
}
