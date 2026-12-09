# Local eframe patch

This is the eframe 0.29.1 crate used by the workspace, vendored to carry one Windows OpenGL fix.

`src/native/glow_integration.rs` preserves transparency when creating explicitly transparent
child viewports on Windows instead of sending them through `glutin_winit::finalize_window`, which
can clear the native transparency flag on some GL configurations. The change follows upstream
egui commit [`7aa7f84`](https://github.com/emilk/egui/commit/7aa7f84) (eframe 0.36.2).
