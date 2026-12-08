use eframe::egui::{self, Color32, FontFamily, FontId, Margin, Rounding, Stroke, TextStyle, Vec2};

use crate::models::ThemeMode;

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub dark_mode: bool,
    pub page_bg: Color32,
    pub sidebar_bg: Color32,
    pub header_bg: Color32,
    pub card_bg: Color32,
    pub card_alt_bg: Color32,
    pub card_stroke: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent_primary: Color32,
    pub accent_primary_text: Color32,
    pub accent_gold: Color32,
    pub accent_orange: Color32,
    pub accent_crimson: Color32,
    pub accent_green: Color32,
    pub accent_blue: Color32,
    pub accent_amber: Color32,
    pub sidebar_active_bg: Color32,
    pub sidebar_active_fg: Color32,
    pub sidebar_text: Color32,
    pub sidebar_muted: Color32,
    pub input_bg: Color32,
    pub pill_bg: Color32,
    pub divider: Color32,
}

pub fn palette(mode: ThemeMode) -> Palette {
    match mode {
        ThemeMode::Default => Palette {
            dark_mode: false,
            page_bg: Color32::from_rgb(0xF6, 0xF3, 0xEC),
            sidebar_bg: Color32::from_rgb(0x26, 0x20, 0x1D),
            header_bg: Color32::from_rgb(0xFC, 0xF9, 0xF2),
            card_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            card_alt_bg: Color32::from_rgb(0xF4, 0xED, 0xDE),
            card_stroke: Color32::from_rgb(0xE6, 0xDC, 0xCB),
            text_primary: Color32::from_rgb(0x1E, 0x19, 0x15),
            text_secondary: Color32::from_rgb(0x5B, 0x52, 0x47),
            text_muted: Color32::from_rgb(0x88, 0x7D, 0x70),
            accent_primary: Color32::from_rgb(0x2C, 0x26, 0x23),
            accent_primary_text: Color32::from_rgb(0xFB, 0xF7, 0xEE),
            accent_gold: Color32::from_rgb(0xC9, 0x97, 0x2C),
            accent_orange: Color32::from_rgb(0xD9, 0x6B, 0x18),
            accent_crimson: Color32::from_rgb(0xBA, 0x23, 0x23),
            accent_green: Color32::from_rgb(0x1B, 0x6B, 0x3A),
            accent_blue: Color32::from_rgb(0x1E, 0x54, 0x8F),
            accent_amber: Color32::from_rgb(0xA1, 0x62, 0x07),
            sidebar_active_bg: Color32::from_rgb(0xC9, 0x97, 0x2C),
            sidebar_active_fg: Color32::from_rgb(0x1C, 0x16, 0x11),
            sidebar_text: Color32::from_rgb(0xF2, 0xEC, 0xE2),
            sidebar_muted: Color32::from_rgb(0xA8, 0x9D, 0x8E),
            input_bg: Color32::from_rgb(0xFC, 0xFA, 0xF6),
            pill_bg: Color32::from_rgb(0xEE, 0xE6, 0xD5),
            divider: Color32::from_rgb(0xE6, 0xDD, 0xCD),
        },
        ThemeMode::Light => Palette {
            dark_mode: false,
            page_bg: Color32::from_rgb(0xF1, 0xF5, 0xF9),
            sidebar_bg: Color32::from_rgb(0x0F, 0x17, 0x2A),
            header_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            card_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            card_alt_bg: Color32::from_rgb(0xED, 0xF2, 0xF7),
            card_stroke: Color32::from_rgb(0xE2, 0xE8, 0xF0),
            text_primary: Color32::from_rgb(0x0F, 0x17, 0x2A),
            text_secondary: Color32::from_rgb(0x47, 0x55, 0x69),
            text_muted: Color32::from_rgb(0x64, 0x74, 0x8B),
            accent_primary: Color32::from_rgb(0x1E, 0x29, 0x3B),
            accent_primary_text: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            accent_gold: Color32::from_rgb(0xC9, 0x97, 0x2C),
            accent_orange: Color32::from_rgb(0xEA, 0x58, 0x0C),
            accent_crimson: Color32::from_rgb(0xDC, 0x26, 0x26),
            accent_green: Color32::from_rgb(0x15, 0x80, 0x3D),
            accent_blue: Color32::from_rgb(0x1D, 0x4E, 0xD8),
            accent_amber: Color32::from_rgb(0xB4, 0x53, 0x09),
            sidebar_active_bg: Color32::from_rgb(0xF8, 0xFA, 0xFC),
            sidebar_active_fg: Color32::from_rgb(0x0F, 0x17, 0x2A),
            sidebar_text: Color32::from_rgb(0xE2, 0xE8, 0xF0),
            sidebar_muted: Color32::from_rgb(0x94, 0xA3, 0xB8),
            input_bg: Color32::from_rgb(0xF8, 0xFA, 0xFC),
            pill_bg: Color32::from_rgb(0xE2, 0xE8, 0xF0),
            divider: Color32::from_rgb(0xE2, 0xE8, 0xF0),
        },
        ThemeMode::Amoled => Palette {
            dark_mode: true,
            page_bg: Color32::from_rgb(0x00, 0x00, 0x00),
            sidebar_bg: Color32::from_rgb(0x08, 0x08, 0x08),
            header_bg: Color32::from_rgb(0x0A, 0x0A, 0x0A),
            card_bg: Color32::from_rgb(0x11, 0x11, 0x11),
            card_alt_bg: Color32::from_rgb(0x18, 0x18, 0x18),
            card_stroke: Color32::from_rgb(0x26, 0x26, 0x26),
            text_primary: Color32::from_rgb(0xF5, 0xF5, 0xF5),
            text_secondary: Color32::from_rgb(0xB5, 0xB5, 0xB5),
            text_muted: Color32::from_rgb(0x82, 0x82, 0x82),
            accent_primary: Color32::from_rgb(0xE0, 0xAE, 0x3E),
            accent_primary_text: Color32::from_rgb(0x0A, 0x0A, 0x0A),
            accent_gold: Color32::from_rgb(0xE0, 0xAE, 0x3E),
            accent_orange: Color32::from_rgb(0xFB, 0x92, 0x3C),
            accent_crimson: Color32::from_rgb(0xEF, 0x44, 0x44),
            accent_green: Color32::from_rgb(0x4A, 0xDE, 0x80),
            accent_blue: Color32::from_rgb(0x60, 0xA5, 0xFA),
            accent_amber: Color32::from_rgb(0xFB, 0xBF, 0x24),
            sidebar_active_bg: Color32::from_rgb(0xE0, 0xAE, 0x3E),
            sidebar_active_fg: Color32::from_rgb(0x08, 0x08, 0x08),
            sidebar_text: Color32::from_rgb(0xEC, 0xEC, 0xEC),
            sidebar_muted: Color32::from_rgb(0x7A, 0x7A, 0x7A),
            input_bg: Color32::from_rgb(0x16, 0x16, 0x16),
            pill_bg: Color32::from_rgb(0x1F, 0x1F, 0x1F),
            divider: Color32::from_rgb(0x1E, 0x1E, 0x1E),
        },
    }
}

pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) {
    let p = palette(mode);
    let mut style = (*ctx.style()).clone();

    style.spacing.item_spacing = Vec2::new(10.0, 8.0);
    style.spacing.button_padding = Vec2::new(14.0, 8.0);
    style.spacing.window_margin = Margin::same(18.0);
    style.spacing.interact_size = Vec2::new(40.0, 32.0);
    style.spacing.scroll.bar_width = 8.0;

    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(20.0, FontFamily::Proportional),
    );
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(13.5, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(12.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(13.0, FontFamily::Monospace),
    );

    let mut visuals = if p.dark_mode {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.panel_fill = p.page_bg;
    visuals.window_fill = p.card_bg;
    visuals.window_stroke = Stroke::new(1.0_f32, p.card_stroke);
    visuals.window_rounding = Rounding::same(14.0);
    visuals.extreme_bg_color = p.input_bg;
    visuals.faint_bg_color = p.card_alt_bg;
    visuals.override_text_color = Some(p.text_primary);

    visuals.widgets.noninteractive.bg_fill = p.card_bg;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.card_stroke);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.noninteractive.rounding = Rounding::same(10.0);
    visuals.widgets.noninteractive.expansion = 0.0;

    visuals.widgets.inactive.bg_fill = p.pill_bg;
    visuals.widgets.inactive.weak_bg_fill = p.pill_bg;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.card_stroke);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.inactive.rounding = Rounding::same(10.0);
    visuals.widgets.inactive.expansion = 0.0;

    visuals.widgets.hovered.bg_fill = p.card_alt_bg;
    visuals.widgets.hovered.weak_bg_fill = p.card_alt_bg;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent_gold);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.hovered.rounding = Rounding::same(10.0);
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = p.accent_gold;
    visuals.widgets.active.weak_bg_fill = p.accent_gold;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent_gold);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, p.sidebar_active_fg);
    visuals.widgets.active.rounding = Rounding::same(10.0);
    visuals.widgets.active.expansion = 0.0;

    visuals.selection.bg_fill = p.accent_gold.gamma_multiply(0.35);
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent_gold);

    style.visuals = visuals;
    ctx.set_style(style);
}

#[cfg(target_os = "windows")]
pub fn apply_windows_titlebar_theme(mode: ThemeMode) -> bool {
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_CAPTION_COLOR: u32 = 35;
    const DWMWA_TEXT_COLOR: u32 = 36;

    #[link(name = "user32")]
    extern "system" {
        fn GetActiveWindow() -> isize;
        fn GetForegroundWindow() -> isize;
        fn SetWindowPos(
            hwnd: isize,
            hwnd_insert_after: isize,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
    }

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: isize,
            dw_attribute: u32,
            pv_attribute: *const core::ffi::c_void,
            cb_attribute: u32,
        ) -> i32;
    }

    fn colorref(c: Color32) -> u32 {
        (c.r() as u32) | ((c.g() as u32) << 8) | ((c.b() as u32) << 16)
    }

    unsafe {
        let mut hwnd = GetActiveWindow();
        if hwnd == 0 {
            hwnd = GetForegroundWindow();
        }
        if hwnd == 0 {
            return false;
        }
        let p = palette(mode);
        let is_dark: i32 = if mode == ThemeMode::Light { 0 } else { 1 };
        let caption = colorref(p.header_bg);
        let text = colorref(p.text_primary);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &is_dark as *const i32 as *const core::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            &caption as *const u32 as *const core::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TEXT_COLOR,
            &text as *const u32 as *const core::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        );
        // SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED
        let _ = SetWindowPos(hwnd, 0, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0004 | 0x0010 | 0x0020);
        true
    }
}

#[cfg(not(target_os = "windows"))]
pub fn apply_windows_titlebar_theme(_mode: ThemeMode) -> bool {
    true
}
