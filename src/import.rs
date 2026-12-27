use crate::{model::Config, presets::valid};
use serde_json::Value;
use std::{
    io::{Cursor, Read},
    path::Path,
};
#[path = "import/layers.rs"]
mod layers;
pub(crate) mod media;
pub fn thumbnail(bytes: &[u8]) -> Option<image::RgbaImage> {
    media::decode(bytes, &mut { 4096 * 4096 })
}
const MAX: u64 = 16 * 1024 * 1024;
// Bound work across all JSON files, including repeated references to one image.
const PIXELS: u64 = 96 * 1024 * 1024;
const MAX_PRESETS: usize = 64;
type Assets = std::collections::BTreeMap<String, Vec<u8>>;
pub type Batch = Vec<Option<(String, Config)>>;

pub fn load(path: &Path) -> Option<Batch> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX {
        return None;
    }
    if !bytes.starts_with(b"PK") {
        if image::guess_format(&bytes).is_ok() {
            let name = path
                .file_stem()?
                .to_str()
                .filter(|n| valid(n))
                .unwrap_or("Imported");
            return Some(vec![Some((name.into(), media::standalone(&bytes)?))]);
        }
        return Some(vec![parse_with(&bytes, &Assets::new(), &mut { PIXELS })]);
    }
    package(&bytes)
}

pub(crate) fn package(bytes: &[u8]) -> Option<Batch> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    if archive.len() > 256 {
        return None;
    }
    let mut remaining = MAX;
    let mut files = Assets::new();
    let mut docs = vec![];
    for i in 0..archive.len() {
        let f = archive.by_index(i).ok()?;
        let name = f.name().to_ascii_lowercase();
        if f.enclosed_name().is_none()
            || f.is_symlink()
            || name.contains(['\\', ':'])
            || name.split('/').any(|p| p == "..")
        {
            return None;
        }
        if f.is_dir() || name.rsplit('/').next() == Some("manifest.json") {
            continue;
        }
        if name.ends_with(".json") {
            if docs.len() >= MAX_PRESETS {
                return None;
            }
            docs.push(name.clone());
        } else if !media::image_name(&name) {
            return None;
        }
        if f.size() > remaining {
            return None;
        }
        let mut buf = Vec::new();
        f.take(remaining + 1).read_to_end(&mut buf).ok()?;
        remaining = remaining.checked_sub(buf.len() as u64)?;
        if files.insert(name, buf).is_some() {
            return None;
        }
    }
    if docs.is_empty() && files.len() == 1 {
        return Some(vec![Some((
            "Imported".into(),
            media::standalone(files.values().next()?)?,
        ))]);
    }
    let mut total = 0usize;
    let mut results = vec![];
    let mut budget = PIXELS;
    for name in docs {
        let result = parse_with(files.get(&name)?, &files, &mut budget);
        if let Some((_, c)) = &result {
            total += c.Layers.iter().map(|l| l.media_bytes()).sum::<usize>();
            if total > 32 * 1024 * 1024 {
                return None;
            }
        }
        results.push(result);
    }
    (!results.is_empty()).then_some(results)
}
fn number(v: &Value, min: f64, max: f64) -> Option<f64> {
    let n = v.as_f64()?;
    (min..=max).contains(&n).then_some(n)
}
fn percent(v: &Value) -> Option<i32> {
    Some((number(v, 0., 1.)? * 100.).round() as i32)
}
fn color(v: &Value) -> Option<String> {
    let s = v.as_str()?;
    (s.len() == 7 && s.starts_with('#') && s.bytes().skip(1).all(|b| b.is_ascii_hexdigit()))
        .then(|| s.to_ascii_uppercase())
}
#[cfg(test)]
fn parse(bytes: &[u8]) -> Option<(String, Config)> {
    parse_with(bytes, &Assets::new(), &mut { PIXELS })
}
// Use the same #RRGGBBAA handling for both the idle and firing states.
fn normalize_colors(model: &mut Value) -> Option<()> {
    for key in ["line", "dot", "outline"] {
        if let Some(ink) = model.get_mut(key) {
            normalize_ink(ink)?;
        }
    }
    normalize_ink(model)
}
fn normalize_ink(ink: &mut Value) -> Option<()> {
    let Some(hex) = ink["color"].as_str() else {
        return Some(());
    };
    if hex.len() != 9 || !hex.starts_with('#') {
        return Some(());
    }
    if !hex[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let alpha = f64::from(u8::from_str_radix(&hex[7..], 16).ok()?) / 255.;
    let opacity = if ink["opacity"].is_null() {
        1.
    } else {
        number(&ink["opacity"], 0., 1.)?
    };
    ink["color"] = Value::from(&hex[..7]);
    ink["opacity"] = Value::from(opacity * alpha);
    Some(())
}
fn parse_with(bytes: &[u8], assets: &Assets, budget: &mut u64) -> Option<(String, Config)> {
    let mut obj: Value =
        serde_json::from_slice(bytes.strip_prefix(&[239, 187, 191]).unwrap_or(bytes)).ok()?;
    let cleaned = obj["name"]
        .as_str()
        .unwrap_or("")
        .replace(['(', ')', '[', ']'], "");
    let name = Some(cleaned.as_str())
        .filter(|n| valid(n))
        .unwrap_or("Imported");
    let models = if obj.is_array() {
        obj.as_array_mut()?
    } else {
        obj.get_mut("model")?.as_array_mut()?
    };
    for model in models.iter_mut() {
        normalize_colors(model)?;
        if let Some(firing) = model.get_mut("firingOptions") {
            normalize_colors(firing)?;
        }
    }
    let style = if let [m] = models.as_slice() {
        advanced(m).or_else(|| layers::convert(models, assets, budget))?
    } else {
        layers::convert(models, assets, budget)?
    };
    Some((name.into(), style))
}

fn advanced(m: &Value) -> Option<Config> {
    if layers::animation(m).is_some()
        || m["rotation"].as_f64().unwrap_or(0.) != 0.
        || m["opacity"].as_f64().unwrap_or(1.) != 1.
        || !layers::geometry(m)
        || m["layer"]["size"].as_f64().unwrap_or(1.) != 1.
        || ["x", "y"]
            .iter()
            .any(|k| m["position"][*k].as_f64().unwrap_or(0.) != 0.)
        || m["line"]["armCount"].as_u64().unwrap_or(4) != 4
        || !m["line"]["visibleArms"].is_null()
        || m["line"]["shape"] == "image"
        || !m["layer"]["rotation"].is_null()
        || m["layer"]["opacity"].as_f64().unwrap_or(1.) != 1.
    {
        return None;
    }
    let (d, l, o) = (&m["dot"], &m["line"], &m["outline"]);
    let mut c = Config {
        Mode: 1,
        Outer: false,
        Lines: false,
        Dot: false,
        Outline: 0,
        ..Config::default()
    };
    c.EdgeAlpha = percent(&o["opacity"])?;
    if c.EdgeAlpha > 0 {
        c.Outline = number(&o["thickness"], 0., 5.)?.round() as i32;
        c.EdgeColor = color(&o["color"])?;
        if o["blur"].as_f64().unwrap_or(0.) != 0. {
            return None;
        }
    }
    c.DotAlpha = percent(&d["opacity"])?;
    c.InnerAlpha = percent(&l["opacity"])?;
    if c.DotAlpha > 0 && number(&d["diameter"], 0., 36.)? > 0. {
        c.Dot = true;
        c.Diameter = d["diameter"].as_f64()?.round().max(1.) as i32;
        c.Color = color(&d["color"])?;
        c.Square = match d["shape"].as_str()? {
            "circle" => false,
            "square" => true,
            _ => return None,
        };
        c.DotBlur = number(&d["blur"], 0., 12.)?.round() as i32;
    }
    if c.InnerAlpha > 0 && number(&l["length"], 0., 40.)? > 0. {
        if l["blur"].as_f64().unwrap_or(0.) != 0. {
            return None;
        }
        let dirs = l["visible"].as_array()?;
        if !["left", "right", "bottom"]
            .iter()
            .all(|v| dirs.iter().any(|x| x == *v))
        {
            return None;
        }
        c.Top = dirs.iter().any(|x| x == "top");
        c.Lines = true;
        c.Length = l["length"].as_f64()?.round().max(1.) as i32;
        c.Width = number(&l["thickness"], 1., 16.)?.round() as i32;
        let gap = if l["shape"] == "rectangle" {
            number(&l["offset"], 0., 60.)? * 0.5
        } else {
            number(&l["offset"], 0., 30.)?
        };
        if gap.fract() != 0. {
            return None;
        }
        c.Gap = gap as i32;
        c.Angle = number(&l["rotation"], -360., 360.)?
            .round()
            .rem_euclid(360.) as i32;
        let line_color = color(&l["color"])?;
        if c.Dot && c.Color != line_color {
            c.DotColor = c.Color.clone();
        }
        c.Color = line_color;
        match l["shape"].as_str()? {
            "rectangle" => c.Round = l["roundness"].as_f64().unwrap_or(0.) >= 0.5,
            "chevronOut" => {
                c.Chevron = true;
                c.ChevronAngle = number(&l["angle"], 5., 180.)?.round() as i32;
                c.ChevronRound = percent(&l["roundness"])?;
            }
            _ => return None,
        }
    }
    if !c.Lines && !c.Dot {
        return None;
    }
    Some(c)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_untrusted_input() {
        assert!(parse(br#"{"model":[]}"#).is_none());
        assert!(parse(br#"{"model":[{"type":"image"}]}"#).is_none());
        assert!(parse(br#"{"model":[{},{}]}"#).is_none());
        assert!(color(&Value::from("#zzzzzz")).is_none());
    }
    #[test]
    fn rgba_colors_preserve_transparency_and_layer_count() {
        let model = serde_json::json!({"type":"model","dot":{"shape":"circle","color":"#00000000","diameter":2,"opacity":1},"line":{"color":"#FF408080","opacity":0.5,"shape":"rectangle","visible":["right"],"length":4,"thickness":2},"outline":{"opacity":0}});
        let obj = serde_json::json!({"name":"Example [Animated]","model":[model,model]});
        let (name, c) = parse(obj.to_string().as_bytes()).unwrap();
        assert_eq!(name, "Example Animated");
        assert_eq!(c.Layers.len(), 2);
        let img = crate::model::decode(&c.Layers[0].png).unwrap();
        assert_eq!(img.pixels().map(|p| p[3]).max(), Some(64));
        assert!(img.pixels().all(|p| p[3] == 0 || p[0] > 0));
        assert!(parse(obj.to_string().replace("#FF408080", "#FF4080ZZ").as_bytes()).is_none());
    }
    #[test]
    fn static_dot() {
        let (name,c)=parse(br##"{"name":"../file","model":[{"type":"model","layer":{"size":1},"dot":{"opacity":1,"shape":"circle","color":"#12AAFF","diameter":5,"blur":2},"outline":{"opacity":0},"line":{"opacity":0}}]}"##).unwrap();
        assert_eq!(name, "Imported");
        assert!(c.Dot && !c.Lines && !c.Outer);
        assert_eq!(c.DotBlur, 2);
        let pix = crate::render::render(&c, None, 1.);
        assert!(
            pix.pixels()
                .iter()
                .any(|p| p.alpha() > 0 && p.alpha() < 255)
        );
    }
    #[test]
    fn mixed_models() {
        let obj = serde_json::json!({"model":[
            {"type":"text","text":"M","fontSize":12,"color":"#ffffff","position":{"x":2,"y":10}},
            {"line":{"length":10,"thickness":4,"offset":6,"shape":"triangle","armCount":6,"visible":["top","bottom","left","right"],"color":"#123456"}},
            {"type":"model","line":{"length":3,"shape":"image","image":""},"dot":{"diameter":3,"shape":"circle","color":"#abcdef"}}
        ]});
        let (_, c) = parse(obj.to_string().as_bytes()).unwrap();
        assert_eq!(c.Layers.len(), 3);
        assert_eq!((c.Layers[0].x, c.Layers[0].y), (2, 10));
        for layer in &c.Layers {
            assert!(
                crate::model::decode(&layer.png)
                    .unwrap()
                    .pixels()
                    .any(|p| p[3] > 0)
            );
        }
    }
    #[test]
    fn package_assets_and_paths() {
        use std::io::Write;
        let mut png = Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(2, 2, image::Rgba([1, 2, 3, 255]))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let archive = |path: &str| {
            let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            zip.start_file(path, opts).unwrap();
            zip.write_all(png.get_ref()).unwrap();
            for name in ["a.json", "b.json"] {
                zip.start_file(name, opts).unwrap();
                zip.write_all(br#"{"model":[{"type":"draw","image":"icon.png","width":55,"height":55,"layer":{"size":2.2}}]}"#).unwrap();
            }
            zip.finish().unwrap().into_inner()
        };
        let batch = package(&archive("icon.png")).unwrap();
        assert_eq!(batch.len(), 2);
        for item in batch {
            assert_eq!(item.unwrap().1.Layers[0].size, 121);
        }
        assert!(package(&archive("../icon.png")).is_none());
        assert!(package(&archive("bad.exe")).is_none());
        assert!(
            parse(br#"{"model":[{"type":"image","image":"https://example.org/a.png"}]}"#).is_none()
        );
        assert!(
            parse(br#"{"model":[{"type":"image","image":"data:image/png;base64,xxx"}]}"#).is_none()
        );
    }
    #[test]
    fn small_glowing_circle_scales_without_square_corners() {
        let obj = serde_json::json!({"model":[{"type":"model",
          "dot":{"diameter":2,"opacity":1,"shape":"circle","color":"#fefefe","blur":0},
          "outline":{"color":"#5700ff","opacity":1,"blur":1,"thickness":1},
          "line":{"opacity":0}
        }]});
        let (_, mut c) = parse(obj.to_string().as_bytes()).unwrap();
        let layer = &c.Layers[0];
        assert_eq!(layer.size, 12);
        assert_eq!(
            layer.dot_pixels.unwrap() * layer.size as f32 / layer.canvas.Width as f32,
            2.
        );
        for scale in [100, 300] {
            c.EditorScale = scale;
            let pix = crate::render::render(&c, None, 1.);
            let mid = pix.width() / 2;
            assert_eq!(mid, 6 * scale as u32 / 100);
            assert!(pix.pixel(mid, mid).unwrap().red() > 100);
            let preview = crate::render::render(&c, None, 16.);
            let m = preview.width() / 2;
            let r = 16 * scale as u32 / 100;
            let x = r * 4 / 5;
            assert!(preview.pixel(m + x, m).unwrap().green() > 220);
            assert!(preview.pixel(m + x, m + x).unwrap().green() < 30);
            assert!(preview.pixel(m + r * 2, m).unwrap().blue() > 30);
            if scale == 300 {
                assert!(pix.pixel(mid + 2, mid + 2).unwrap().green() < 80);
            }
        }
    }
    #[test]
    fn image_arms_keep_source_and_optional_pose() {
        let mut assets = Assets::new();
        let mut png = Cursor::new(Vec::new());
        let img = image::RgbaImage::from_fn(12, 12, |_, y| {
            image::Rgba([255, 255, 255, if y < 6 { 255 } else { 0 }])
        });
        img.write_to(&mut png, image::ImageFormat::Png).unwrap();
        assets.insert("stamp.png".into(), png.into_inner());
        let model = serde_json::json!({"type":"model","line":{"length":5,"thickness":39,"offset":2,"image":"stamp.png","shape":"image","flipImage":true,"armCount":5,"rotation":180},"firingOptions":{"line":{"length":41,"rotation":324},"layer":{"size":0.9}}});
        let c = layers::convert(&[model], &assets, &mut { PIXELS }).unwrap();
        assert_eq!(c.Layers.len(), 3);
        assert!(c.Layers[0].visible && !c.Layers[1].visible && !c.Layers[2].visible);
        assert_ne!(c.Layers[0].png, c.Layers[1].png);
        assert_eq!(crate::model::decode(&c.Layers[2].png).unwrap(), img);
        assert!(c.Layers[0].canvas.Width > c.Layers[0].size);
    }
    #[test]
    fn held_fades_use_independent_delays_and_reset() {
        let dot = serde_json::json!({"type":"model","dot":{"opacity":1,"diameter":6,"shape":"circle","color":"#ff0000","blur":0},"line":{"opacity":0,"length":10},"outline":{"opacity":0}});
        let mut fading = dot.clone();
        fading["firingOptions"] = serde_json::json!({"mouseButton":"left","pressType":"hold","releaseBehavior":"reset","easing":"linear","duration":0.1,"startDelay":0.1,"dot":{"opacity":0},"line":{"offset":246,"opacity":0}});
        assert!(advanced(&fading).is_none());
        let mut late = fading.clone();
        late["firingOptions"]["startDelay"] = Value::from(0.8);
        let c = layers::convert(&[dot, fading, late], &Assets::new(), &mut { PIXELS }).unwrap();
        let mut player = crate::motion::Player::default();
        for (now, left, right, want) in [
            (0., false, true, [0., 0., 0.]),
            (100., true, false, [0., 0., 0.]),
            (225., true, false, [0., 0.25, 0.]),
            (950., true, false, [0., 1., 0.5]),
            (1000., true, false, [0., 1., 1.]),
            (1001., false, false, [0., 0., 0.]),
            (1002., true, false, [0., 0., 0.]),
        ] {
            assert_eq!(&player.tick(&c, now, left, right)[..3], &want);
        }
    }
    #[test]
    fn workshop_array_and_animated_ring() {
        let models = serde_json::json!([{"type":"model","line":{"length":7,"thickness":2,"offset":4,"opacity":1,"shape":"rectangle","visible":["top","right","left","bottom"],"color":"#11AA44","blur":0,"rotation":0},"dot":{"diameter":6,"opacity":1,"shape":"ring","color":"#ffffff","thickness":0,"blur":0},"outline":{"opacity":0},"firingOptions":{"duration":1,"mouseButton":"right","easing":"easeInSine","releaseBehavior":"reset","line":{"length":3,"color":"#FF8800"}}}]);
        let (_, c) = parse(models.to_string().as_bytes()).unwrap();
        assert!(c.Layers[0].motion.arms.is_some());
        let mut player = crate::motion::Player::default();
        player.tick(&c, 0., false, true);
        assert!((player.tick(&c, 500., false, true)[0] - 0.29289).abs() < 0.001);
        assert_eq!(player.tick(&c, 1000., false, true)[0], 1.);
    }
}

#[test]
fn ellipse_import() {
    let (_,c)=parse(br##"{"model":[
      {"type":"shape","shape":"circle","width":34,"height":25,"opacity":0,
       "anchor":{"x":"left","y":"top"},"position":{"x":-17,"y":-12},
       "outline":{"color":"#00ff00","opacity":0.8,"thickness":1}},
      {"type":"shape","shape":"circle","width":4,"height":4,"color":"#0000ff",
       "firingOptions":{"duration":0.1,"color":"#ff0000","easing":"easeInBounce","releaseBehavior":"reset"}}
    ]}"##).unwrap();
    assert_eq!(c.Layers.len(), 2);
    assert_eq!((c.Layers[0].x, c.Layers[0].y), (0, 0));
    let mut player = crate::motion::Player::default();
    let mut cache = crate::render::FrameCache::default();
    let mut draw = |t, down| cache.draw(&c, 4., &player.tick(&c, t, down, false));
    let start = draw(0., false);
    let mid = start.width() / 2;
    assert_eq!(start.pixel(mid, mid).unwrap().blue(), 255);
    assert!(start.pixel(mid + 68, mid).unwrap().green() > 0);
    assert!(start.pixel(mid, mid + 50).unwrap().green() > 0);
    draw(10., true);
    assert_eq!(draw(120., true).pixel(mid, mid).unwrap().red(), 255);
    assert!(draw(140., false).data() == start.data());
}

#[test]
fn shape_families_and_rgba() {
    for name in [
        "circle",
        "ellipse",
        "oval",
        "rectangle",
        "rect",
        "square",
        "triangle",
        "diamond",
    ] {
        let models = serde_json::json!([{"type":"shape","shape":name,"width":18,"height":14,
            "color":"#ff000080","opacity":0.5,"outline":{"color":"#ff000080","thickness":1},
            "firingOptions":{"mouseButton":"right","color":"#00ff00ff","opacity":1,
            "outline":{"color":"#00000000"}}}]);
        let (_, c) = parse(models.to_string().as_bytes()).unwrap();
        let m = &c.Layers[0].motion;
        assert_eq!(m.trigger, 3);
        let spec = m.shape_animation.as_ref().unwrap();
        let base = spec.raster(0.);
        let mid = base.width() / 2;
        assert_eq!(base.pixel(mid, mid).unwrap().alpha(), 64);
        assert_eq!(spec.raster(1.).pixel(mid, mid).unwrap().green(), 255);
        assert_eq!(spec.end_edge.alpha, 0.);
        let xml = quick_xml::se::to_string(m).unwrap();
        assert_eq!(
            &quick_xml::de::from_str::<crate::model::Motion>(&xml).unwrap(),
            m
        );
    }
}
