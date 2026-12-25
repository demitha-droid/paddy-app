use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr;
use std::sync::{Arc, Mutex};

use eframe::egui::{
    self, Align2, Color32, ColorImage, FontId, Pos2, Rect, Sense, TextureHandle, TextureOptions,
    Vec2,
};

type Hdc = *mut c_void;
type Hgdiobj = *mut c_void;
type Hbitmap = *mut c_void;
type Hfont = *mut c_void;

const BI_RGB: u32 = 0;
const DIB_RGB_COLORS: u32 = 0;
const TRANSPARENT: i32 = 1;
const FW_NORMAL: i32 = 400;
const FW_SEMIBOLD: i32 = 600;
const FW_BOLD: i32 = 700;
const DEFAULT_CHARSET: u32 = 1;
const CLEARTYPE_QUALITY: u32 = 5;

const DT_LEFT: u32 = 0x0000;
const DT_WORDBREAK: u32 = 0x0010;
const DT_SINGLELINE: u32 = 0x0020;
const DT_CALCRECT: u32 = 0x0400;
const DT_NOPREFIX: u32 = 0x0800;
const DT_END_ELLIPSIS: u32 = 0x8000;

#[repr(C)]
struct BitmapInfoHeader {
    bi_size: u32,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: u32,
    bi_size_image: u32,
    bi_xpels_per_meter: i32,
    bi_ypels_per_meter: i32,
    bi_clr_used: u32,
    bi_clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    bmi_header: BitmapInfoHeader,
    bmi_colors: [u32; 1],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct WinRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: Hdc) -> Hdc;
    fn DeleteDC(hdc: Hdc) -> i32;
    fn SelectObject(hdc: Hdc, h: Hgdiobj) -> Hgdiobj;
    fn DeleteObject(ho: Hgdiobj) -> i32;
    fn SetBkMode(hdc: Hdc, mode: i32) -> i32;
    fn SetTextColor(hdc: Hdc, color: u32) -> u32;
    fn CreateFontW(
        c_height: i32,
        c_width: i32,
        c_escapement: i32,
        c_orientation: i32,
        c_weight: i32,
        b_italic: u32,
        b_underline: u32,
        b_strike_out: u32,
        i_char_set: u32,
        i_out_precision: u32,
        i_clip_precision: u32,
        i_quality: u32,
        i_pitch_and_family: u32,
        psz_face_name: *const u16,
    ) -> Hfont;
    fn CreateDIBSection(
        hdc: Hdc,
        pbmi: *const BitmapInfo,
        usage: u32,
        ppv_bits: *mut *mut c_void,
        h_section: *mut c_void,
        offset: u32,
    ) -> Hbitmap;
}

#[link(name = "user32")]
extern "system" {
    fn DrawTextW(hdc: Hdc, lpch_text: *const u16, cch_text: i32, lprc: *mut WinRect, format: u32)
        -> i32;
}

struct DcGuard(Hdc);
impl Drop for DcGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                DeleteDC(self.0);
            }
        }
    }
}

struct ObjGuard(Hgdiobj);
impl Drop for ObjGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                DeleteObject(self.0);
            }
        }
    }
}

pub fn has_sinhala(text: &str) -> bool {
    text.chars().any(|c| ('\u{0D80}'..='\u{0DFF}').contains(&c))
}

#[derive(Hash, PartialEq, Eq, Clone)]
struct CacheKey {
    text: String,
    size_q: u32,
    bold: bool,
    mono: bool,
    max_w_q: u32,
    truncate: bool,
    ppp_q: u32,
}

#[derive(Clone)]
struct CachedGlyph {
    texture: TextureHandle,
    logical_size: Vec2,
}

#[derive(Default, Clone)]
struct GlyphCache {
    map: Arc<Mutex<HashMap<CacheKey, CachedGlyph>>>,
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn to_wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn snap_pos(pos: Pos2, ppp: f32) -> Pos2 {
    Pos2::new((pos.x * ppp).round() / ppp, (pos.y * ppp).round() / ppp)
}

/// Rasterizes UI text (English, numbers, and complex-script Sinhala) via Windows GDI
/// hinted `CLEARTYPE_QUALITY` (`Segoe UI` / `Nirmala UI` / `Consolas`) into a 1:1 physical-pixel
/// alpha mask so every character, number, and Sinhala ligature renders razor-sharp on Full HD displays.
pub fn rasterize_white_alpha(
    text: &str,
    px_height: i32,
    bold: bool,
    mono: bool,
    max_width_px: i32,
    truncate: bool,
) -> Option<(usize, usize, Vec<Color32>)> {
    if text.is_empty() {
        return None;
    }

    let hdc = unsafe { CreateCompatibleDC(ptr::null_mut()) };
    if hdc.is_null() {
        return None;
    }
    let _dc_guard = DcGuard(hdc);

    let is_si = has_sinhala(text);
    let face = if is_si {
        "Nirmala UI"
    } else if mono {
        "Consolas"
    } else {
        "Segoe UI"
    };
    let font_name = to_wide_z(face);
    let weight = if bold {
        if is_si {
            FW_BOLD
        } else {
            FW_SEMIBOLD
        }
    } else {
        FW_NORMAL
    };
    let hfont = unsafe {
        CreateFontW(
            -px_height.max(9),
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            0,
            0,
            CLEARTYPE_QUALITY,
            0,
            font_name.as_ptr(),
        )
    };
    if hfont.is_null() {
        return None;
    }
    let _font_guard = ObjGuard(hfont as Hgdiobj);
    let old_font = unsafe { SelectObject(hdc, hfont as Hgdiobj) };

    let wide = to_wide(text);
    let mut calc_rect = WinRect {
        left: 0,
        top: 0,
        right: if max_width_px > 0 { max_width_px } else { 4096 },
        bottom: 0,
    };

    let base_flags = if truncate {
        DT_LEFT | DT_NOPREFIX | DT_SINGLELINE | DT_END_ELLIPSIS
    } else if max_width_px > 0 {
        DT_LEFT | DT_NOPREFIX | DT_WORDBREAK
    } else {
        DT_LEFT | DT_NOPREFIX | DT_SINGLELINE
    };

    unsafe {
        DrawTextW(
            hdc,
            wide.as_ptr(),
            wide.len() as i32,
            &mut calc_rect,
            base_flags | DT_CALCRECT,
        );
    }

    let mut w = (calc_rect.right - calc_rect.left).max(1) + if is_si { 10 } else { 4 };
    if truncate && max_width_px > 0 && w > max_width_px {
        w = max_width_px;
    }
    let h = (calc_rect.bottom - calc_rect.top).max(1) + if is_si { 6 } else { 4 };

    let bmi = BitmapInfo {
        bmi_header: BitmapInfoHeader {
            bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
            bi_width: w,
            bi_height: -h, // top-down DIB
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: BI_RGB,
            bi_size_image: 0,
            bi_xpels_per_meter: 0,
            bi_ypels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        },
        bmi_colors: [0],
    };

    let mut bits: *mut c_void = ptr::null_mut();
    let hbmp = unsafe {
        CreateDIBSection(
            hdc,
            &bmi,
            DIB_RGB_COLORS,
            &mut bits,
            ptr::null_mut(),
            0,
        )
    };
    if hbmp.is_null() || bits.is_null() {
        unsafe {
            SelectObject(hdc, old_font);
        }
        return None;
    }
    let _bmp_guard = ObjGuard(hbmp as Hgdiobj);
    let old_bmp = unsafe { SelectObject(hdc, hbmp as Hgdiobj) };

    let total_pixels = (w as usize) * (h as usize);
    unsafe {
        ptr::write_bytes(bits as *mut u32, 0, total_pixels);
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, 0x00FF_FFFF); // pure white on black mask
    }

    let pad_x = if is_si { 2 } else { 1 };
    let pad_y = if is_si { 2 } else { 1 };
    let mut draw_rect = WinRect {
        left: pad_x,
        top: pad_y,
        right: w,
        bottom: h,
    };
    unsafe {
        DrawTextW(
            hdc,
            wide.as_ptr(),
            wide.len() as i32,
            &mut draw_rect,
            base_flags,
        );
    }

    let slice = unsafe { std::slice::from_raw_parts(bits as *const u8, total_pixels * 4) };
    let mut pixels = Vec::with_capacity(total_pixels);
    for px in slice.chunks_exact(4) {
        let b = px[0] as f32;
        let g = px[1] as f32;
        let r = px[2] as f32;
        let lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
        // Subtle gamma curve gives crisp Full-HD stroke contrast without subpixel color fringing
        let alpha = if lum <= 0.01 {
            0u8
        } else {
            (lum.powf(0.84) * 255.0).round().clamp(0.0, 255.0) as u8
        };
        pixels.push(Color32::from_rgba_unmultiplied(255, 255, 255, alpha));
    }

    unsafe {
        SelectObject(hdc, old_bmp);
        SelectObject(hdc, old_font);
    }

    Some((w as usize, h as usize, pixels))
}

fn get_or_render(
    ctx: &egui::Context,
    text: &str,
    size_pt: f32,
    bold: bool,
    mono: bool,
    max_width_pt: f32,
    truncate: bool,
) -> Option<CachedGlyph> {
    let ppp = ctx.pixels_per_point().max(1.0);
    let key = CacheKey {
        text: text.to_string(),
        size_q: (size_pt * 10.0).round() as u32,
        bold,
        mono,
        max_w_q: if max_width_pt > 0.0 {
            (max_width_pt * 2.0).round() as u32
        } else {
            0
        },
        truncate,
        ppp_q: (ppp * 100.0).round() as u32,
    };

    let cache = ctx.data_mut(|d| {
        d.get_temp::<GlyphCache>(egui::Id::new("sinhala_glyph_cache"))
            .unwrap_or_else(|| {
                let c = GlyphCache::default();
                d.insert_temp(egui::Id::new("sinhala_glyph_cache"), c.clone());
                c
            })
    });

    if let Ok(guard) = cache.map.lock() {
        if let Some(hit) = guard.get(&key) {
            return Some(hit.clone());
        }
    }

    let scale = if has_sinhala(text) { 1.14 } else { 1.18 };
    let px_height = (size_pt * scale * ppp).round() as i32;
    let max_w_px = if max_width_pt > 0.0 {
        (max_width_pt * ppp).floor() as i32
    } else {
        0
    };

    let (w, h, pixels) = rasterize_white_alpha(text, px_height, bold, mono, max_w_px, truncate)?;
    let img = ColorImage {
        size: [w, h],
        pixels,
    };
    // NEAREST + exact physical-pixel snapping prevents any bilinear blur on 1:1 textures
    let tex = ctx.load_texture(
        format!("txt_{}_{}_{}_{}", key.size_q, key.bold, key.mono, key.text),
        img,
        TextureOptions::NEAREST,
    );
    let logical_size = Vec2::new(w as f32 / ppp, h as f32 / ppp);
    let glyph = CachedGlyph {
        texture: tex,
        logical_size,
    };

    if let Ok(mut guard) = cache.map.lock() {
        if guard.len() > 1500 {
            guard.clear();
        }
        guard.insert(key, glyph.clone());
    }
    Some(glyph)
}

pub fn measure_text_width(ctx: &egui::Context, text: &str, size: f32, bold: bool) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    if let Some(g) = get_or_render(ctx, text, size, bold, false, 0.0, false) {
        g.logical_size.x
    } else {
        text.chars().count() as f32 * size * 0.62
    }
}

pub fn show_label(ui: &mut egui::Ui, text: &str, size: f32, bold: bool, color: Color32) {
    if text.is_empty() {
        return;
    }
    let max_w = ui.available_width().max(40.0);
    if let Some(g) = get_or_render(ui.ctx(), text, size, bold, false, max_w, false) {
        let ppp = ui.ctx().pixels_per_point().max(1.0);
        let (rect, _) = ui.allocate_exact_size(g.logical_size, Sense::hover());
        let snapped = Rect::from_min_size(snap_pos(rect.min, ppp), g.logical_size);
        ui.painter().image(
            g.texture.id(),
            snapped,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            color,
        );
    } else {
        ui.label(egui::RichText::new(text).size(size).color(color));
    }
}

pub fn show_label_truncated(
    ui: &mut egui::Ui,
    text: &str,
    size: f32,
    bold: bool,
    color: Color32,
) {
    if text.is_empty() {
        return;
    }
    let max_w = ui.available_width().max(24.0);
    if let Some(g) = get_or_render(ui.ctx(), text, size, bold, false, max_w, true) {
        let ppp = ui.ctx().pixels_per_point().max(1.0);
        let (rect, _) = ui.allocate_exact_size(g.logical_size, Sense::hover());
        let snapped = Rect::from_min_size(snap_pos(rect.min, ppp), g.logical_size);
        ui.painter().image(
            g.texture.id(),
            snapped,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            color,
        );
    } else {
        ui.add(egui::Label::new(egui::RichText::new(text).size(size).color(color)).truncate());
    }
}

pub fn paint_text_left(
    ui: &egui::Ui,
    pos_left_center: Pos2,
    text: &str,
    size: f32,
    bold: bool,
    color: Color32,
    max_width: f32,
) {
    if text.is_empty() {
        return;
    }
    let avail_w = max_width.max(40.0);
    let natural_w = measure_text_width(ui.ctx(), text, size, bold);
    let use_trunc = natural_w > avail_w + 1.0;
    let max_w = if use_trunc { avail_w } else { 0.0 };
    if let Some(g) = get_or_render(ui.ctx(), text, size, bold, false, max_w, use_trunc) {
        let ppp = ui.ctx().pixels_per_point().max(1.0);
        let raw_min = Pos2::new(
            pos_left_center.x,
            pos_left_center.y - g.logical_size.y * 0.5,
        );
        let rect = Rect::from_min_size(snap_pos(raw_min, ppp), g.logical_size);
        ui.painter().image(
            g.texture.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            color,
        );
    }
}

pub fn paint_text_centered(
    ui: &egui::Ui,
    rect: Rect,
    text: &str,
    size: f32,
    bold: bool,
    color: Color32,
) {
    if text.is_empty() {
        return;
    }
    let avail_w = (rect.width() - 4.0).max(20.0);
    let natural_w = measure_text_width(ui.ctx(), text, size, bold);
    let use_trunc = natural_w > avail_w + 1.0;
    let max_w = if use_trunc { avail_w } else { 0.0 };
    if let Some(g) = get_or_render(ui.ctx(), text, size, bold, false, max_w, use_trunc) {
        let ppp = ui.ctx().pixels_per_point().max(1.0);
        let raw_min = Pos2::new(
            rect.center().x - g.logical_size.x * 0.5,
            rect.center().y - g.logical_size.y * 0.5,
        );
        let img_rect = Rect::from_min_size(snap_pos(raw_min, ppp), g.logical_size);
        ui.painter().image(
            g.texture.id(),
            img_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            color,
        );
    } else {
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(size),
            color,
        );
    }
}

pub fn show_report_text(ui: &mut egui::Ui, text: &str, size: f32, color: Color32) {
    if text.is_empty() {
        return;
    }
    let max_w = ui.available_width().max(120.0);
    if let Some(g) = get_or_render(ui.ctx(), text, size, false, true, max_w, false) {
        let ppp = ui.ctx().pixels_per_point().max(1.0);
        let (rect, _) = ui.allocate_exact_size(g.logical_size, Sense::hover());
        let snapped = Rect::from_min_size(snap_pos(rect.min, ppp), g.logical_size);
        ui.painter().image(
            g.texture.id(),
            snapped,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            color,
        );
    } else {
        ui.label(egui::RichText::new(text).monospace().size(size).color(color));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sinhala_shaping_rasterizes_cleanly() {
        assert!(has_sinhala("සංස්කාරක ප්‍රවේශය"));
        assert!(!has_sinhala("Paddy Store 2026"));

        let res = rasterize_white_alpha("සංස්කාරක ප්‍රවේශය · තේමාව", 18, true, false, 300, false);
        assert!(res.is_some());
        let (w, h, pixels) = res.unwrap();
        assert!(w > 20 && h > 10);
        assert!(pixels.iter().any(|p| p.a() > 64));

        let en = rasterize_white_alpha("27,000 kg", 24, true, false, 300, false);
        assert!(en.is_some());
        let (ew, eh, epix) = en.unwrap();
        assert!(ew > 20 && eh > 10);
        assert!(epix.iter().any(|p| p.a() > 64));
    }
}
