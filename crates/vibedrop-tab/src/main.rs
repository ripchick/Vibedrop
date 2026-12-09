//! Vibedrop Tab — lightweight standalone **Soundboard** edition.
//!
//! No music player, no music playlists, no music history, no unneeded modules (the `music` feature
//! is not even compiled in). Own information architecture: sound pads + sidebar + compact mode.
//!
//! Real functionality on the shared Vibedrop Core: soundboard library, categories, custom
//! collections, favorites, search, tags, global hotkeys, simultaneous playback, per-sound volume,
//! audio import + drag-and-drop, rename/delete, output/input device settings, per-app volume mixer.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use vibedrop::audio::engine::{DeviceConfig, Engine, Levels};
use vibedrop::edition::Edition;
use vibedrop::hotkeys::Hotkeys;
use vibedrop::library::{import_file, normalize_hotkey, ImportSource, Library, SoundEntry};
use vibedrop::paths::AppPaths;
use vibedrop::settings::Settings;
use vibedrop::soundboard::{
    all_categories, all_tags, visible_sounds, CompactMode, SoundFilter, SoundSort, SoundboardExt,
};
use vibedrop::volume_mixer::{platform_mixer, AudioSession, VolumeMixer};

use eframe::egui::{
    self, vec2, Align, Align2, Color32, FontId, Layout, Margin, Pos2, Rect, RichText, Rounding, Sense, Stroke,
};
use vibedrop::theme::{self, Icon};

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

#[derive(Default)]
struct PlayIndex {
    sounds: HashMap<String, (PathBuf, f32)>,
    gain: f32,
}

struct TabApp {
    paths: AppPaths,
    settings: Settings,
    library: Library,
    engine: Arc<Engine>,
    hotkeys: Option<Hotkeys>,
    play_index: Arc<Mutex<PlayIndex>>,
    query: String,
    filter: SoundFilter,
    sort: SoundSort,
    compact: CompactMode,
    show_settings: bool,
    show_mixer: bool,
    rename_id: Option<String>,
    rename_buf: String,
    hotkey_id: Option<String>,
    hotkey_buf: String,
    hotkey_error: Option<String>,
    tag_buf: String,
    status: String,
    output_devices: Vec<String>,
    input_devices: Vec<String>,
    mixer: Box<dyn VolumeMixer>,
    sessions: Vec<AudioSession>,
    dirty: bool,
}

enum PadAction {
    Play(SoundEntry),
    Favorite(String),
    StartRename(String, String),
    Delete(String),
    PromptHotkey(String),
    Volume(String, f32),
    Tag(String, String),
}

impl TabApp {
    fn new(cc: &eframe::CreationContext<'_>, paths: AppPaths, settings: Settings, library: Library) -> Self {
        let levels = Levels {
            master: settings.master_volume,
            main: settings.main_volume,
            mic: settings.mic_volume,
            mic_muted: settings.mic_muted,
            voice: settings.voice_volume,
        }
        .sanitized();
        let engine = Arc::new(Engine::start(
            DeviceConfig {
                main: settings.main_output.clone(),
                secondary: settings.secondary_output.clone(),
                secondary_enabled: settings.secondary_enabled,
                voice: settings.voice_input.clone(),
                voice_enabled: settings.voice_enabled,
            },
            levels,
        ));

        let play_index = Arc::new(Mutex::new(PlayIndex {
            sounds: HashMap::new(),
            gain: settings.default_sound_volume,
        }));
        let mut app = TabApp {
            paths,
            settings,
            library,
            engine,
            hotkeys: None,
            play_index: play_index.clone(),
            query: String::new(),
            filter: SoundFilter::All,
            sort: SoundSort::Name,
            compact: CompactMode::Off,
            show_settings: false,
            show_mixer: false,
            rename_id: None,
            rename_buf: String::new(),
            hotkey_id: None,
            hotkey_buf: String::new(),
            hotkey_error: None,
            tag_buf: String::new(),
            status: String::new(),
            output_devices: vibedrop::audio::engine::output_device_names(),
            input_devices: vibedrop::audio::engine::input_device_names(),
            mixer: platform_mixer(),
            sessions: Vec::new(),
            dirty: false,
        };

        match Hotkeys::new() {
            Ok(mut hk) => {
                let engine = app.engine.clone();
                let idx = play_index.clone();
                hk.start_listener(move |sound_id| {
                    let (path, gain) = {
                        let g = lock(&idx);
                        match g.sounds.get(sound_id) {
                            Some((p, v)) => (p.clone(), g.gain * *v),
                            None => return,
                        }
                    };
                    engine.play(
                        sound_id,
                        &path,
                        gain,
                        vibedrop::settings::RetriggerPolicy::Restart,
                        true,
                    );
                });
                app.hotkeys = Some(hk);
            }
            Err(e) => app.status = format!("Global hotkeys unavailable: {e}"),
        }
        app.rebuild_index();
        app.resync_hotkeys();
        app.apply_engine();
        let _ = cc;
        app
    }

    fn rebuild_index(&mut self) {
        let gain = self.settings.default_sound_volume;
        let mut g = lock(&self.play_index);
        g.sounds = self
            .library
            .entries
            .iter()
            .map(|e| (e.id.clone(), (e.path.clone(), e.volume)))
            .collect();
        g.gain = gain;
    }

    fn resync_hotkeys(&mut self) {
        if let Some(hk) = &mut self.hotkeys {
            let wanted: Vec<(String, String)> = self
                .library
                .entries
                .iter()
                .filter_map(|e| e.hotkey.clone().map(|h| (e.id.clone(), h)))
                .collect();
            let failures = hk.sync(&wanted);
            if !failures.is_empty() {
                self.status = format!("{} hotkey(s) could not be registered", failures.len());
            }
        }
    }

    fn apply_engine(&self) {
        self.engine.configure(DeviceConfig {
            main: self.settings.main_output.clone(),
            secondary: self.settings.secondary_output.clone(),
            secondary_enabled: self.settings.secondary_enabled,
            voice: self.settings.voice_input.clone(),
            voice_enabled: self.settings.voice_enabled,
        });
        self.engine.set_levels(
            Levels {
                master: self.settings.master_volume,
                main: self.settings.main_volume,
                mic: self.settings.mic_volume,
                mic_muted: self.settings.mic_muted,
                voice: self.settings.voice_volume,
            }
            .sanitized(),
        );
    }

    fn play(&self, e: &SoundEntry) {
        let gain = self.settings.default_sound_volume * e.volume;
        self.engine.play(
            &e.id,
            &e.path,
            gain,
            self.settings.retrigger,
            self.settings.allow_overlap,
        );
    }

    fn save_library(&self) {
        if let Err(e) = self.library.save(&self.paths.library_file) {
            tracing::warn!("save library failed: {e}");
        }
    }

    fn save_settings(&self) {
        if let Err(e) = self.settings.save(&self.paths.settings_file) {
            tracing::warn!("save settings failed: {e}");
        }
    }

    fn import_path(&mut self, src: &Path) {
        let managed = if self.settings.copy_on_import {
            Some(self.paths.sounds_dir.as_path())
        } else {
            None
        };
        match import_file(src, managed, ImportSource::Local) {
            Ok(entry) => {
                self.library.add_entry(entry);
                self.dirty = true;
                self.status = format!("Imported {}", src.display());
            }
            Err(e) => self.status = format!("Import failed: {e}"),
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        for p in dropped {
            self.import_path(&p);
        }
        if self.dirty {
            self.save_library();
            self.rebuild_index();
            self.resync_hotkeys();
            self.dirty = false;
        }
    }

    fn apply_pad_action(&mut self, a: PadAction) {
        match a {
            PadAction::Play(e) => self.play(&e),
            PadAction::Favorite(id) => {
                let _ = self.library.toggle_favorite(&id);
                self.dirty = true;
            }
            PadAction::StartRename(id, name) => {
                self.rename_id = Some(id);
                self.rename_buf = name;
            }
            PadAction::Delete(id) => {
                self.engine.stop(&id);
                let _ = self.library.remove(&id);
                self.dirty = true;
                self.rebuild_index();
                self.resync_hotkeys();
            }
            PadAction::PromptHotkey(id) => {
                let cur = self.library.get(&id).and_then(|e| e.hotkey.clone()).unwrap_or_default();
                self.hotkey_id = Some(id);
                self.hotkey_buf = cur;
                self.hotkey_error = None;
            }
            PadAction::Volume(id, v) => {
                let _ = self.library.set_volume(&id, v);
                self.dirty = true;
                self.rebuild_index();
            }
            PadAction::Tag(id, tag) => {
                let tag = tag.trim().to_lowercase();
                if let (false, Some(entry)) = (tag.is_empty(), self.library.get_mut(&id)) {
                    if !entry.tags.iter().any(|t| t == &tag) {
                        entry.tags.push(tag);
                        self.dirty = true;
                    }
                }
            }
        }
    }

    fn draw_rename_dialog(&mut self, ctx: &egui::Context) {
        let Some(rid) = self.rename_id.clone() else { return };
        let mut open = true;
        let mut commit = false;
        let mut cancel = false;
        egui::Window::new("Rename sound")
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.text_edit_singleline(&mut self.rename_buf);
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        commit = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        if commit {
            let _ = self.library.rename(&rid, &self.rename_buf);
            self.dirty = true;
            self.rename_id = None;
        } else if cancel || !open {
            self.rename_id = None;
        }
    }

    fn draw_hotkey_dialog(&mut self, ctx: &egui::Context) {
        let Some(hid) = self.hotkey_id.clone() else { return };
        let mut open = true;
        let mut commit = false;
        let mut clear = false;
        let mut cancel = false;
        egui::Window::new("Set hotkey")
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label("Canonical combination, e.g. Ctrl+Alt+K or F5.");
                ui.text_edit_singleline(&mut self.hotkey_buf);
                if let Some(e) = &self.hotkey_error {
                    ui.colored_label(egui::Color32::LIGHT_RED, e);
                }
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        commit = true;
                    }
                    if ui.button("Clear").clicked() {
                        clear = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        if commit {
            let text = self.hotkey_buf.trim();
            let value = if text.is_empty() { None } else { Some(text) };
            // validate before applying; reject conflicts (never silent)
            match value {
                Some(h) => match normalize_hotkey(h) {
                    Ok(norm) => match self.library.set_hotkey(&hid, Some(&norm)) {
                        Ok(_) => {
                            self.dirty = true;
                            self.hotkey_id = None;
                            self.hotkey_error = None;
                            self.resync_hotkeys();
                        }
                        Err(e) => self.hotkey_error = Some(e.to_string()),
                    },
                    Err(e) => self.hotkey_error = Some(e.to_string()),
                },
                None => match self.library.set_hotkey(&hid, None) {
                    Ok(_) => {
                        self.dirty = true;
                        self.hotkey_id = None;
                        self.hotkey_error = None;
                        self.resync_hotkeys();
                    }
                    Err(e) => self.hotkey_error = Some(e.to_string()),
                },
            }
        } else if clear {
            let _ = self.library.set_hotkey(&hid, None);
            self.dirty = true;
            self.hotkey_id = None;
            self.resync_hotkeys();
        } else if cancel || !open {
            self.hotkey_id = None;
            self.hotkey_error = None;
        }
    }
}

impl eframe::App for TabApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        theme::apply_tab(ctx);
        self.handle_dropped_files(ctx);

        let compact = !matches!(self.compact, CompactMode::Off);
        let ultra = matches!(self.compact, CompactMode::UltraCompact);

        // ---- Status strip -------------------------------------------------------------------
        egui::TopBottomPanel::bottom("status")
            .exact_height(30.0)
            .frame(
                egui::Frame::none()
                    .fill(theme::c_sidebar())
                    .inner_margin(Margin::symmetric(14.0, 6.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{} playing", self.engine.voice_count()))
                            .size(10.5)
                            .strong()
                            .color(theme::c_accent()),
                    );
                    ui.separator();
                    ui.label(RichText::new(&self.status).size(10.5).color(theme::c_text_dim()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{} sounds · drop files anywhere", self.library.entries.len()))
                                .size(10.0)
                                .color(theme::c_text_faint()),
                        );
                    });
                });
            });

        // ---- Sidebar ------------------------------------------------------------------------
        if !compact {
            egui::SidePanel::left("side")
                .exact_width(232.0)
                .resizable(false)
                .frame(
                    egui::Frame::none()
                        .fill(theme::c_sidebar())
                        .inner_margin(Margin::symmetric(12.0, 16.0)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
                        theme::brand_mark(ui.painter(), rect);
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.label(RichText::new("VibeDrop").size(17.0).strong().color(theme::c_text()));
                            ui.label(RichText::new("TAB").size(9.5).strong().color(theme::c_accent()));
                        });
                    });
                    ui.add_space(14.0);

                    egui::ScrollArea::vertical()
                        .id_salt("tab_sidebar")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if theme::nav_item(ui, Icon::Library, "All sounds", self.filter == SoundFilter::All, true)
                                .clicked()
                            {
                                self.filter = SoundFilter::All;
                            }
                            let fav_count = self.library.entries.iter().filter(|e| e.favorite).count();
                            if theme::nav_item(
                                ui,
                                Icon::Star,
                                &format!("Favorites ({fav_count})"),
                                self.filter == SoundFilter::Favorites,
                                true,
                            )
                            .clicked()
                            {
                                self.filter = SoundFilter::Favorites;
                            }

                            ui.add_space(14.0);
                            ui.label(
                                RichText::new(vibedrop::lang::t(&self.settings.language, "COLLECTIONS"))
                                    .size(9.5)
                                    .strong()
                                    .color(theme::c_text_faint()),
                            );
                            ui.add_space(2.0);
                            let collections = self.library.collections.clone();
                            if collections.is_empty() {
                                ui.label(
                                    RichText::new(vibedrop::lang::t(&self.settings.language, "No collections yet"))
                                        .size(10.5)
                                        .color(theme::c_text_faint()),
                                );
                            }
                            for collection in &collections {
                                if filter_row(
                                    ui,
                                    &format!("{}  ({})", truncate(&collection.name, 17), collection.sound_ids.len()),
                                    self.filter == SoundFilter::Collection(collection.id.clone()),
                                ) {
                                    self.filter = SoundFilter::Collection(collection.id.clone());
                                }
                            }
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(vibedrop::lang::t(&self.settings.language, "+  New collection"))
                                            .size(11.5)
                                            .color(theme::c_accent()),
                                    )
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE),
                                )
                                .clicked()
                            {
                                self.library.create_collection("Collection");
                                self.dirty = true;
                            }

                            ui.add_space(12.0);
                            ui.label(
                                RichText::new(vibedrop::lang::t(&self.settings.language, "CATEGORIES"))
                                    .size(9.5)
                                    .strong()
                                    .color(theme::c_text_faint()),
                            );
                            ui.add_space(2.0);
                            for category in all_categories(&self.library) {
                                let count = self.library.entries.iter().filter(|e| e.category == category).count();
                                if filter_row(
                                    ui,
                                    &format!("{}  ({count})", truncate(&category, 17)),
                                    self.filter == SoundFilter::Category(category.clone()),
                                ) {
                                    self.filter = SoundFilter::Category(category);
                                }
                            }

                            let tags = all_tags(&self.library);
                            if !tags.is_empty() {
                                ui.add_space(12.0);
                                ui.label(
                                    RichText::new(vibedrop::lang::t(&self.settings.language, "TAGS"))
                                        .size(9.5)
                                        .strong()
                                        .color(theme::c_text_faint()),
                                );
                                ui.add_space(2.0);
                                ui.horizontal_wrapped(|ui| {
                                    for tag in tags {
                                        let selected = self.filter == SoundFilter::Tag(tag.clone());
                                        if theme::pill_button(ui, &format!("#{tag}"), selected).clicked() {
                                            self.filter = SoundFilter::Tag(tag);
                                        }
                                    }
                                });
                            }
                        });
                });
        }

        // ---- Header -------------------------------------------------------------------------
        egui::TopBottomPanel::top("top")
            .exact_height(if compact { 78.0 } else { 104.0 })
            .frame(
                egui::Frame::none()
                    .fill(theme::c_bg())
                    .inner_margin(Margin::symmetric(20.0, 12.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(
                            RichText::new(vibedrop::lang::t(&self.settings.language, "Soundboard"))
                                .size(if compact { 18.0 } else { 23.0 })
                                .strong()
                                .color(theme::c_text()),
                        );
                        if !compact {
                            let shown = visible_sounds(&self.library, &self.filter, &self.query, self.sort).len();
                            ui.label(
                                RichText::new(format!("{shown} shown · {} total", self.library.entries.len()))
                                    .size(10.5)
                                    .color(theme::c_text_dim()),
                            );
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::icon_button(ui, Icon::Settings, 18.0, self.show_settings)
                            .on_hover_text(vibedrop::lang::t(&self.settings.language, "Device & playback settings"))
                            .clicked()
                        {
                            self.show_settings = !self.show_settings;
                            if self.show_settings {
                                self.show_mixer = false;
                            }
                        }
                        if theme::icon_button(ui, Icon::Volume, 18.0, self.show_mixer)
                            .on_hover_text(vibedrop::lang::t(&self.settings.language, "Per-app volume mixer"))
                            .clicked()
                        {
                            self.show_mixer = !self.show_mixer;
                            if self.show_mixer {
                                self.show_settings = false;
                                self.sessions = self.mixer.sessions();
                            }
                        }
                        ui.toggle_value(
                            &mut self.show_mixer,
                            RichText::new(vibedrop::lang::t(&self.settings.language, "Mixer")).size(11.5),
                        );
                        if theme::secondary_button(ui, vibedrop::lang::t(&self.settings.language, "Stop all")).clicked()
                        {
                            self.engine.stop_all();
                            self.status = "Stopped all sounds".to_string();
                        }
                        if theme::primary_button(ui, vibedrop::lang::t(&self.settings.language, "Add sounds")).clicked()
                        {
                            if let Some(files) = rfd_dialog() {
                                let mut added = 0;
                                for file in files {
                                    let before = self.library.entries.len();
                                    self.import_path(&file);
                                    if self.library.entries.len() > before {
                                        added += 1;
                                    }
                                }
                                if added > 0 {
                                    self.save_library();
                                    self.rebuild_index();
                                    self.resync_hotkeys();
                                    self.status = format!("Imported {added} sound(s)");
                                }
                            }
                        }
                        ui.add_space(4.0);
                        let compact_label = vibedrop::lang::t(
                            &self.settings.language,
                            match self.compact {
                                CompactMode::Off => "Compact",
                                CompactMode::Compact => "Compact: on",
                                CompactMode::UltraCompact => "Ultra",
                            },
                        );
                        if ui
                            .selectable_label(compact, compact_label)
                            .on_hover_text(vibedrop::lang::t(
                                &self.settings.language,
                                "Cycle compact / ultra-compact layout",
                            ))
                            .clicked()
                        {
                            self.compact = match self.compact {
                                CompactMode::Off => CompactMode::Compact,
                                CompactMode::Compact => CompactMode::UltraCompact,
                                CompactMode::UltraCompact => CompactMode::Off,
                            };
                        }
                    });
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    theme::inset().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (icon_rect, _) = ui.allocate_exact_size(vec2(15.0, 15.0), Sense::hover());
                            theme::paint_icon(
                                ui.painter(),
                                Icon::Search,
                                icon_rect.center(),
                                14.0,
                                theme::c_text_faint(),
                            );
                            ui.add(
                                egui::TextEdit::singleline(&mut self.query)
                                    .frame(false)
                                    .hint_text(vibedrop::lang::t(
                                        &self.settings.language,
                                        "Search sounds, tags, categories...",
                                    ))
                                    .desired_width(240.0),
                            );
                        });
                    });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(vibedrop::lang::t(&self.settings.language, "Master"))
                            .size(10.5)
                            .color(theme::c_text_dim()),
                    );
                    ui.scope(|ui| {
                        ui.spacing_mut().slider_width = 120.0;
                        if theme::volume_slider(ui, &mut self.settings.master_volume, true).changed() {
                            self.engine.set_master_volume(self.settings.master_volume);
                            self.dirty = true;
                        }
                    });
                    ui.add_space(8.0);
                    egui::ComboBox::from_id_salt("tab_sort")
                        .selected_text(vibedrop::lang::t(&self.settings.language, sort_label(self.sort)))
                        .width(130.0)
                        .show_ui(ui, |ui| {
                            for sort in [
                                SoundSort::Name,
                                SoundSort::AddedRecent,
                                SoundSort::AddedOldest,
                                SoundSort::Duration,
                                SoundSort::MostPlayed,
                                SoundSort::Category,
                            ] {
                                ui.selectable_value(
                                    &mut self.sort,
                                    sort,
                                    vibedrop::lang::t(&self.settings.language, sort_label(sort)),
                                );
                            }
                        });
                });
            });

        // ---- Right-hand panels --------------------------------------------------------------
        if self.show_mixer {
            egui::SidePanel::right("mixer")
                .default_width(280.0)
                .frame(
                    egui::Frame::none()
                        .fill(theme::c_sidebar())
                        .inner_margin(Margin::symmetric(14.0, 16.0)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(vibedrop::lang::t(&self.settings.language, "Volume mixer"))
                                .size(17.0)
                                .strong()
                                .color(theme::c_text()),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .small_button(vibedrop::lang::t(&self.settings.language, "Close"))
                                .clicked()
                            {
                                self.show_mixer = false;
                            }
                        });
                    });
                    ui.label(
                        RichText::new(self.mixer.backend_name())
                            .size(10.5)
                            .color(theme::c_text_faint()),
                    );
                    if ui
                        .small_button(vibedrop::lang::t(&self.settings.language, "Refresh sessions"))
                        .clicked()
                    {
                        self.sessions = self.mixer.sessions();
                    }
                    if self.sessions.is_empty() {
                        self.sessions = self.mixer.sessions();
                    }
                    let mut changes: Vec<(String, f32, bool)> = Vec::new();
                    egui::ScrollArea::vertical()
                        .id_salt("mixer_sessions")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for session in &mut self.sessions {
                                theme::frame_card().show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(
                                        RichText::new(if session.name.is_empty() {
                                            format!("Process {}", session.pid)
                                        } else {
                                            session.name.clone()
                                        })
                                        .size(12.0)
                                        .strong()
                                        .color(theme::c_text()),
                                    );
                                    if !session.process_alive {
                                        ui.label(
                                            RichText::new(vibedrop::lang::t(&self.settings.language, "process exited"))
                                                .size(9.5)
                                                .color(theme::c_text_faint()),
                                        );
                                    }
                                    if ui.checkbox(&mut session.muted, "Mute").changed() {
                                        changes.push((session.session_id.clone(), session.volume, session.muted));
                                    }
                                    if ui.add(egui::Slider::new(&mut session.volume, 0.0..=1.0)).changed() {
                                        changes.push((session.session_id.clone(), session.volume, session.muted));
                                    }
                                });
                            }
                        });
                    for (id, volume, muted) in changes {
                        let _ = self.mixer.set_session_volume(&id, volume);
                        let _ = self.mixer.set_session_muted(&id, muted);
                    }
                    if !self.mixer.is_supported() {
                        ui.label(
                            RichText::new(vibedrop::lang::t(
                                &self.settings.language,
                                "Per-app volume requires Windows (WASAPI).",
                            ))
                            .size(10.0)
                            .color(theme::c_text_faint()),
                        );
                    }
                });
        }

        if self.show_settings {
            egui::SidePanel::right("settings")
                .default_width(300.0)
                .frame(
                    egui::Frame::none()
                        .fill(theme::c_sidebar())
                        .inner_margin(Margin::symmetric(14.0, 16.0)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(vibedrop::lang::t(&self.settings.language, "Settings"))
                                .size(17.0)
                                .strong()
                                .color(theme::c_text()),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .small_button(vibedrop::lang::t(&self.settings.language, "Close"))
                                .clicked()
                            {
                                self.show_settings = false;
                            }
                        });
                    });
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical()
                        .id_salt("tab_settings")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            theme::frame_card().show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Language / Язык").size(11.0).color(theme::c_text_dim()));
                                    let current = if self.settings.language == "ru" {
                                        "Русский"
                                    } else {
                                        "English"
                                    };
                                    egui::ComboBox::from_id_salt("tab_language")
                                        .selected_text(current)
                                        .show_ui(ui, |ui| {
                                            if ui
                                                .selectable_value(
                                                    &mut self.settings.language,
                                                    "en".to_string(),
                                                    "English",
                                                )
                                                .changed()
                                            {
                                                self.dirty = true;
                                            }
                                            if ui
                                                .selectable_value(
                                                    &mut self.settings.language,
                                                    "ru".to_string(),
                                                    "Русский",
                                                )
                                                .changed()
                                            {
                                                self.dirty = true;
                                            }
                                        });
                                });
                            });
                            ui.add_space(8.0);
                            theme::frame_card().show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                theme::section_title(ui, vibedrop::lang::t(&self.settings.language, "AUDIO ROUTING"));
                                device_combo(
                                    ui,
                                    vibedrop::lang::t(&self.settings.language, "Output device"),
                                    &mut self.settings.main_output,
                                    &self.output_devices,
                                    &mut self.dirty,
                                    &self.settings.language,
                                );
                                device_combo(
                                    ui,
                                    vibedrop::lang::t(&self.settings.language, "Mic-route output"),
                                    &mut self.settings.secondary_output,
                                    &self.output_devices,
                                    &mut self.dirty,
                                    &self.settings.language,
                                );
                                ui.checkbox(
                                    &mut self.settings.secondary_enabled,
                                    vibedrop::lang::t(&self.settings.language, "Send sounds to the mic route"),
                                );
                                device_combo(
                                    ui,
                                    vibedrop::lang::t(&self.settings.language, "Input device"),
                                    &mut self.settings.voice_input,
                                    &self.input_devices,
                                    &mut self.dirty,
                                    &self.settings.language,
                                );
                                ui.checkbox(
                                    &mut self.settings.voice_enabled,
                                    vibedrop::lang::t(&self.settings.language, "Mix my microphone into the mic route"),
                                );
                                if ui
                                    .button(vibedrop::lang::t(&self.settings.language, "Rescan devices"))
                                    .clicked()
                                {
                                    self.engine.rescan_devices();
                                    self.output_devices = vibedrop::audio::engine::output_device_names();
                                    self.input_devices = vibedrop::audio::engine::input_device_names();
                                }
                            });
                            ui.add_space(8.0);
                            theme::frame_card().show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                theme::section_title(ui, vibedrop::lang::t(&self.settings.language, "PLAYBACK"));
                                ui.checkbox(
                                    &mut self.settings.copy_on_import,
                                    vibedrop::lang::t(&self.settings.language, "Copy imported files"),
                                );
                                ui.checkbox(
                                    &mut self.settings.allow_overlap,
                                    vibedrop::lang::t(&self.settings.language, "Allow simultaneous playback"),
                                );
                                ui.label(
                                    RichText::new(vibedrop::lang::t(
                                        &self.settings.language,
                                        "Default per-sound volume",
                                    ))
                                    .size(10.5)
                                    .color(theme::c_text_dim()),
                                );
                                ui.add(egui::Slider::new(&mut self.settings.default_sound_volume, 0.0..=1.0));
                            });
                        });
                    ui.add_space(6.0);
                    if ui
                        .button(vibedrop::lang::t(&self.settings.language, "Apply audio settings"))
                        .clicked()
                    {
                        self.apply_engine();
                        self.status = "Audio settings applied".to_string();
                    }
                });
        }

        // ---- Sound grid ---------------------------------------------------------------------
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(theme::c_bg())
                    .inner_margin(Margin::symmetric(20.0, 14.0)),
            )
            .show(ctx, |ui| {
                let ids: Vec<String> =
                    visible_sounds(&self.library, &self.filter, &self.query, self.sort)
                        .iter()
                        .map(|entry| entry.id.clone())
                        .collect();

                if ids.is_empty() {
                    ui.add_space(30.0);
                    theme::frame_card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.vertical_centered(|ui| {
                            ui.add_space(16.0);
                            ui.label(
                                RichText::new(vibedrop::lang::t(&self.settings.language, if self.query.is_empty() {
                                    "No sounds here yet"
                                } else {
                                    "Nothing matched your search"
                                }))
                                .size(20.0)
                                .strong()
                                .color(theme::c_text()),
                            );
                            ui.label(
                                RichText::new(
                                vibedrop::lang::t(
                                    &self.settings.language,
                                    "Drag audio files into the window or press Add sounds. Right-click a pad for rename, hotkey, volume and delete.",
                                ),
                                )
                                .size(11.5)
                                .color(theme::c_text_dim()),
                            );
                            ui.add_space(14.0);
                        });
                    });
                    return;
                }

                let mut actions: Vec<PadAction> = Vec::new();
                egui::ScrollArea::vertical()
                    .id_salt("pads_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
                        ui.horizontal_wrapped(|ui| {
                            for id in &ids {
                                let Some(entry) = self.library.get(id).cloned() else {
                                    continue;
                                };
                                let playing = self.engine.is_playing(&entry.id);
                                let resp = pad_tile(ui, &entry, playing, compact, ultra);
                                if resp.clicked() {
                                    actions.push(PadAction::Play(entry.clone()));
                                }
                                resp.context_menu(|ui| {
                                    if ui.button("Play").clicked() {
                                        actions.push(PadAction::Play(entry.clone()));
                                        ui.close_menu();
                                    }
                                    if ui
                                        .button(if entry.favorite {
                                            "Remove from favorites"
                                        } else {
                                            "Add to favorites"
                                        })
                                        .clicked()
                                    {
                                        actions.push(PadAction::Favorite(entry.id.clone()));
                                        ui.close_menu();
                                    }
                                    if ui.button("Rename...").clicked() {
                                        actions.push(PadAction::StartRename(
                                            entry.id.clone(),
                                            entry.name.clone(),
                                        ));
                                        ui.close_menu();
                                    }
                                    if ui.button("Change hotkey...").clicked() {
                                        actions.push(PadAction::PromptHotkey(entry.id.clone()));
                                        ui.close_menu();
                                    }
                                    ui.separator();
                                    if entry.tags.is_empty() {
                                        ui.label(
                                        RichText::new(vibedrop::lang::t(&self.settings.language, "No tags"))
                                                .size(10.0)
                                                .color(theme::c_text_faint()),
                                        );
                                    } else {
                                        ui.label(
                                            RichText::new(entry.tags.join("  "))
                                                .size(10.0)
                                                .color(theme::c_text_dim()),
                                        );
                                    }
                                    ui.horizontal(|ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.tag_buf)
                                                .hint_text("add tag")
                                                .desired_width(110.0),
                                        );
                                        if ui.small_button("Add").clicked() {
                                            let tag = self.tag_buf.trim().to_string();
                                            if !tag.is_empty() {
                                                actions.push(PadAction::Tag(
                                                    entry.id.clone(),
                                                    tag,
                                                ));
                                                self.tag_buf.clear();
                                            }
                                        }
                                    });
                                    ui.separator();
                                    let mut volume = entry.volume;
                                    if ui
                                        .add(egui::Slider::new(&mut volume, 0.0..=2.0).text("Volume"))
                                        .changed()
                                    {
                                        actions.push(PadAction::Volume(entry.id.clone(), volume));
                                    }
                                    if ui
                                        .button(RichText::new("Delete").color(theme::c_danger()))
                                        .clicked()
                                    {
                                        actions.push(PadAction::Delete(entry.id.clone()));
                                        ui.close_menu();
                                    }
                                });
                            }
                        });
                    });
                for action in actions {
                    self.apply_pad_action(action);
                }
            });

        self.draw_rename_dialog(ctx);
        self.draw_hotkey_dialog(ctx);

        if self.dirty {
            self.save_library();
            self.save_settings();
            self.rebuild_index();
            self.dirty = false;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

/// A painted, clickable sound pad. Right-click actions are attached by the caller.
fn pad_tile(ui: &mut egui::Ui, entry: &SoundEntry, playing: bool, compact: bool, ultra: bool) -> egui::Response {
    let size = if ultra {
        vec2(86.0, 68.0)
    } else if compact {
        vec2(118.0, 88.0)
    } else {
        vec2(154.0, 118.0)
    };
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = ui.rect_contains_pointer(rect) || resp.hovered();
    let rounding = Rounding::same(14.0);
    let fill = if playing {
        theme::c_accent_fill()
    } else if hovered {
        theme::c_card_hover()
    } else {
        theme::c_card()
    };
    let painter = ui.painter();
    painter.rect_filled(rect, rounding, fill);
    if playing || hovered {
        painter.rect_stroke(
            rect,
            rounding,
            Stroke::new(1.2_f32, if playing { theme::c_accent() } else { theme::c_border() }),
        );
    }

    let icon_center = if ultra {
        rect.left_top() + vec2(18.0, 18.0)
    } else {
        rect.left_top() + vec2(24.0, 26.0)
    };
    let icon_r = if ultra { 11.0 } else { 15.0 };
    painter.circle_filled(
        icon_center,
        icon_r,
        if playing {
            theme::c_accent()
        } else {
            theme::c_accent_fill()
        },
    );
    theme::paint_icon(
        painter,
        if playing { Icon::Pause } else { Icon::Play },
        icon_center,
        icon_r * 1.05,
        if playing { theme::c_bg() } else { theme::c_accent() },
    );

    if entry.favorite {
        theme::paint_icon(
            painter,
            Icon::Star,
            rect.right_top() + vec2(-16.0, 16.0),
            if ultra { 10.0 } else { 13.0 },
            theme::c_accent(),
        );
    }

    if ultra {
        painter.text(
            rect.center_bottom() - vec2(0.0, 12.0),
            Align2::CENTER_CENTER,
            truncate(&entry.name, 11),
            FontId::proportional(10.5),
            theme::c_text(),
        );
        return resp;
    }

    let name_y = rect.top() + if compact { 50.0 } else { 58.0 };
    painter.text(
        Pos2::new(rect.left() + 12.0, name_y),
        Align2::LEFT_TOP,
        truncate(&entry.name, if compact { 15 } else { 21 }),
        FontId::proportional(if compact { 11.5 } else { 13.0 }),
        theme::c_text(),
    );

    if !compact {
        let category = if entry.category.trim().is_empty() {
            "Uncategorized".to_string()
        } else {
            entry.category.clone()
        };
        painter.text(
            Pos2::new(rect.left() + 12.0, rect.bottom() - 22.0),
            Align2::LEFT_CENTER,
            truncate(&category, 18),
            FontId::proportional(9.5),
            theme::c_text_faint(),
        );
    }

    if let Some(hotkey) = entry.hotkey.as_deref().filter(|h| !h.is_empty()) {
        let label = truncate(hotkey, if compact { 9 } else { 14 });
        let width = label.chars().count() as f32 * 5.4 + 12.0;
        let chip = Rect::from_min_size(
            Pos2::new(rect.right() - width - 10.0, rect.bottom() - 31.0),
            vec2(width, 18.0),
        );
        if !compact {
            painter.rect_filled(chip, Rounding::same(9.0), theme::c_input_bg());
            painter.text(
                chip.center(),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(9.0),
                theme::c_text_dim(),
            );
        }
    }

    if hovered {
        painter.text(
            Pos2::new(
                rect.right() - 10.0,
                rect.top() + if entry.favorite { 32.0 } else { 18.0 },
            ),
            Align2::RIGHT_CENTER,
            "right-click",
            FontId::proportional(8.5),
            theme::c_text_faint(),
        );
    }
    resp
}

fn filter_row(ui: &mut egui::Ui, text: &str, selected: bool) -> bool {
    ui.add(
        egui::Button::new(RichText::new(text).size(11.5).color(if selected {
            theme::c_accent()
        } else {
            theme::c_text_dim()
        }))
        .fill(if selected {
            theme::c_accent_fill()
        } else {
            Color32::TRANSPARENT
        })
        .stroke(Stroke::NONE)
        .rounding(Rounding::same(8.0))
        .min_size(vec2(ui.available_width(), 26.0)),
    )
    .clicked()
}

fn sort_label(sort: SoundSort) -> &'static str {
    match sort {
        SoundSort::Name => "Name",
        SoundSort::AddedRecent => "Newest",
        SoundSort::AddedOldest => "Oldest",
        SoundSort::Duration => "Duration",
        SoundSort::MostPlayed => "Most played",
        SoundSort::Category => "Category",
    }
}

fn device_combo(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut Option<String>,
    devices: &[String],
    dirty: &mut bool,
    language: &str,
) {
    let cur = value
        .clone()
        .unwrap_or_else(|| vibedrop::lang::t(language, "System default").to_string());
    egui::ComboBox::from_label(label).selected_text(cur).show_ui(ui, |ui| {
        if ui
            .selectable_label(value.is_none(), vibedrop::lang::t(language, "System default"))
            .clicked()
        {
            *value = None;
            *dirty = true;
        }
        for d in devices {
            if ui.selectable_label(value.as_deref() == Some(d.as_str()), d).clicked() {
                *value = Some(d.clone());
                *dirty = true;
            }
        }
    });
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n.saturating_sub(1)).collect::<String>())
    }
}

#[cfg(not(target_os = "android"))]
fn rfd_dialog() -> Option<Vec<PathBuf>> {
    rfd::FileDialog::new()
        .add_filter("Audio & video", &["wav", "mp3", "mp4", "m4a", "mov"])
        .pick_files()
}

#[cfg(target_os = "android")]
fn rfd_dialog() -> Option<Vec<PathBuf>> {
    None
}

fn main() -> eframe::Result<()> {
    let edition = Edition::Tab;
    let mut notices = Vec::new();
    let paths = AppPaths::discover_for_edition(edition)
        .unwrap_or_else(|| AppPaths::from_root_edition(std::env::temp_dir().join("VibeDrop"), edition));
    if let Err(e) = paths.ensure_dirs() {
        notices.push(format!("could not create data dir: {e}"));
    }
    let _ = paths.migrate();
    let _ = notices;

    let settings = Settings::load(&paths.settings_file).map(|(s, _)| s).unwrap_or_default();
    let library = Library::load(&paths.library_file).map(|(l, _)| l).unwrap_or_default();

    let log_path = paths.logs_dir.join("vibedrop-tab.log");
    if let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(log_path) {
        let _ = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(Mutex::new(f))
            .try_init();
    }

    let title = edition.title().to_string();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title.clone())
            .with_inner_size([900.0, 600.0])
            .with_min_inner_size([420.0, 360.0])
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon.png"))
                    .expect("icon.png is a valid PNG"),
            ),
        ..Default::default()
    };
    eframe::run_native(
        &title,
        options,
        Box::new(move |cc| {
            egui_extras::install_image_loaders(&cc.egui_ctx);
            Ok(Box::new(TabApp::new(cc, paths, settings, library)))
        }),
    )
}
