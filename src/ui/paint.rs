use super::*;
#[derive(Default)]
pub(super) struct Canvas {
    pub image: Option<RgbaImage>,
    pub texture: Option<TextureHandle>,
    undo: Vec<(String, i32, i32)>,
    redo: Vec<(String, i32, i32)>,
    erase: bool,
    mirror: bool,
    brush: i32,
    pan: Vec2,
    stroke: Option<(Pos2, i32, i32, bool)>,
    prefs: Option<CanvasPrefs>,
    stretch: bool,
    solo: bool,
    guide: Option<(Config, TextureHandle)>,
}
impl Canvas {
    pub fn release(&mut self, c: &mut Config) {
        if self.stroke.take().is_some() && self.image.is_some() {
            self.commit(c);
        }
        self.texture = None;
        self.image = None;
        self.guide = None;
    }
    pub fn ensure(&mut self, c: &Config) {
        if self.image.is_none() {
            self.image =
                Some(decode(&c.Drawing).unwrap_or_else(|| {
                    RgbaImage::new(c.Canvas.Width as u32, c.Canvas.Height as u32)
                }))
        }
    }
    fn remember(&mut self, c: &Config) {
        self.redo.clear();
        let mut sum = c.Drawing.len();
        let keep = self
            .undo
            .iter()
            .rev()
            .take(99)
            .take_while(|v| {
                sum += v.0.len();
                sum < 32_000_000
            })
            .count();
        self.undo.drain(..self.undo.len() - keep);
        self.undo
            .push((c.Drawing.clone(), c.Canvas.Width, c.Canvas.Height));
    }
    fn commit(&mut self, c: &mut Config) {
        c.Drawing = encode(self.image.as_ref().unwrap());
        self.texture = None;
    }
    fn dot(&mut self, x: i32, y: i32, ink: image::Rgba<u8>) {
        let im = self.image.as_mut().unwrap();
        let (w, h) = (im.width() as i32, im.height() as i32);
        let n = self.brush.max(1);
        let offset = if n % 2 == 0 { 0.5 } else { 0. };
        for i in n / 2 + 1 - n..=n / 2 {
            for j in n / 2 + 1 - n..=n / 2 {
                if (i as f32 - offset).hypot(j as f32 - offset) > n as f32 / 2. {
                    continue;
                }
                let (x, y) = (x + i, y + j);
                if x < 0 || y < 0 || x >= w || y >= h {
                    continue;
                }
                im.put_pixel(x as _, y as _, ink);
                if self.mirror {
                    im.put_pixel((w - 1 - x) as _, y as _, ink);
                    im.put_pixel(x as _, (h - 1 - y) as _, ink);
                    im.put_pixel((w - 1 - x) as _, (h - 1 - y) as _, ink);
                }
            }
        }
    }
    fn draw(&mut self, c: &mut Config, pos: Pos2, x: i32, y: i32, first: bool) {
        let [r, g, b] = rgb(&c.Color);
        let ink = image::Rgba(if self.erase { [0; 4] } else { [r, g, b, 255] });
        if first {
            self.remember(c);
            self.stroke = Some((pos, x, y, false));
            self.dot(x, y, ink)
        } else if let Some((origin, a, b, started)) = self.stroke {
            if !started && (pos - origin).abs().max_elem() < 4. {
                return;
            }
            let steps = (x - a).abs().max((y - b).abs());
            if steps == 0 {
                return;
            }
            for i in 1..=steps {
                self.dot(a + (x - a) * i / steps, b + (y - b) * i / steps, ink)
            }
            self.stroke = Some((origin, x, y, true));
        } else {
            return;
        }
        self.texture = None;
    }
    fn resize(&mut self, c: &mut Config, prefs: CanvasPrefs) {
        let (w, h) = (prefs.Width as u32, prefs.Height as u32);
        if (w, h) != self.image.as_ref().unwrap().dimensions() {
            self.remember(c);
            let src = self.image.as_ref().unwrap();
            let im = if self.stretch {
                image::imageops::resize(src, w, h, image::imageops::FilterType::Nearest)
            } else {
                let mut out = RgbaImage::new(w, h);
                image::imageops::replace(
                    &mut out,
                    src,
                    (w / 2) as i64 - (src.width() / 2) as i64,
                    (h / 2) as i64 - (src.height() / 2) as i64,
                );
                out
            };
            self.image = Some(im);
            self.commit(c);
        }
        c.Canvas = prefs;
        self.pan = Vec2::ZERO;
        c.normalize()
    }
    fn settings(&mut self, ui: &Ui, c: &mut Config) {
        let Some(mut p) = self.prefs.take() else {
            return;
        };
        let tr = |a, b| l(c.English, a, b);
        let mut cancel = false;
        let mut ok = false;
        let res = Modal::new(Id::new("canvas")).show(ui.ctx(), |u| {
            u.set_width(460.);
            u.heading(tr("Настройки холста", "Canvas settings"));
            u.add_space(10.);
            u.checkbox(
                &mut p.Huge,
                tr(
                    "Огромный холст   ·   до 1024 × 1024",
                    "Large canvas   ·   up to 1024 × 1024",
                ),
            );
            let limit = if p.Huge { 1024 } else { 256 };
            u.horizontal(|u| {
                u.label(tr("Ширина", "Width"));
                u.add(DragValue::new(&mut p.Width).range(8..=limit));
                u.label(tr("Высота", "Height"));
                u.add(DragValue::new(&mut p.Height).range(8..=limit));
                u.label(format!("8–{limit} px"));
            });
            u.horizontal(|u| {
                for n in if p.Huge {
                    &[256, 512, 768, 1024][..]
                } else {
                    &[17, 33, 65, 129, 256][..]
                } {
                    if u.button(format!("{n} × {n}")).clicked() {
                        p.Width = *n;
                        p.Height = *n
                    }
                }
            });
            u.separator();
            u.horizontal(|u| {
                u.selectable_value(
                    &mut self.stretch,
                    false,
                    tr("Оставить по центру", "Keep centered"),
                );
                u.selectable_value(
                    &mut self.stretch,
                    true,
                    tr("Масштабировать", "Scale to fit"),
                );
            });
            u.label(if self.stretch {
                tr(
                    "При изменении пропорций рисунок растянется.",
                    "Changing proportions will stretch the drawing.",
                )
            } else {
                tr(
                    "Меньший холст может обрезать края рисунка.",
                    "A smaller canvas may crop the drawing.",
                )
            });
            u.separator();
            u.horizontal(|u| {
                u.label(tr("Фон", "Background"));
                for (i, s) in [
                    tr("Шахматный", "Checks"),
                    tr("Тёмный", "Dark"),
                    tr("Светлый", "Light"),
                    tr("Серый", "Gray"),
                ]
                .iter()
                .enumerate()
                {
                    u.selectable_value(&mut p.Background, i as i32, *s);
                }
            });
            u.checkbox(&mut p.Grid, tr("Пиксельная сетка", "Pixel grid"));
            u.checkbox(&mut p.Axes, tr("Оси центра", "Center guides"));
            u.label(tr(
                "Фон, сетка и оси видны только в редакторе.",
                "Background, grid and guides appear only in the editor.",
            ));
            u.add_space(12.);
            u.horizontal(|u| {
                cancel = u.button(tr("Отмена", "Cancel")).clicked();
                ok = u.button(tr("Применить", "Apply")).clicked();
            });
        });
        if ok {
            self.resize(c, p)
        } else if !cancel && !res.should_close() {
            self.prefs = Some(p)
        }
    }
    pub(super) fn reference(&mut self, ui: &Ui, c: &Config) {
        if c.Layers.len() < 2 {
            self.guide = None;
            return;
        }
        let mut others = c.clone();
        let active = &mut others.Layers[c.Active];
        active.png.clear();
        active.visible = false;
        if self.guide.as_ref().is_some_and(|(prev, _)| prev == &others) {
            return;
        }
        let tex = texture(ui, &render(&others, None, 1.));
        self.guide = Some((others, tex));
    }
    pub fn ui(&mut self, ui: &mut Ui, c: &mut Config) {
        self.ensure(c);
        let en = c.English;
        let t = |a, b| l(en, a, b);
        self.brush = self.brush.max(1);
        let view = super::layers::board(ui);
        let dx = super::layers::extra(ui);
        let paint = ui.painter_at(view);
        let (w, h) = self.image.as_ref().unwrap().dimensions();
        c.Canvas.Width = w as i32;
        c.Canvas.Height = h as i32;
        let cell = view.height() * c.Canvas.Zoom as f32 / w.max(h) as f32;
        let size = vec2(w as f32, h as f32) * cell;
        let resp = ui
            .interact(view, Id::new("paint"), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::Crosshair);
        if resp.dragged_by(PointerButton::Secondary) {
            self.pan += ui.input(|i| i.pointer.delta())
        }
        let limit = ((size - view.size()) * 0.5).max(Vec2::ZERO);
        self.pan = self.pan.clamp(-limit, limit);
        let board = Rect::from_center_size(view.center() + self.pan, size);
        let area = board.intersect(view);
        let bg = c.Canvas.Background;
        paint.rect_filled(view, 3., BG);
        paint.rect_filled(
            area,
            0.,
            [Color32::from_rgb(39, 47, 59), BG, WHITE, Color32::GRAY][bg as usize],
        );
        if bg == 0 {
            for x in 0..(area.width() / 20.).ceil() as i32 {
                for y in 0..26 {
                    if (x + y) % 2 == 0 {
                        paint.rect_filled(
                            rect(
                                area.left() + 20. * x as f32,
                                area.top() + 20. * y as f32,
                                20.,
                                20.,
                            )
                            .intersect(area),
                            0.,
                            Color32::from_rgb(46, 56, 70),
                        );
                    }
                }
            }
        }
        if let Some((others, tex)) = &self.guide {
            if btn(
                ui,
                rect(764. + dx, 681., 206., 25.),
                t("Другие слои", "Other layers"),
                !self.solo,
            ) {
                self.solo = !self.solo;
            }
            if !self.solo {
                let layer = &others.Layers[others.Active];
                let k = size.max_elem() / layer.size as f32;
                let rot = egui::emath::Rot2::from_angle(-(layer.angle as f32).to_radians());
                let origin = board.center() - rot * vec2(layer.x as f32, layer.y as f32) * k;
                let mut mesh = Mesh::with_texture(tex.id());
                mesh.add_rect_with_uv(
                    Rect::from_center_size(origin, tex.size_vec2() * k),
                    rect(0., 0., 1., 1.),
                    Color32::from_white_alpha(120),
                );
                mesh.rotate(rot, origin);
                ui.painter_at(area).add(Shape::mesh(mesh));
            }
        }
        if self.prefs.is_none() {
            let (pos, down, press) = ui.input(|i| {
                (
                    i.pointer.interact_pos(),
                    i.pointer.primary_down(),
                    i.pointer.primary_pressed(),
                )
            });
            if let Some(pt) = pos {
                let first = press && resp.hovered() && area.contains(pt);
                if first || down && self.stroke.is_some() {
                    let q = (pt - board.min) / cell;
                    self.draw(
                        c,
                        pt,
                        (q.x as i32).clamp(0, w as i32 - 1),
                        (q.y as i32).clamp(0, h as i32 - 1),
                        first,
                    );
                }
            }
            if !down && self.stroke.take().is_some() {
                self.commit(c);
            }
        }
        let tex = self.texture.get_or_insert_with(|| {
            ui.ctx().load_texture(
                "canvas",
                ColorImage::from_rgba_unmultiplied(
                    [w as _, h as _],
                    self.image.as_ref().unwrap().as_raw(),
                ),
                TextureOptions::NEAREST,
            )
        });
        paint.image(tex.id(), board, rect(0., 0., 1., 1.), Color32::WHITE);
        if c.Canvas.Grid && cell >= 4. {
            let col = if bg == 2 {
                Color32::from_black_alpha(65)
            } else {
                Color32::from_white_alpha(55)
            };
            for x in 1..w {
                let xx = board.left() + x as f32 * cell;
                if area.x_range().contains(xx) {
                    paint.vline(xx, area.y_range(), Stroke::new(0.7f32, col));
                }
            }
            for y in 1..h {
                let yy = board.top() + y as f32 * cell;
                if area.y_range().contains(yy) {
                    paint.hline(area.x_range(), yy, Stroke::new(0.7f32, col));
                }
            }
        }
        if c.Canvas.Axes {
            let st = Stroke::new(1.0f32, Color32::from_rgba_unmultiplied(55, 214, 177, 128));
            paint.hline(area.x_range(), board.center().y, st);
            paint.vline(board.center().x, area.y_range(), st);
        }
        for (i, s) in [
            t("Кисть", "Brush"),
            t("Ластик", "Eraser"),
            t("Симметрия X/Y", "X/Y symmetry"),
            t("Назад", "Undo"),
            t("Вперёд", "Redo"),
            t("Очистить", "Clear"),
        ]
        .iter()
        .enumerate()
        {
            if btn(
                ui,
                match i {
                    0 | 1 => rect(764. + dx + 106. * i as f32, 461., 100., 33.),
                    2 => rect(764. + dx, 504., 206., 33.),
                    _ => rect(762. + dx + 71. * (i - 3) as f32, 594., 67., 33.),
                },
                s,
                [!self.erase, self.erase, self.mirror, false, false, false][i],
            ) {
                match i {
                    0 => self.erase = false,
                    1 => self.erase = true,
                    2 => self.mirror = !self.mirror,
                    3 | 4 => {
                        let (from, to) = if i == 3 {
                            (&mut self.undo, &mut self.redo)
                        } else {
                            (&mut self.redo, &mut self.undo)
                        };
                        if let Some((png, w, h)) = from.pop() {
                            to.push((
                                std::mem::take(&mut c.Drawing),
                                c.Canvas.Width,
                                c.Canvas.Height,
                            ));
                            c.Drawing = png;
                            c.Canvas.Width = w;
                            c.Canvas.Height = h;
                            c.Canvas.Huge |= w.max(h) > 256;
                            self.texture = None;
                            self.image = None;
                            self.pan = Vec2::ZERO;
                            self.ensure(c);
                        }
                    }
                    _ => {
                        self.remember(c);
                        self.image.as_mut().unwrap().fill(0);
                        self.commit(c)
                    }
                }
            }
        }
        text(ui, 764. + dx, 562., t("Кисть", "Brush"), 14., WHITE);
        ui.place(
            rect(872. + dx, 548., 98., 28.),
            DragValue::new(&mut self.brush).range(1..=64).suffix(" px"),
        );
        if btn(
            ui,
            rect(764. + dx, 641., 206., 33.),
            &format!("{}  {w} × {h}  ⚙", t("Холст", "Canvas")),
            true,
        ) {
            self.prefs = Some(c.Canvas.clone());
        }
        let max = if c.Canvas.Huge { 32 } else { 8 };
        for (i, n) in [1, 2, 4, 8, 16, 32].iter().enumerate() {
            if *n <= max
                && btn(
                    ui,
                    rect(292. + dx / 2. + 49. * i as f32, 718., 44., 33.),
                    &format!("{n}×"),
                    c.Canvas.Zoom == *n,
                )
            {
                c.Canvas.Zoom = *n;
                self.pan = Vec2::ZERO;
            }
        }
        ui.place(
            rect(607. + dx / 2., 718., 75., 32.),
            DragValue::new(&mut c.Canvas.Zoom)
                .range(1..=max)
                .suffix("×"),
        );
        self.settings(ui, c);
    }
}
