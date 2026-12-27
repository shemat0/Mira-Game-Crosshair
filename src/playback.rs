use crate::model::{Config, Layer, MAX_LAYERS};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{AnimationDecoder, ImageDecoder, codecs::gif::GifDecoder};
use serde::{Deserialize, Serialize};
use std::{io::Cursor, sync::Arc};
use tiny_skia::{ColorU8, Pixmap};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Gif {
    pub data: Arc<String>,
    pub speed: i32,
    pub playing: bool,
    pub looping: bool,
}
// Limit both decompression work and resident animation buffers.
pub const BUDGET: u64 = 24 * 1024 * 1024;
struct Clip {
    frames: Vec<(u64, Pixmap)>,
    duration: u64,
}
// Detect animation from the container, including PNG files with an acTL chunk.
// The optional cover image of an APNG is not part of its animation timeline.
enum Source<'a> {
    Still,
    Animated((u32, u32), image::Frames<'a>),
}
fn animation(bytes: &[u8]) -> Option<Source<'_>> {
    use image::{
        ImageFormat,
        codecs::{png::PngDecoder, webp::WebPDecoder},
    };
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(96 * 1024 * 1024);
    let cursor = Cursor::new(bytes);
    let result = match image::guess_format(bytes).ok()? {
        ImageFormat::Gif => {
            let mut d = GifDecoder::new(cursor).ok()?;
            d.set_limits(limits).ok()?;
            (d.dimensions(), d.into_frames())
        }
        ImageFormat::Png => {
            let d = PngDecoder::with_limits(cursor, limits).ok()?;
            if !d.is_apng().ok()? {
                return Some(Source::Still);
            }
            (d.dimensions(), d.apng().ok()?.into_frames())
        }
        ImageFormat::WebP => {
            let mut d = WebPDecoder::new(cursor).ok()?;
            if !d.has_animation() {
                return Some(Source::Still);
            }
            d.set_limits(limits).ok()?;
            (d.dimensions(), d.into_frames())
        }
        _ => return Some(Source::Still),
    };
    Some(Source::Animated(result.0, result.1))
}
pub fn is_animated(bytes: &[u8]) -> Option<bool> {
    Some(matches!(animation(bytes)?, Source::Animated(..)))
}
impl Clip {
    fn decode(bytes: &[u8], dims: (u32, u32), budget: &mut u64, keep: bool) -> Option<Self> {
        if bytes.len() > 6 * 1024 * 1024 {
            return None;
        }
        let Source::Animated((w, h), input) = animation(bytes)? else {
            return None;
        };
        if w == 0 || h == 0 || w > 4096 || h > 4096 {
            return None;
        }
        let cost = (u64::from(w) * u64::from(h)).max(u64::from(dims.0) * u64::from(dims.1));
        let mut duration = 0;
        let mut frames = Vec::new();
        // image composes the changed rectangles and honours frame disposal before yielding.
        for (i, frame) in input.enumerate() {
            if i >= 600 {
                return None;
            }
            *budget = budget.checked_sub(cost)?;
            let frame = frame.ok()?;
            let (num, den) = frame.delay().numer_denom_ms();
            duration += u64::from((num / den).max(10));
            if !keep {
                continue;
            }
            let mut buf = frame.into_buffer();
            for pixel in buf.pixels_mut() {
                let [r, g, b, a] = pixel.0;
                let px = ColorU8::from_rgba(r, g, b, a).premultiply();
                pixel.0 = [px.red(), px.green(), px.blue(), px.alpha()];
            }
            let buf = if dims == buf.dimensions() {
                buf
            } else {
                image::imageops::resize(&buf, dims.0, dims.1, image::imageops::Triangle)
            };
            frames.push((
                duration,
                Pixmap::from_vec(buf.into_raw(), tiny_skia::IntSize::from_wh(dims.0, dims.1)?)?,
            ));
        }
        (duration > 0).then_some(Self { frames, duration })
    }
    fn index(&self, elapsed: u64, looping: bool) -> usize {
        let pos = if looping {
            elapsed % self.duration
        } else {
            elapsed.min(self.duration - 1)
        };
        self.frames.partition_point(|(end, _)| *end <= pos)
    }
}
fn dimensions(l: &Layer) -> (u32, u32) {
    (l.canvas.Width as u32, l.canvas.Height as u32)
}
pub fn attach(layer: &mut Layer, bytes: &[u8], budget: &mut u64) -> Option<()> {
    if !is_animated(bytes)? {
        return Some(());
    }
    let mut available = (*budget).min(BUDGET);
    let before = available;
    Clip::decode(bytes, dimensions(layer), &mut available, false)?;
    *budget -= before - available;
    layer.gif = Some(Gif {
        data: Arc::new(STANDARD.encode(bytes)),
        speed: 100,
        playing: true,
        looping: true,
    });
    layer.smooth = true;
    Some(())
}
pub fn validate(l: &Layer, budget: &mut u64) -> Option<()> {
    if let Some(g) = &l.gif {
        if l.png.is_empty() || l.design.is_some() || l.lettering.is_some() {
            return None;
        }
        Clip::decode(
            &STANDARD.decode(g.data.as_bytes()).ok()?,
            dimensions(l),
            budget,
            false,
        )?;
    }
    Some(())
}
struct Track {
    data: Arc<String>,
    dims: (u32, u32),
    clip: Clip,
    elapsed: f64,
    last: Option<f64>,
    index: usize,
    playing: bool,
    enabled: bool,
    cost: u64,
}
#[derive(Default)]
pub struct Player {
    tracks: [Option<Track>; MAX_LAYERS],
    pub revision: u64,
}
impl Player {
    pub fn sync(&mut self, c: &Config, now: f64) {
        let mut budget = BUDGET;
        for (i, slot) in self.tracks.iter_mut().enumerate() {
            let Some(layer) = c.Layers.get(i).filter(|l| c.Mode == 4 && l.gif.is_some()) else {
                *slot = None;
                continue;
            };
            let g = layer.gif.as_ref().unwrap();
            let dims = dimensions(layer);
            if let Some(t) = slot
                && t.data == g.data
                && t.dims == dims
                && t.cost <= budget
            {
                budget -= t.cost;
                let enabled = g.playing && layer.visible;
                if enabled != t.enabled {
                    t.last = Some(now);
                }
                if enabled && !t.enabled && !g.looping && t.elapsed >= t.clip.duration as f64 {
                    t.elapsed = 0.;
                    t.index = 0;
                }
                t.enabled = enabled;
                t.playing = enabled && (g.looping || t.elapsed < t.clip.duration as f64);
                continue;
            }
            *slot = None;
            let before = budget;
            let Some(clip) = STANDARD
                .decode(g.data.as_bytes())
                .ok()
                .and_then(|b| Clip::decode(&b, dims, &mut budget, true))
            else {
                continue;
            };
            *slot = Some(Track {
                data: g.data.clone(),
                dims,
                clip,
                elapsed: 0.,
                last: None,
                index: 0,
                playing: g.playing && layer.visible,
                enabled: g.playing && layer.visible,
                cost: before - budget,
            });
        }
        self.revision = self.revision.wrapping_add(1);
    }
    pub fn tick(&mut self, c: &Config, now: f64) -> bool {
        let mut changed = false;
        for (track, l) in self.tracks.iter_mut().zip(&c.Layers) {
            let (Some(t), Some(g)) = (track, &l.gif) else {
                continue;
            };
            if t.playing {
                if let Some(last) = t.last {
                    t.elapsed += (now - last).max(0.) * g.speed as f64 / 100.;
                }
                let index = t.clip.index(t.elapsed as u64, g.looping);
                changed |= t.index != index;
                t.index = index;
                if !g.looping && t.elapsed >= t.clip.duration as f64 {
                    t.playing = false;
                    changed = true;
                }
            }
            t.last = Some(now);
        }
        if changed {
            self.revision = self.revision.wrapping_add(1);
        }
        changed
    }
    pub fn replay(&mut self, i: usize) {
        if let Some(t) = self.tracks.get_mut(i).and_then(|t| t.as_mut()) {
            t.elapsed = 0.;
            t.index = 0;
            t.last = None;
            t.playing = true;
            self.revision = self.revision.wrapping_add(1);
        }
    }
    pub fn ended(&self, i: usize) -> bool {
        self.tracks
            .get(i)
            .and_then(|t| t.as_ref())
            .is_some_and(|t| t.enabled && !t.playing)
    }
    pub fn running(&self) -> bool {
        self.tracks
            .iter()
            .flatten()
            .any(|t| t.playing && t.clip.frames.len() > 1)
    }
    pub fn frame(&self, i: usize) -> Option<&Pixmap> {
        let t = self.tracks.get(i)?.as_ref()?;
        Some(&t.clip.frames[t.index].1)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use image::{Delay, Frame, Rgba, RgbaImage, codecs::gif::GifEncoder};
    pub fn sample() -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder = GifEncoder::new(&mut bytes);
            for (x, ms) in [(0, 40), (1, 130), (2, 70)] {
                let mut img = RgbaImage::new(4, 4);
                img.put_pixel(x, 1, Rgba([255, 0, 0, 255]));
                encoder
                    .encode_frame(Frame::from_parts(
                        img,
                        0,
                        0,
                        Delay::from_numer_denom_ms(ms, 1),
                    ))
                    .unwrap();
            }
        }
        bytes
    }
    #[test]
    fn png_and_webp_animation() {
        // Two 2x2 frames, solid red for 50 ms then translucent blue for 150 ms.
        for fixture in [
            "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAACGFjVEwAAAACAAAAAPONk3AAAAAaZmNUTAAAAAAAAAACAAAAAgAAAAAAAAAAAAEAFAAA/uxSegAAABVJREFUeJxj/M/A8J+BgYGBCUSAMAAfFwICAkezFAAAABpmY1RMAAAAAQAAAAIAAAACAAAAAAAAAAAAAwAUAAAfX+vOAAAAGWZkQVQAAAACeJxjZGD438DAwMDABCJAGAAWJwGDmRg/9wAAAABJRU5ErkJggg==",
            "UklGRoQAAABXRUJQVlA4WAoAAAASAAAAAQAAAQAAQU5JTQYAAAAAAAAAAABBTk1GKAAAAAAAAAAAAAEAAAEAADIAAAJWUDhMDwAAAC8BQAAABxD9j/4HIqL/AQBBTk1GKAAAAAAAAAAAAAEAAAEAAJYAAAJWUDhMDwAAAC8BQAAQBxDR/wIGIqL/AQA=",
        ] {
            let bytes = STANDARD.decode(fixture).unwrap();
            let c = crate::import::media::standalone(&bytes).unwrap();
            let mut player = Player::default();
            player.sync(&c, 0.);
            assert!(player.running());
            for (time, red, alpha) in [
                (0., 255, 255),
                (49., 255, 255),
                (50., 0, 128),
                (199., 0, 128),
                (200., 255, 255),
            ] {
                player.tick(&c, time);
                let px = player.frame(0).unwrap().pixel(0, 0).unwrap();
                assert_eq!((px.red(), px.alpha()), (red, alpha));
            }
            assert!(Clip::decode(&bytes, (2, 2), &mut 7, true).is_none());
        }
        let mut png = Cursor::new(Vec::new());
        RgbaImage::new(4, 4)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        assert!(!is_animated(png.get_ref()).unwrap());
    }
    #[test]
    fn timing_transparency_and_save() {
        let dir = std::env::temp_dir().join(format!(
            "mira-gif-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("demo.gif");
        let bytes = sample();
        std::fs::write(&path, &bytes).unwrap();
        let c = crate::import::load(&path)
            .unwrap()
            .pop()
            .unwrap()
            .unwrap()
            .1;
        let file = dir.join("demo.mira");
        crate::presets::export(&file, &c).unwrap();
        std::fs::remove_file(&path).unwrap();
        let mut c = crate::presets::import(&file)
            .unwrap()
            .pop()
            .unwrap()
            .unwrap()
            .1;
        let mut player = Player::default();
        player.sync(&c, 0.);
        let mut cache = crate::render::FrameCache::default();
        for (time, x) in [
            (0, 0),
            (39, 0),
            (40, 1),
            (169, 1),
            (170, 2),
            (239, 2),
            (240, 0),
        ] {
            player.tick(&c, time as f64);
            let pix = cache.draw_live(&c, 1., &Default::default(), &player);
            assert_eq!(pix.pixel(x, 1).unwrap().alpha(), 255);
            assert_eq!(pix.pixels().iter().filter(|p| p.alpha() > 0).count(), 1);
        }
        c.Layers[0].gif.as_mut().unwrap().playing = false;
        player.sync(&c, 240.);
        assert!(!player.running());
        {
            let gif = c.Layers[0].gif.as_mut().unwrap();
            gif.playing = true;
            gif.speed = 200;
            gif.looping = false;
        }
        player.sync(&c, 1000.);
        player.tick(&c, 1020.);
        assert_eq!(player.frame(0).unwrap().pixel(1, 1).unwrap().alpha(), 255);
        player.tick(&c, 1120.);
        assert!(player.ended(0));
        player.replay(0);
        player.tick(&c, 3000.);
        assert_eq!(player.frame(0).unwrap().pixel(0, 1).unwrap().alpha(), 255);
        assert!(Clip::decode(&bytes, (4, 4), &mut 12, true).is_none());
        assert!(Clip::decode(b"GIF89a", (4, 4), &mut { BUDGET }, true).is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
