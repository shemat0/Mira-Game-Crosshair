use crate::presets::{self, Store};
use crate::{
    model::*,
    render::*,
    win::{self, Screen},
};
use egui::*;
use image::RgbaImage;
use std::path::PathBuf;
use windows_sys::Win32::Foundation::HWND;
pub(crate) mod chrome;
mod editor;
mod files;
mod help;
mod history;
mod hotkeys;
mod layers;
mod paint;
mod workshop;
use paint::Canvas;
const BG: Color32 = Color32::from_rgb(16, 18, 22);
const PANEL: Color32 = Color32::from_rgb(25, 28, 34);
const TILE: Color32 = Color32::from_rgb(37, 41, 49);
const MUTED: Color32 = Color32::from_rgb(175, 186, 200);
const MINT: Color32 = Color32::from_rgb(94, 242, 186);
const ACTIVE: Color32 = Color32::from_rgb(32, 62, 55);
const WHITE: Color32 = Color32::from_rgb(238, 242, 247);
fn l(en: bool, r: &'static str, e: &'static str) -> &'static str {
    if en { e } else { r }
}
pub fn style(ctx: &Context) {
    let mut s = (*ctx.global_style()).clone();
    s.visuals = Visuals::dark();
    s.visuals.panel_fill = BG;
    s.visuals.window_fill = PANEL;
    s.visuals.extreme_bg_color = TILE;
    s.visuals.selection.bg_fill = ACTIVE;
    s.visuals.widgets.active.bg_fill = MINT;
    s.visuals.widgets.hovered.bg_fill = MINT;
    s.visuals.widgets.inactive.bg_fill = Color32::from_rgb(64, 73, 84);
    s.visuals.widgets.inactive.bg_stroke = Stroke::new(1_f32, MINT);
    s.spacing.slider_width = 190.;
    s.animation_time = 0.;
    s.visuals.override_text_color = Some(WHITE);
    ctx.set_global_style(s);
    let mut fonts = FontDefinitions::default();
    if let Ok(data) = std::fs::read(
        std::path::Path::new(&std::env::var_os("WINDIR").unwrap_or_default())
            .join("Fonts/segoeui.ttf"),
    ) {
        fonts
            .font_data
            .insert("segoe".into(), FontData::from_owned(data).into());
        fonts
            .families
            .get_mut(&FontFamily::Proportional)
            .unwrap()
            .insert(0, "segoe".into());
    }
    ctx.set_fonts(fonts);
}
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn text(ui: &Ui, x: f32, y: f32, s: &str, size: f32, color: Color32) {
    ui.painter().text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        s,
        FontId::proportional(size),
        color,
    );
}
fn center(ui: &Ui, r: Rect, s: &str, size: f32, color: Color32) {
    ui.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        s,
        FontId::proportional(size),
        color,
    );
}
fn card(ui: &Ui, r: Rect) {
    ui.painter().rect_filled(r, 13., PANEL);
    ui.painter()
        .rect_stroke(r, 13., Stroke::new(1.0f32, TILE), StrokeKind::Inside);
}
fn hit(ui: &Ui, r: Rect) -> Response {
    ui.interact(
        r,
        ui.id().with((r.min.x as i32, r.min.y as i32)),
        Sense::click(),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}
fn btn(ui: &Ui, r: Rect, s: &str, on: bool) -> bool {
    let b = hit(ui, r);
    ui.painter().rect_filled(
        r,
        7.,
        if on {
            ACTIVE
        } else if b.hovered() {
            Color32::from_rgb(50, 60, 69)
        } else {
            TILE
        },
    );
    if on {
        ui.painter().rect_stroke(
            r,
            7.,
            Stroke::new(1.0f32, Color32::from_rgb(57, 120, 97)),
            StrokeKind::Inside,
        );
    }
    center(ui, r, s, 14., if on { MINT } else { WHITE });
    b.clicked()
}
fn line(ui: &Ui, x: f32, y: f32, w: f32) {
    ui.painter()
        .hline(x..=x + w, y, Stroke::new(1.0f32, Color32::from_gray(52)));
}
fn logo(ui: &Ui, p: Pos2) {
    let st = Stroke::new(2.4f32, MINT);
    ui.painter().circle_stroke(p, 12., st);
    ui.painter().circle_filled(p, 2., MINT);
    for v in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
        ui.painter().line_segment([p + v * 6., p + v * 18.], st);
    }
}
fn texture(ui: &Ui, p: &tiny_skia::Pixmap) -> TextureHandle {
    ui.ctx().load_texture(
        "sight",
        ColorImage::from_rgba_premultiplied([p.width() as _, p.height() as _], p.data()),
        TextureOptions::NEAREST,
    )
}
fn drawtex(ui: &Ui, t: &TextureHandle, r: Rect, scale: f32) {
    let size = t.size_vec2() * scale;
    ui.painter_at(r).image(
        t.id(),
        Rect::from_center_size(r.center(), size),
        rect(0., 0., 1., 1.),
        Color32::WHITE,
    );
}
pub struct App {
    hwnd: HWND,
    dir: PathBuf,
    pub c: Config,
    pub choice: bool,
    pub quit: bool,
    pub window: chrome::WindowState,
    pub capture: bool,
    pub pinned_click_through: Option<bool>,
    keys: hotkeys::Keys,
    pub held: Option<Config>,
    pub moving: bool,
    pub screens: Vec<Screen>,
    pub hot: i32,
    pub tried: bool,
    tab: i32,
    page: i32,
    startup: i32,
    manual: Option<bool>,
    position: Option<(i32, i32)>,
    move_start: (i32, i32),
    name: String,
    workshop: workshop::Browser,
    document: files::Document,
    notice: String,
    lib: Option<Library>,
    confirm: Option<(usize, bool)>,
    preview: Option<(Config, TextureHandle)>,
    pub gifs: crate::playback::Player,
    pub phase: crate::motion::Frame,
    pub simulate: u8,
    preview_cache: FrameCache,
    icons: Vec<TextureHandle>,
    thumbs: std::collections::HashMap<usize, TextureHandle>,
    canvas: Canvas,
    history: history::History,
    studio: layers::Studio,
    remove_layer: Option<usize>,
    photo: Option<RgbaImage>,
    saved: Option<Config>,
}
impl App {
    pub fn new(hwnd: HWND, auto: bool, hidden: bool) -> Result<Self, String> {
        Self::from_dir(hwnd, auto, hidden, data_dir())
    }
    fn from_dir(hwnd: HWND, auto: bool, hidden: bool, dir: PathBuf) -> Result<Self, String> {
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        for f in ["config.xml", "presets.xml"] {
            let path = dir.join(f);
            if !path.exists() {
                let old = dir.parent().unwrap().join("MiraCrosshair").join(f);
                if old.is_file() {
                    std::fs::copy(old, &path).map_err(|e| e.to_string())?;
                }
            }
            if path.exists() {
                let backup = path.with_extension("before-rust.xml");
                if !backup.exists() {
                    std::fs::copy(&path, backup).map_err(|e| e.to_string())?;
                }
            }
        }
        // Retry on the library screen and report any failure there.
        let _ = Store::open(&dir).and_then(|store| store.migrate());
        let mut c: Config = load(&dir.join("config.xml"))?;
        c.normalize();
        let manual = auto.then_some(c.Visible);
        if auto {
            c.Visible = !hidden
        }
        Ok(Self {
            hwnd,
            keys: hotkeys::Keys::load(&dir),
            held: None,
            dir,
            c,
            choice: !auto,
            quit: false,
            window: Default::default(),
            capture: false,
            pinned_click_through: None,
            moving: false,
            screens: win::screens(),
            hot: 0,
            tried: false,
            tab: 0,
            page: 0,
            startup: win::startup(),
            manual,
            position: None,
            move_start: (0, 0),
            name: String::new(),
            workshop: Default::default(),
            document: Default::default(),
            notice: String::new(),
            lib: None,
            confirm: None,
            preview: None,
            gifs: Default::default(),
            phase: Default::default(),
            simulate: 0,
            preview_cache: Default::default(),
            icons: vec![],
            thumbs: Default::default(),
            canvas: Canvas::default(),
            history: Default::default(),
            studio: Default::default(),
            remove_layer: None,
            photo: None,
            saved: None,
        })
    }
    pub fn show_motion(&self) -> bool {
        self.tab == 0 && self.c.Mode == 4 && !self.studio.paint
    }
    pub fn ui_zoom(&self) -> i32 {
        if self.window.maximized {
            self.c.UiZoom
        } else {
            self.c.WindowZoom
        }
    }
    fn set_ui_zoom(&mut self, zoom: i32) {
        let target = if self.window.maximized {
            &mut self.c.UiZoom
        } else {
            &mut self.c.WindowZoom
        };
        *target = zoom.clamp(50, 100);
    }
    pub fn zoom_by(&mut self, delta: i32) {
        let default = if self.window.maximized {
            DEFAULT_UI_ZOOM
        } else {
            100
        };
        self.set_ui_zoom(if delta == 0 {
            default
        } else {
            self.ui_zoom() + delta
        });
    }
    pub fn monitor(&self) -> Screen {
        self.screens
            .get(self.c.Monitor as usize)
            .copied()
            .unwrap_or(self.screens[0])
    }
    pub fn clamp_position(&mut self) {
        if self.c.Monitor as usize >= self.screens.len() {
            self.c.Monitor = 0
        }
        let m = self.monitor();
        self.c.X = self.c.X.clamp(-m.w / 2, (m.w - 1) / 2);
        self.c.Y = self.c.Y.clamp(-m.h / 2, (m.h - 1) / 2);
    }
    pub fn free_ui(&mut self) {
        self.icons.clear();
        self.thumbs.clear();
        self.studio = Default::default();
        self.preview = None;
        self.preview_cache = Default::default();
        self.simulate = 0;
        if self.c.Mode == 4 && !self.c.Layers.is_empty() {
            self.edit_pixels(None);
        } else {
            self.canvas.release(&mut self.c);
        }
        self.photo = None;
        self.lib = None;
    }
    pub fn save(&mut self) {
        if self.choice {
            return;
        }
        let mut c = self.c.clone();
        if let Some(v) = self.manual {
            c.Visible = v
        }
        if let Some((x, y)) = self.position {
            c.X = x;
            c.Y = y
        }
        if self.saved.as_ref() == Some(&c) {
            return;
        }
        match save(&self.dir.join("config.xml"), &c) {
            Ok(()) => self.saved = Some(c),
            Err(e) => self.notice = e,
        }
    }
    pub fn raster(&mut self) -> tiny_skia::Pixmap {
        if self.c.Mode == 2 {
            self.canvas.ensure(&self.c);
            render(&self.c, self.canvas.image.as_ref(), 1.)
        } else {
            if self.c.Mode == 3 && self.photo.is_none() {
                self.photo = decode(&self.c.Picture)
            }
            render(&self.c, self.photo.as_ref(), 1.)
        }
    }
    pub fn finish_move(&mut self, commit: bool) {
        if !commit {
            (self.c.X, self.c.Y) = self.move_start
        }
        self.moving = false;
    }
    pub fn shortcut(&mut self, key: i32, m: Modifiers) {
        if self.keys.record.is_some() {
            self.record_key(key, m);
            return;
        }
        if key == 27 {
            self.capture = false;
            return;
        }
        if matches!(key, 16..=18 | 91 | 92) {
            return;
        }
        let flags = m.alt as i32 + 2 * m.ctrl as i32 + 4 * m.shift as i32;
        if flags == 0 && !(112..=135).contains(&key) {
            return;
        }
        self.capture = false;
        if self.hot != 0 && (flags, key) == (self.c.Mods, self.c.Vk) {
            return;
        }
        if self.keys.conflict(key, flags, None) {
            self.notice = l(
                self.c.English,
                "Сочетание уже назначено",
                "Shortcut already assigned",
            )
            .into();
        } else if let Some(id) = if self.global_enabled() {
            win::bind(self.hwnd, self.hot, flags, key)
        } else {
            Some(0)
        } {
            self.hot = id;
            self.c.Mods = flags;
            self.c.Vk = key;
            self.notice.clear()
        } else {
            self.notice = l(self.c.English, "Сочетание занято", "Shortcut unavailable").into()
        }
    }
    pub fn widget_command(&mut self, cmd: u32) -> Option<String> {
        if self.choice || self.moving || self.position.is_some() || self.capture {
            return None;
        }
        if cmd == 1 {
            self.c.Visible = !self.c.Visible;
            return None;
        }
        if cmd != 2 && cmd != 3 {
            return None;
        }
        let (lib, _) = Store::open(&self.dir).ok()?.list().ok()?;
        let entries = lib.Items.Entry;
        if entries.is_empty() {
            return None;
        }
        let current = entries.iter().position(|e| {
            let mut a = self.c.clone();
            a.apply(e.Style.clone());
            a == self.c
        });
        let n = entries.len();
        let idx = if cmd == 2 {
            (current.unwrap_or(0) + n - 1) % n
        } else {
            current.map_or(0, |i| (i + 1) % n)
        };
        self.activate_entry(entries[idx].clone());
        Some(entries[idx].Name.clone())
    }
    fn activate_entry(&mut self, entry: Entry) {
        self.history.open_document();
        self.c.apply(entry.Style.clone());
        self.document.active = Some(entry);
        self.page = 0;
        self.canvas = Canvas::default();
        self.studio = Default::default();
        self.photo = None;
        self.confirm = None;
        self.remove_layer = None;
        self.simulate = 0;
    }
    fn go(&mut self, tab: i32) {
        self.remove_layer = None;
        self.simulate = 0;
        if matches!(tab, 2 | 3) {
            self.workshop.refresh = true;
            self.workshop.page = 1;
        }
        self.workshop.hide();
        self.keys.record = None;
        self.tab = tab;
        self.confirm = None;
        self.capture = false;
        self.notice.clear();
        if tab != 1 {
            self.lib = None;
            self.thumbs.clear();
        }
    }
    pub fn show(&mut self, ui: &mut Ui) {
        let en = self.c.English;
        let tr = |a, b| l(en, a, b);
        let viewport = ui.ctx().content_rect();
        let margin = if self.choice {
            (viewport.size() - vec2(450., 240.)).max(Vec2::ZERO) * 0.5
        } else {
            Vec2::ZERO
        };
        let dy = layers::vertical(ui);
        ui.ctx().set_transform_layer(
            ui.layer_id(),
            egui::emath::TSTransform::from_translation(margin),
        );
        ui.set_clip_rect(viewport.translate(-margin));
        ui.painter()
            .rect_filled(viewport.translate(-margin), 0., BG);
        let extra = layers::extra(ui);
        let old_page = (self.tab, self.c.Mode);
        self.window_buttons(ui);
        if self.choice {
            logo(ui, pos2(162., 39.));
            text(ui, 189., 39., "Crosshair Mira", 16., MINT);
            center(ui, rect(0., 68., 450., 36.), "Choose language", 26., WHITE);
            center(ui, rect(0., 106., 450., 22.), "Выберите язык", 16., MUTED);
            for (i, t) in ["English", "Русский"].iter().enumerate() {
                if btn(ui, rect(31. + i as f32 * 200., 151., 188., 55.), t, true) {
                    self.c.English = i == 0;
                    self.choice = false;
                }
            }
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                self.quit = true
            }
            return;
        }
        logo(ui, pos2(48., 46.));
        text(ui, 76., 45., "Crosshair Mira", 25., WHITE);
        text(ui, 248., 47., "BETA", 12., MINT);
        let gear = rect(484. + extra / 2., 19., 52., 52.);
        if btn(ui, gear, "", matches!(self.tab, 4 | 5)) {
            self.go(if self.tab == 4 { 0 } else { 4 })
        }
        let col = if matches!(self.tab, 4 | 5) {
            MINT
        } else {
            WHITE
        };
        let hub = gear.center();
        ui.painter()
            .circle_stroke(hub, 5.5, Stroke::new(5.5_f32, col));
        for i in 0..8 {
            let v = Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
            let side = v.rot90();
            ui.painter().add(Shape::convex_polygon(
                vec![
                    hub + v * 9. - side * 3.5,
                    hub + v * 15. - side * 2.5,
                    hub + v * 15. + side * 2.5,
                    hub + v * 9. + side * 3.5,
                ],
                col,
                Stroke::NONE,
            ));
        }
        let visible = self.held.as_ref().unwrap_or(&self.c).Visible;
        if btn(
            ui,
            rect(808. + extra, 82., 182., 38.),
            if visible && self.waiting_for_hold() {
                tr("○   Жду удержания", "○   Waiting for hold")
            } else if visible {
                tr("●   Прицел включён", "●   Crosshair on")
            } else {
                tr("○   Прицел выключен", "○   Crosshair off")
            },
            visible,
        ) {
            self.c.Visible = !self.c.Visible
        }
        let labels = [
            tr("Настройка прицела", "Crosshair settings"),
            tr("Пресеты", "Presets"),
            tr("Доступные прицелы", "Available crosshairs"),
            tr("На компьютере", "On this PC"),
        ];
        let mut order = [0usize, 1, 2, 3];
        order.sort_by_key(|&n| -((n as i32 - self.tab).abs()));
        for n in order {
            let active = self.tab == n as i32;
            let x = [30., 212., 332., 558.][n];
            let w = [218., 156., 262., 234.][n];
            let y = if active { 82. } else { 88. };
            let b = hit(
                ui,
                rect(
                    x + if n == 0 { 0. } else { 18. },
                    82.,
                    w - if n == 0 || n == 3 { 18. } else { 36. },
                    40.,
                ),
            );
            let points = vec![
                pos2(x, 122.),
                pos2(x + 7., y + 7.),
                pos2(x + 11., y + 2.),
                pos2(x + 18., y),
                pos2(x + w - 18., y),
                pos2(x + w - 11., y + 2.),
                pos2(x + w - 7., y + 7.),
                pos2(x + w, 122.),
            ];
            ui.painter().add(Shape::convex_polygon(
                points,
                if active {
                    ACTIVE
                } else if b.hovered() {
                    TILE
                } else {
                    PANEL
                },
                Stroke::new(1.0f32, if active { MINT } else { Color32::from_gray(69) }),
            ));
            center(
                ui,
                rect(x + [-8., 0., 0., 9.][n], 84., w, 38.),
                labels[n],
                14.,
                if active { MINT } else { MUTED },
            );
            if b.clicked() {
                ui.ctx().request_repaint();
                self.go(n as i32)
            }
        }
        if self.tab == 0 {
            self.file_bar(ui);
        }
        if self.tab == 4 {
            card(ui, rect(30., 136., 960., 568.))
        } else if self.tab != 0 {
            card(ui, rect(30., 136., 960. + extra, 568. + dy))
        }
        match self.tab {
            0 => self.editor(ui),
            1 => self.library(ui),
            2 | 3 => self.workshop(ui),
            4 => self.settings(ui),
            5 => self.hotkey_menu(ui),
            _ => {
                center(
                    ui,
                    rect(30., 375. + dy / 2., 960. + extra, 40.),
                    labels[self.tab as usize],
                    24.,
                    WHITE,
                );
                center(
                    ui,
                    rect(30., 424. + dy / 2., 960. + extra, 30.),
                    tr("Раздел в разработке", "Coming soon"),
                    16.,
                    MINT,
                );
            }
        }
        if !matches!(self.tab, 4 | 5) && (self.tab != 0 || self.c.Mode < 2) {
            if btn(
                ui,
                rect(30., 720. + dy, 188., 34.),
                tr("Горячие клавиши", "Hotkeys"),
                false,
            ) {
                self.go(5);
            }
            let label = self.global_label();
            text(ui, 232., 737. + dy, &label, 13., MUTED);
            if self.tab == 0
                && btn(
                    ui,
                    rect(808. + extra, 720. + dy, 182., 34.),
                    tr("Сбросить настройки", "Reset settings"),
                    false,
                )
            {
                self.c.apply(Config::default());
                self.page = 0
            }
        }
        if self.tab == 0 {
            self.edits(ui);
            self.file_dialog(ui);
        }
        if !self.notice.is_empty() {
            text(ui, 32., 777. + dy, &self.notice, 14., MINT);
        }
        self.workshop.toast(ui);
        if old_page != (self.tab, self.c.Mode) {
            ui.ctx().request_discard("refresh active page");
        }
        if self.position.is_some() {
            self.position_window(ui);
        }
        self.close_dialog(ui);
    }
    fn settings(&mut self, ui: &mut Ui) {
        if btn(
            ui,
            rect(357., 172., 154., 33.),
            l(self.c.English, "Горячие клавиши", "Hotkeys"),
            false,
        ) {
            self.go(5);
        }
        text(ui, 74., 647., "Xbox Game Bar", 17., WHITE);
        if btn(
            ui,
            rect(540., 634., 193., 36.),
            l(self.c.English, "Подключить виджет", "Connect widget"),
            false,
        ) {
            self.notice=if crate::gamebar::install(){
              l(self.c.English,"Виджет подключён. Нажмите Win + G.","Widget connected. Press Win + G.")
           }else{
              l(self.c.English,"Не удалось подключить виджет. Проверьте режим разработчика Windows и Game Bar.","Could not register widget. Check Windows Developer Mode and Game Bar.")
           }.into();
        }
        text(
            ui,
            74.,
            673.,
            match self.pinned_click_through {
                Some(false)=>l(self.c.English,"Мышь может попадать на виджет. Включите сквозные щелчки в Win + G.","The widget can receive mouse clicks. Enable click-through in Win + G."),
                Some(true)=>l(self.c.English,"Виджет закреплён  ·  Сквозные щелчки включены","Widget pinned  ·  Click-through enabled"),
                None=>l(self.c.English,"Win + G  ·  Виджеты → Crosshair Mira  ·  Закрепите для показа в игре","Win + G  ·  Widgets → Crosshair Mira  ·  Pin to show in game"),
            },
            14.,
            match self.pinned_click_through {
                Some(false)=>Color32::from_rgb(255,195,104),
                Some(true)=>MINT,
                None=>MUTED,
            },
        );
        let en = self.c.English;
        let tr = |a, b| l(en, a, b);
        text(
            ui,
            72.,
            190.,
            tr("Настройки приложения", "App settings"),
            25.,
            WHITE,
        );
        text(
            ui,
            524.,
            189.,
            tr("Масштаб интерфейса", "Interface scale"),
            14.,
            MUTED,
        );
        if btn(ui, rect(679., 172., 36., 33.), "−", false) {
            self.zoom_by(-5);
        }
        let mut zoom = self.ui_zoom();
        if ui
            .place(
                rect(721., 172., 78., 33.),
                DragValue::new(&mut zoom).range(50..=100).suffix("%"),
            )
            .changed()
        {
            self.set_ui_zoom(zoom);
        }
        if btn(ui, rect(805., 172., 36., 33.), "+", false) {
            self.zoom_by(5);
        }
        if btn(ui, rect(848., 172., 97., 33.), tr("Сброс", "Reset"), false) {
            self.zoom_by(0);
        }
        self.close_settings(ui, 541.);
        let rows = [
            (
                tr("Автозапуск с Windows", "Start with Windows"),
                tr(
                    "Открывать редактор свёрнутым при входе в Windows.",
                    "Start the editor minimized when you sign in.",
                ),
            ),
            (
                tr(
                    "Запускать со скрытым прицелом",
                    "Start with the crosshair hidden",
                ),
                if self.startup == 0 {
                    tr(
                        "Сначала включите автозапуск.",
                        "Enable automatic startup first.",
                    )
                } else {
                    tr(
                        "Показать прицел можно горячей клавишей.",
                        "Use the shortcut to show the crosshair.",
                    )
                },
            ),
            (
                tr("Язык интерфейса", "Language"),
                tr(
                    "При автозапуске используется последний выбор.",
                    "Automatic startup uses your last choice.",
                ),
            ),
            (
                tr("Папки с пресетами", "Preset folders"),
                tr(
                    "Два каталога, один список в приложении.",
                    "Two folders, one list in the app.",
                ),
            ),
        ];
        for (i, (a, b)) in rows.iter().enumerate() {
            let y = 225. + i as f32 * 79.;
            line(ui, 72., y, 876.);
            let enabled = i != 1 || self.startup != 0;
            text(
                ui,
                74.,
                y + 34.,
                a,
                17.,
                if enabled { WHITE } else { MUTED },
            );
            text(ui, 74., y + 60., b, 14., MUTED);
            if i < 2 {
                let on = self.startup > i as i32;
                let r = rect(540., y + 30., 56., 29.);
                ui.painter()
                    .rect_filled(r, 15., if on { MINT } else { TILE });
                ui.painter().circle_filled(
                    pos2(
                        if on { r.right() - 15. } else { r.left() + 15. },
                        r.center().y,
                    ),
                    10.,
                    if on { BG } else { MUTED },
                );
                if enabled && hit(ui, r).clicked() {
                    let state = if i == 0 {
                        if on { 0 } else { 1 }
                    } else if on {
                        1
                    } else {
                        2
                    };
                    if let Err(e) = win::set_startup(state) {
                        self.notice = e.to_string()
                    }
                    self.startup = win::startup();
                }
            } else if i == 2 {
                for (j, label) in ["English", "Русский"].iter().enumerate() {
                    if btn(
                        ui,
                        rect(540. + j as f32 * 108., y + 30., 103., 36.),
                        label,
                        en == (j == 0),
                    ) {
                        self.c.English = j == 0;
                    }
                }
            } else {
                for (j, label) in [tr("Обычные", "Presets"), tr("Рисунки", "Drawings")]
                    .iter()
                    .enumerate()
                {
                    if btn(
                        ui,
                        rect(540. + j as f32 * 140., y + 30., 132., 36.),
                        label,
                        false,
                    ) {
                        if Store::open(&self.dir)
                            .and_then(|_store| {
                                std::process::Command::new("explorer.exe")
                                    .arg(self.dir.join(presets::DIRS[j]))
                                    .spawn()
                            })
                            .is_err()
                        {
                            self.notice =
                                tr("Не удалось открыть папку", "Cannot open folder").into();
                        }
                    }
                }
            }
        }
    }
    fn library(&mut self, ui: &mut Ui) {
        let dx = layers::extra(ui);
        let dy = layers::vertical(ui);
        let en = self.c.English;
        let tr = |a, b| l(en, a, b);
        let failure = tr(
            "Не удалось изменить файл. Проверьте папки и откройте вкладку заново.",
            "File operation failed. Check both folders and reopen this tab.",
        );
        if self.lib.is_none() {
            match Store::open(&self.dir).and_then(|store| {
                let migration_error = store.migrate().is_err();
                store
                    .list()
                    .map(|(lib, skipped)| (lib, skipped, migration_error))
            }) {
                Ok((lib, skipped, failed)) => {
                    if failed {
                        self.notice=tr("Не все пресеты перенесены. Исходный presets.xml сохранён.","Some presets could not be migrated. The original presets.xml is intact.").into();
                    } else if skipped {
                        self.notice = tr(
                            "Часть файлов пропущена. Проверьте имена, содержимое и папки.",
                            "Some files were skipped. Check names, contents and folders.",
                        )
                        .into();
                    }
                    self.lib = Some(lib);
                    self.confirm = None;
                    self.thumbs.clear();
                }
                Err(_) => {
                    self.notice = failure.into();
                    return;
                }
            }
        }
        if btn(
            ui,
            rect(228., 158., 200., 35.),
            tr("Импорт MIRA / ZIP / JSON", "Import MIRA / ZIP / JSON"),
            false,
        ) {
            self.import_file();
            return;
        }
        let items = &mut self.lib.as_mut().unwrap().Items.Entry;
        text(ui, 62., 176., tr("Мои пресеты", "My presets"), 23., WHITE);
        ui.place(
            rect(62., 210., 366., 36.),
            TextEdit::singleline(&mut self.name)
                .char_limit(36)
                .hint_text(tr("Название пресета", "Preset name"))
                .desired_width(356.),
        );
        text(
            ui,
            604.,
            228.,
            tr(
                "До 36 символов · А–Я, A–Z, 0–9, пробел, - и _",
                "Up to 36 characters · A–Z, А–Я, 0–9, space, - and _",
            ),
            13.,
            MUTED,
        );
        let mut dirty = false;
        if btn(
            ui,
            rect(440., 210., 144., 36.),
            tr("+  Сохранить", "+  Save"),
            true,
        ) {
            let name = self.name.as_str();
            if !presets::valid(name) {
                self.notice=tr("Недопустимое имя. Проверьте символы, крайние пробелы и системные имена Windows.","Invalid name. Check characters, surrounding spaces and reserved Windows names.").into()
            } else if items
                .iter()
                .any(|e| e.Name.to_lowercase() == name.to_lowercase())
            {
                self.notice = tr("Введите уникальное название", "Enter a unique name").into()
            } else if (self.c.Mode == 4 && self.c.Layers.iter().all(|l| l.png.is_empty()))
                || (self.c.Mode == 2 && self.c.Drawing.is_empty())
                || (self.c.Mode == 3 && self.c.Picture.is_empty())
            {
                self.notice = tr(
                    "Сначала добавьте рисунок или картинку",
                    "Draw or load an image first",
                )
                .into()
            } else {
                let style = snapshot(&self.c);
                match Store::open(&self.dir).and_then(|store| store.put(name, &style, None)) {
                    Ok(()) => {
                        items.insert(
                            0,
                            Entry {
                                Name: name.into(),
                                Style: style,
                            },
                        );
                        self.document.active = Some(items[0].clone());
                        self.name.clear();
                        self.confirm = None;
                        self.thumbs.clear();
                        dirty = true;
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                        self.notice = tr("Имя файла уже занято", "Filename already in use").into()
                    }
                    Err(_) => self.notice = failure.into(),
                }
            }
        }
        if items.is_empty() {
            center(
                ui,
                rect(60., 395. + dy / 2., 900. + dx, 45.),
                tr(
                    "Здесь появятся сохранённые прицелы",
                    "Your saved crosshairs will appear here",
                ),
                16.,
                MUTED,
            );
        }
        let mut action = None;
        let mut child =
            ui.new_child(UiBuilder::new().max_rect(rect(62., 265., 894. + dx, 422. + dy)));
        let columns = ((882. + dx) / 216.).floor() as usize;
        let pitch = (882. + dx) / columns as f32;
        let w = pitch - 12.;
        child.spacing_mut().item_spacing.y = 12.;
        ScrollArea::vertical().show_rows(
            &mut child,
            184.,
            items.len().div_ceil(columns),
            |u, rows| {
                for row in rows {
                    let (strip, _) = u.allocate_exact_size(vec2(870. + dx, 184.), Sense::hover());
                    for col in 0..columns {
                        let i = row * columns + col;
                        let Some(e) = items.get(i) else { break };
                        let x = strip.left() + col as f32 * pitch;
                        let y = strip.top();
                        let tile = rect(x, y, w, 184.);
                        let preview = rect(x + 6., y + 6., w - 12., 100.);
                        let thumb = self.thumbs.entry(i).or_insert_with(|| {
                            let a = &e.Style;
                            let art = match a.Mode {
                                2 => decode(&a.Drawing),
                                3 => decode(&a.Picture),
                                _ => None,
                            };
                            let zoom = match a.Mode {
                                4 => (44. / extent(a)).min(4.),
                                2 | 3 => 88. / a.ArtSize as f32,
                                _ => (43. / (bounds(a).1 * a.Scale as f32 / 100.).max(1.)).min(4.),
                            };
                            texture(u, &render(a, art.as_ref(), zoom))
                        });
                        let active = self
                            .document
                            .active
                            .as_ref()
                            .is_some_and(|a| a.Name == e.Name);
                        let confirm = self.confirm.filter(|v| v.0 == i);
                        let mut highlight = active;
                        if confirm.is_none() {
                            let response = hit(u, rect(x, y, w, 141.)).on_hover_text(format!(
                                "{} · {}",
                                e.Name,
                                tr("Применить", "Apply")
                            ));
                            highlight |= response.hovered();
                            if response.clicked() {
                                action = Some((i, 0));
                            }
                        }
                        u.painter()
                            .rect_filled(tile, 10., if highlight { ACTIVE } else { TILE });
                        u.painter()
                            .rect_filled(preview, 7., Color32::from_rgb(24, 34, 41));
                        drawtex(u, thumb, preview, 1.);
                        let caption = rect(x + 8., y + 108., w - 16., 31.);
                        let left = rect(x + 7., y + 143., (w - 20.) / 2., 34.);
                        let right = left.translate(vec2(left.width() + 6., 0.));
                        if let Some((_, delete)) = confirm {
                            center(
                                u,
                                caption,
                                if delete {
                                    tr("Удалить?", "Delete?")
                                } else {
                                    tr("Заменить?", "Replace?")
                                },
                                15.,
                                MINT,
                            );
                            if btn(u, left, tr("Да", "Yes"), true) {
                                action = Some((i, if delete { 2 } else { 1 }));
                                self.confirm = None;
                            }
                            if btn(u, right, tr("Отмена", "Cancel"), false) {
                                self.confirm = None;
                            }
                        } else {
                            let mut job = text::LayoutJob::simple_singleline(
                                e.Name.clone(),
                                FontId::proportional(15.),
                                if highlight { MINT } else { WHITE },
                            );
                            job.wrap.max_width = caption.width();
                            job.wrap.max_rows = 1;
                            job.wrap.break_anywhere = true;
                            let name = u.painter().layout_job(job);
                            u.painter()
                                .galley(caption.center() - name.size() / 2., name, WHITE);
                            if btn(u, left, tr("Обновить", "Update"), false) {
                                self.confirm = Some((i, false));
                            }
                            if btn(u, right, tr("Удалить", "Delete"), false) {
                                self.confirm = Some((i, true));
                            }
                        }
                    }
                }
            },
        );
        if let Some((i, kind)) = action {
            if kind == 0 {
                self.history.open_document();
                self.document.active = Some(items[i].clone());
                self.c.apply(items[i].Style.clone());
                self.page = 0;
                self.canvas = Canvas::default();
                self.studio = Default::default();
                self.photo = None;
                self.go(0);
                return;
            }
            let entry = &items[i];
            let style = snapshot(&self.c);
            let result = Store::open(&self.dir).and_then(|store| {
                if kind == 1 {
                    store.put(&entry.Name, &style, Some(entry))
                } else {
                    store.delete(entry)
                }
            });
            if result.is_err() {
                self.notice = failure.into();
                self.lib = None;
                return;
            }
            if kind == 1 {
                items[i].Style = style;
                self.document.active = Some(items[i].clone());
            } else {
                if self
                    .document
                    .active
                    .as_ref()
                    .is_some_and(|e| e.Name == items[i].Name)
                {
                    self.document.active = None;
                }
                items.remove(i);
            }
            dirty = true;
        }
        if dirty {
            self.thumbs.clear();
            self.notice = tr("Изменения сохранены", "Changes saved").into();
        }
    }
}
fn snapshot(c: &Config) -> Config {
    let mut a = c.clone();
    a.UiZoom = DEFAULT_UI_ZOOM;
    a.WindowZoom = 100;
    a.CloseAction = CloseAction::Ask;
    if c.Mode != 4 {
        a.EditorScale = 100;
        a.Layers.clear();
        a.Active = 0;
    }
    if c.Mode != 2 {
        a.Drawing.clear()
    }
    if c.Mode != 3 {
        a.Picture.clear()
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_xml() {
        let config:Config=quick_xml::de::from_str(r#"<Config xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><Canvas><Width>129</Width></Canvas><Scale>250</Scale><Length>10</Length><X>-19</X><Visible>false</Visible></Config>"#).unwrap();
        assert_eq!(config.Scale, 250.);
        assert_eq!(config.X, -19);
        assert!(!config.Visible);
        assert_eq!(config.Canvas.Width, 129);
        let xml = quick_xml::se::to_string(&config).unwrap();
        assert_eq!(config, quick_xml::de::from_str(&xml).unwrap());
        let lib:Library=quick_xml::de::from_str("<Library><Items><Entry><Name>Прицел &amp; X</Name><Style><Mode>1</Mode></Style></Entry></Items></Library>").unwrap();
        assert_eq!(lib.Items.Entry[0].Name, "Прицел & X");
        assert_eq!(lib.Items.Entry[0].Style.Mode, 1);
    }
    #[test]
    fn sizes() {
        let mut c = Config::default();
        assert_eq!(bounds(&c).0, 30.);
        c.Mode = 1;
        assert_eq!(bounds(&c).0, 54.);
        c.OuterSplit = true;
        c.OuterVertical = 37;
        assert_eq!(bounds(&c).0, 116.);
        c.Scale = 1024.;
        assert!(render(&c, None, 1.).width() >= 1188);
        let mut fourth = preset(3);
        assert!(!fourth.Top);
        fourth.Top = true;
        assert_eq!(preset(QUICK_SHAPES - 1), fourth);
        for i in 0..QUICK_SHAPES {
            let p = render(&preset(i), None, 1.);
            assert!(p.data().iter().any(|b| *b > 0));
        }
    }
    #[test]
    fn scale_composition() {
        let image = RgbaImage::from_pixel(4, 4, image::Rgba([255, 255, 255, 255]));
        let mut c = Config {
            Mode: 4,
            ..Default::default()
        };
        for x in [-6, 6] {
            let mut layer = Layer::image("Square".into(), &image);
            layer.x = x;
            c.Layers.push(layer);
        }
        let original = c.Layers.clone();
        for (percent, side) in [(100, 16), (300, 48), (50, 8)] {
            c.EditorScale = percent;
            let pix = render(&c, None, 1.);
            assert_eq!(pix.width(), side);
            for x in 0..side {
                let on = x < side / 4 || x >= side * 3 / 4;
                assert_eq!(pix.pixel(x, side / 2).unwrap().alpha() > 0, on);
            }
            assert_eq!(c.Layers, original);
        }
        c.EditorScale = 999;
        c.normalize();
        assert_eq!(c.EditorScale, 300);
        let xml = quick_xml::se::to_string(&snapshot(&c)).unwrap();
        assert_eq!(
            quick_xml::de::from_str::<Config>(&xml).unwrap().EditorScale,
            300
        );
    }
    #[test]
    #[ignore = "Set MIRA_SAMPLES to a path list of local Crosshair X packages"]
    fn local_packages() {
        let dir = std::env::temp_dir()
            .join(format!(
                "mira-packages-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ))
            .join("config");
        let mut failures = vec![];
        for path in std::env::split_paths(&std::env::var_os("MIRA_SAMPLES").unwrap()) {
            let mut app = App::from_dir(std::ptr::null_mut(), false, false, dir.clone()).unwrap();
            app.import_path(&path);
            println!(
                "{:?} {} layers={}",
                path.file_name(),
                app.notice,
                app.c.Layers.len()
            );
            let Some(entry) = app.document.active.as_ref() else {
                failures.push(path);
                continue;
            };
            let saved = Store::open(&dir)
                .unwrap()
                .list()
                .unwrap()
                .0
                .Items
                .Entry
                .into_iter()
                .find(|e| e.Name == entry.Name)
                .unwrap();
            assert!(app.c.Layers == saved.Style.Layers);
            for (i, l) in saved.Style.Layers.iter().enumerate() {
                if l.gif.is_some() {
                    app.gifs.sync(&saved.Style, 0.);
                    let first = app.gifs.frame(i).unwrap().clone();
                    let changed = (1..=600).any(|n| {
                        app.gifs.tick(&saved.Style, n as f64 * 10.);
                        app.gifs.frame(i).unwrap().data() != first.data()
                    });
                    println!("Animated layer {i}, different frames: {changed}");
                }
            }
            let pix = crate::render::render(&app.c, None, 1.);
            assert!(pix.pixels().iter().any(|p| p.alpha() > 0), "{path:?}");
            assert!(
                pix.data() == crate::render::render(&saved.Style, None, 1.).data(),
                "{path:?}"
            );
        }
        assert!(failures.is_empty(), "{failures:?}");
        std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }
    #[test]
    fn render_and_input() {
        use egui_software_backend::*;
        let dir = std::env::temp_dir()
            .join(format!("mira-test-{}", std::process::id()))
            .join("config");
        let mut app = App::from_dir(std::ptr::null_mut(), false, false, dir.clone()).unwrap();
        let ctx = Context::default();
        style(&ctx);
        let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Rgba);
        let mut data = vec![[0u8; 4]; 1020 * 804];
        let view_width = std::cell::Cell::new(1020usize);
        let view_height = std::cell::Cell::new(804usize);
        let clock = std::cell::Cell::new(0.0);
        let mut frame = |app: &mut App, events: Vec<Event>, name: &str| {
            let width = view_width.get();
            let height = view_height.get();
            data.resize(width * height, [0; 4]);
            clock.set(clock.get() + 0.02);
            let raw = RawInput {
                time: Some(clock.get()),
                events,
                screen_rect: Some(rect(0., 0., width as f32, height as f32)),
                ..Default::default()
            };
            let out = ctx.run_ui(raw, |ui| app.show(ui));
            let prim = ctx.tessellate(out.shapes, 1.);
            renderer.render(
                &mut BufferMutRef::new(&mut data, width, height),
                &prim,
                &out.textures_delta,
                1.,
            );
            if !name.is_empty() && std::env::var_os("MIRA_SNAPSHOTS").is_some() {
                image::save_buffer(
                    format!("target/{name}.png"),
                    data.as_flattened(),
                    width as u32,
                    height as u32,
                    image::ColorType::Rgba8,
                )
                .unwrap();
            }
        };
        macro_rules! click {
            ($x:expr,$y:expr) => {{
                let pos = pos2($x, $y);
                frame(&mut app, vec![Event::PointerMoved(pos)], "");
                for pressed in [true, false] {
                    frame(
                        &mut app,
                        vec![Event::PointerButton {
                            pos,
                            pressed,
                            button: PointerButton::Primary,
                            modifiers: Default::default(),
                        }],
                        "",
                    );
                }
                frame(&mut app, vec![], "");
            }};
        }
        frame(&mut app, vec![], "choose");
        click!(585., 462.);
        assert!(!app.choice && !app.c.English);
        frame(&mut app, vec![], "simple");
        click!(718., 391.);
        assert_eq!(app.page, 1);
        let before_help = app.c.clone();
        frame(&mut app, vec![Event::PointerMoved(pos2(514., 467.))], "");
        clock.set(clock.get() + 1.46);
        frame(&mut app, vec![], "");
        let preview_id = || {
            ctx.data(|d| {
                d.get_temp::<TextureHandle>(Id::new("live-help"))
                    .map(|h| h.id())
            })
        };
        assert!(preview_id().is_none());
        clock.set(clock.get() + 0.02);
        frame(&mut app, vec![], "diameter-small");
        let first = preview_id().unwrap();
        clock.set(clock.get() + 1.45);
        frame(
            &mut app,
            vec![Event::PointerMoved(pos2(550., 467.))],
            "diameter-large",
        );
        assert_ne!(preview_id(), Some(first));
        assert_eq!(app.c, before_help);
        click!(714., 175.);
        assert_eq!(app.c.Mode, 1);
        frame(&mut app, vec![], "advanced");
        click!(877., 175.);
        assert_eq!(app.c.Mode, 4);
        assert!(app.c.Layers[0].design.is_some());
        frame(&mut app, vec![], "design");
        let mut drag = |app: &mut App, p: Pos2, q: Pos2| {
            frame(app, vec![Event::PointerMoved(p)], "");
            frame(
                app,
                vec![Event::PointerButton {
                    pos: p,
                    pressed: true,
                    button: PointerButton::Primary,
                    modifiers: Default::default(),
                }],
                "",
            );
            frame(app, vec![Event::PointerMoved(q)], "");
            frame(
                app,
                vec![Event::PointerButton {
                    pos: q,
                    pressed: false,
                    button: PointerButton::Primary,
                    modifiers: Default::default(),
                }],
                "",
            );
        };
        drag(&mut app, pos2(320., 785.), pos2(360., 785.));
        assert_eq!(app.window.command.take(), Some(chrome::Command::Drag));
        drag(&mut app, pos2(486., 454.), pos2(502., 446.));
        assert_eq!((app.c.Layers[0].x, app.c.Layers[0].y), (2, -1));
        assert!(app.window.command.is_none());
        let side = app.c.Layers[0].size;
        let corner = pos2(502., 471.) + Vec2::splat(side as f32 * 4.);
        drag(&mut app, corner, corner + Vec2::splat(16.));
        assert_eq!(app.c.Layers[0].size, side + 4);
        app.c.Layers[0].x = 0;
        app.c.Layers[0].y = 0;
        click!(852., 235.);
        assert_eq!(app.c.Active, 1);
        click!(620., 445.);
        click!(692., 501.);
        let before = app.c.Layers[1].png.clone();
        let img = decode(&before).unwrap();
        assert_eq!(img.pixels().filter(|v| v[3] > 0).count(), 2);
        frame(&mut app, vec![], "draw");
        click!(284., 227.);
        assert_ne!(app.c.Layers[1].png, before);
        click!(369., 227.);
        assert_eq!(app.c.Layers[1].png, before);
        click!(189., 265.);
        assert!(!app.c.Layers[1].visible);
        click!(89., 308.);
        assert_eq!(app.c.Active, 0);
        click!(73., 466.);
        assert_eq!(app.c.Active, 1);
        assert_eq!(app.c.Layers[0].png, before);
        click!(167., 465.);
        assert_eq!(app.c.Active, 0);
        click!(332., 732.);
        assert_eq!(app.c.Layers[2].design.as_ref().unwrap().kind, 1);
        click!(865., 700.);
        assert_eq!(app.c.Layers[2].design.as_ref().unwrap().kind, 2);
        frame(&mut app, vec![], "stack");
        click!(931., 698.);
        assert_eq!(app.c.Layers[2].design.as_ref().unwrap().kind, 3);
        let mut check = app.c.Layers[2].clone();
        check.design.as_mut().unwrap().blur = 4;
        check.rebuild();
        assert_ne!(check.png, app.c.Layers[2].png);
        assert!(decode(&check.png).unwrap().pixels().any(|p| p[3] > 0));
        click!(527., 175.);
        assert_eq!(app.c.Mode, 0);
        click!(881., 175.);
        assert_eq!(app.c.Layers.len(), 3);
        assert_eq!(app.c.Active, 2);
        view_width.set(1480);
        frame(&mut app, vec![], "wide");
        click!(462., 733.);
        frame(&mut app, vec![], "gallery");
        assert_eq!(app.c.Layers.len(), 3);
        click!(628., 457.);
        assert_eq!(app.c.Layers.len(), 4);
        assert_eq!(app.c.Layers[3].design.as_ref().unwrap().pattern, 6);
        frame(&mut app, vec![], "added");
        macro_rules! keypress {
            ($key:expr,$mods:expr) => {{
                for pressed in [true, false] {
                    frame(
                        &mut app,
                        vec![Event::Key {
                            key: $key,
                            physical_key: None,
                            pressed,
                            repeat: false,
                            modifiers: $mods,
                        }],
                        "",
                    );
                }
            }};
        }
        let ctrl = Modifiers {
            ctrl: true,
            command: true,
            ..Default::default()
        };
        let layers = app.c.Layers.clone();
        keypress!(Key::N, ctrl);
        assert_eq!(app.c.Layers.len(), 5);
        assert_eq!(app.c.Active, 4);
        assert!(app.c.Layers[4].png.is_empty() && app.studio.paint);
        keypress!(Key::Z, ctrl);
        assert_eq!(app.c.Layers, layers);
        keypress!(Key::Delete, Modifiers::NONE);
        assert_eq!(app.c.Layers.len(), 3);
        keypress!(Key::Z, ctrl);
        assert_eq!(app.c.Layers, layers);
        keypress!(
            Key::Z,
            Modifiers {
                shift: true,
                ..ctrl
            }
        );
        assert_eq!(app.c.Layers.len(), 3);
        keypress!(Key::Z, ctrl);
        click!(1270., 280.);
        assert!(ctx.egui_wants_keyboard_input());
        keypress!(Key::N, ctrl);
        keypress!(Key::Delete, Modifiers::NONE);
        assert_eq!(app.c.Layers.len(), 4);
        click!(710., 144.);
        let renamed = app.c.Layers.clone();
        assert_ne!(layers[3].name, renamed[3].name);
        view_height.set(1072);
        view_width.set(1804);
        frame(&mut app, vec![], "compact");
        click!(982., 45.);
        frame(&mut app, vec![], "");
        frame(&mut app, vec![], "history");
        click!(360., 441.);
        assert_eq!(app.c.Layers.len(), 2);
        for _ in 0..8 {
            keypress!(Key::Y, ctrl);
        }
        assert_eq!(app.c.Layers, renamed);
        let history_rect = || ctx.memory(|m| m.area_rect(Id::new("edit-history")).unwrap());
        for delta in [88., -88.] {
            let before = history_rect();
            let start = before.center_bottom() - vec2(0., 1.);
            let end = start + vec2(0., delta);
            frame(&mut app, vec![Event::PointerMoved(start)], "");
            for pressed in [true, false] {
                let pos = if pressed { start } else { end };
                frame(
                    &mut app,
                    vec![Event::PointerButton {
                        pos,
                        pressed,
                        button: PointerButton::Primary,
                        modifiers: Default::default(),
                    }],
                    "",
                );
                frame(&mut app, vec![Event::PointerMoved(end)], "");
            }
            let after = history_rect();
            assert!(
                ((after.height() - before.height()) - delta).abs() < 6.,
                "{before:?} -> {after:?}"
            );
        }
        assert_eq!(app.c.Layers, renamed);
        click!(982., 45.);
        view_height.set(804);
        view_width.set(1480);
        frame(&mut app, vec![], "");
        click!(740., 40.);
        frame(&mut app, vec![], "wide-settings");
        click!(294., 103.);
        assert_eq!(app.tab, 1);
        frame(&mut app, vec![], "wide-presets");
        click!(113., 103.);
        assert_eq!(app.tab, 0);
        click!(980., 170.);
        assert_eq!(app.c.Mode, 0);
        frame(&mut app, vec![], "wide-simple");
        click!(1330., 170.);
        assert_eq!(app.c.Mode, 4);
        click!(740., 40.);
        view_width.set(1020);
        frame(&mut app, vec![], "");
        assert_eq!(app.tab, 4);
        assert_eq!(app.ui_zoom(), 100);
        click!(698., 187.);
        assert_eq!(app.ui_zoom(), 95);
        app.window.maximized = true;
        assert_eq!(app.ui_zoom(), 65);
        click!(818., 187.);
        assert_eq!(app.ui_zoom(), 70);
        click!(886., 187.);
        assert_eq!(app.ui_zoom(), 65);
        app.window.maximized = false;
        assert_eq!(app.ui_zoom(), 95);
        frame(&mut app, vec![], "settings-ru");
        click!(580., 430.);
        assert!(app.c.English);
        frame(&mut app, vec![], "settings");
        click!(375., 189.);
        assert_eq!(app.tab, 5);
        frame(&mut app, vec![], "hotkeys");
        click!(865., 500.);
        frame(&mut app, vec![], "hotkeys-add");
        click!(700., 322.);
        assert!(app.recording_input());
        app.shortcut(75, ctrl);
        assert!(!app.capture);
        frame(&mut app, vec![], "hotkeys-bound");
        app.c.English = false;
        frame(&mut app, vec![], "");
        click!(398., 323.);
        frame(&mut app, vec![], "hotkeys-actions");
        click!(263., 401.);
        assert!(app.needs_inputs());
        click!(700., 322.);
        app.shortcut(2, Modifiers::NONE);
        app.input_state(false, 0, 0, |_| false);
        frame(&mut app, vec![], "hotkeys-ru");
        let was_visible = app.c.Visible;
        app.input_state(false, 0, 0, |k| k == 2);
        assert!(!app.held.as_ref().unwrap().Visible);
        frame(&mut app, vec![], "hotkeys-held");
        app.input_state(false, 0, 0, |_| false);
        assert!(app.held.is_none() && app.c.Visible == was_visible);
        click!(320., 273.);
        assert!(!app.global_enabled());
        click!(320., 273.);
        assert!(app.global_enabled());
        app.c.English = true;
        frame(&mut app, vec![], "");
        click!(290., 108.);
        assert_eq!(app.tab, 1);
        app.name = "Mira Русский".into();
        click!(510., 227.);
        assert_eq!(app.lib.as_ref().unwrap().Items.Entry.len(), 1);
        frame(&mut app, vec![], "library");
        click!(222., 422.);
        assert_eq!(app.confirm, Some((0, true)));
        click!(222., 422.);
        assert_eq!(app.confirm, None);
        click!(152., 310.);
        assert_eq!(app.tab, 0);
        assert_eq!(app.document.active.as_ref().unwrap().Name, "Mira Русский");
        app.c.Layers[0].x = 16;
        keypress!(Key::S, ctrl);
        let (stored, _) = Store::open(&dir).unwrap().list().unwrap();
        assert_eq!(stored.Items.Entry[0].Style.Layers[0].x, 16);
        let share = dir.join("Share.mira");
        presets::export(&share, &snapshot(&app.c)).unwrap();
        assert!(presets::export(&share, &snapshot(&app.c)).is_err());
        assert_eq!(
            presets::import(&share).unwrap()[0]
                .as_ref()
                .unwrap()
                .1
                .Layers,
            app.c.Layers
        );
        keypress!(
            Key::S,
            Modifiers {
                shift: true,
                ..ctrl
            }
        );
        assert!(app.document.draft.is_some());
        keypress!(Key::Escape, Modifiers::NONE);
        assert!(app.document.draft.is_none());
        view_width.set(1480);
        app.c.English = false;
        frame(&mut app, vec![], "");
        click!(450., 43.);
        frame(&mut app, vec![], "file-menu");
        keypress!(Key::Escape, Modifiers::NONE);
        keypress!(Key::O, ctrl);
        assert_eq!(app.tab, 1);
        frame(&mut app, vec![], "opened-presets");
        app.c.English = true;
        app.save();
        let saved = App::from_dir(std::ptr::null_mut(), true, true, dir.clone()).unwrap();
        assert_eq!(saved.c.UiZoom, 65);
        assert_eq!(saved.c.WindowZoom, 95);
        assert!(saved.c.English && !saved.c.Visible && !saved.choice);
        assert_eq!(saved.c.Layers, app.c.Layers);
        assert_eq!(saved.c.Layers[1].png, before);
        assert!(dir.join("Drawings/Mira Русский.mira").is_file());
        let (library, skipped) = Store::open(&dir).unwrap().list().unwrap();
        assert!(!skipped);
        assert_eq!(library.Items.Entry[0].Style.Layers[1].png, before);
        click!(152., 310.);
        assert!(app.document.active.is_some());
        keypress!(Key::Z, ctrl);
        assert!(app.document.active.is_none());
        keypress!(Key::S, ctrl);
        assert!(app.document.draft.is_some());
        keypress!(Key::Escape, Modifiers::NONE);
        app.go(0);
        app.c.English = false;
        view_width.set(2495);
        view_height.set(1340);
        frame(&mut app, vec![], "");
        click!(2150., 170.);
        assert_eq!(app.c.Mode, 1);
        frame(&mut app, vec![], "compact-display");
        click!(436., 1204.);
        assert!(app.position.is_some());
        app.position = None;
        app.go(1);
        frame(&mut app, vec![], "");
        let entries = &mut app.lib.as_mut().unwrap().Items.Entry;
        for i in 0..8 {
            entries.push(Entry {
                Name: if i == 0 {
                    "Длинное название для проверки плитки".into()
                } else {
                    format!("Mira {}", i + 1)
                },
                Style: preset(i % 6),
            });
        }
        view_width.set(1020);
        view_height.set(804);
        frame(&mut app, vec![], "tiles");
        click!(150., 510.);
        assert_eq!(app.document.active.as_ref().unwrap().Name, "Mira 4");
        click!(920., 170.);
        assert_eq!(app.c.Mode, 4);
        click!(536., 735.);
        let i = app.c.Active;
        assert!(app.c.Layers[i].lettering.is_some());
        click!(855., 569.);
        keypress!(Key::A, ctrl);
        frame(&mut app, vec![Event::Text("Мира".into())], "");
        assert_eq!(app.c.Layers[i].lettering.as_ref().unwrap().value, "Мира");
        click!(918., 686.);
        assert!(app.c.Layers[i].lettering.as_ref().unwrap().bold);
        frame(&mut app, vec![], "lettering");
        click!(936., 235.);
        click!(810., 342.);
        assert_eq!(app.c.Layers[i].motion.trigger, 2);
        let pos = pos2(300., 276.);
        frame(&mut app, vec![Event::PointerMoved(pos)], "");
        for pressed in [true, false] {
            frame(
                &mut app,
                vec![Event::PointerButton {
                    pos,
                    pressed,
                    button: PointerButton::Primary,
                    modifiers: Default::default(),
                }],
                "",
            );
            assert_eq!(app.simulate, if pressed { 2 } else { 0 });
        }
        let plain = app.raster();
        app.phase[i] = 1.;
        let animated = app.preview_cache.draw(&app.c, 1., &app.phase);
        assert_ne!(plain.width(), animated.width());
        frame(&mut app, vec![], "animation");
        let share = dir.join("motion.mira");
        presets::export(&share, &app.c).unwrap();
        let reread = presets::import(&share).unwrap().remove(0).unwrap().1;
        assert_eq!(reread.Layers, app.c.Layers);
        app.phase[i] = 0.;
        click!(786., 235.);
        keypress!(Key::Delete, Modifiers::NONE);
        let source = app.c.Layers[app.c.Active].clone();
        let initial_count = app.c.Layers.len();
        for count in initial_count + 1..=MAX_LAYERS {
            click!(83., 502.);
            assert_eq!(app.c.Layers.len(), count);
            assert_eq!(app.c.Active, count - 1);
            let copy = &app.c.Layers[app.c.Active];
            assert_eq!(copy.png, source.png);
            assert_eq!(copy.design, source.design);
            assert!(copy.name.chars().count() <= 24);
        }
        click!(83., 502.);
        assert_eq!(app.c.Layers.len(), MAX_LAYERS);
        keypress!(Key::Z, ctrl);
        assert_eq!(app.c.Layers.len(), MAX_LAYERS - 1);
        keypress!(Key::Y, ctrl);
        assert_eq!(app.c.Layers.len(), MAX_LAYERS);
        frame(&mut app, vec![], "copied-layers");
        click!(881., 25.);
        assert_eq!(app.window.command.take(), Some(chrome::Command::Minimize));
        click!(924., 25.);
        assert_eq!(app.window.command.take(), Some(chrome::Command::ToggleSize));
        click!(968., 25.);
        assert!(app.window.prompt);
        frame(&mut app, vec![], "close-dialog");
        keypress!(Key::Escape, Modifiers::NONE);
        assert!(!app.window.prompt && !app.quit);
        click!(510., 44.);
        assert_eq!(app.tab, 4);
        click!(720., 580.);
        assert_eq!(app.c.CloseAction, CloseAction::Tray);
        app.c.apply(Config::default());
        app.save();
        let mut reopened = App::from_dir(std::ptr::null_mut(), true, true, dir.clone()).unwrap();
        reopened.request_close();
        assert_eq!(reopened.window.command.take(), Some(chrome::Command::Tray));
        click!(865., 580.);
        assert_eq!(app.c.CloseAction, CloseAction::Exit);
        click!(600., 580.);
        assert_eq!(app.c.CloseAction, CloseAction::Ask);
        click!(968., 25.);
        assert!(app.window.prompt);
        click!(320., 409.);
        click!(395., 452.);
        assert_eq!(app.window.command.take(), Some(chrome::Command::Tray));
        assert_eq!(app.c.CloseAction, CloseAction::Tray);
        let gif_path = dir.join("loop.gif");
        std::fs::write(&gif_path, crate::playback::tests::sample()).unwrap();
        let image_layer = editor::import(&gif_path).unwrap();
        assert!(image_layer.gif.is_some());
        app.import_path(&gif_path);
        app.gifs.sync(&app.c, 0.);
        app.gifs.tick(&app.c, 0.);
        frame(&mut app, vec![], "");
        frame(&mut app, vec![], "gif-controls");
        assert!(app.gifs.tick(&app.c, 40.));
        frame(&mut app, vec![], "gif-second");
        click!(807., 577.);
        assert!(!app.c.Layers[0].gif.as_ref().unwrap().playing);
        click!(902., 575.);
        assert!(!app.c.Layers[0].gif.as_ref().unwrap().looping);
        if std::env::var_os("MIRA_TEST_LOCAL").is_some() {
            click!(660., 103.);
            for _ in 0..100 {
                frame(&mut app, vec![], "");
                if app.workshop.rx.is_none() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            frame(&mut app, vec![], "local-gallery");
            assert_eq!(app.tab, 3);
            click!(150., 391.);
            assert_eq!(app.tab, 0, "{}", app.notice);
            assert!(app.document.active.is_some());
        }
        if std::env::var_os("MIRA_TEST_MODIO").is_some() {
            use windows_sys::Win32::UI::WindowsAndMessaging::*;
            unsafe {
                let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
                let h = CreateWindowExW(
                    0,
                    class.as_ptr(),
                    class.as_ptr(),
                    WS_POPUP,
                    0,
                    0,
                    1024,
                    768,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                );
                assert!(!h.is_null());
                app.hwnd = h;
                app.workshop.query = std::env::var("MIRA_TEST_QUERY").unwrap_or_default();
                click!(430., 103.);
                let mut msg = std::mem::zeroed();
                for n in 0..500 {
                    while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                    frame(&mut app, vec![], "");
                    if n == 5 && app.workshop.query.is_empty() {
                        click!(320., 172.);
                        frame(&mut app, vec![Event::Text("Мира".into())], "");
                        assert_eq!(app.workshop.query, "Мира");
                        keypress!(Key::A, ctrl);
                        keypress!(Key::Backspace, Modifiers::NONE);
                        assert!(app.workshop.query.is_empty());
                    }
                    if n == 90 && app.workshop.query.is_empty() {
                        click!(550., 668.);
                        keypress!(Key::A, ctrl);
                        frame(&mut app, vec![Event::Text("15".into())], "");
                        keypress!(Key::Enter, Modifiers::NONE);
                        assert_eq!(app.workshop.page, 15);
                    }
                    if n == 160 {
                        frame(&mut app, vec![], "modio-grid");
                        click!(362., 391.);
                    }
                    if n > 160 && app.tab == 0 {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(32));
                }
                assert_eq!(app.tab, 0, "{}", app.notice);
                let name = &app.document.active.as_ref().unwrap().Name;
                println!(
                    "mod.io import {name} · layers={} · GIF={}",
                    app.c.Layers.len(),
                    app.c.Layers.iter().any(|l| l.gif.is_some())
                );
                assert!(!name.starts_with("Imported"));
                assert!(
                    Store::open(&dir)
                        .unwrap()
                        .list()
                        .unwrap()
                        .0
                        .Items
                        .Entry
                        .iter()
                        .any(|e| &e.Name == name)
                );
                app.hwnd = std::ptr::null_mut();
                DestroyWindow(h);
            }
        }
        if std::env::var_os("MIRA_TEST_STEAM").is_some() {
            click!(643., 103.);
            assert_eq!(app.tab, 3);
            std::thread::sleep(std::time::Duration::from_millis(500));
            frame(&mut app, vec![], "steam-installed");
            click!(150., 397.);
            assert_eq!(app.tab, 0);
            assert!(app.document.active.is_some());
            frame(&mut app, vec![], "steam-toast");
        }
        std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }
}
