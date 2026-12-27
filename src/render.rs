use crate::model::*;
use std::f32::consts::FRAC_PI_2;
use tiny_skia::*;

pub fn rgb(hex: &str) -> [u8; 3] {
    let n = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0x5EF2BA);
    [(n >> 16) as u8, (n >> 8) as u8, n as u8]
}
pub fn hex(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}
fn arms(c: &Config, outer: bool) -> Vec<(f32, f32, f32, f32, bool)> {
    let (angle, top, round, gap, width, len, vertical) = if outer {
        (
            c.OuterAngle,
            c.OuterTop,
            c.OuterRound,
            c.OuterGap,
            c.OuterWidth,
            c.OuterLength,
            if c.OuterSplit {
                c.OuterVertical
            } else {
                c.OuterLength
            },
        )
    } else {
        (
            c.Angle,
            c.Top,
            c.Round,
            c.Gap,
            c.Width,
            c.Length,
            if c.Mode == 1 && c.Split {
                c.Vertical
            } else {
                c.Length
            },
        )
    };
    (0..if top { 4 } else { 3 })
        .map(|i| {
            (
                (angle as f32).to_radians() + i as f32 * FRAC_PI_2,
                gap as f32,
                width as f32 * 0.5,
                if i % 2 == 0 { len } else { vertical } as f32,
                round,
            )
        })
        .collect()
}
pub fn bounds(c: &Config) -> (f32, f32) {
    let adv = c.Mode == 1;
    let o = if adv && c.EdgeAlpha == 0 {
        0.
    } else {
        c.Outline as f32
    };
    let mut r: f32 = 0.;
    if c.Dot && (!adv || c.DotAlpha > 0) {
        r = c.Diameter as f32 * 0.5 + o + if adv { c.DotBlur as f32 } else { 0. }
    }
    if c.Ring && (!adv || c.RingAlpha > 0) {
        r = r.max(c.Radius as f32 + c.Rim as f32 * 0.5 + o)
    }
    let (mut x0, mut x1, mut y0, mut y1) = (-r, r, -r, r);
    for outer in [false, true] {
        if if outer {
            !adv || !c.Outer || c.OuterAlpha == 0
        } else {
            !c.Lines || adv && c.InnerAlpha == 0
        } {
            continue;
        }
        for (angle, gap, h, len, round) in arms(c, outer) {
            let (sin, cos) = angle.sin_cos();
            if adv && !outer && c.Chevron {
                let (dy, dx) = (c.ChevronAngle as f32 * 0.5).to_radians().sin_cos();
                let pad = h + o;
                for (x, y) in [(gap + len * dx, 0.), (gap, len * dy), (gap, -len * dy)] {
                    let (xx, yy) = (x * cos - y * sin, x * sin + y * cos);
                    x0 = x0.min(xx - pad);
                    x1 = x1.max(xx + pad);
                    y0 = y0.min(yy - pad);
                    y1 = y1.max(yy + pad);
                }
                continue;
            }
            let mid = gap + len * 0.5;
            let (a, b) = (len * 0.5 + o, h + o);
            let (rx, ry) = if round { (a.min(b), b) } else { (0., 0.) };
            let extent =
                |x: f32, y: f32| x.abs() * (a - rx) + y.abs() * (b - ry) + (x * rx).hypot(y * ry);
            let (dx, dy) = (extent(cos, sin), extent(sin, cos));
            x0 = x0.min(mid * cos - dx);
            x1 = x1.max(mid * cos + dx);
            y0 = y0.min(mid * sin - dy);
            y1 = y1.max(mid * sin + dy);
        }
    }
    ((x1 - x0).max(y1 - y0), x1.max(-x0).max(y1).max(-y0))
}
fn paint(color: &str, alpha: i32) -> Paint<'static> {
    let mut p = Paint::default();
    let [r, g, b] = rgb(color);
    p.set_color_rgba8(r, g, b, (alpha.clamp(0, 100) as f32 * 2.55).round() as u8);
    p
}
fn square(side: i32) -> Pixmap {
    let n = side.clamp(2, 2048) as u32;
    Pixmap::new(n, n).unwrap()
}
pub fn render(c: &Config, art: Option<&image::RgbaImage>, zoom: f32) -> Pixmap {
    let adv = c.Mode == 1;
    if c.Mode == 4 {
        return compose(c, zoom);
    }
    let k = c.Scale as f32 * zoom / 100.;
    let mut out;
    if c.Mode >= 2 {
        let Some(img) = art else { return square(2) };
        let (w, h) = img.dimensions();
        let s = c.ArtSize as f32 * zoom / w.max(h) as f32;
        let angle = if c.Mode == 3 { c.ArtAngle as f32 } else { 0. };
        let (sin, cos) = angle.to_radians().sin_cos();
        let half = ((w.max(h) as f32 * s * (sin.abs() + cos.abs())) * 0.5).ceil() + 1.;
        out = square(half as i32 * 2);
        let mut src = Pixmap::new(w, h).unwrap();
        for (p, q) in src.pixels_mut().iter_mut().zip(img.pixels()) {
            let [r, g, b, a] = q.0;
            *p = ColorU8::from_rgba(r, g, b, a).premultiply();
        }
        let trans = Transform::from_translate(-(w as f32) * 0.5, -(h as f32) * 0.5)
            .post_scale(s, s)
            .post_rotate(angle)
            .post_translate(half, half);
        let mut pp = PixmapPaint::default();
        pp.quality = if c.Mode == 2 {
            FilterQuality::Nearest
        } else {
            FilterQuality::Bilinear
        };
        out.draw_pixmap(0, 0, src.as_ref(), &pp, trans, None);
    } else {
        let half = (bounds(c).1 * k).ceil().clamp(0., 1022.) + 2.;
        out = square(half as i32 * 2);
        let transform = Transform::from_scale(k, k).post_translate(half, half);
        for edge in [true, false] {
            if edge && c.Outline == 0 {
                continue;
            }
            let o = if edge { c.Outline as f32 } else { 0. };
            let brush = |color: &str, alpha: i32| {
                paint(
                    if edge {
                        if adv { &c.EdgeColor } else { "#000000" }
                    } else {
                        color
                    },
                    if adv {
                        alpha.clamp(0, 100) * if edge { c.EdgeAlpha.clamp(0, 100) } else { 100 }
                            / 100
                    } else {
                        100
                    },
                )
            };
            if c.Ring {
                let radius = c.Radius as f32;
                let h = c.Rim as f32 * 0.5 + o;
                let mut path = PathBuilder::new();
                path.push_circle(0., 0., radius + h);
                if radius > h {
                    path.push_circle(0., 0., radius - h);
                }
                if let Some(path) = path.finish() {
                    out.fill_path(
                        &path,
                        &brush(&c.Color, c.RingAlpha),
                        FillRule::EvenOdd,
                        transform,
                        None,
                    );
                }
            }
            for outer in [true, false] {
                if if outer { !adv || !c.Outer } else { !c.Lines } {
                    continue;
                }
                let b = if outer {
                    brush(&c.OuterColor, c.OuterAlpha)
                } else {
                    brush(&c.Color, c.InnerAlpha)
                };
                for (angle, gap, h, len, round) in arms(c, outer) {
                    let tr = Transform::from_rotate(angle.to_degrees()).post_concat(transform);
                    let left = gap - o;
                    let right = gap + len + o;
                    let h = h + o;
                    if adv && !outer && c.Chevron {
                        let (dy, dx) = (c.ChevronAngle as f32 * 0.5).to_radians().sin_cos();
                        let tip = gap + len * dx;
                        let t = c.ChevronRound as f32 / 100.;
                        let mut path = PathBuilder::new();
                        path.move_to(gap, -len * dy);
                        if t > 0. {
                            path.line_to(tip - t * len * dx, -t * len * dy);
                            path.quad_to(tip, 0., tip - t * len * dx, t * len * dy);
                        } else {
                            path.line_to(tip, 0.);
                        }
                        path.line_to(gap, len * dy);
                        let stroke = Stroke {
                            width: h * 2.,
                            line_join: LineJoin::Round,
                            line_cap: if t > 0. || edge {
                                LineCap::Round
                            } else {
                                LineCap::Butt
                            },
                            ..Default::default()
                        };
                        if let Some(path) = path.finish() {
                            out.stroke_path(&path, &b, &stroke, tr, None);
                        }
                    } else if round {
                        let mut path = PathBuilder::new();
                        if right - left <= 2. * h {
                            if let Some(r) = Rect::from_ltrb(left, -h, right, h) {
                                path.push_oval(r);
                            }
                        } else {
                            path.push_circle(left + h, 0., h);
                            path.push_circle(right - h, 0., h);
                            if let Some(r) = Rect::from_ltrb(left + h, -h, right - h, h) {
                                path.push_rect(r);
                            }
                        }
                        if let Some(path) = path.finish() {
                            out.fill_path(&path, &b, FillRule::Winding, tr, None);
                        }
                    } else if let Some(r) = Rect::from_ltrb(left, -h, right, h) {
                        out.fill_rect(r, &b, tr, None);
                    }
                }
            }
            if c.Dot {
                let p = brush(
                    if adv && !c.DotColor.is_empty() {
                        &c.DotColor
                    } else {
                        &c.Color
                    },
                    c.DotAlpha,
                );
                let r = c.Diameter as f32 * 0.5 + o + if adv { c.DotBlur as f32 } else { 0. };
                if adv && c.DotBlur > 0 {
                    // Feather only the center shape, in local pixels, without blurring the lines.
                    let blur = c.DotBlur as f32;
                    let reach = ((r + blur) * k).ceil().min(half) as i32;
                    let Shader::SolidColor(color) = p.shader else {
                        unreachable!()
                    };
                    let color = color.to_color_u8();
                    for y in -reach..reach {
                        for x in -reach..reach {
                            let (xx, yy) = ((x as f32 + 0.5) / k, (y as f32 + 0.5) / k);
                            let d = if c.Square {
                                xx.abs().max(yy.abs())
                            } else {
                                xx.hypot(yy)
                            };
                            let f = ((r + blur - d) / (2. * blur)).clamp(0., 1.);
                            let a = f * f * (3. - 2. * f) * color.alpha() as f32 / 255.;
                            if a <= 0. {
                                continue;
                            }
                            let i = ((half as i32 + y) * out.width() as i32 + half as i32 + x)
                                as usize
                                * 4;
                            for (dst, src) in out.data_mut()[i..i + 4].iter_mut().zip([
                                color.red(),
                                color.green(),
                                color.blue(),
                                255,
                            ]) {
                                *dst = (src as f32 * a + *dst as f32 * (1. - a)).round() as u8;
                            }
                        }
                    }
                } else if adv && c.Square {
                    if let Some(rect) = Rect::from_ltrb(-r, -r, r, r) {
                        out.fill_rect(rect, &p, transform, None);
                    }
                } else if let Some(path) = PathBuilder::from_circle(0., 0., r) {
                    out.fill_path(&path, &p, FillRule::Winding, transform, None);
                }
            }
        }
    }
    if c.Alpha != 100 {
        for b in out.data_mut() {
            *b = (*b as i32 * c.Alpha.clamp(0, 100) / 100) as u8
        }
    }
    out
}

pub fn rgba(p: &Pixmap) -> image::RgbaImage {
    image::RgbaImage::from_fn(p.width(), p.height(), |x, y| {
        let v = p.pixel(x, y).unwrap().demultiply();
        image::Rgba([v.red(), v.green(), v.blue(), v.alpha()])
    })
}
pub fn extent(c: &Config) -> f32 {
    let radius = c
        .Layers
        .iter()
        .filter(|l| l.visible && !l.png.is_empty())
        .map(|l| {
            let (s, co) = (l.angle as f32).to_radians().sin_cos();
            let r = l.size as f32 * 0.5 * (s.abs() + co.abs());
            l.x.abs().max(l.y.abs()) as f32 + r
        })
        .fold(1., f32::max)
        .ceil();
    radius * c.editor_scale()
}
fn compose(c: &Config, zoom: f32) -> Pixmap {
    FrameCache::default().draw(c, zoom, &Default::default())
}
pub fn frame_extent(c: &Config, frame: &crate::motion::Frame) -> f32 {
    poses(c, frame).0.ceil() * c.editor_scale()
}
type Pose<'a> = (usize, &'a Layer, f32, f32, f32, f32, f32);
fn poses<'a>(c: &'a Config, frame: &crate::motion::Frame) -> (f32, Vec<Pose<'a>>) {
    let mut radius = 1f32;
    let mut transforms = vec![];
    for (i, l) in c
        .Layers
        .iter()
        .enumerate()
        .filter(|(_, l)| l.visible && l.opacity > 0 && !l.png.is_empty())
    {
        let a = frame.get(i).copied().unwrap_or_default();
        let m = &l.motion;
        let x = l.x as f32 + m.dx as f32 * a;
        let y = l.y as f32 + m.dy as f32 * a;
        let angle = l.angle as f32 + m.turn as f32 * a;
        let size = (l.size as f32 * (1. + a * (m.scale as f32 / 100. - 1.))).clamp(1., 1024.);
        let alpha = l.opacity as f32 / 100. * (1. + a * (m.fade as f32 / 100. - 1.));
        let (sn, cs) = angle.to_radians().sin_cos();
        radius = radius.max(x.abs().max(y.abs()) + size * 0.5 * (sn.abs() + cs.abs()));
        transforms.push((i, l, x, y, angle, size, alpha));
    }
    (radius, transforms)
}
impl ArmAnimation {
    fn draw(&self, out: &mut Pixmap, tr: Transform, t: f32, alpha: f32) {
        let (a, b) = (&self.start, &self.end);
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let paint = |from: &str, to: &str, opacity: f32| {
            let (u, v) = (rgb(from), rgb(to));
            let channel = |i: usize| mix(u[i] as f32, v[i] as f32).round() as u8;
            let mut ink = Paint::default();
            ink.set_color_rgba8(
                channel(0),
                channel(1),
                channel(2),
                (255. * opacity * alpha).round() as u8,
            );
            ink
        };
        let length = mix(a.length, b.length);
        let width = mix(a.width, b.width);
        let gap = mix(a.gap, b.gap);
        let ink = paint(
            &a.line_color,
            &b.line_color,
            mix(a.line_alpha, b.line_alpha),
        );
        if let Some(rect) = Rect::from_xywh(-width * 0.5, -gap - length, width, length) {
            for i in 0..4 {
                out.fill_rect(rect, &ink, tr.pre_rotate(i as f32 * 90.), None);
            }
        }
        let radius = mix(a.diameter, b.diameter) / 2.;
        let ink = paint(&a.dot_color, &b.dot_color, mix(a.dot_alpha, b.dot_alpha));
        let thickness = self.ring.min(radius);
        if let Some(path) = PathBuilder::from_circle(0., 0., radius - thickness / 2.) {
            if thickness > 0. {
                out.stroke_path(
                    &path,
                    &ink,
                    &Stroke {
                        width: thickness,
                        ..Default::default()
                    },
                    tr,
                    None,
                );
            } else {
                out.fill_path(&path, &ink, FillRule::Winding, tr, None);
            }
        }
    }
}
#[derive(Default)]
pub struct FrameCache {
    sources: Vec<(String, Pixmap)>,
}
impl FrameCache {
    pub fn draw(&mut self, c: &Config, zoom: f32, frame: &crate::motion::Frame) -> Pixmap {
        self.draw_live(c, zoom, frame, &Default::default())
    }
    pub fn draw_live(
        &mut self,
        c: &Config,
        zoom: f32,
        frame: &crate::motion::Frame,
        gifs: &crate::playback::Player,
    ) -> Pixmap {
        let (radius, transforms) = poses(c, frame);
        let half = (radius.ceil() * c.editor_scale() * zoom)
            .ceil()
            .clamp(1., 3711.);
        let side = half as u32 * 2;
        let mut out = Pixmap::new(side, side).unwrap();
        let zoom = zoom * c.editor_scale();
        self.sources.truncate(transforms.len());
        for (index, (slot, l, x, y, angle, size, alpha)) in transforms.into_iter().enumerate() {
            if self.sources.get(index).is_none_or(|(key, _)| *key != l.png) {
                let Some(img) = decode(&l.png) else {
                    self.sources.truncate(index);
                    continue;
                };
                let (w, h) = img.dimensions();
                let mut src = Pixmap::new(w, h).unwrap();
                for (dst, pixel) in src.pixels_mut().iter_mut().zip(img.pixels()) {
                    let [r, g, b, a] = pixel.0;
                    *dst = ColorU8::from_rgba(r, g, b, a).premultiply();
                }
                let entry = (l.png.clone(), src);
                if index >= self.sources.len() {
                    self.sources.push(entry);
                } else {
                    self.sources[index] = entry;
                }
            }
            let Some((_, src)) = self.sources.get(index) else {
                continue;
            };
            let src = if l.gif.is_some() {
                gifs.frame(slot).unwrap_or(src)
            } else {
                src
            };
            let animated;
            let src = if let Some(e) = &l.motion.shape_animation
                && l.motion.trigger != 0
                && frame[slot] > 0.
            {
                animated = e.raster(frame[slot]);
                &animated
            } else {
                src
            };
            let (w, h) = (src.width(), src.height());
            let resized;
            let target = size * zoom;
            let src = if (l.smooth || l.dot_pixels.is_some()) && target < w.max(h) as f32 {
                let k = target / w.max(h) as f32;
                let nw = (w as f32 * k).ceil().max(1.) as u32;
                let nh = (h as f32 * k).ceil().max(1.) as u32;
                let source =
                    image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(w, h, src.data()).unwrap();
                let filtered = image::imageops::resize(&source, nw, nh, image::imageops::Triangle);
                resized = Pixmap::from_vec(
                    filtered.into_raw(),
                    tiny_skia::IntSize::from_wh(nw, nh).unwrap(),
                )
                .unwrap();
                &resized
            } else {
                src
            };
            let (w, h) = (src.width(), src.height());
            let k = target / w.max(h) as f32;
            let tr = Transform::from_translate(-(w as f32) * 0.5, -(h as f32) * 0.5)
                .post_scale(k, k)
                .post_rotate(angle)
                .post_translate(half + x * zoom, half + y * zoom);
            if let Some(spec) = &l.motion.arms
                && l.motion.trigger != 0
            {
                let k = target / l.canvas.Width.max(l.canvas.Height).max(1) as f32;
                let tr = Transform::from_scale(k, k)
                    .post_rotate(angle)
                    .post_translate(half + x * zoom, half + y * zoom);
                spec.draw(&mut out, tr, frame[slot], alpha);
                continue;
            }
            let paint = PixmapPaint {
                opacity: alpha,
                quality: if (l.smooth || l.dot_pixels.is_some()) || k < 1. || angle % 90. != 0. {
                    FilterQuality::Bilinear
                } else {
                    FilterQuality::Nearest
                },
                ..Default::default()
            };
            out.draw_pixmap(0, 0, src.as_ref(), &paint, tr, None);
        }
        out
    }
}
impl Layer {
    // Store a PNG alongside the editable parameters for older Mira clients.
    pub fn rebuild(&mut self) {
        let Some(d) = self.design.as_mut() else {
            return;
        };
        d.normalize();
        let mut img = if d.kind == 0 && d.pattern != 0 {
            radial(d)
        } else if d.kind == 0 {
            let style = Config {
                Mode: 1,
                Lines: true,
                Outer: false,
                Ring: false,
                Length: d.length,
                Width: d.width,
                Gap: d.gap,
                Outline: d.outline,
                Top: d.top,
                Round: d.round,
                Dot: d.dot > 0,
                Diameter: d.dot,
                Color: d.color.clone(),
                DotColor: d.color.clone(),
                InnerAlpha: 100,
                DotAlpha: 100,
                Alpha: 100,
                Scale: 100.,
                ..Config::default()
            };
            rgba(&render(&style, None, 1.))
        } else {
            let pad = d.outline * 2;
            let (w, h) = (d.length as f32, d.width as f32);
            let mut out = Pixmap::new((d.length + 2 * pad) as _, (d.width + 2 * pad) as _).unwrap();
            let a = pad as f32;
            let r = Rect::from_xywh(a, a, w, h).unwrap();
            let mut path = PathBuilder::new();
            match d.kind {
                1 => path.push_rect(r),
                2 => path.push_oval(r),
                _ => {
                    path.move_to(a + w / 2., a);
                    path.line_to(a + w, a + h);
                    path.line_to(a, a + h);
                    path.close();
                }
            }
            if let Some(path) = path.finish() {
                if d.outline > 0 {
                    out.stroke_path(
                        &path,
                        &paint("#000000", 100),
                        &Stroke {
                            width: 2. * d.outline as f32,
                            line_join: LineJoin::Round,
                            ..Default::default()
                        },
                        Transform::identity(),
                        None,
                    );
                }
                out.fill_path(
                    &path,
                    &paint(&d.color, 100),
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
            rgba(&out)
        };
        if d.blur > 0 {
            let pad = 2 * d.blur as u32;
            let mut padded = image::RgbaImage::new(img.width() + 2 * pad, img.height() + 2 * pad);
            image::imageops::replace(&mut padded, &img, pad as i64, pad as i64);
            for p in padded.pixels_mut() {
                for i in 0..3 {
                    p[i] = (p[i] as u16 * p[3] as u16 / 255) as u8;
                }
            }
            img = image::imageops::fast_blur(&padded, d.blur as f32 * 0.65);
            for p in img.pixels_mut() {
                if p[3] > 0 {
                    for i in 0..3 {
                        p[i] = (p[i] as u16 * 255 / p[3] as u16).min(255) as u8;
                    }
                }
            }
        }
        let base = self.canvas.Width.max(self.canvas.Height).max(1);
        self.canvas.Width = img.width() as i32;
        self.canvas.Height = img.height() as i32;
        let side = self.canvas.Width.max(self.canvas.Height);
        self.canvas.Huge = side > 256;
        self.size = ((self.size as f32 * side as f32 / base as f32).round() as i32).clamp(1, 1024);
        self.png = encode(&img);
    }
}

// Each family is drawn in local coordinates along the positive X axis.
fn radial(d: &Design) -> image::RgbaImage {
    let family = d.pattern / 3;
    let variant = d.pattern % 3;
    let (count, phase) = match (family, variant) {
        (0, 1) | (1, 1) => (4, 0.),
        (3, _) => (4, std::f32::consts::FRAC_PI_4),
        (4, 0) => (3, -FRAC_PI_2),
        (4, 1) => (2, 0.),
        (4, 2) => (6, 0.),
        (_, 0) => (4, 0.),
        (_, 1) => (2, 0.),
        _ => (3, -FRAC_PI_2),
    };
    let len = d.length as f32;
    let gap = d.gap as f32;
    let thickness = d.width as f32;
    let end = gap + len;
    let mid = gap + len * 0.5;
    let mut path = PathBuilder::new();
    let mut solid = false;
    let mut trace = |pts: &[(f32, f32)]| {
        path.move_to(pts[0].0, pts[0].1);
        for &(x, y) in &pts[1..] {
            path.line_to(x, y);
        }
    };
    match family {
        0 => trace(&[(gap, 0.), (end, 0.)]),
        1 => {
            let h = thickness * 0.8;
            trace(&[(gap, 0.), (end, h), (end, -h)]);
            path.close();
            solid = true;
        }
        2 => trace(&[(end, -len * 0.8), (gap, 0.), (end, len * 0.8)]),
        3 => {
            let (a, b) = match variant {
                0 => (gap, -len),
                1 => (end, len),
                _ => (end, -len),
            };
            let tip = if variant == 1 { gap } else { end };
            trace(&[(a, b), (tip, 0.), (a, -b)]);
            if variant == 2 {
                trace(&[(mid, 0.), (end, 0.)]);
            }
        }
        4 => {
            let span = std::f32::consts::PI / count as f32 * len / (len + 3.);
            let points: Vec<_> = (0..=48)
                .map(|i| {
                    let a = span * (i as f32 / 24. - 1.);
                    (mid * a.cos(), mid * a.sin())
                })
                .collect();
            trace(&points);
        }
        5 => {
            trace(&[(gap, 0.), (end, 0.)]);
            trace(&[(end, -len * 0.52), (end, len * 0.52)]);
        }
        6 => {
            trace(&[(gap, 0.), (end, 0.)]);
            trace(&[(mid, -len * 0.48), (end, 0.), (mid, len * 0.48)]);
        }
        7 => {
            trace(&[
                (mid, -len * 0.55),
                (end, -len * 0.55),
                (end, len * 0.55),
                (mid, len * 0.55),
            ]);
        }
        8 => {
            trace(&[(gap, 0.), (mid, len * 0.34), (end, 0.), (mid, -len * 0.34)]);
            path.close();
        }
        9 => {
            trace(&[(gap, 0.), (mid, 0.)]);
            trace(&[(end, -len * 0.45), (mid, 0.), (end, len * 0.45)]);
        }
        10 => {
            for y in [-thickness, thickness] {
                trace(&[(gap, y), (end, y)]);
            }
        }
        _ => {
            trace(&[(gap, 0.), (gap + len * 0.35, 0.)]);
            trace(&[(gap + len * 0.78, 0.), (end, 0.)]);
        }
    }
    let path = path.finish().unwrap();
    let half = (end.hypot(len.max(2. * thickness)) + thickness * 0.5 + d.outline as f32 + 2.)
        .max(d.dot as f32 * 0.5 + d.outline as f32 + 1.)
        .ceil()
        .min(470.);
    let side = half as u32 * 2;
    let mut out = Pixmap::new(side, side).unwrap();
    for edge in [true, false] {
        if edge && d.outline == 0 {
            continue;
        }
        let ink = paint(if edge { "#000000" } else { &d.color }, 100);
        let pad = if edge { d.outline as f32 } else { 0. };
        let stroke = Stroke {
            width: if solid {
                pad * 2.
            } else {
                thickness + pad * 2.
            },
            line_cap: if d.round {
                LineCap::Round
            } else {
                LineCap::Butt
            },
            line_join: if d.round {
                LineJoin::Round
            } else {
                LineJoin::Bevel
            },
            ..Default::default()
        };
        for i in 0..count {
            let angle = phase + std::f32::consts::TAU * i as f32 / count as f32;
            if !d.top && angle.sin() < -0.65 {
                continue;
            }
            let tr = Transform::from_rotate(angle.to_degrees()).post_translate(half, half);
            if solid {
                out.fill_path(&path, &ink, FillRule::Winding, tr, None);
            }
            if !solid || edge {
                out.stroke_path(&path, &ink, &stroke, tr, None);
            }
        }
        if d.dot > 0 {
            let dot = PathBuilder::from_circle(half, half, d.dot as f32 * 0.5 + pad).unwrap();
            out.fill_path(&dot, &ink, FillRule::Winding, Transform::identity(), None);
        }
    }
    let img = rgba(&out);
    let radius = img
        .enumerate_pixels()
        .filter(|(_, _, p)| p[3] != 0)
        .map(|(x, y, _)| x.max(y).max(side - 1 - x).max(side - 1 - y) + 1 - side / 2)
        .max()
        .unwrap_or(1);
    let offset = side / 2 - radius;
    image::imageops::crop_imm(&img, offset, offset, 2 * radius, 2 * radius).to_image()
}

impl ShapeAnimation {
    pub fn raster(&self, t: f32) -> Pixmap {
        let scale = (256 / self.side).clamp(1, 8);
        let side = self.side * scale;
        let mut out = Pixmap::new(side, side).unwrap();
        let k = scale as f32;
        let center = side as f32 / 2.;
        let Some(rect) = Rect::from_xywh(
            center - self.width * k / 2.,
            center - self.height * k / 2.,
            self.width * k,
            self.height * k,
        ) else {
            return out;
        };
        let path = match self.kind {
            ShapeKind::Ellipse => PathBuilder::from_oval(rect),
            ShapeKind::Rectangle => Some(PathBuilder::from_rect(rect)),
            ShapeKind::Diamond | ShapeKind::Triangle => {
                let mut builder = PathBuilder::new();
                builder.move_to(center, rect.top());
                if self.kind == ShapeKind::Diamond {
                    builder.line_to(rect.right(), center);
                    builder.line_to(center, rect.bottom());
                    builder.line_to(rect.left(), center);
                } else {
                    builder.line_to(rect.right(), rect.bottom());
                    builder.line_to(rect.left(), rect.bottom());
                }
                builder.close();
                builder.finish()
            }
        };
        let Some(path) = path else {
            return out;
        };
        let mix = |a: f32, b: f32| a + (b - a) * t;
        for (start, end, edge) in [
            (&self.fill, &self.end_fill, false),
            (&self.edge, &self.end_edge, true),
        ] {
            let alpha = mix(start.alpha, end.alpha);
            if alpha <= 0. || (edge && self.stroke <= 0.) {
                continue;
            }
            let mut mask = Pixmap::new(side, side).unwrap();
            let ink = Paint::default();
            if edge {
                mask.stroke_path(
                    &path,
                    &ink,
                    &Stroke {
                        width: self.stroke * k,
                        line_join: LineJoin::Round,
                        ..Default::default()
                    },
                    Transform::identity(),
                    None,
                );
            } else {
                mask.fill_path(&path, &ink, FillRule::Winding, Transform::identity(), None);
            }
            let mut a = image::GrayImage::from_fn(side, side, |x, y| {
                image::Luma([mask.pixel(x, y).unwrap().alpha()])
            });
            let sigma = mix(start.blur, end.blur) * k;
            if sigma > 0. {
                a = image::imageops::fast_blur(&a, sigma.min(side as f32 / 3.));
            }
            let (x, y) = (rgb(&start.color), rgb(&end.color));
            let ch = |i: usize| mix(x[i] as f32, y[i] as f32).round() as u8;
            for (dst, &v) in mask.pixels_mut().iter_mut().zip(a.as_raw()) {
                *dst = ColorU8::from_rgba(ch(0), ch(1), ch(2), (v as f32 * alpha).round() as u8)
                    .premultiply();
            }
            out.draw_pixmap(
                0,
                0,
                mask.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
        out
    }
}
