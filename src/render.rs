//! Which graphics device the window ended up on.
//!
//! When there is no usable graphics card, wgpu draws with WARP — the software rasteriser that
//! ships with Windows. Everything looks the same, but every frame costs far more CPU than on a
//! real GPU, so the UI asks this module whether it should slow its animation rate down a little.

use std::sync::atomic::{AtomicBool, Ordering};

static SOFTWARE: AtomicBool = AtomicBool::new(false);

/// Remembers that the window is drawn by a software rasteriser (no graphics card).
pub fn set_software(value: bool) {
    SOFTWARE.store(value, Ordering::Relaxed);
}

/// Whether the window is drawn by a software rasteriser.
pub fn software() -> bool {
    SOFTWARE.load(Ordering::Relaxed)
}
