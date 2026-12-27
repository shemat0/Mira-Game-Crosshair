// Crosshair X static geometry. Rasterize each model independently so that its
// local origin, visibility, opacity and stack position remain editable.
use super::{Value, color, number};
use crate::model::{ArmAnimation, ArmPose, Motion};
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
    // Crosshair X measures the opening across both arms.
    let gap = if matches!(
        l["shape"].as_str(),
        Some("rectangle" | "triangle" | "image")
    ) {
        gap * 0.5
    } else {
        gap
    };
    let radius = if rays.is_empty() {
        0.
    } else {
        gap + len + width
    };
    let stamps = l["shape"] == "image" && !rays.is_empty();
    let radius = if stamps {
        (gap + len).hypot(width * 0.5)
    } else {
        radius
    };
    let half =
        (radius.max(diameter * 0.5) + outline + 2. * glow.max(soft).max(dot_soft) + 2.).ceil();
    if half > 512. || half * half * rays.len() as f32 > 2_000_000. {
        return None;
    }
    // Keep detail for the editor and overlay even for a two-pixel source dot.
    let motion = animation(m).unwrap_or_default();
    let half = if let Some(spec) = &motion.arms {
        let end = &spec.end;
        half.max(
            (end.diameter / 2.)
                .max(end.length + end.gap + end.width / 2.)
                .ceil()
                + 2.,
        )
    } else {
        half
    };
    let logical_side = half as u32 * 2;
    let round_dot = rays.is_empty() && diameter > 0. && d["shape"] == "circle";
    let samples = if stamps {
        (1024 / logical_side).clamp(1, 32)
    } else if round_dot {
        (512 / logical_side).clamp(1, 32)
    } else {
        1
    };
    let side = logical_side * samples;
    let mut out = Pixmap::new(side, side)?;
    *budget = budget.checked_sub(u64::from(side).pow(2) * (rays.len() as u64 + 1) * 2)?;
    if stamps {
        let src = super::media::source(l, assets, budget)?;
        // Transform the original stamp directly. Resizing to a five-pixel strip
        // before rotating discarded the fine strokes of wide image arms.
        let mut stamp = Pixmap::new(src.width(), src.height())?;
        for (dst, pixel) in stamp.pixels_mut().iter_mut().zip(src.pixels()) {
            let [r, g, b, a] = pixel.0;
            *dst = ColorU8::from_rgba(r, g, b, a).premultiply();
        }
        let paint = PixmapPaint {
            opacity: bounded(&l["opacity"], 0., 1., 1.)?,
            quality: FilterQuality::Bilinear,
            ..Default::default()
        };
        let flip = l["flipImage"] == true;
        for angle in rays.drain(..) {
            let tr = Transform::from_scale(
                width / src.width() as f32,
                if flip { -len } else { len } / src.height() as f32,
            )
            .post_translate(-width / 2., if flip { -gap } else { -gap - len })
            .post_rotate(angle)
            .post_translate(half, half)
            .post_scale(samples as f32, samples as f32);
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
            let mut stroke = 0.;
            match d["shape"].as_str()? {
                "circle" if edge && dot_soft == 0. && d["opacity"].as_f64().unwrap_or(1.) < 1. => {
                    // A translucent fill must not expose an opaque disc underneath.
                    stroke = outline;
                    path.push_circle(0., 0., r - outline * 0.5);
                }
                "circle" => path.push_circle(0., 0., r),
                "ring" => {
                    let width = bounded(&d["thickness"], 0., 128., 1.)?
                        .max(1.)
                        .min(diameter / 2.);
                    stroke = width + 2. * pad;
                    path.push_circle(0., 0., (diameter - width) * 0.5);
                }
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
                stroke,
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
    layer.motion = motion;
    layer.smooth = stamps || layer.motion.arms.is_some() || layer.motion.turn != 0;
    if d["opacity"].as_f64() == Some(0.) && l["opacity"].as_f64() == Some(0.) {
        layer.visible = false;
    }
    if round_dot {
        layer.dot_pixels = Some(diameter * samples as f32);
    }
    layer.size = (logical_side as f32 * scale).round().clamp(1., 1024.) as i32;
    Some(layer)
}
fn pose(m: &Value, changes: &Value) -> Option<ArmPose> {
    let field = |part: &str, key: &str| {
        let v = &changes[part][key];
        if v.is_null() || v == "" {
            &m[part][key]
        } else {
            v
        }
    };
    Some(ArmPose {
        length: bounded(field("line", "length"), 0., 200., 0.)?,
        width: bounded(field("line", "thickness"), 0., 64., 1.)?,
        gap: bounded(field("line", "offset"), 0., 200., 0.)? * 0.5,
        diameter: bounded(field("dot", "diameter"), 0., 128., 0.)?,
        line_color: color(field("line", "color"))?,
        dot_color: color(field("dot", "color"))?,
        line_alpha: bounded(field("line", "opacity"), 0., 1., 1.)?,
        dot_alpha: bounded(field("dot", "opacity"), 0., 1., 1.)?,
    })
}
pub(super) fn animation(m: &Value) -> Option<Motion> {
    let f = &m["firingOptions"];
    let l = &m["line"];
    let d = &m["dot"];
    if l["shape"] != "rectangle" || f["stages"].as_array().is_some_and(|s| !s.is_empty()) {
        return firing_fade(m);
    }
    let auto = f["mouseButton"] == "autoplay" && f["loop"] == true;
    let trigger = if auto {
        1
    } else if f["mouseButton"] == "right" {
        3
    } else {
        2
    };
    let mut result = Motion {
        trigger,
        scale: 100,
        duration: (bounded(&f["duration"], 0.04, 10., 0.3)? * 1000.).round() as i32,
        delay: (bounded(&f["startDelay"], 0., 5., 0.)? * 1000.).round() as i32,
        linear: f["easing"] == "linear",
        sine: match f["easing"].as_str() {
            Some("easeInSine") => 1,
            Some("easeOutSine") => -1,
            _ => 0,
        },
        reset_on_release: f["releaseBehavior"] == "reset",
        forward_loop: auto && f["direction"] != "alternate",
        ..Default::default()
    };
    let angle = l["rotation"].as_f64().unwrap_or(0.);
    if let Some(target) = f["line"]["rotation"].as_f64()
        && angle != target
        && d["opacity"] == 0
    {
        result.turn = (target - angle).round().clamp(-360., 360.) as i32;
        return Some(result);
    }
    if angle == 0.
        && l["blur"].as_f64().unwrap_or(0.) == 0.
        && m["outline"]["opacity"].as_f64().unwrap_or(0.) == 0.
        && l["visible"].as_array().is_some_and(|a| a.len() == 4)
        && l["armCount"].as_u64().unwrap_or(4) == 4
        && l["visibleArms"].is_null()
        && matches!(d["shape"].as_str(), Some("circle" | "ring"))
        && let (Some(start), Some(end)) = (pose(m, &Value::Null), pose(m, f))
        && start != end
        && start.line_alpha > 0.
        && start.length > 0.
    {
        let ring = if d["shape"] == "ring" {
            bounded(&d["thickness"], 0., 64., 1.)?.max(1.)
        } else {
            0.
        };
        result.arms = Some(ArmAnimation { start, end, ring });
        return Some(result);
    }
    firing_fade(m)
}
// Only map shared opacity changes. Invisible arms can have nonzero
// firing offsets even on a dot-only model and must not move that dot.
pub(super) fn firing_fade(m: &Value) -> Option<crate::model::Motion> {
    let f = &m["firingOptions"];
    if !f.is_object()
        || f["pressType"].as_str().unwrap_or("hold") != "hold"
        || f["direction"].as_str().unwrap_or("normal") != "normal"
        || f["stages"].as_array().is_some_and(|s| !s.is_empty())
        || f["loop"] == true
    {
        return None;
    }
    let trigger = match f["mouseButton"].as_str().unwrap_or("left") {
        "left" => 2,
        "right" => 3,
        _ => return None,
    };
    let mut ratio = None;
    let global = bounded(&f["finalOpacity"], 0., 1., 1.)?;
    if geometry(m) {
        for (part, field) in [
            ("dot", "diameter"),
            ("line", "length"),
            ("outline", "thickness"),
        ] {
            let base = bounded(&m[part]["opacity"], 0., 1., 1.)?;
            if base == 0. || m[part][field].as_f64().unwrap_or(0.) <= 0. {
                continue;
            }
            let target = if f[part]["opacity"].is_null() {
                global
            } else {
                bounded(&f[part]["opacity"], 0., 1., base)? / base
            };
            if ratio.is_some_and(|r: f32| (r - target).abs() > 0.001) {
                return None;
            }
            ratio = Some(target);
        }
    }
    let fade = (ratio.unwrap_or(global) * 100.).round() as i32;
    if !(0..100).contains(&fade) {
        return None;
    }
    let duration = (bounded(&f["duration"], 0.04, 10., 0.3)? * 1000.).round() as i32;
    let delay = (bounded(&f["startDelay"], 0., 5., 0.)? * 1000.).round() as i32;
    Some(crate::model::Motion {
        trigger,
        duration,
        delay,
        scale: 100,
        fade,
        linear: f["easing"] == "linear",
        reset_on_release: f["releaseBehavior"] == "reset",
        ..Default::default()
    })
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
        let shape = m["type"] == "shape";
        let mut layer = if shape {
            shape_layer(m, i, budget)?
        } else if geometry(m) {
            models_layer(m, i, assets, budget)?
        } else {
            super::media::layer(m, i, assets, budget)?
        };
        if !shape {
            layer.x = bounded(&m["position"]["x"], -512., 512., 0.)?.round() as i32;
            layer.y = bounded(&m["position"]["y"], -512., 512., 0.)?.round() as i32;
        }
        layer.angle = ((bounded(&m["rotation"], -360., 360., 0.)?
            + bounded(&m["layer"]["rotation"], -360., 360., 0.)?)
        .round() as i32)
            .rem_euclid(360);
        layer.opacity = (100.
            * if shape
                || m["line"]["shape"] == "image"
                    && !m["line"]["image"].as_str().unwrap_or("").is_empty()
            {
                1.
            } else {
                bounded(&m["opacity"], 0., 1., 1.)?
            }
            * bounded(&m["layer"]["opacity"], 0., 1., 1.)?)
        .round() as i32;
        if !shape
            && !geometry(m)
            && let Some(motion) = firing_fade(m)
        {
            layer.motion = motion;
        }
        c.Layers.push(layer);
    }
    c.Active = c.Layers.len() - 1;
    // A single repeated-image model can carry an alternate firing pose and a
    // reusable source image. Keep the extra views hidden until selected.
    if let [m] = models
        && m["line"]["shape"] == "image"
        && !m["line"]["image"].as_str().unwrap_or("").is_empty()
        && c.Layers[0].gif.is_none()
    {
        c.Layers[0].name = "Base".into();
        let fire = &m["firingOptions"];
        if fire["line"].is_object() {
            let mut alternate = m.clone();
            for (section, keys) in [
                (
                    "line",
                    &[
                        "length",
                        "thickness",
                        "offset",
                        "rotation",
                        "visibleArms",
                        "opacity",
                    ][..],
                ),
                ("layer", &["size"][..]),
                ("position", &["x", "y"][..]),
            ] {
                if !alternate[section].is_null() && !alternate[section].is_object() {
                    continue;
                }
                for &key in keys {
                    let v = &fire[section][key];
                    if v.is_number() || (key == "visibleArms" && v.is_array()) {
                        alternate[section][key] = v.clone();
                    }
                }
            }
            if alternate != *m
                && let Some(mut item) = models_layer(&alternate, 1, assets, budget)
            {
                item.name = "Firing".into();
                item.opacity = c.Layers[0].opacity;
                item.visible = false;
                item.x = bounded(&alternate["position"]["x"], -512., 512., 0.)
                    .unwrap_or(0.)
                    .round() as i32;
                item.y = bounded(&alternate["position"]["y"], -512., 512., 0.)
                    .unwrap_or(0.)
                    .round() as i32;
                item.angle = c.Layers[0].angle;
                c.Layers.push(item);
            }
        }
        if let Some(img) = super::media::source(&m["line"], assets, budget) {
            let source = if img.width().max(img.height()) > 1024 {
                image::DynamicImage::ImageRgba8(img)
                    .thumbnail(1024, 1024)
                    .into_rgba8()
            } else {
                img
            };
            let mut item = Layer::image("Source".into(), &source);
            item.size = c.Layers[0].size;
            item.visible = false;
            item.smooth = true;
            c.Layers.push(item);
        }
    }
    Some(c)
}

fn shape_layer(m: &Value, index: usize, budget: &mut u64) -> Option<Layer> {
    use crate::model::{ShapeAnimation, ShapeInk, ShapeKind};
    let kind = match m["shape"].as_str()? {
        "circle" | "ellipse" | "oval" => ShapeKind::Ellipse,
        "rectangle" | "square" | "rect" => ShapeKind::Rectangle,
        "triangle" => ShapeKind::Triangle,
        "diamond" => ShapeKind::Diamond,
        _ => return None,
    };
    let width = bounded(&m["width"], 0.01, 1024., 0.)?;
    let height = bounded(&m["height"], 0.01, 1024., 0.)?;
    if width == 0. || height == 0. {
        return None;
    }
    let stroke = bounded(&m["outline"]["thickness"], 0., 32., 0.)?;
    let f = &m["firingOptions"];
    let ink = |src: &Value, base: Option<&ShapeInk>| -> Option<ShapeInk> {
        Some(ShapeInk {
            color: if src["color"].is_null() {
                base.map_or_else(|| "#FFFFFF".into(), |b| b.color.clone())
            } else {
                color(&src["color"])?
            },
            alpha: bounded(&src["opacity"], 0., 1., base.map_or(1., |b| b.alpha))?,
            blur: bounded(&src["blur"], 0., 32., base.map_or(0., |b| b.blur))?,
        })
    };
    let fill = ink(m, None)?;
    let edge = ink(&m["outline"], None)?;
    let end_fill = ink(f, Some(&fill))?;
    let end_edge = ink(&f["outline"], Some(&edge))?;
    let blur = fill
        .blur
        .max(edge.blur)
        .max(end_fill.blur)
        .max(end_edge.blur);
    let side = ((width.max(height) + stroke + 6. * blur) / 2.).ceil() as u32 * 2;
    if side > 1024 {
        return None;
    }
    *budget = budget.checked_sub(u64::from(side * (256 / side).clamp(1, 8)).pow(2) * 4)?;
    let e = ShapeAnimation {
        kind,
        width,
        height,
        stroke,
        side,
        fill,
        edge,
        end_fill,
        end_edge,
        bounce: f["easing"] == "easeInBounce",
    };
    let mut layer = Layer::image(
        format!("{:?} {}", e.kind, index + 1),
        &crate::render::rgba(&e.raster(0.)),
    );
    layer.smooth = true;
    let scale = bounded(&m["layer"]["size"], 0.001, 32., 1.)?;
    layer.size = (side as f32 * scale).round().clamp(1., 1024.) as i32;
    let center = |key: &str, extent: f32, start: &str, end: &str| -> Option<i32> {
        let pos = bounded(&m["position"][key], -1024., 1024., 0.)?;
        let anchor = &m["anchor"][key];
        let offset = if anchor == start {
            0.5
        } else if anchor == end {
            -0.5
        } else {
            0.
        };
        Some((pos + offset * extent * scale).trunc().clamp(-512., 512.) as i32)
    };
    layer.x = center("x", width, "left", "right")?;
    layer.y = center("y", height, "top", "bottom")?;
    if e.fill != e.end_fill || e.edge != e.end_edge {
        layer.motion = Motion {
            trigger: match f["mouseButton"].as_str() {
                Some("right") => 3,
                Some("autoplay") => 1,
                _ => 2,
            },
            scale: 100,
            shape_animation: Some(e),
            duration: (bounded(&f["duration"], 0., 10., 0.3)? * 1000.)
                .round()
                .max(40.) as i32,
            delay: (bounded(&f["startDelay"], 0., 5., 0.)? * 1000.).round() as i32,
            reset_on_release: f["releaseBehavior"] == "reset",
            repeat: f["loop"] == true,
            linear: f["easing"] == "linear",
            ..Default::default()
        };
    }
    Some(layer)
}
