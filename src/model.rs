#![allow(non_snake_case)]
use base64::{Engine, engine::general_purpose::STANDARD};
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum CloseAction {
    #[default]
    Ask,
    Tray,
    Exit,
}

pub const DEFAULT_UI_ZOOM: i32 = 65;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CanvasPrefs {
    pub Width: i32,
    pub Height: i32,
    pub Zoom: i32,
    pub Background: i32,
    pub Grid: bool,
    pub Axes: bool,
    pub Huge: bool,
}
impl Default for CanvasPrefs {
    fn default() -> Self {
        Self {
            Width: 65,
            Height: 65,
            Zoom: 1,
            Background: 0,
            Grid: false,
            Axes: true,
            Huge: false,
        }
    }
}
pub const MAX_LAYERS: usize = 16;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Design {
    #[serde(default)]
    pub pattern: u8,
    pub kind: i32,
    pub color: String,
    pub length: i32,
    pub width: i32,
    pub gap: i32,
    pub outline: i32,
    pub dot: i32,
    pub blur: i32,
    pub round: bool,
    pub top: bool,
}
impl Design {
    pub fn normalize(&mut self) {
        self.pattern = self.pattern.min(35);
        self.kind = self.kind.clamp(0, 3);
        self.length = self.length.clamp(1, 128);
        self.width = self.width.clamp(1, 128);
        self.gap = self.gap.clamp(0, 64);
        self.outline = self.outline.clamp(0, 8);
        self.blur = self.blur.clamp(0, 12);
        self.dot = self.dot.clamp(0, 48);
        self.color = crate::render::hex(crate::render::rgb(&self.color));
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Lettering {
    pub natural: i32,
    pub value: String,
    pub face: u8,
    pub px: i32,
    pub bold: bool,
    pub spacing: i32,
    pub color: String,
}
impl Lettering {
    pub const FONTS: [&'static str; 5] = ["Segoe UI", "Arial", "Consolas", "Georgia", "Impact"];
    fn normalize(&mut self) {
        self.value.retain(|c| !c.is_control());
        self.value = self.value.chars().take(36).collect();
        self.natural = self.natural.clamp(1, 1024);
        self.face = self.face.min(4);
        self.px = self.px.clamp(6, 80);
        self.spacing = self.spacing.clamp(0, 12);
        self.color = crate::render::hex(crate::render::rgb(&self.color));
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ArmPose {
    pub length: f32,
    pub width: f32,
    pub gap: f32,
    pub diameter: f32,
    pub line_color: String,
    pub dot_color: String,
    pub line_alpha: f32,
    pub dot_alpha: f32,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ArmAnimation {
    pub start: ArmPose,
    pub end: ArmPose,
    pub ring: f32,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ShapeInk {
    pub color: String,
    pub alpha: f32,
    pub blur: f32,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum ShapeKind {
    Ellipse,
    Rectangle,
    Triangle,
    Diamond,
}
impl Default for ShapeKind {
    fn default() -> Self {
        Self::Ellipse
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ShapeAnimation {
    #[serde(default)]
    pub kind: ShapeKind,
    pub width: f32,
    pub height: f32,
    pub stroke: f32,
    pub side: u32,
    pub fill: ShapeInk,
    pub edge: ShapeInk,
    pub end_fill: ShapeInk,
    pub end_edge: ShapeInk,
    pub bounce: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Motion {
    // 0 off, 1 automatic, 2 left mouse, 3 right mouse
    pub trigger: u8,
    pub duration: i32,
    pub delay: i32,
    pub repeat: bool,
    pub linear: bool,
    pub sine: i8,
    pub forward_loop: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arms: Option<ArmAnimation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(rename = "ellipse")]
    pub shape_animation: Option<ShapeAnimation>,
    pub reset_on_release: bool,
    pub scale: i32,
    pub turn: i32,
    pub dx: i32,
    pub dy: i32,
    pub fade: i32,
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            trigger: 0,
            duration: 400,
            delay: 0,
            repeat: false,
            linear: false,
            sine: 0,
            forward_loop: false,
            arms: None,
            shape_animation: None,
            reset_on_release: false,
            scale: 135,
            turn: 0,
            dx: 0,
            dy: 0,
            fade: 100,
        }
    }
}
impl Motion {
    fn normalize(&mut self) {
        self.trigger = self.trigger.min(3);
        if let Some(e) = &mut self.shape_animation {
            e.width = e.width.clamp(0.01, 1024.);
            e.height = e.height.clamp(0.01, 1024.);
            e.stroke = e.stroke.clamp(0., 32.);
            e.side = e.side.clamp(2, 1024);
            for ink in [&mut e.fill, &mut e.edge, &mut e.end_fill, &mut e.end_edge] {
                ink.alpha = ink.alpha.clamp(0., 1.);
                ink.blur = ink.blur.clamp(0., 32.);
            }
        }
        if let Some(arms) = &mut self.arms {
            for pose in [&mut arms.start, &mut arms.end] {
                pose.length = pose.length.clamp(0., 200.);
                pose.width = pose.width.clamp(0., 64.);
                pose.gap = pose.gap.clamp(0., 100.);
                pose.diameter = pose.diameter.clamp(0., 128.);
                pose.line_alpha = pose.line_alpha.clamp(0., 1.);
                pose.dot_alpha = pose.dot_alpha.clamp(0., 1.);
                pose.line_color = crate::render::hex(crate::render::rgb(&pose.line_color));
                pose.dot_color = crate::render::hex(crate::render::rgb(&pose.dot_color));
            }
            arms.ring = arms.ring.clamp(0., 64.);
        }
        self.duration = self.duration.clamp(40, 10000);
        self.delay = self.delay.clamp(0, 5000);
        self.scale = self.scale.clamp(1, 300);
        self.turn = self.turn.clamp(-360, 360);
        self.dx = self.dx.clamp(-512, 512);
        self.dy = self.dy.clamp(-512, 512);
        self.fade = self.fade.clamp(0, 100);
    }
    pub fn off(&self) -> bool {
        self == &Self::default()
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Layer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gif: Option<crate::playback::Gif>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lettering: Option<Lettering>,
    #[serde(default, skip_serializing_if = "Motion::off")]
    pub motion: Motion,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub design: Option<Design>,
    pub name: String,
    pub png: String,
    // Diameter in source pixels before the layer and editor transforms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dot_pixels: Option<f32>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub smooth: bool,
    pub canvas: CanvasPrefs,
    pub x: i32,
    pub y: i32,
    pub angle: i32,
    pub size: i32,
    pub opacity: i32,
    pub visible: bool,
}
impl Layer {
    pub fn media_bytes(&self) -> usize {
        self.png.len() + self.gif.as_ref().map_or(0, |g| g.data.len())
    }
    pub fn blank(name: String) -> Self {
        Self {
            name,
            design: None,
            gif: None,
            lettering: None,
            motion: Motion::default(),
            png: String::new(),
            dot_pixels: None,
            smooth: false,
            canvas: CanvasPrefs::default(),
            x: 0,
            y: 0,
            angle: 0,
            size: 65,
            opacity: 100,
            visible: true,
        }
    }
    pub fn image(name: String, img: &RgbaImage) -> Self {
        let mut layer = Self::blank(name);
        layer.png = encode(img);
        layer.size = img.width().max(img.height()) as i32;
        layer.canvas.Width = img.width() as i32;
        layer.canvas.Height = img.height() as i32;
        layer.canvas.Huge = layer.size > 256;
        layer
    }
    pub fn normalize(&mut self) {
        self.motion.normalize();
        if let Some(g) = &mut self.gif {
            g.speed = g.speed.clamp(10, 400);
        }
        if let Some(t) = &mut self.lettering {
            t.normalize();
        }
        if let Some(d) = &mut self.design {
            d.normalize();
        }
        self.x = self.x.clamp(-512, 512);
        self.y = self.y.clamp(-512, 512);
        self.size = self.size.clamp(1, 1024);
        self.dot_pixels = self.dot_pixels.filter(|d| (0.001..=1024.).contains(d));
        self.angle = self.angle.clamp(0, 360);
        self.opacity = self.opacity.clamp(0, 100);
        self.canvas.Width = self.canvas.Width.clamp(1, 1024);
        self.canvas.Height = self.canvas.Height.clamp(1, 1024);
        self.canvas.Huge |= self.canvas.Width.max(self.canvas.Height) > 256;
        self.canvas.Zoom = self
            .canvas
            .Zoom
            .clamp(1, if self.canvas.Huge { 32 } else { 8 });
        self.canvas.Background = self.canvas.Background.clamp(0, 3);
        self.name = self
            .name
            .chars()
            .filter(|c| !c.is_control())
            .take(28)
            .collect()
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub Layers: Vec<Layer>,
    pub Active: usize,
    pub English: bool,
    pub Canvas: CanvasPrefs,
    pub Length: i32,
    pub Gap: i32,
    pub Width: i32,
    pub Angle: i32,
    pub Diameter: i32,
    pub Radius: i32,
    pub Rim: i32,
    pub Alpha: i32,
    pub Outline: i32,
    pub Monitor: i32,
    pub Background: i32,
    pub Zoom: i32,
    pub Lines: bool,
    pub Dot: bool,
    pub Ring: bool,
    pub Round: bool,
    pub Top: bool,
    pub Visible: bool,
    pub Color: String,
    pub Mode: i32,
    pub BaseMode: i32,
    pub UiZoom: i32,
    pub WindowZoom: i32,
    pub CloseAction: CloseAction,
    pub X: i32,
    pub Y: i32,
    pub Vertical: i32,
    pub InnerAlpha: i32,
    pub OuterAlpha: i32,
    pub OuterLength: i32,
    pub OuterVertical: i32,
    pub OuterWidth: i32,
    pub OuterGap: i32,
    pub OuterAngle: i32,
    pub DotAlpha: i32,
    pub DotColor: String,
    pub DotBlur: i32,
    pub Chevron: bool,
    pub ChevronAngle: i32,
    pub ChevronRound: i32,
    pub RingAlpha: i32,
    pub EdgeAlpha: i32,
    pub ArtSize: i32,
    pub ArtAngle: i32,
    pub Outer: bool,
    pub OuterTop: bool,
    pub OuterRound: bool,
    pub Square: bool,
    pub Split: bool,
    pub OuterSplit: bool,
    pub OuterColor: String,
    pub EdgeColor: String,
    pub Drawing: String,
    pub Picture: String,
    pub Scale: f64,
    pub EditorScale: i32,
    pub Mods: i32,
    pub Vk: i32,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            Layers: Vec::new(),
            Active: 0,
            English: Default::default(),
            Canvas: CanvasPrefs::default(),
            Length: 10,
            Gap: 4,
            Width: 2,
            Angle: 0,
            Diameter: 4,
            Radius: 14,
            Rim: 2,
            Alpha: 100,
            Outline: 1,
            Monitor: 0,
            Background: 0,
            Zoom: 4,
            Lines: true,
            Dot: false,
            Ring: false,
            Round: false,
            Top: true,
            Visible: true,
            Color: "#5EF2BA".into(),
            Mode: Default::default(),
            BaseMode: 0,
            UiZoom: DEFAULT_UI_ZOOM,
            WindowZoom: 100,
            CloseAction: CloseAction::Ask,
            X: Default::default(),
            Y: Default::default(),
            Vertical: 10,
            InnerAlpha: 100,
            OuterAlpha: 75,
            OuterLength: 6,
            OuterVertical: 6,
            OuterWidth: 2,
            OuterGap: 20,
            OuterAngle: 0,
            DotAlpha: 100,
            DotColor: String::new(),
            DotBlur: 0,
            Chevron: false,
            ChevronAngle: 90,
            ChevronRound: 0,
            RingAlpha: 100,
            EdgeAlpha: 100,
            ArtSize: 64,
            ArtAngle: Default::default(),
            Outer: true,
            OuterTop: true,
            OuterRound: Default::default(),
            Square: Default::default(),
            Split: Default::default(),
            OuterSplit: Default::default(),
            OuterColor: "#FFFFFF".into(),
            EdgeColor: "#000000".into(),
            Drawing: "".into(),
            Picture: "".into(),
            Scale: 100.0,
            EditorScale: 100,
            Mods: 3,
            Vk: 72,
        }
    }
}
#[derive(Default, Serialize, Deserialize)]
pub struct Library {
    #[serde(default)]
    pub Items: Items,
}
#[derive(Default, Serialize, Deserialize)]
pub struct Items {
    #[serde(default)]
    pub Entry: Vec<Entry>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    pub Name: String,
    pub Style: Config,
}
pub fn data_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("CrosshairMira")
}
pub fn load<T: serde::de::DeserializeOwned + Default>(path: &Path) -> Result<T, String> {
    if !path.try_exists().map_err(|e| e.to_string())? {
        return Ok(T::default());
    }
    let contents = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    quick_xml::de::from_str(contents.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("{}: {}", path.display(), e))
}
pub fn save(path: &Path, obj: &impl Serialize) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::*;
    let data = quick_xml::se::to_string(obj).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("xml.tmp");
    std::fs::write(&tmp, data).map_err(|e| e.to_string())?;
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    if unsafe {
        MoveFileExW(
            wide(&tmp).as_ptr(),
            wide(path).as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(())
}
pub fn encode(image: &RgbaImage) -> String {
    let mut out = std::io::Cursor::new(Vec::new());
    image.write_to(&mut out, image::ImageFormat::Png).unwrap();
    STANDARD.encode(out.into_inner())
}
pub fn decode(data: &str) -> Option<RgbaImage> {
    let raw = STANDARD.decode(data).ok()?;
    let reader =
        image::ImageReader::with_format(std::io::Cursor::new(&raw), image::ImageFormat::Png);
    let (w, h) = reader.into_dimensions().ok()?;
    if w > 1024 || h > 1024 {
        return None;
    }
    Some(
        image::load_from_memory_with_format(&raw, image::ImageFormat::Png)
            .ok()?
            .into_rgba8(),
    )
}
pub const QUICK_SHAPES: usize = 7;
pub fn preset(n: usize) -> Config {
    let mut a = Config::default();
    match n {
        1 => {
            a.Lines = false;
            a.Dot = true;
            a.Diameter = 6
        }
        2 => {
            a.Lines = false;
            a.Ring = true;
            a.Dot = true;
            a.Radius = 10
        }
        3 | 6 => {
            a.Top = n == 6;
            a.Dot = true;
            a.Gap = 6
        }
        4 => {
            a.Angle = 45;
            a.Round = true;
            a.Width = 3
        }
        5 => {
            a.Ring = true;
            a.Dot = true;
            a.Length = 8;
            a.Gap = 10;
            a.Radius = 13
        }
        _ => {}
    }
    a
}
impl Config {
    pub fn editor_scale(&self) -> f32 {
        self.EditorScale.clamp(1, 300) as f32 / 100.
    }
    pub fn normalize(&mut self) {
        self.UiZoom = self.UiZoom.clamp(50, 100);
        self.WindowZoom = self.WindowZoom.clamp(50, 100);
        self.EditorScale = self.EditorScale.clamp(1, 300);
        self.Mode = self.Mode.clamp(0, 4);
        self.Layers.truncate(MAX_LAYERS);
        for layer in &mut self.Layers {
            layer.normalize();
        }
        self.Active = self.Active.min(self.Layers.len().saturating_sub(1));
        self.Monitor = self.Monitor.max(0);
        for n in [
            &mut self.Length,
            &mut self.Vertical,
            &mut self.OuterLength,
            &mut self.OuterVertical,
        ] {
            *n = (*n).clamp(1, 40)
        }
        for n in [&mut self.Width, &mut self.OuterWidth] {
            *n = (*n).clamp(1, 16)
        }
        for n in [
            &mut self.InnerAlpha,
            &mut self.OuterAlpha,
            &mut self.DotAlpha,
            &mut self.RingAlpha,
            &mut self.EdgeAlpha,
        ] {
            *n = (*n).clamp(0, 100)
        }
        self.Gap = self.Gap.clamp(0, 30);
        self.OuterGap = self.OuterGap.clamp(0, 48);
        self.Diameter = self.Diameter.clamp(1, 36);
        self.Radius = self.Radius.clamp(2, 60);
        self.Rim = self.Rim.clamp(1, 14);
        self.Angle = self.Angle.clamp(0, 360);
        self.DotBlur = self.DotBlur.clamp(0, 12);
        self.ChevronAngle = self.ChevronAngle.clamp(5, 180);
        self.ChevronRound = self.ChevronRound.clamp(0, 100);
        if self.DotColor.len() > 7 {
            self.DotColor.clear();
        }
        self.OuterAngle = self.OuterAngle.clamp(0, 180);
        self.Background = self.Background.clamp(0, 2);
        self.Zoom = self.Zoom.clamp(1, 8);
        self.Alpha = self.Alpha.clamp(0, 100);
        if !self.Scale.is_finite() {
            self.Scale = 100.
        }
        self.Scale = self.Scale.clamp(0.01, 1024.);
        self.ArtSize = self.ArtSize.clamp(4, 1024);
        self.Outline = self.Outline.clamp(0, 5);
        self.Canvas.Width = self.Canvas.Width.clamp(8, 1024);
        self.Canvas.Height = self.Canvas.Height.clamp(8, 1024);
        self.Canvas.Huge |= self.Canvas.Width.max(self.Canvas.Height) > 256;
        self.Canvas.Zoom = self
            .Canvas
            .Zoom
            .clamp(1, if self.Canvas.Huge { 32 } else { 8 });
        self.Canvas.Background = self.Canvas.Background.clamp(0, 3);
    }
    pub fn enter_editor(&mut self) {
        if self.Mode < 2 {
            self.BaseMode = self.Mode;
        }
        if matches!(self.Mode, 2 | 3) || self.Layers.is_empty() {
            let image = self.Mode == 3;
            let mut l = Layer::blank(
                if self.English {
                    if image { "Image" } else { "Drawing" }
                } else if image {
                    "Картинка"
                } else {
                    "Рисунок"
                }
                .into(),
            );
            if image {
                if let Some(img) = decode(&self.Picture) {
                    l = Layer::image(l.name, &img);
                }
                l.angle = self.ArtAngle;
            } else if self.Mode == 2 || !self.Drawing.is_empty() {
                l.png = self.Drawing.clone();
                l.canvas = self.Canvas.clone();
            }
            if self.Mode >= 2 {
                l.size = self.ArtSize;
                l.opacity = self.Alpha;
            }
            self.Layers = vec![l];
            self.Active = 0;
        }
        self.Mode = 4;
    }
    pub fn apply(&mut self, mut a: Self) {
        a.normalize();
        if a.Mode < 2 {
            a.Layers = std::mem::take(&mut self.Layers);
            a.Active = self.Active;
            a.EditorScale = self.EditorScale;
        }
        a.UiZoom = self.UiZoom;
        a.WindowZoom = self.WindowZoom;
        a.CloseAction = self.CloseAction;
        a.Monitor = self.Monitor;
        a.X = self.X;
        a.Y = self.Y;
        a.Zoom = self.Zoom;
        a.Background = self.Background;
        a.Mods = self.Mods;
        a.Vk = self.Vk;
        a.Visible = self.Visible;
        a.English = self.English;
        if a.Mode != 2 {
            a.Drawing = std::mem::take(&mut self.Drawing);
            a.Canvas = self.Canvas.clone()
        }
        if a.Mode != 3 {
            a.Picture = std::mem::take(&mut self.Picture)
        }
        *self = a;
    }
}
