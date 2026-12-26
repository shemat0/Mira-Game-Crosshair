// Crosshair X static geometry. Rasterize each model independently so that its
// local origin, visibility, opacity and stack position remain editable.
use super::{Value, color, number};
use crate::{
    model::{Config, Layer, MAX_LAYERS},
    render::rgb,
};
use tiny_skia::*;
pub(super) fn bounded(v: &Value, min: f64, max: f64, default: f32) -> Option<f32> {
    if v.is_null() {
        Some(default)
    } else {
        Some(number(v, min, max)? as f32)
    }
}
pub(super) fn geometry(m: &Value) -> bool {
    m["type"] == "model" || (m["type"].is_null() && (m["dot"].is_object() || m["line"].is_object()))
}
fn models_layer(
    m: &Value,
    index: usize,
    assets: &super::Assets,
    budget: &mut u64,
) -> Option<Layer> {
    if !geometry(m) {
        return None;
    }
    let scale = bounded(&m["layer"]["size"], 0.001, 32., 1.)?;
    let (l, d, o) = (&m["line"], &m["dot"], &m["outline"]);
    let diameter = bounded(&d["diameter"], 0., 128., 0.)?;
    let len = bounded(&l["length"], 0., 200., 0.)?;
    let gap = bounded(&l["offset"], 0., 200., 0.)?;
    let width = bounded(&l["thickness"], 0., 64., 1.)?;
    let outline = bounded(&o["thickness"], 0., 12., 0.)?;
    let glow = bounded(&o["blur"], 0., 32., 0.)?;
    let soft = bounded(&l["blur"], 0., 32., 0.)?;
    let dot_soft = bounded(&d["blur"], 0., 32., 0.)?;
    let mut rays = vec![];
    if len > 0.
        && width > 0.
        && l["opacity"].as_f64() != Some(0.)
        && !(l["shape"] == "image" && l["image"].as_str().unwrap_or("").is_empty())
    {
        let count = if l["armCount"].is_null() {
            4
        } else {
            usize::try_from(l["armCount"].as_u64()?).ok()?
        };
        if !(1..=32).contains(&count) {
            return None;
        }
        let rotation = bounded(&l["rotation"], -360., 360., 0.)?;
        for i in 0..count {
            let enabled = if let Some(ids) = l["visibleArms"].as_array() {
                ids.iter().any(|id| id.as_u64() == Some(i as u64))
            } else if let Some(names) = l["visible"].as_array().filter(|_| count == 4) {
                let dir = *["top", "right", "bottom", "left"].get(i)?;
                names.iter().any(|n| n == dir)
            } else {
                true
            };
            if enabled {
                rays.push(rotation + i as f32 * 360. / count as f32);
            }
        }
    }
    if rays.is_empty() && diameter == 0. {
        return None;
    }
    let radius = if rays.is_empty() {
        0.
    } else {
        gap + len + width
    };
    let half =
        (radius.max(diameter * 0.5) + outline + 2. * glow.max(soft).max(dot_soft) + 2.).ceil();
    if half > 512. || half * half * rays.len() as f32 > 2_000_000. {
        return None;
    }
    // Keep detail for the editor and overlay even for a two-pixel source dot.
    let logical_side = half as u32 * 2;
    let round_dot = rays.is_empty() && diameter > 0. && d["shape"] == "circle";
    let samples = if round_dot {
        (512 / logical_side).clamp(1, 32)
    } else {
        1
    };
    let side = logical_side * samples;
    let mut out = Pixmap::new(side, side)?;
    *budget = budget.checked_sub(u64::from(side).pow(2) * (rays.len() as u64 + 1) * 2)?;
    if l["shape"] == "image" && !rays.is_empty() {
        let src = super::media::source(l, assets, budget)?;
        let img = image::imageops::resize(
            &src,
            width.round().max(1.) as u32,
            len.round().max(1.) as u32,
            image::imageops::Triangle,
        );
        let mut stamp = Pixmap::new(img.width(), img.height())?;
        for (dst, pixel) in stamp.pixels_mut().iter_mut().zip(img.pixels()) {
            let [r, g, b, a] = pixel.0;
            *dst = ColorU8::from_rgba(r, g, b, a).premultiply();
        }
        let paint = PixmapPaint {
            opacity: bounded(&l["opacity"], 0., 1., 1.)?,
            quality: FilterQuality::Bilinear,
            ..Default::default()
        };
        for angle in rays.drain(..) {
            let tr = Transform::from_translate(-width / 2., -gap - len)
                .post_rotate(angle)
                .post_translate(half, half);
            out.draw_pixmap(0, 0, stamp.as_ref(), &paint, tr, None);
        }
    }
    let mut paint_shape = |path: &Path,
                           tr: Transform,
                           stroke: f32,
                           style: &Value,
                           blur: f32|
     -> Option<()> {
        let opacity = bounded(&style["opacity"], 0., 1., 1.)?;
        if opacity == 0. {
            return Some(());
        }
        let [r, g, b] = rgb(&color(&style["color"])?);
        let mut mask = Pixmap::new(side, side)?;
        let mut ink = Paint::default();
        ink.set_color_rgba8(255, 255, 255, 255);
        if stroke > 0. {
            mask.stroke_path(
                path,
                &ink,
                &Stroke {
                    width: stroke,
                    line_cap: if l["capStyle"] == "flat" {
                        LineCap::Butt
                    } else {
                        LineCap::Round
                    },
                    line_join: LineJoin::Round,
                    ..Default::default()
                },
                tr,
                None,
            );
        } else {
            mask.fill_path(path, &ink, FillRule::Winding, tr, None);
        }
        let a = image::GrayImage::from_fn(side, side, |x, y| {
            image::Luma([mask.pixel(x, y).unwrap().alpha()])
        });
        let alpha = if blur > 0. {
            image::imageops::fast_blur(&a, blur * samples as f32 * if round_dot { 1. } else { 0.5 })
        } else {
            a
        };
        for (dst, &v) in mask.pixels_mut().iter_mut().zip(alpha.as_raw()) {
            *dst = ColorU8::from_rgba(r, g, b, (v as f32 * opacity).round() as u8).premultiply();
        }
        out.draw_pixmap(
            0,
            0,
            mask.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
        Some(())
    };
    for edge in [true, false] {
        if edge && (outline == 0. || o["opacity"].as_f64() == Some(0.)) {
            continue;
        }
        let pad = if edge { outline } else { 0. };
        for &angle in &rays {
            let tr = Transform::from_rotate(angle).post_translate(half, half);
            let mut path = PathBuilder::new();
            let mut stroke = 0.;
            let w = width / 2. + pad;
            match l["shape"].as_str()? {
                "arc" => {
                    let radius = gap + len;
                    let span = (std::f32::consts::TAU / l["armCount"].as_u64().unwrap_or(4) as f32
                        - gap / radius)
                        .max(0.01);
                    for j in 0..=32 {
                        let (sin, cos) = ((j as f32 / 32. - 0.5) * span).sin_cos();
                        if j == 0 {
                            path.move_to(radius * sin, -radius * cos);
                        } else {
                            path.line_to(radius * sin, -radius * cos);
                        }
                    }
                    stroke = 2. * w;
                }
                "tShape" => {
                    path.push_rect(Rect::from_ltrb(-w, -gap - len - pad, w, -gap + pad)?);
                    path.push_rect(Rect::from_ltrb(
                        -2. * w,
                        -gap - len - pad,
                        2. * w,
                        -gap - len + width + pad,
                    )?);
                }
                "circle" | "ellipse" => {
                    path.push_oval(Rect::from_ltrb(-w, -gap - len - pad, w, -gap + pad)?)
                }
                "rectangle" => {
                    path.push_rect(Rect::from_ltrb(-w, -gap - len - pad, w, -gap + pad)?)
                }
                "triangle" => {
                    path.move_to(0., -gap + pad);
                    path.line_to(-w, -gap - len - pad);
                    path.line_to(w, -gap - len - pad);
                    path.close();
                }
                "chevronOut" | "chevronIn" => {
                    let (s, c) = (bounded(&l["angle"], 1., 180., 90.)? * 0.5)
                        .to_radians()
                        .sin_cos();
                    let x = s * len;
                    let (tip, end) = if l["shape"] == "chevronOut" {
                        (-gap, -gap + c * len)
                    } else {
                        (-gap, -gap - c * len)
                    };
                    let k = bounded(&l["roundness"], 0., 1., 0.)?;
                    path.move_to(-x, end);
                    path.line_to(-x * k, tip + (end - tip) * k);
                    if k > 0. {
                        path.quad_to(0., tip, x * k, tip + (end - tip) * k);
                    }
                    path.line_to(x, end);
                    stroke = 2. * w;
                }
                _ => return None,
            }
            paint_shape(
                &path.finish()?,
                tr,
                stroke,
                if edge { o } else { l },
                if edge { glow } else { soft },
            )?;
        }
        if diameter > 0. && d["opacity"].as_f64() != Some(0.) {
            let r = diameter * 0.5 + pad;
            let mut path = PathBuilder::new();
            match d["shape"].as_str()? {
                "circle" => path.push_circle(0., 0., r),
                "square" => path.push_rect(Rect::from_ltrb(-r, -r, r, r)?),
                "diamond" => {
                    path.move_to(0., -r);
                    path.line_to(r, 0.);
                    path.line_to(0., r);
                    path.line_to(-r, 0.);
                    path.close();
                }
                _ => return None,
            }
            paint_shape(
                &path.finish()?,
                Transform::from_translate(half, half).post_scale(samples as f32, samples as f32),
                0.,
                if edge { o } else { d },
                if edge { glow } else { dot_soft },
            )?;
        }
    }
    let label = if rays.is_empty() && l["shape"] != "image" {
        d["shape"].as_str()?
    } else {
        l["shape"].as_str()?
    };
    let mut layer = Layer::image(
        format!("{} {}", label, index + 1),
        &crate::render::rgba(&out),
    );
    if round_dot {
        layer.dot_pixels = Some(diameter * samples as f32);
    }
    layer.size = (logical_side as f32 * scale).round().clamp(1., 1024.) as i32;
    Some(layer)
}
pub(super) fn convert(
    models: &[Value],
    assets: &super::Assets,
    budget: &mut u64,
) -> Option<Config> {
    if models.is_empty() || models.len() > MAX_LAYERS {
        return None;
    }
    let mut c = Config {
        Mode: 4,
        ..Default::default()
    };
    for (i, m) in models.iter().enumerate() {
        let mut layer = if geometry(m) {
            models_layer(m, i, assets, budget)?
        } else {
            super::media::layer(m, i, assets, budget)?
        };
        layer.x = bounded(&m["position"]["x"], -512., 512., 0.)?.round() as i32;
        layer.y = bounded(&m["position"]["y"], -512., 512., 0.)?.round() as i32;
        layer.angle = ((bounded(&m["rotation"], -360., 360., 0.)?
            + bounded(&m["layer"]["rotation"], -360., 360., 0.)?)
        .round() as i32)
            .rem_euclid(360);
        layer.opacity = (100.
            * bounded(&m["opacity"], 0., 1., 1.)?
            * bounded(&m["layer"]["opacity"], 0., 1., 1.)?)
        .round() as i32;
        c.Layers.push(layer);
    }
    c.Active = c.Layers.len() - 1;
    Some(c)
}
