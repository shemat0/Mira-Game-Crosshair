use crate::{model::Config, presets::valid};
use serde_json::Value;
use std::{
    io::{Cursor, Read},
    path::Path,
};
#[path = "import/layers.rs"]
mod layers;
const MAX: u64 = 256 * 1024;
pub fn load(path: &Path) -> Option<(String, Config)> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX {
        return None;
    }
    if bytes.starts_with(b"PK") {
        let mut archive = zip::ZipArchive::new(Cursor::new(&bytes)).ok()?;
        if archive.len() > 16 {
            return None;
        }
        let mut data = None;
        for i in 0..archive.len() {
            let f = archive.by_index(i).ok()?;
            if f.enclosed_name().is_none() || f.is_symlink() {
                return None;
            }
            if matches!(
                f.name(),
                "crosshairs/" | "manifest.json" | "crosshairs/manifest.json"
            ) {
                continue;
            }
            let id = f
                .name()
                .strip_prefix("crosshairs/")?
                .strip_suffix(".json")?;
            if id.is_empty()
                || !id.bytes().all(|b| b.is_ascii_digit())
                || data.is_some()
                || f.size() > MAX
            {
                return None;
            }
            let mut buf = Vec::new();
            f.take(MAX + 1).read_to_end(&mut buf).ok()?;
            if buf.len() as u64 > MAX {
                return None;
            }
            data = Some(buf)
        }
        parse(&data?)
    } else {
        parse(&bytes)
    }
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
fn parse(bytes: &[u8]) -> Option<(String, Config)> {
    let obj: Value = serde_json::from_slice(bytes).ok()?;
    let models = obj["model"].as_array()?;
    if models.len() > 1 {
        let name = obj["name"]
            .as_str()
            .filter(|n| valid(n))
            .unwrap_or("Imported");
        return Some((name.into(), layers::convert(models)?));
    }
    let [m] = models.as_slice() else {
        return None;
    };
    if m["type"] != "model" || m["layer"]["size"].as_f64() != Some(1.) {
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
        c.Gap = number(&l["offset"], 0., 30.)?.round() as i32;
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
    let name = obj["name"]
        .as_str()
        .filter(|n| valid(n))
        .unwrap_or("Imported");
    Some((name.into(), c))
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
}
