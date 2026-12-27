use super::{Assets, Value, color, layers::bounded};
use crate::model::{Config, Layer};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{RgbaImage, imageops};
use std::ptr::null_mut;
use windows_sys::Win32::{Foundation::SIZE, Graphics::Gdi::*};

pub(super) fn image_name(name: &str) -> bool {
    matches!(
        name.rsplit_once('.').map(|x| x.1),
        Some("png" | "apng" | "gif" | "jpeg" | "jpg" | "bmp" | "webp")
    )
}
pub(super) fn decode(bytes: &[u8], budget: &mut u64) -> Option<RgbaImage> {
    let (w, h) = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()?;
    *budget = budget.checked_sub(u64::from(w) * u64::from(h))?;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut lim = image::Limits::default();
    lim.max_image_width = Some(4096);
    lim.max_image_height = Some(4096);
    lim.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(lim);
    Some(reader.decode().ok()?.into_rgba8())
}
fn scaled(img: RgbaImage, m: &Value, name: String) -> Option<Layer> {
    let w = bounded(&m["width"], 1., 8192., img.width() as f32)?;
    let h = bounded(&m["height"], 1., 8192., img.height() as f32)?;
    let scale = bounded(&m["layer"]["size"], 0.001, 32., 1.)?;
    let size = (w.max(h) * scale).round().clamp(1., 1024.);
    let factor = size / w.max(h);
    let dims = (
        (w * factor).round().max(1.) as u32,
        (h * factor).round().max(1.) as u32,
    );
    let img = if dims == img.dimensions() {
        img
    } else {
        let filter = if m["type"] == "draw" {
            imageops::Nearest
        } else {
            imageops::Triangle
        };
        imageops::resize(&img, dims.0, dims.1, filter)
    };
    Some(Layer::image(name, &img))
}
fn picture(bytes: &[u8], m: &Value, name: String, budget: &mut u64) -> Option<Layer> {
    let mut layer = scaled(decode(bytes, budget)?, m, name)?;
    crate::playback::attach(&mut layer, bytes, budget)?;
    Some(layer)
}
pub(crate) fn standalone(bytes: &[u8]) -> Option<Config> {
    Some(Config {
        Mode: 4,
        Layers: vec![picture(bytes, &Value::Null, "Image".into(), &mut {
            super::PIXELS
        })?],
        ..Default::default()
    })
}
fn payload<'a>(m: &Value, assets: &'a Assets) -> Option<std::borrow::Cow<'a, [u8]>> {
    let source = m["image"].as_str()?;
    if let Some((header, data)) = source.split_once(',') {
        if !matches!(
            header,
            "data:image/png;base64"
                | "data:image/apng;base64"
                | "data:image/webp;base64"
                | "data:image/gif;base64"
                | "data:image/jpeg;base64"
                | "data:image/bmp;base64"
        ) {
            return None;
        }
        Some(std::borrow::Cow::Owned(STANDARD.decode(data).ok()?))
    } else {
        let key = source.to_ascii_lowercase();
        if !image_name(&key) {
            return None;
        }
        Some(std::borrow::Cow::Borrowed(assets.get(&key)?))
    }
}
pub(super) fn source(m: &Value, assets: &Assets, budget: &mut u64) -> Option<RgbaImage> {
    decode(&payload(m, assets)?, budget)
}
pub(super) fn layer(m: &Value, index: usize, assets: &Assets, budget: &mut u64) -> Option<Layer> {
    let kind = m["type"].as_str()?;
    *budget = budget.checked_sub(1024 * 1024)?;
    let name = format!("{} {}", kind, index + 1);
    match kind {
        "image" | "draw" => picture(&payload(m, assets)?, m, name, budget),
        "text" => scaled(text(m)?, m, name),
        _ => None,
    }
}
// Draw into an isolated top-down 32-bit DIB. Only installed fonts are used.
fn text(m: &Value) -> Option<RgbaImage> {
    text_at(m, 1)
}
fn text_at(m: &Value, factor: i32) -> Option<RgbaImage> {
    let s = m["text"].as_str()?;
    if s.trim().is_empty() || s.len() > 512 || s.chars().any(char::is_control) {
        return None;
    }
    let chars: Vec<_> = s.encode_utf16().collect();
    if chars.len() > 128 {
        return None;
    }
    let family = m["fontFamily"]
        .as_str()
        .filter(|f| {
            f.len() <= 31
                && f.chars()
                    .all(|c| c.is_ascii_alphanumeric() || " -".contains(c))
        })
        .unwrap_or("Arial");
    let face: Vec<_> = family.encode_utf16().chain([0]).collect();
    let weight = bounded(&m["fontWeight"], 100., 900., 400.)? as i32;
    let size = bounded(&m["fontSize"], 1., 256., 16.)?.round() as i32 * factor;
    let spacing = bounded(&m["letterSpacing"], -16., 64., 0.)? as i32 * factor;
    let blur = bounded(&m["blur"], 0., 32., 0.)?;
    let [r, g, b] = crate::render::rgb(&color(&m["color"])?);
    let pad = (2 + (blur * 2.).ceil() as i32) * factor;
    let mask = unsafe {
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return None;
        }
        let font = CreateFontW(
            -size,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            ANTIALIASED_QUALITY as u32,
            0,
            face.as_ptr(),
        );
        let mut bitmap = null_mut();
        let result = (|| {
            if font.is_null() || SelectObject(dc, font).is_null() {
                return None;
            }
            SetTextCharacterExtra(dc, spacing);
            let mut extent = SIZE { cx: 0, cy: 0 };
            let len = chars.len() as i32;
            if GetTextExtentPoint32W(dc, chars.as_ptr(), len, &mut extent) == 0 {
                return None;
            }
            let (w, h) = (extent.cx + 2 * pad, extent.cy + 2 * pad);
            if !(1..=4096).contains(&w) || !(1..=1024).contains(&h) {
                return None;
            }
            let mut bits = null_mut();
            bitmap = CreateDIBSection(
                dc,
                &crate::win::info(w, h),
                DIB_RGB_COLORS,
                &mut bits,
                null_mut(),
                0,
            );
            if bitmap.is_null() || bits.is_null() || SelectObject(dc, bitmap).is_null() {
                return None;
            }
            std::ptr::write_bytes(bits.cast::<u8>(), 0, (w * h * 4) as usize);
            SetTextColor(dc, 0xffffff);
            SetBkColor(dc, 0);
            if TextOutW(dc, pad, pad, chars.as_ptr(), len) == 0 || GdiFlush() == 0 {
                return None;
            }
            Some(image::GrayImage::from_fn(w as u32, h as u32, |x, y| {
                image::Luma([*bits.cast::<u8>().add(((y * w as u32 + x) * 4) as usize)])
            }))
        })();
        DeleteDC(dc);
        if !font.is_null() {
            DeleteObject(font);
        }
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        result?
    };
    let mask = if blur > 0. {
        imageops::fast_blur(&mask, blur * 0.5)
    } else {
        mask
    };
    Some(RgbaImage::from_fn(mask.width(), mask.height(), |x, y| {
        image::Rgba([r, g, b, mask.get_pixel(x, y)[0]])
    }))
}

impl Layer {
    pub fn update_text(&mut self) -> bool {
        let Some(t) = &mut self.lettering else {
            return false;
        };
        let settings = serde_json::json!({
            "text": t.value,
            "fontFamily":crate::model::Lettering::FONTS[t.face as usize],
            "fontSize":t.px,
            "fontWeight":if t.bold{700}else{400},
            "letterSpacing":t.spacing,
            "color":t.color
        });
        let Some(native) = text(&settings) else {
            return false;
        };
        let natural = native.width().max(native.height()).min(1024);
        let factor = (1024 / natural).clamp(1, 4) as i32;
        let img = if factor > 1 {
            text_at(&settings, factor).unwrap_or(native)
        } else {
            native
        };
        let img = if img.width().max(img.height()) > 1024 {
            image::DynamicImage::ImageRgba8(img)
                .resize(1024, 1024, imageops::Triangle)
                .into_rgba8()
        } else {
            img
        };
        let ratio = if self.png.is_empty() {
            1.
        } else {
            self.size as f32 / t.natural.max(1) as f32
        };
        t.natural = natural as i32;
        let raster = Layer::image(String::new(), &img);
        self.size = (natural as f32 * ratio).round().clamp(1., 1024.) as i32;
        self.png = raster.png;
        self.canvas = raster.canvas;
        self.smooth = true;
        true
    }
}
