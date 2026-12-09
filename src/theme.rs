//! Central visual identity of VibeDrop: CLASSIC SOUNDBOARD (dark grey + blue).
//!
//! All colors live here. `apply` installs the palette into egui, and the helpers below draw
//! buttons, cards and icons that match it. Icons are painted with shapes (not font glyphs), so
//! they look the same on every machine and never turn into "tofu" boxes.

use eframe::egui::{
    self, epaint::Shadow, vec2, Align2, Color32, CursorIcon, FontData, FontDefinitions, FontFamily, FontId, Margin,
    Pos2, Rect, Response, RichText, Rounding, Sense, Shape, Stroke, TextStyle, Ui,
};

// ---- Palette ---------------------------------------------------------------------------------

/// The colour set the whole UI is drawn with. It can be changed at runtime
/// (Settings -> Appearance) without restarting the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub bg: Color32,
    pub card: Color32,
    pub card_hover: Color32,
    pub sidebar: Color32,
    pub input_bg: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_dim: Color32,
    pub accent_fill: Color32,
    pub accent_alt: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    pub danger: Color32,
    pub warning: Color32,
}

/// The VibeDrop hub identity: graphite surfaces and a restrained signal-green accent.
const DARK: Palette = Palette {
    bg: Color32::from_rgb(0x11, 0x15, 0x1A),
    card: Color32::from_rgb(0x1A, 0x20, 0x27),
    card_hover: Color32::from_rgb(0x22, 0x2A, 0x33),
    sidebar: Color32::from_rgb(0x15, 0x1B, 0x22),
    input_bg: Color32::from_rgb(0x0D, 0x12, 0x17),
    accent: Color32::from_rgb(0x70, 0xD6, 0x96),
    accent_hover: Color32::from_rgb(0x8A, 0xE6, 0xAA),
    accent_dim: Color32::from_rgb(0x39, 0x82, 0x58),
    accent_fill: Color32::from_rgb(0x1A, 0x32, 0x24),
    accent_alt: Color32::from_rgb(0x70, 0xC9, 0xD6),
    border: Color32::from_rgb(0x2B, 0x34, 0x3E),
    text: Color32::from_rgb(0xF0, 0xF3, 0xF5),
    text_dim: Color32::from_rgb(0xB4, 0xBE, 0xC6),
    text_faint: Color32::from_rgb(0x7F, 0x8D, 0x98),
    danger: Color32::from_rgb(0xFF, 0x6B, 0x6B),
    warning: Color32::from_rgb(0xFF, 0xD1, 0x66),
};

/// Deep blue-black surfaces with the same blue accent.
const MIDNIGHT: Palette = Palette {
    bg: Color32::from_rgb(0x10, 0x15, 0x20),
    card: Color32::from_rgb(0x18, 0x20, 0x2D),
    card_hover: Color32::from_rgb(0x21, 0x2B, 0x3A),
    sidebar: Color32::from_rgb(0x13, 0x1A, 0x27),
    input_bg: Color32::from_rgb(0x0C, 0x12, 0x1C),
    accent: Color32::from_rgb(0x73, 0xC9, 0xE8),
    accent_hover: Color32::from_rgb(0x94, 0xD9, 0xEF),
    accent_dim: Color32::from_rgb(0x3B, 0x78, 0x94),
    accent_fill: Color32::from_rgb(0x18, 0x2E, 0x3A),
    accent_alt: Color32::from_rgb(0x95, 0xA6, 0xFC),
    border: Color32::from_rgb(0x29, 0x34, 0x44),
    text: Color32::from_rgb(0xF2, 0xF5, 0xFA),
    text_dim: Color32::from_rgb(0xB4, 0xBE, 0xCE),
    text_faint: Color32::from_rgb(0x76, 0x82, 0x95),
    danger: Color32::from_rgb(0xFF, 0x6B, 0x6B),
    warning: Color32::from_rgb(0xFF, 0xD1, 0x66),
};

/// Vibedrop Music: near-black surfaces, warm amber accent (Yandex Music warmth) and a green
/// secondary accent (Spotify familiarity). This palette is used only by the Music edition.
const MUSIC: Palette = Palette {
    bg: Color32::from_rgb(0x0D, 0x0F, 0x12),
    card: Color32::from_rgb(0x17, 0x1A, 0x1E),
    card_hover: Color32::from_rgb(0x21, 0x25, 0x2A),
    sidebar: Color32::from_rgb(0x12, 0x15, 0x18),
    input_bg: Color32::from_rgb(0x0A, 0x0C, 0x0F),
    accent: Color32::from_rgb(0xF2, 0xBA, 0x52),
    accent_hover: Color32::from_rgb(0xFF, 0xD0, 0x77),
    accent_dim: Color32::from_rgb(0x8C, 0x67, 0x26),
    accent_fill: Color32::from_rgb(0x2E, 0x25, 0x16),
    accent_alt: Color32::from_rgb(0x77, 0xD9, 0xA4),
    border: Color32::from_rgb(0x2A, 0x2D, 0x31),
    text: Color32::from_rgb(0xF6, 0xF6, 0xF8),
    text_dim: Color32::from_rgb(0xAC, 0xAC, 0xB8),
    text_faint: Color32::from_rgb(0x70, 0x70, 0x7E),
    danger: Color32::from_rgb(0xFF, 0x6B, 0x6B),
    warning: Color32::from_rgb(0xFF, 0xD2, 0x4A),
};

/// Vibedrop Tab: deep midnight blue with a violet accent. Used only by the Tab edition.
const TAB: Palette = Palette {
    bg: Color32::from_rgb(0x0D, 0x11, 0x1A),
    card: Color32::from_rgb(0x16, 0x1C, 0x28),
    card_hover: Color32::from_rgb(0x20, 0x28, 0x36),
    sidebar: Color32::from_rgb(0x12, 0x17, 0x22),
    input_bg: Color32::from_rgb(0x0A, 0x0E, 0x16),
    accent: Color32::from_rgb(0xA4, 0x96, 0xF5),
    accent_hover: Color32::from_rgb(0xBB, 0xB0, 0xFF),
    accent_dim: Color32::from_rgb(0x5F, 0x55, 0x9A),
    accent_fill: Color32::from_rgb(0x25, 0x22, 0x39),
    accent_alt: Color32::from_rgb(0x70, 0xD0, 0xC2),
    border: Color32::from_rgb(0x2A, 0x31, 0x41),
    text: Color32::from_rgb(0xF1, 0xF4, 0xFB),
    text_dim: Color32::from_rgb(0xA9, 0xB4, 0xCB),
    text_faint: Color32::from_rgb(0x6C, 0x79, 0x93),
    danger: Color32::from_rgb(0xFF, 0x76, 0x86),
    warning: Color32::from_rgb(0xFF, 0xC9, 0x5C),
};

/// Light surfaces for bright rooms.
const LIGHT: Palette = Palette {
    bg: Color32::from_rgb(0xF2, 0xF2, 0xF2),
    card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    card_hover: Color32::from_rgb(0xE9, 0xEE, 0xF5),
    sidebar: Color32::from_rgb(0xEC, 0xEC, 0xEC),
    input_bg: Color32::from_rgb(0xF7, 0xF7, 0xF7),
    accent: Color32::from_rgb(0x0F, 0x76, 0xBD),
    accent_hover: Color32::from_rgb(0x1B, 0x8A, 0xD8),
    accent_dim: Color32::from_rgb(0x9A, 0xC9, 0xE8),
    accent_fill: Color32::from_rgb(0xDC, 0xEC, 0xFA),
    accent_alt: Color32::from_rgb(0x10, 0x8A, 0x74),
    border: Color32::from_rgb(0xD6, 0xD6, 0xD6),
    text: Color32::from_rgb(0x1A, 0x1A, 0x1A),
    text_dim: Color32::from_rgb(0x4A, 0x4A, 0x4A),
    text_faint: Color32::from_rgb(0x8A, 0x8A, 0x8A),
    danger: Color32::from_rgb(0xC4, 0x28, 0x28),
    warning: Color32::from_rgb(0xB2, 0x7A, 0x00),
};

static PALETTE: std::sync::RwLock<Palette> = std::sync::RwLock::new(DARK);

/// The palette currently in use.
pub fn palette() -> Palette {
    *PALETTE.read().unwrap_or_else(|e| e.into_inner())
}

/// Replace the palette (called when the user changes the appearance settings).
pub fn set_palette(p: Palette) {
    *PALETTE.write().unwrap_or_else(|e| e.into_inner()) = p;
}

/// Corner radius currently in use.
static CORNER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(8);

pub fn corner() -> f32 {
    CORNER.load(std::sync::atomic::Ordering::Relaxed) as f32
}

pub fn set_corner(radius: f32) {
    CORNER.store(radius.clamp(0.0, 24.0) as u32, std::sync::atomic::Ordering::Relaxed);
}

pub fn c_bg() -> Color32 {
    palette().bg
}
pub fn c_card() -> Color32 {
    palette().card
}
pub fn c_card_hover() -> Color32 {
    palette().card_hover
}
pub fn c_sidebar() -> Color32 {
    palette().sidebar
}
pub fn c_input_bg() -> Color32 {
    palette().input_bg
}
pub fn c_accent() -> Color32 {
    palette().accent
}
pub fn c_accent_hover() -> Color32 {
    palette().accent_hover
}
pub fn c_accent_dim() -> Color32 {
    palette().accent_dim
}
pub fn c_accent_fill() -> Color32 {
    palette().accent_fill
}
pub fn c_accent_alt() -> Color32 {
    palette().accent_alt
}
pub fn c_border() -> Color32 {
    palette().border
}
pub fn c_text() -> Color32 {
    palette().text
}
pub fn c_text_dim() -> Color32 {
    palette().text_dim
}
pub fn c_text_faint() -> Color32 {
    palette().text_faint
}
pub fn c_danger() -> Color32 {
    palette().danger
}
pub fn c_warning() -> Color32 {
    palette().warning
}

/// Parse a `#RRGGBB` colour string.
pub fn parse_color(text: &str) -> Option<Color32> {
    let t = text.trim();
    let hex = t.strip_prefix('#')?;
    let value = u32::from_str_radix(hex, 16).ok()?;
    match hex.len() {
        6 => Some(Color32::from_rgb(
            ((value >> 16) & 0xFF) as u8,
            ((value >> 8) & 0xFF) as u8,
            (value & 0xFF) as u8,
        )),
        3 => {
            let r = ((value >> 8) & 0xF) as u8;
            let g = ((value >> 4) & 0xF) as u8;
            let b = (value & 0xF) as u8;
            Some(Color32::from_rgb(r * 17, g * 17, b * 17))
        }
        _ => None,
    }
}

/// The colour a custom accent is mixed with (darker variant of the accent).
fn dim_of(accent: Color32) -> Color32 {
    Color32::from_rgb(
        (accent.r() as f32 * 0.68) as u8,
        (accent.g() as f32 * 0.68) as u8,
        (accent.b() as f32 * 0.68) as u8,
    )
}

fn hover_of(accent: Color32) -> Color32 {
    Color32::from_rgb(
        (accent.r() as f32 * 1.25).min(255.0) as u8,
        (accent.g() as f32 * 1.25).min(255.0) as u8,
        (accent.b() as f32 * 1.25).min(255.0) as u8,
    )
}

fn fill_of(accent: Color32) -> Color32 {
    Color32::from_rgb(
        (accent.r() as f32 * 0.22) as u8,
        (accent.g() as f32 * 0.22) as u8,
        (accent.b() as f32 * 0.22) as u8,
    )
}

/// Build the palette from the user's appearance settings.
pub fn palette_for(settings: &crate::settings::ThemeSettings) -> Palette {
    let mut p = match settings.variant.as_str() {
        "midnight" => MIDNIGHT,
        "light" => LIGHT,
        _ => DARK,
    };
    if let Some(custom) = parse_color(&settings.accent) {
        p.accent = custom;
        p.accent_hover = hover_of(custom);
        p.accent_dim = dim_of(custom);
        p.accent_fill = fill_of(custom);
    }
    p
}
// ---- egui style ------------------------------------------------------------------------------

/// Install the VibeDrop look into an egui context. Call once at start-up.
pub fn apply(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.dark_mode = true;
    v.panel_fill = palette().bg;
    v.window_fill = palette().card;
    v.extreme_bg_color = palette().input_bg;
    v.faint_bg_color = palette().card;
    v.code_bg_color = palette().card_hover;
    v.window_stroke = Stroke::new(1.0_f32, c_border());
    v.window_rounding = Rounding::same(8.0);
    v.menu_rounding = Rounding::same(6.0);
    v.window_shadow = Shadow {
        offset: vec2(0.0, 16.0),
        blur: 38.0,
        spread: 0.0,
        color: Color32::from_black_alpha(205),
    };
    v.popup_shadow = Shadow {
        offset: vec2(0.0, 9.0),
        blur: 24.0,
        spread: 0.0,
        color: Color32::from_black_alpha(175),
    };
    v.selection.bg_fill = c_accent_dim();
    v.selection.stroke = Stroke::new(1.0_f32, c_accent());
    v.hyperlink_color = c_accent();
    v.slider_trailing_fill = true;

    let r = Rounding::same(corner());

    v.widgets.noninteractive.bg_fill = c_card();
    v.widgets.noninteractive.weak_bg_fill = c_card();
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, c_border());
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, c_text());
    v.widgets.noninteractive.rounding = r;

    v.widgets.inactive.bg_fill = c_input_bg();
    v.widgets.inactive.weak_bg_fill = c_card_hover();
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, c_border());
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, c_text());
    v.widgets.inactive.rounding = r;

    v.widgets.hovered.bg_fill = c_card_hover();
    v.widgets.hovered.weak_bg_fill = c_accent_fill();
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, c_accent_dim());
    v.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, c_accent());
    v.widgets.hovered.rounding = r;

    v.widgets.active.bg_fill = c_accent_fill();
    v.widgets.active.weak_bg_fill = c_accent_fill();
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, c_accent());
    v.widgets.active.fg_stroke = Stroke::new(2.0_f32, c_accent());
    v.widgets.active.rounding = r;

    v.widgets.open.bg_fill = c_card_hover();
    v.widgets.open.weak_bg_fill = c_card_hover();
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, c_accent_dim());
    v.widgets.open.fg_stroke = Stroke::new(1.0_f32, c_text());
    v.widgets.open.rounding = r;

    ctx.set_visuals(v);

    // Fluent look: use the system UI font (Segoe UI on Windows) when available.
    load_system_font(ctx);

    ctx.style_mut(|s| {
        let font = font_scale();
        s.spacing.item_spacing = vec2(9.0, 8.0);
        s.spacing.button_padding = vec2(12.0, 7.0);
        s.spacing.interact_size.y = 32.0;
        s.spacing.window_margin = Margin::same(18.0);
        s.spacing.slider_width = 150.0;
        s.spacing.combo_width = 190.0;
        s.text_styles = [
            (TextStyle::Heading, FontId::new(font + 10.0, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(font, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(font - 0.25, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(font - 2.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(font - 1.0, FontFamily::Monospace)),
        ]
        .into();
    });
}

/// The base font size the user chose.
static FONT_SCALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(150);

pub fn font_scale() -> f32 {
    FONT_SCALE.load(std::sync::atomic::Ordering::Relaxed) as f32 / 10.0
}

pub fn set_font_scale(size: f32) {
    FONT_SCALE.store(
        (size.clamp(12.0, 20.0) * 10.0) as u32,
        std::sync::atomic::Ordering::Relaxed,
    );
}

/// Apply the user's appearance settings: palette, corner radius and font size.
pub fn apply_settings(ctx: &egui::Context, settings: &crate::settings::ThemeSettings) {
    set_palette(palette_for(settings));
    set_corner(settings.corner_radius);
    set_font_scale(settings.font_scale);
    apply(ctx);
}

/// Install the Music edition identity (near-black + amber).
pub fn apply_music(ctx: &egui::Context) {
    set_palette(MUSIC);
    set_corner(12.0);
    set_font_scale(15.0);
    apply(ctx);
}

/// Install the Tab edition identity (midnight blue + violet).
pub fn apply_tab(ctx: &egui::Context) {
    set_palette(TAB);
    set_corner(14.0);
    set_font_scale(15.0);
    apply(ctx);
}

// ---- Frames ----------------------------------------------------------------------------------

/// Fluent look: prefer the system UI font (Segoe UI on Windows). Falls back silently.
fn load_system_font(ctx: &egui::Context) {
    if !cfg!(target_os = "windows") {
        return;
    }
    static SYSTEM_FONT: std::sync::OnceLock<Option<&'static [u8]>> = std::sync::OnceLock::new();
    let bytes = SYSTEM_FONT.get_or_init(|| {
        let path = std::path::Path::new(r"C:\Windows\Fonts\segoeui.ttf");
        std::fs::read(path)
            .ok()
            .map(|bytes| Box::leak(bytes.into_boxed_slice()) as &'static [u8])
    });
    let Some(bytes) = bytes else {
        return;
    };
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("segoe".to_owned(), FontData::from_static(bytes));
    if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
        family.insert(0, "segoe".to_owned());
    }
    ctx.set_fonts(fonts);
}

/// A rounded card with a thin border.
pub fn frame_card() -> egui::Frame {
    egui::Frame::none()
        .fill(c_card())
        .stroke(Stroke::new(1.0_f32, c_border()))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(14.0, 10.0))
}

/// A sound row card: quietly tinted while it is playing.
pub fn sound_card(playing: bool) -> egui::Frame {
    egui::Frame::none()
        .fill(if playing { c_accent_fill() } else { Color32::TRANSPARENT })
        .stroke(Stroke::new(
            1.0_f32,
            if playing { c_accent_dim() } else { Color32::TRANSPARENT },
        ))
        .rounding(Rounding::same(4.0))
        .inner_margin(Margin::symmetric(12.0, 8.0))
}

/// A sound tile card: loudly tinted while it is playing.
pub fn tile_card(playing: bool) -> egui::Frame {
    egui::Frame::none()
        .fill(if playing { c_accent_fill() } else { c_card() })
        .stroke(Stroke::new(
            1.0_f32,
            if playing { c_accent() } else { Color32::TRANSPARENT },
        ))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(13.0, 10.0))
}

/// A right-hand control-deck card.
pub fn deck_card() -> egui::Frame {
    egui::Frame::none()
        .fill(c_card())
        .stroke(Stroke::new(1.0_f32, c_border().gamma_multiply(0.55)))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(14.0, 11.0))
}

/// A soft inset field used for search and filters.
pub fn inset() -> egui::Frame {
    egui::Frame::none()
        .fill(c_input_bg())
        .stroke(Stroke::new(1.0_f32, c_border()))
        .rounding(Rounding::same(4.0))
        .inner_margin(Margin::symmetric(13.0, 7.0))
}

/// Smaller section title used inside the settings page.
pub fn section_title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(13.0).strong().color(c_accent()));
}

// ---- Text buttons ----------------------------------------------------------------------------

/// Filled amber call-to-action button.
pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(c_bg()).strong())
            .fill(c_accent())
            .stroke(Stroke::NONE)
            .rounding(Rounding::same(6.0)),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}

/// Outlined neutral button.
pub fn secondary_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(c_text()))
            .fill(c_card_hover())
            .stroke(Stroke::new(1.0_f32, c_border()))
            .rounding(Rounding::same(6.0)),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}

/// Red-tinted button for destructive actions.
pub fn danger_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(c_danger()).strong())
            .fill(Color32::from_rgb(0x3B, 0x1B, 0x1B))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x6B, 0x2B, 0x2B)))
            .rounding(Rounding::same(6.0)),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}

/// Pill-shaped label that can be clicked (used for hotkeys).
pub fn chip(ui: &mut Ui, text: &str, color: Color32, filled: bool) -> Response {
    let fill = if filled { c_accent_fill() } else { Color32::TRANSPARENT };
    let border = if filled { color } else { c_border() };
    ui.add(
        egui::Button::new(RichText::new(text).size(12.5).color(color))
            .fill(fill)
            .stroke(Stroke::new(1.0_f32, border))
            .rounding(Rounding::same(9.0))
            .min_size(vec2(0.0, 26.0)),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}

/// Compact volume slider with an opaque black handle.
///
/// egui paints a slider handle with the current widget's `bg_fill`; on a dark panel the default
/// translucent-looking handle let the blue track show through. Scoped visuals keep every other
/// widget unchanged while the handle becomes solid black with a light rim.
pub fn volume_slider(ui: &mut Ui, value: &mut f32, enabled: bool) -> Response {
    ui.scope(|ui| {
        let w = &mut ui.style_mut().visuals.widgets;
        w.inactive.bg_fill = Color32::from_rgb(0x0A, 0x0A, 0x0A);
        w.inactive.fg_stroke = Stroke::new(1.4_f32, c_text_dim());
        w.hovered.bg_fill = Color32::BLACK;
        w.hovered.fg_stroke = Stroke::new(1.6_f32, c_accent());
        w.active.bg_fill = Color32::BLACK;
        w.active.fg_stroke = Stroke::new(2.0_f32, c_accent());
        ui.add_enabled(enabled, egui::Slider::new(value, 0.0..=1.0).show_value(false))
    })
    .inner
}

// ---- Icons -----------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Play,
    Stop,
    Pause,
    Star,
    StarOutline,
    Library,
    History,
    Settings,
    Volume,
    Search,
    Quit,
    /// Headphones (listen device).
    Headphones,
    /// Microphone.
    Mic,
    /// "Add" / plus.
    Plus,
    /// Home / category.
    Home,
    /// Stop-all square.
    StopAll,
    /// Undo / reload.
    Reload,
    /// Wrench / settings shortcut.
    Wrench,
    /// Music note (Music section).
    Music,
    /// Previous track.
    Previous,
    /// Next track.
    Next,
    /// Shuffle / crossed arrows.
    Shuffle,
    /// Repeat / loop.
    Repeat,
    /// Repeat one track.
    RepeatOne,
    /// Playback queue.
    Queue,
}

fn star_points(c: Pos2, outer: f32) -> Vec<Pos2> {
    (0..10)
        .map(|i| {
            let angle = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
            let radius = if i % 2 == 0 { outer } else { outer * 0.42 };
            Pos2::new(c.x + radius * angle.cos(), c.y + radius * angle.sin())
        })
        .collect()
}

/// Paint an icon centered at `c`; `s` is the nominal icon size in points.
pub fn paint_icon(p: &egui::Painter, icon: Icon, c: Pos2, s: f32, color: Color32) {
    let stroke = Stroke::new((s * 0.09).max(1.4), color);
    match icon {
        Icon::Play => {
            p.add(Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - s * 0.26, c.y - s * 0.38),
                    Pos2::new(c.x - s * 0.26, c.y + s * 0.38),
                    Pos2::new(c.x + s * 0.40, c.y),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Stop => {
            let r = Rect::from_center_size(c, vec2(s * 0.58, s * 0.58));
            p.rect_filled(r, Rounding::same(s * 0.08), color);
        }
        Icon::Star | Icon::StarOutline => {
            let pts = star_points(c, s * 0.5);
            if icon == Icon::Star {
                for i in 0..10 {
                    p.add(Shape::convex_polygon(
                        vec![c, pts[i], pts[(i + 1) % 10]],
                        color,
                        Stroke::NONE,
                    ));
                }
            }
            p.add(Shape::closed_line(pts, stroke));
        }
        Icon::Library => {
            let cell = s * 0.34;
            let gap = s * 0.10;
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let center = Pos2::new(c.x + dx * (cell + gap) / 2.0, c.y + dy * (cell + gap) / 2.0);
                p.rect_filled(
                    Rect::from_center_size(center, vec2(cell, cell)),
                    Rounding::same(s * 0.07),
                    color,
                );
            }
        }
        Icon::History => {
            p.circle_stroke(c, s * 0.42, stroke);
            p.add(Shape::line_segment([c, Pos2::new(c.x, c.y - s * 0.26)], stroke));
            p.add(Shape::line_segment(
                [c, Pos2::new(c.x + s * 0.20, c.y + s * 0.10)],
                stroke,
            ));
        }
        Icon::Settings => {
            let half = s * 0.42;
            for (dy, knob) in [(-0.27, -0.18), (0.0, 0.20), (0.27, -0.05)] {
                let y = c.y + dy * s;
                p.add(Shape::line_segment(
                    [Pos2::new(c.x - half, y), Pos2::new(c.x + half, y)],
                    stroke,
                ));
                p.circle_filled(Pos2::new(c.x + knob * s, y), s * 0.09, color);
            }
        }
        Icon::Volume => {
            p.rect_filled(
                Rect::from_min_max(
                    Pos2::new(c.x - s * 0.40, c.y - s * 0.15),
                    Pos2::new(c.x - s * 0.14, c.y + s * 0.15),
                ),
                Rounding::same(s * 0.04),
                color,
            );
            p.add(Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - s * 0.14, c.y - s * 0.15),
                    Pos2::new(c.x + s * 0.10, c.y - s * 0.38),
                    Pos2::new(c.x + s * 0.10, c.y + s * 0.38),
                    Pos2::new(c.x - s * 0.14, c.y + s * 0.15),
                ],
                color,
                Stroke::NONE,
            ));
            let arc: Vec<Pos2> = (-4..=4)
                .map(|i| {
                    let a = i as f32 * 0.14;
                    Pos2::new(c.x + s * 0.12 + s * 0.26 * a.cos(), c.y + s * 0.26 * a.sin())
                })
                .collect();
            p.add(Shape::line(arc, stroke));
        }
        Icon::Quit => {
            p.circle_stroke(c, s * 0.38, stroke);
            p.add(Shape::line_segment(
                [Pos2::new(c.x, c.y - s * 0.46), Pos2::new(c.x, c.y - s * 0.08)],
                Stroke::new(stroke.width + 0.6, color),
            ));
        }
        Icon::Search => {
            let center = Pos2::new(c.x - s * 0.08, c.y - s * 0.08);
            p.circle_stroke(center, s * 0.28, stroke);
            p.add(Shape::line_segment(
                [
                    Pos2::new(center.x + s * 0.20, center.y + s * 0.20),
                    Pos2::new(c.x + s * 0.38, c.y + s * 0.38),
                ],
                Stroke::new(stroke.width + 0.5, color),
            ));
        }
        Icon::Pause => {
            let h = s * 0.34;
            let w = s * 0.11;
            p.rect_filled(
                Rect::from_center_size(Pos2::new(c.x - s * 0.16, c.y), vec2(w, h * 2.0)),
                Rounding::same(s * 0.03),
                color,
            );
            p.rect_filled(
                Rect::from_center_size(Pos2::new(c.x + s * 0.16, c.y), vec2(w, h * 2.0)),
                Rounding::same(s * 0.03),
                color,
            );
        }
        Icon::Headphones => {
            p.circle_stroke(c, s * 0.40, stroke);
            p.rect_filled(
                Rect::from_center_size(Pos2::new(c.x - s * 0.30, c.y + s * 0.12), vec2(s * 0.16, s * 0.26)),
                Rounding::same(s * 0.05),
                color,
            );
            p.rect_filled(
                Rect::from_center_size(Pos2::new(c.x + s * 0.30, c.y + s * 0.12), vec2(s * 0.16, s * 0.26)),
                Rounding::same(s * 0.05),
                color,
            );
        }
        Icon::Mic => {
            p.rect_filled(
                Rect::from_center_size(Pos2::new(c.x, c.y - s * 0.10), vec2(s * 0.24, s * 0.42)),
                Rounding::same(s * 0.12),
                color,
            );
            let arc = (-3..=3)
                .map(|i| {
                    let a = i as f32 * 0.28;
                    Pos2::new(c.x + a * s * 0.34, c.y + s * 0.16 + a * a * s * 0.06)
                })
                .collect::<Vec<_>>();
            p.add(Shape::line(arc, stroke));
            p.add(Shape::line_segment(
                [Pos2::new(c.x, c.y + s * 0.30), Pos2::new(c.x, c.y + s * 0.42)],
                stroke,
            ));
        }
        Icon::Plus => {
            p.add(Shape::line_segment(
                [Pos2::new(c.x - s * 0.34, c.y), Pos2::new(c.x + s * 0.34, c.y)],
                stroke,
            ));
            p.add(Shape::line_segment(
                [Pos2::new(c.x, c.y - s * 0.34), Pos2::new(c.x, c.y + s * 0.34)],
                stroke,
            ));
        }
        Icon::Home => {
            p.add(Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - s * 0.40, c.y + s * 0.02),
                    Pos2::new(c.x, c.y - s * 0.34),
                    Pos2::new(c.x + s * 0.40, c.y + s * 0.02),
                ],
                color,
                Stroke::NONE,
            ));
            p.rect_filled(
                Rect::from_center_size(Pos2::new(c.x, c.y + s * 0.20), vec2(s * 0.54, s * 0.34)),
                Rounding::same(s * 0.05),
                color,
            );
        }
        Icon::StopAll => {
            p.rect_filled(
                Rect::from_center_size(c, vec2(s * 0.52, s * 0.52)),
                Rounding::same(s * 0.06),
                color,
            );
        }
        Icon::Reload => {
            let arc = (0..=10)
                .map(|i| {
                    let a = i as f32 * 0.42 - 1.2;
                    Pos2::new(c.x + a.cos() * s * 0.30, c.y + a.sin() * s * 0.30)
                })
                .collect::<Vec<_>>();
            p.add(Shape::line(arc, stroke));
            p.add(Shape::convex_polygon(
                vec![
                    Pos2::new(c.x + s * 0.16, c.y - s * 0.44),
                    Pos2::new(c.x + s * 0.40, c.y - s * 0.20),
                    Pos2::new(c.x + s * 0.10, c.y - s * 0.16),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Wrench => {
            p.add(Shape::line_segment(
                [
                    Pos2::new(c.x - s * 0.30, c.y + s * 0.30),
                    Pos2::new(c.x + s * 0.16, c.y - s * 0.16),
                ],
                stroke,
            ));
            p.circle_stroke(Pos2::new(c.x + s * 0.22, c.y - s * 0.22), s * 0.20, stroke);
        }
        Icon::Music => {
            // Stem with a filled note head and a small flag.
            p.add(Shape::line_segment(
                [
                    Pos2::new(c.x + s * 0.10, c.y + s * 0.16),
                    Pos2::new(c.x + s * 0.10, c.y - s * 0.40),
                ],
                stroke,
            ));
            p.add(Shape::convex_polygon(
                vec![
                    Pos2::new(c.x + s * 0.10, c.y - s * 0.40),
                    Pos2::new(c.x + s * 0.38, c.y - s * 0.28),
                    Pos2::new(c.x + s * 0.36, c.y - s * 0.04),
                    Pos2::new(c.x + s * 0.10, c.y - s * 0.14),
                ],
                color,
                Stroke::NONE,
            ));
            p.circle_filled(Pos2::new(c.x - s * 0.10, c.y + s * 0.24), s * 0.17, color);
        }
        Icon::Previous => {
            let h = s * 0.34;
            for dx in [-0.16, 0.12] {
                p.add(Shape::convex_polygon(
                    vec![
                        Pos2::new(c.x + dx * s + s * 0.16, c.y - h),
                        Pos2::new(c.x + dx * s + s * 0.16, c.y + h),
                        Pos2::new(c.x + dx * s - s * 0.10, c.y),
                    ],
                    color,
                    Stroke::NONE,
                ));
            }
            p.rect_filled(
                Rect::from_center_size(Pos2::new(c.x - s * 0.36, c.y), vec2(s * 0.08, h * 2.0)),
                Rounding::same(s * 0.03),
                color,
            );
        }
        Icon::Next => {
            let h = s * 0.34;
            for dx in [-0.12, 0.16] {
                p.add(Shape::convex_polygon(
                    vec![
                        Pos2::new(c.x + dx * s - s * 0.16, c.y - h),
                        Pos2::new(c.x + dx * s - s * 0.16, c.y + h),
                        Pos2::new(c.x + dx * s + s * 0.10, c.y),
                    ],
                    color,
                    Stroke::NONE,
                ));
            }
            p.rect_filled(
                Rect::from_center_size(Pos2::new(c.x + s * 0.36, c.y), vec2(s * 0.08, h * 2.0)),
                Rounding::same(s * 0.03),
                color,
            );
        }
        Icon::Shuffle => {
            let (a, b) = (
                Pos2::new(c.x - s * 0.38, c.y + s * 0.22),
                Pos2::new(c.x + s * 0.38, c.y - s * 0.22),
            );
            let (d, e) = (
                Pos2::new(c.x - s * 0.38, c.y - s * 0.22),
                Pos2::new(c.x + s * 0.38, c.y + s * 0.22),
            );
            p.add(Shape::line_segment([a, b], stroke));
            p.add(Shape::line_segment([d, e], stroke));
            for (tip, dir) in [(b, -1.0_f32), (e, 1.0_f32)] {
                p.add(Shape::convex_polygon(
                    vec![
                        tip + vec2(-s * 0.12, -s * 0.14 * dir),
                        tip + vec2(-s * 0.12, s * 0.14 * dir),
                        tip + vec2(s * 0.06, 0.0),
                    ],
                    color,
                    Stroke::NONE,
                ));
            }
        }
        Icon::Repeat | Icon::RepeatOne => {
            let r = Rect::from_center_size(c, vec2(s * 0.72, s * 0.50));
            p.rect_stroke(r, Rounding::same(s * 0.12), stroke);
            p.add(Shape::convex_polygon(
                vec![
                    Pos2::new(c.x + s * 0.14, c.y - s * 0.38),
                    Pos2::new(c.x + s * 0.40, c.y - s * 0.25),
                    Pos2::new(c.x + s * 0.14, c.y - s * 0.12),
                ],
                color,
                Stroke::NONE,
            ));
            if icon == Icon::RepeatOne {
                p.text(c, Align2::CENTER_CENTER, "1", FontId::proportional(s * 0.30), color);
            }
        }
        Icon::Queue => {
            for dy in [-0.26_f32, 0.0, 0.26] {
                let y = c.y + s * dy;
                p.circle_filled(Pos2::new(c.x - s * 0.38, y), s * 0.06, color);
                p.add(Shape::line_segment(
                    [Pos2::new(c.x - s * 0.20, y), Pos2::new(c.x + s * 0.40, y)],
                    stroke,
                ));
            }
        }
    }
}

/// Brand mark for the rail: the VibeDrop pulse on a rounded accent tile.
pub fn brand_mark(p: &egui::Painter, rect: Rect) {
    p.rect_filled(rect, Rounding::same(rect.width() * 0.32), c_accent());
    let w = rect.width();
    let h = rect.height();
    // A single heartbeat line, drawn as a stroked polyline.
    let pts = [
        (-0.42, 0.02),
        (-0.26, 0.02),
        (-0.14, -0.30),
        (0.02, 0.34),
        (0.16, -0.12),
        (0.26, 0.02),
        (0.42, 0.02),
    ];
    let line: Vec<Pos2> = pts
        .iter()
        .map(|(x, y)| Pos2::new(rect.center().x + x * w, rect.center().y + y * h))
        .collect();
    p.add(Shape::line(line, Stroke::new((w * 0.085).max(1.8), Color32::WHITE)));
}

/// Rail navigation button with icon and tiny label.
pub fn rail_button(ui: &mut Ui, icon: Icon, label: &str, selected: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(68.0, 66.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let p = ui.painter();
        if selected {
            p.rect_filled(rect, Rounding::same(7.0), c_accent_fill());
            p.rect_stroke(rect, Rounding::same(7.0), Stroke::new(1.0_f32, c_accent_dim()));
        } else if hovered {
            p.rect_filled(rect, Rounding::same(7.0), c_card());
        }
        let color = if selected {
            c_accent()
        } else if hovered {
            c_text()
        } else {
            c_text_dim()
        };
        paint_icon(p, icon, Pos2::new(rect.center().x, rect.top() + 24.0), 20.0, color);
        p.text(
            Pos2::new(rect.center().x, rect.bottom() - 8.0),
            Align2::CENTER_BOTTOM,
            label,
            FontId::new(9.5, FontFamily::Proportional),
            color,
        );
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// A flat toolbar button with an icon and a tiny caption (soundboard style).
pub fn toolbar_button(ui: &mut Ui, icon: Icon, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        if hovered {
            ui.painter().rect_filled(rect, Rounding::same(6.0), c_card_hover());
        }
        let color = if hovered { c_accent() } else { c_text_dim() };
        paint_icon(ui.painter(), icon, rect.center(), 18.0, color);
    }
    resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip)
}

/// Flat, square icon button. `active` tints it with the accent color.
pub fn icon_button(ui: &mut Ui, icon: Icon, size: f32, active: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size + 10.0, size + 10.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        if hovered {
            ui.painter().rect_filled(rect, Rounding::same(8.0), c_card_hover());
        }
        let color = if active {
            c_accent()
        } else if hovered {
            c_text()
        } else {
            c_text_dim()
        };
        paint_icon(ui.painter(), icon, rect.center(), size, color);
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Round button with an icon. `primary` = solid accent circle, otherwise outlined.
pub fn round_button(ui: &mut Ui, icon: Icon, diameter: f32, primary: bool, enabled: bool) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(diameter, diameter), sense);
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered() && enabled;
        let (bg, fg, stroke) = if !enabled {
            (c_card_hover(), c_text_faint(), Stroke::new(1.0_f32, c_border()))
        } else if primary {
            (
                if hovered { c_accent_hover() } else { c_accent() },
                c_bg(),
                Stroke::NONE,
            )
        } else {
            (
                if hovered { c_accent_fill() } else { c_card_hover() },
                c_accent(),
                Stroke::new(1.0_f32, if hovered { c_accent() } else { c_border() }),
            )
        };
        ui.painter().circle(rect.center(), diameter / 2.0, bg, stroke);
        paint_icon(ui.painter(), icon, rect.center(), diameter * 0.5, fg);
    }
    if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// Sidebar navigation row. `show_label` = false draws only the icon.
pub fn nav_item(ui: &mut Ui, icon: Icon, label: &str, selected: bool, show_label: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let p = ui.painter();
        if selected {
            p.rect_filled(rect, Rounding::same(6.0), c_accent_fill());
            p.rect_filled(
                Rect::from_min_max(
                    Pos2::new(rect.left(), rect.top() + 9.0),
                    Pos2::new(rect.left() + 3.0, rect.bottom() - 9.0),
                ),
                Rounding::same(2.0),
                c_accent(),
            );
        } else if hovered {
            p.rect_filled(rect, Rounding::same(6.0), c_card());
        }
        let color = if selected {
            c_accent()
        } else if hovered {
            c_text()
        } else {
            c_text_dim()
        };
        let icon_x = if show_label {
            rect.left() + 24.0
        } else {
            rect.center().x
        };
        paint_icon(p, icon, Pos2::new(icon_x, rect.center().y), 20.0, color);
        if show_label {
            p.text(
                Pos2::new(rect.left() + 48.0, rect.center().y),
                Align2::LEFT_CENTER,
                label,
                FontId::new(15.0, FontFamily::Proportional),
                color,
            );
        }
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Top-bar navigation pill. Selected pills get a quiet accent wash and border.
pub fn nav_pill(ui: &mut Ui, icon: Icon, label: &str, selected: bool) -> Response {
    let text_width = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::new(14.5, FontFamily::Proportional), c_text())
        .rect
        .width();
    let (rect, resp) = ui.allocate_exact_size(vec2(text_width + 58.0, 42.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let p = ui.painter();
        if selected {
            p.rect_filled(rect, Rounding::same(6.0), c_accent_fill());
            p.rect_stroke(rect, Rounding::same(6.0), Stroke::new(1.0_f32, c_accent_dim()));
        } else if hovered {
            p.rect_filled(rect, Rounding::same(6.0), c_card());
        }
        let color = if selected {
            c_accent()
        } else if hovered {
            c_text()
        } else {
            c_text_dim()
        };
        paint_icon(p, icon, Pos2::new(rect.left() + 21.0, rect.center().y), 17.0, color);
        p.text(
            Pos2::new(rect.left() + 37.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::new(14.5, FontFamily::Proportional),
            color,
        );
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

// ---- Formatting helpers ----------------------------------------------------------------------

/// `m:ss` for a number of seconds.
pub fn fmt_time(secs: f64) -> String {
    let total = if secs.is_finite() && secs > 0.0 {
        secs.round() as u64
    } else {
        0
    };
    format!("{}:{:02}", total / 60, total % 60)
}

/// Rough "5 min ago" text for a unix timestamp.
pub fn fmt_ago(now: u64, then: u64) -> String {
    let d = now.saturating_sub(then);
    match d {
        0..=4 => "just now".to_string(),
        5..=59 => format!("{d} s ago"),
        60..=3599 => format!("{} min ago", d / 60),
        3600..=86399 => format!("{} h ago", d / 3600),
        _ => format!("{} d ago", d / 86400),
    }
}

/// Render an album/track cover. Uses real cover art (`url` may be `http(s)`, a local file, or a
/// `data:`/`file:` URI). When no cover is available, draws a tasteful placeholder — **never a
/// fabricated image**. Requires `egui_extras::install_image_loaders`.
pub fn cover(ui: &mut Ui, url: Option<&str>, size: f32) -> Response {
    let size = size.max(8.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let r = Rounding::same((size * 0.10).clamp(4.0, 12.0));
    match resolve_cover_uri(url).as_deref() {
        Some(u) => {
            // If the loader has already failed (offline CDN, corrupt file), show the neutral
            // placeholder instead of egui's red broken-image glyph.
            if ui
                .ctx()
                .try_load_image(u, egui::load::SizeHint::Size(size as u32, size as u32))
                .is_err()
            {
                paint_cover_placeholder(ui.painter(), rect, r);
            } else {
                // paint a placeholder backdrop first, then the image
                ui.painter().rect_filled(rect, r, c_card());
                let img = egui::Image::from_uri(u).max_width(size).max_height(size).rounding(r);
                ui.put(rect, img);
            }
        }
        None => paint_cover_placeholder(ui.painter(), rect, r),
    }
    resp
}

/// Rounded placeholder when there is no cover.
pub fn paint_cover_placeholder(p: &egui::Painter, rect: Rect, r: Rounding) {
    p.rect_filled(rect, r, c_card_hover());
    p.rect_stroke(rect, r, Stroke::new(1.0_f32, c_border()));
    paint_icon(p, Icon::Music, rect.center(), rect.width() * 0.42, c_text_faint());
}

/// Big cover card for home/playlist/album pages.
pub fn cover_card(ui: &mut Ui, url: Option<&str>, size: f32, title: &str, subtitle: &str) -> Response {
    ui.vertical(|ui| {
        ui.set_width(size);
        cover(ui, url, size);
        ui.add_space(6.0);
        ui.label(
            RichText::new(truncate_str(title, 22))
                .size(13.5)
                .strong()
                .color(c_text()),
        );
        ui.label(RichText::new(truncate_str(subtitle, 26)).size(11.5).color(c_text_dim()));
    })
    .response
}

fn truncate_str(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n.saturating_sub(1)).collect::<String>())
    }
}

/// Turn a stored cover reference into something `egui_extras` can load.
///
/// `cover_url` may already be an `http(s)://`, `file://` or `data:` URI, but imported/local music
/// often stores a bare Windows path. A bare path is converted to a proper `file://` URI when the
/// file exists; anything else is passed through unchanged (the loader then fails gracefully and
/// the placeholder is shown).
pub fn resolve_cover_uri(url: Option<&str>) -> Option<String> {
    let text = url?.trim();
    if text.is_empty() {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("data:")
        || lower.starts_with("file:")
        || lower.starts_with("bytes:")
    {
        return Some(text.to_string());
    }
    let path = std::path::Path::new(text);
    if path.is_file() {
        if let Ok(uri) = url::Url::from_file_path(path) {
            return Some(uri.to_string());
        }
        return None;
    }
    // A bare reference that is not an existing file is not loadable; let the caller draw the
    // neutral placeholder instead of egui's broken-image icon.
    None
}

/// Paint a smooth vertical two-colour gradient (used by the Music hero banner).
pub fn gradient_rect(ui: &Ui, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::epaint::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    ui.painter().add(Shape::mesh(mesh));
}

/// Rounded filter chip (used for search modes, library tabs, categories).
pub fn pill_button(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let (fill, stroke, fg) = if selected {
        (c_accent(), Stroke::NONE, c_bg())
    } else {
        (Color32::TRANSPARENT, Stroke::new(1.0_f32, c_border()), c_text_dim())
    };
    ui.add(
        egui::Button::new(RichText::new(text).size(13.0).color(fg).strong())
            .fill(fill)
            .stroke(stroke)
            .rounding(Rounding::same(10.0))
            .min_size(vec2(0.0, 30.0)),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}

/// A large, clickable album card: rounded cover art, title, subtitle and a play badge on hover.
///
/// Returns the click response for the whole card. The cover is real when `url` resolves to an
/// image and a neutral placeholder otherwise — no artwork is ever invented.
pub fn album_tile(ui: &mut Ui, url: Option<&str>, title: &str, subtitle: &str, size: f32, playing: bool) -> Response {
    let pad = 8.0;
    let card_size = vec2(size + pad * 2.0, size + pad * 2.0 + 42.0);
    let (rect, resp) = ui.allocate_exact_size(card_size, Sense::click());
    let hovered = ui.rect_contains_pointer(rect) || resp.hovered();
    if hovered || playing {
        let fill = if playing { c_accent_fill() } else { c_card_hover() };
        ui.painter().rect_filled(rect, Rounding::same(6.0), fill);
    }
    let art = Rect::from_min_size(rect.min + vec2(pad, pad), vec2(size, size));
    let rounding = Rounding::same(10.0);
    match resolve_cover_uri(url) {
        Some(uri) => {
            ui.painter().rect_filled(art, rounding, c_card());
            ui.put(
                art,
                egui::Image::from_uri(uri)
                    .max_width(size)
                    .max_height(size)
                    .rounding(rounding),
            );
        }
        None => paint_cover_placeholder(ui.painter(), art, rounding),
    }
    let painter = ui.painter();
    painter.text(
        rect.min + vec2(pad + 2.0, size + pad * 2.0 + 2.0),
        Align2::LEFT_TOP,
        truncate_str(title, 24),
        FontId::proportional(13.5_f32),
        c_text(),
    );
    painter.text(
        rect.min + vec2(pad + 2.0, size + pad * 2.0 + 21.0),
        Align2::LEFT_TOP,
        truncate_str(subtitle, 28),
        FontId::proportional(11.5_f32),
        c_text_dim(),
    );
    if hovered {
        let badge = Pos2::new(art.right() - 20.0, art.bottom() - 20.0);
        painter.circle_filled(badge, 16.0, c_accent());
        painter.add(Shape::convex_polygon(
            vec![
                badge + vec2(-4.0, -7.0),
                badge + vec2(8.0, 0.0),
                badge + vec2(-4.0, 7.0),
            ],
            c_bg(),
            Stroke::NONE,
        ));
    }
    resp
}

/// Top-centre position for the "music island" on the current monitor.
pub fn top_center_position(ctx: &egui::Context, width: f32) -> Option<Pos2> {
    let monitor = ctx.input(|i| i.viewport().monitor_size)?;
    if monitor.x <= 1.0 || monitor.y <= 1.0 {
        return None;
    }
    Some(Pos2::new(((monitor.x - width) * 0.5).max(0.0), 0.0))
}

/// Borderless, transparent, always-on-top helper window used by the music island and the mini
/// player. It is hidden from the taskbar so it behaves like an overlay instead of a second app.
pub fn overlay_viewport(
    title: &str,
    width: f32,
    height: f32,
    position: Option<Pos2>,
    always_on_top: bool,
) -> egui::ViewportBuilder {
    let mut builder = egui::ViewportBuilder::default()
        .with_title(title)
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_taskbar(false)
        .with_inner_size([width, height])
        .with_min_inner_size([width, height])
        .with_clamp_size_to_monitor_size(false);
    if always_on_top {
        builder = builder.with_always_on_top();
    }
    if let Some(pos) = position {
        builder = builder.with_position(pos);
    }
    builder
}
