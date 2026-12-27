use super::*;
#[derive(Default)]
pub(super) struct Studio {
    pub(super) paint: bool,
    animation: bool,
    gif_revision: u64,
    last_frame: crate::motion::Frame,
    zoom: f32,
    pan: Vec2,
    pub(super) thumbs: Vec<(String, Option<TextureHandle>)>,
    pub(super) scroll: bool,
    pub(super) gallery: bool,
    samples: Vec<TextureHandle>,
}
pub(super) fn extra(ui: &Ui) -> f32 {
    (ui.ctx().content_rect().width() - 1020.).max(0.)
}
pub(super) fn vertical(ui: &Ui) -> f32 {
    (ui.ctx().content_rect().height() - 804.).max(0.)
}
pub(super) fn board(ui: &Ui) -> Rect {
    rect(234., 252., 504. + extra(ui), 454. + vertical(ui))
}
fn field(
    ui: &mut Ui,
    x: f32,
    y: f32,
    label: &str,
    v: &mut i32,
    range: std::ops::RangeInclusive<i32>,
    unit: &str,
) {
    text(ui, x, y, label, 13., MUTED);
    ui.place(
        rect(x, y + 13., 97., 28.),
        DragValue::new(v).range(range).suffix(unit),
    );
}
fn color(ui: &mut Ui, y: f32, value: &mut String) {
    let dx = extra(ui);
    let mut c = rgb(value);
    let mut picker = ui.new_child(UiBuilder::new().max_rect(rect(764. + dx, y, 56., 29.)));
    picker.spacing_mut().interact_size = vec2(54., 28.);
    if picker.color_edit_button_srgb(&mut c).changed() {
        *value = hex(c);
    }
    let id = Id::new("studio_hex");
    let mut typed = ui
        .data(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| value.clone());
    let edit = ui.place(
        rect(830. + dx, y, 140., 28.),
        TextEdit::singleline(&mut typed).id(id).char_limit(7),
    );
    if edit.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, typed.clone()));
    } else {
        ui.data_mut(|d| d.remove::<String>(id));
    }
    let code = typed.trim_start_matches('#');
    if edit.changed() && code.len() == 6 && code.bytes().all(|b| b.is_ascii_hexdigit()) {
        *value = hex(rgb(code));
    }
}
impl App {
    pub(super) fn edit_pixels(&mut self, ui: Option<&mut Ui>) {
        if let Some(ui) = ui.as_deref() {
            self.canvas.reference(ui, &self.c);
        }
        let l = &mut self.c.Layers[self.c.Active];
        let original = l.dot_pixels.map(|_| l.png.clone());
        let mut tmp = Config {
            Mode: 2,
            Drawing: std::mem::take(&mut l.png),
            Canvas: l.canvas.clone(),
            Color: self.c.Color.clone(),
            English: self.c.English,
            ..Config::default()
        };
        if let Some(ui) = ui {
            self.canvas.ui(ui, &mut tmp);
        } else {
            self.canvas.release(&mut tmp);
        }
        if original.is_some_and(|png| png != tmp.Drawing) {
            l.dot_pixels = None;
        }
        l.png = tmp.Drawing;
        l.canvas = tmp.Canvas;
    }
    pub(super) fn new_layer(&mut self) {
        let mut layer = Layer::blank(format!(
            "{} {}",
            l(self.c.English, "Рисунок", "Drawing"),
            self.c.Layers.len() + 1
        ));
        if self.c.Layers[self.c.Active].design.is_none() {
            layer.canvas = self.c.Layers[self.c.Active].canvas.clone();
            layer.size = self.c.Layers[self.c.Active].size;
        }
        self.add_layer(layer);
    }
    pub(super) fn delete_layer(&mut self) {
        let i = self.c.Active;
        self.c.Layers.remove(i);
        if self.c.Layers.is_empty() {
            self.c
                .Layers
                .push(Layer::blank(l(self.c.English, "Рисунок", "Drawing").into()));
        }
        self.select_layer(i.saturating_sub(1));
    }
    fn select_layer(&mut self, i: usize) {
        self.c.Active = i;
        self.studio.animation = false;
        self.simulate = 0;
        self.studio.paint = self.c.Layers[i].design.is_none() && self.c.Layers[i].png.is_empty();
        self.studio.scroll = true;
        self.remove_layer = None;
        self.canvas = Canvas::default();
    }
    fn add_layer(&mut self, layer: Layer) {
        if self.c.Layers.len() >= MAX_LAYERS {
            self.notice = l(self.c.English, "Максимум 16 слоёв", "Maximum 16 layers").into();
            return;
        }
        if layer.gif.is_some() {
            let mut budget = crate::playback::BUDGET;
            let mut bytes = 0;
            for l in self.c.Layers.iter().chain(std::iter::once(&layer)) {
                bytes += l.media_bytes();
                if bytes > 8 * 1024 * 1024 - 32768
                    || crate::playback::validate(l, &mut budget).is_none()
                {
                    self.notice = super::l(
                        self.c.English,
                        "Превышен лимит GIF или размер пресета",
                        "GIF or preset size limit exceeded",
                    )
                    .into();
                    return;
                }
            }
        }
        self.c.Layers.push(layer);
        self.select_layer(self.c.Layers.len() - 1);
        self.notice.clear();
    }
    pub(super) fn layer_panel(&mut self, ui: &mut Ui) {
        let en = self.c.English;
        let t = |a, b| l(en, a, b);
        let mut child = ui.new_child(UiBuilder::new().max_rect(ui.max_rect()).id_salt("studio"));
        let ui = &mut child;
        ui.visuals_mut().widgets.inactive.bg_stroke =
            Stroke::new(1.0f32, Color32::from_rgb(59, 67, 78));
        ui.visuals_mut().widgets.inactive.bg_fill = TILE;
        let dx = extra(ui);
        let dy = vertical(ui);
        let len = self.c.Layers.len();
        let i = self.c.Active;
        let board_rect = board(ui);
        ui.painter().rect_filled(
            Rect::from_min_max(board_rect.min - vec2(0., 50.), board_rect.max),
            8.,
            Color32::from_rgb(19, 22, 27),
        );
        let x = 440. + dx / 2.;
        text(
            ui,
            x,
            227.,
            t("Размер прицела", "Crosshair size"),
            14.,
            MUTED,
        );
        ui.place(
            rect(x + 114., 211., 68., 32.),
            DragValue::new(&mut self.c.EditorScale)
                .range(1..=300)
                .suffix("%"),
        );
        if btn(
            ui,
            rect(x + 188., 211., 48., 32.),
            t("Сброс", "Reset"),
            false,
        ) {
            self.c.EditorScale = 100;
        }
        card(ui, rect(30., 202., 194., 555. + dy));
        card(ui, rect(748. + dx, 202., 242., 555.));
        text(
            ui,
            32.,
            165.,
            t("Редактор слоёв", "Layer editor"),
            21.,
            WHITE,
        );
        let mut display = ui.new_child(UiBuilder::new().max_rect(rect(214., 150., 110., 36.)));
        display.spacing_mut().interact_size.y = 34.;
        ComboBox::from_id_salt("studio-monitor")
            .width(110.)
            .selected_text(format!("{} {}", t("Экран", "Display"), self.c.Monitor + 1))
            .show_ui(&mut display, |u| {
                for (n, m) in self.screens.iter().enumerate() {
                    u.selectable_value(
                        &mut self.c.Monitor,
                        n as i32,
                        format!("{}   {} × {}", n + 1, m.w, m.h),
                    );
                }
            });
        if btn(
            ui,
            rect(334., 150., 113., 34.),
            t("Положение", "Position"),
            false,
        ) {
            self.position = Some((self.c.X, self.c.Y));
        }

        let confirm = self.remove_layer == Some(i);
        for (n, title) in [
            t("Выше", "Up"),
            t("Ниже", "Down"),
            t("Копия", "Copy"),
            if confirm {
                t("Точно?", "Sure?")
            } else {
                t("Удалить", "Delete")
            },
        ]
        .iter()
        .enumerate()
        {
            if btn(
                ui,
                rect(
                    42. + (n % 2) as f32 * 87.,
                    451. + dy + (n / 2) as f32 * 36.,
                    82.,
                    30.,
                ),
                title,
                confirm && n == 3,
            ) {
                match n {
                    0 if i + 1 < len => {
                        self.c.Layers.swap(i, i + 1);
                        self.select_layer(i + 1);
                    }
                    1 if i > 0 => {
                        self.c.Layers.swap(i, i - 1);
                        self.select_layer(i - 1);
                    }
                    2 => {
                        let mut layer = self.c.Layers[i].clone();
                        layer.name =
                            format!("{} +", layer.name.chars().take(22).collect::<String>());
                        self.add_layer(layer);
                    }
                    3 if confirm => self.delete_layer(),
                    3 => self.remove_layer = Some(i),
                    _ => {}
                }
            }
        }
        // A toolbar action can change both the layer count and selection this frame.
        let len = self.c.Layers.len();
        let i = self.c.Active;
        text(
            ui,
            46.,
            224.,
            &format!("{}   {len}/{MAX_LAYERS}", t("Слои", "Layers")),
            16.,
            WHITE,
        );
        let mut panel = ui.new_child(
            UiBuilder::new()
                .max_rect(rect(41., 246., 177., 194. + dy))
                .id_salt("layer-list"),
        );
        self.studio.thumbs.resize_with(len, Default::default);
        let mut select = None;
        ScrollArea::vertical().show(&mut panel, |u| {
            for (index, layer) in self.c.Layers.iter_mut().enumerate().rev() {
                let (r, _) = u.allocate_exact_size(vec2(163., 38.), Sense::hover());
                if index == i && self.studio.scroll {
                    u.scroll_to_rect(r, None);
                }
                let x = r.left();
                let y = r.top();
                if btn(u, rect(x, y, 128., 36.), "", index == i) {
                    select = Some(index);
                }
                let thumb = rect(x + 4., y + 4., 28., 28.);
                u.painter().rect_filled(thumb, 4., BG);
                let cached = &mut self.studio.thumbs[index];
                if cached.0 != layer.png {
                    cached.0 = layer.png.clone();
                    cached.1 = decode(&layer.png).map(|img| {
                        let img = image::imageops::thumbnail(&img, 26, 26);
                        u.ctx().load_texture(
                            "layer-thumb",
                            ColorImage::from_rgba_unmultiplied(
                                [img.width() as _, img.height() as _],
                                img.as_raw(),
                            ),
                            TextureOptions::LINEAR,
                        )
                    });
                }
                if let Some(tex) = &cached.1 {
                    drawtex(u, tex, thumb, 1.);
                }
                let title = layer.name.chars().take(11).collect::<String>();
                u.painter_at(rect(x + 36., y, 90., 36.)).text(
                    pos2(x + 37., y + 18.),
                    Align2::LEFT_CENTER,
                    title,
                    FontId::proportional(13.),
                    if index == i { MINT } else { WHITE },
                );
                let eye = rect(x + 132., y, 32., 36.);
                if btn(u, eye, "", false) {
                    layer.visible = !layer.visible;
                }
                let col = if layer.visible { MINT } else { MUTED };
                let pt = eye.center();
                u.painter().add(Shape::ellipse_stroke(
                    pt,
                    vec2(8., 5.),
                    Stroke::new(1.3f32, col),
                ));
                if layer.visible {
                    u.painter().circle_filled(pt, 2.4, col);
                } else {
                    u.painter().line_segment(
                        [pt - vec2(7., -7.), pt + vec2(7., -7.)],
                        Stroke::new(1.4f32, col),
                    );
                }
            }
        });
        self.studio.scroll = false;
        if let Some(index) = select {
            self.select_layer(index)
        }
        if btn(
            ui,
            rect(42., 535. + dy, 169., 33.),
            t("+ Рисунок   Ctrl+N", "+ Drawing   Ctrl+N"),
            false,
        ) {
            self.new_layer();
        }
        if btn(
            ui,
            rect(42., 574. + dy, 169., 33.),
            t("+ Картинка", "+ Image"),
            false,
        ) && let Some(path) = win::pick(self.hwnd)
        {
            if let Some(mut layer) = super::editor::import(&path) {
                layer.name = if layer.gif.is_some() {
                    "GIF"
                } else {
                    t("Картинка", "Image")
                }
                .into();
                layer.size = layer.size.min(128);
                self.add_layer(layer);
            } else {
                self.notice = t(
                    "Ошибка изображения или превышен лимит GIF",
                    "Invalid image or GIF limit exceeded",
                )
                .into();
            }
        }
        if btn(
            ui,
            rect(42., 613. + dy, 169., 33.),
            t("+ Копия прицела", "+ Snapshot"),
            false,
        ) {
            let mut style = self.c.clone();
            style.Mode = self.c.BaseMode.clamp(0, 1);
            let mut p = render(&style, None, 1.);
            if p.width() > 1024 {
                p = render(&style, None, 1020. / p.width() as f32);
            }
            self.add_layer(Layer::image(t("Прицел", "Crosshair").into(), &rgba(&p)));
        }
        let i = self.c.Active;
        let param = self.c.Layers[i].design.is_some()
            || self.c.Layers[i].lettering.is_some()
            || self.c.Layers[i].gif.is_some()
            || self.c.Layers[i].motion.shape_animation.is_some()
            || self.c.Layers[i].motion.arms.is_some();
        let current = if self.studio.animation {
            2
        } else if self.studio.paint && !param {
            1
        } else {
            0
        };
        for (n, title) in [
            t("Дизайн", "Design"),
            t("Рисунок", "Paint"),
            t("Анимация", "Animation"),
        ]
        .iter()
        .enumerate()
        {
            let r = rect(
                760. + dx + 70. * n as f32,
                218.,
                if n == 2 { 76. } else { 66. },
                33.,
            );
            let clicked = btn(ui, r, "", current == n);
            center(ui, r, title, 12., if current == n { MINT } else { WHITE });
            if clicked {
                if param && n == 1 {
                    self.new_layer();
                    ui.ctx().request_repaint();
                    return;
                }
                self.studio.paint = n == 1;
                self.studio.animation = n == 2;
                self.simulate = 0;
                ui.ctx().request_repaint();
            }
        }
        self.simulate = 0;
        if self.studio.animation {
            animation_panel(ui, dx, en, &mut self.c.Layers[i], &mut self.simulate);
            self.design_view(ui);
        } else {
            let output_scale = self.c.editor_scale();
            let layer = &mut self.c.Layers[i];
            ui.place(
                rect(764. + dx, 264., 206., 30.),
                TextEdit::singleline(&mut layer.name)
                    .char_limit(24)
                    .hint_text(t("Имя слоя", "Layer name")),
            );
            field(ui, 764. + dx, 314., "X", &mut layer.x, -512..=512, " px");
            field(ui, 872. + dx, 314., "Y", &mut layer.y, -512..=512, " px");
            field(
                ui,
                764. + dx,
                376.,
                t("Размер", "Size"),
                &mut layer.size,
                1..=1024,
                " px",
            );
            field(
                ui,
                872. + dx,
                376.,
                t("Поворот", "Rotation"),
                &mut layer.angle,
                0..=360,
                "°",
            );
            line(ui, 764. + dx, 434., 206.);
            if self.studio.paint && !param {
                self.edit_pixels(Some(ui));
                color(ui, 711., &mut self.c.Color);
                text(ui, 245. + dx / 2., 735. + dy, t("Зум", "Zoom"), 13., MUTED);
            } else {
                field(
                    ui,
                    764. + dx,
                    454.,
                    t("Видимость", "Opacity"),
                    &mut layer.opacity,
                    0..=100,
                    "%",
                );
                if layer.lettering.is_some() {
                    text_panel(ui, dx, en, layer);
                } else if let Some(d) = &mut layer.design {
                    let old = d.clone();
                    field(
                        ui,
                        872. + dx,
                        454.,
                        t("Размытие", "Blur"),
                        &mut d.blur,
                        0..=12,
                        " px",
                    );
                    color(ui, 510., &mut d.color);
                    let cross = d.kind == 0;
                    field(
                        ui,
                        764. + dx,
                        557.,
                        if cross {
                            t("Длина", "Length")
                        } else {
                            t("Ширина", "Width")
                        },
                        &mut d.length,
                        1..=128,
                        " px",
                    );
                    field(
                        ui,
                        872. + dx,
                        557.,
                        if cross {
                            t("Толщина", "Thickness")
                        } else {
                            t("Высота", "Height")
                        },
                        &mut d.width,
                        1..=128,
                        " px",
                    );
                    field(
                        ui,
                        764. + dx,
                        617.,
                        t("Обводка", "Outline"),
                        &mut d.outline,
                        0..=8,
                        " px",
                    );
                    if cross {
                        field(
                            ui,
                            872. + dx,
                            617.,
                            t("Отступ", "Gap"),
                            &mut d.gap,
                            0..=64,
                            " px",
                        );
                        field(
                            ui,
                            764. + dx,
                            681.,
                            t("Точка", "Center dot"),
                            &mut d.dot,
                            0..=48,
                            " px",
                        );
                        if btn(
                            ui,
                            rect(872. + dx, 674., 98., 31.),
                            t("Скруглить", "Round"),
                            d.round,
                        ) {
                            d.round = !d.round;
                        }
                        if btn(
                            ui,
                            rect(872. + dx, 711., 98., 31.),
                            t("Верх", "Top arm"),
                            d.top,
                        ) {
                            d.top = !d.top;
                        }
                    } else {
                        for (n, s) in [t("Прям.", "Rect"), t("Овал", "Oval"), t("Треуг.", "Tri")]
                            .iter()
                            .enumerate()
                        {
                            if btn(
                                ui,
                                rect(764. + dx + n as f32 * 70., 682., 65., 33.),
                                s,
                                d.kind == n as i32 + 1,
                            ) {
                                d.kind = n as i32 + 1;
                            }
                        }
                    }
                    if *d != old {
                        layer.rebuild();
                    }
                } else {
                    if btn(
                        ui,
                        rect(872. + dx, 466., 98., 30.),
                        t("В центр", "Center"),
                        false,
                    ) {
                        layer.x = 0;
                        layer.y = 0;
                    }
                    if let Some(g) = &mut layer.gif {
                        let ended = self.gifs.ended(i);
                        let x = 764. + dx;
                        line(ui, x, 516., 206.);
                        text(
                            ui,
                            x,
                            540.,
                            t("Воспроизведение GIF", "GIF playback"),
                            16.,
                            WHITE,
                        );
                        if btn(
                            ui,
                            rect(x, 563., 100., 32.),
                            if g.playing && !ended {
                                t("Пауза", "Pause")
                            } else {
                                t("Играть", "Play")
                            },
                            g.playing && !ended,
                        ) {
                            if ended {
                                self.gifs.replay(i);
                            } else {
                                g.playing = !g.playing;
                            }
                        }
                        if btn(
                            ui,
                            rect(x + 106., 563., 100., 32.),
                            t("Повтор", "Loop"),
                            g.looping,
                        ) {
                            g.looping = !g.looping;
                        }
                        field(
                            ui,
                            x,
                            622.,
                            t("Скорость", "Speed"),
                            &mut g.speed,
                            10..=400,
                            "%",
                        );
                        if btn(
                            ui,
                            rect(x + 106., 635., 100., 28.),
                            t("Сброс", "Reset"),
                            false,
                        ) {
                            g.speed = 100;
                        }
                        text(
                            ui,
                            x,
                            692.,
                            t("100% — исходный темп", "100% = original timing"),
                            13.,
                            MUTED,
                        );
                    } else if let Some(dot) = layer.dot_pixels {
                        let ratio = dot * output_scale / layer.canvas.Width.max(1) as f32;
                        let mut diameter = ratio * layer.size as f32;
                        text(
                            ui,
                            764. + dx,
                            540.,
                            t("Диаметр точки", "Dot diameter"),
                            14.,
                            WHITE,
                        );
                        if ui
                            .place(
                                rect(764. + dx, 556., 100., 30.),
                                DragValue::new(&mut diameter)
                                    .range(ratio..=ratio * 1024.)
                                    .speed(0.1)
                                    .fixed_decimals(1)
                                    .suffix(" px"),
                            )
                            .changed()
                        {
                            layer.size = (diameter / ratio).round().clamp(1., 1024.) as i32;
                        }
                        text(
                            ui,
                            764. + dx,
                            609.,
                            t("На экране, с учётом", "On screen, including"),
                            14.,
                            MUTED,
                        );
                        text(
                            ui,
                            764. + dx,
                            631.,
                            t("масштаба прицела.", "crosshair scaling."),
                            14.,
                            MUTED,
                        );
                        text(
                            ui,
                            764. + dx,
                            665.,
                            t("Свечение меняется", "Glow scales with"),
                            14.,
                            MUTED,
                        );
                        text(
                            ui,
                            764. + dx,
                            687.,
                            t("вместе с точкой.", "the dot."),
                            14.,
                            MUTED,
                        );
                    } else {
                        text(
                            ui,
                            764. + dx,
                            542.,
                            t("Пиксельный слой", "Pixel layer"),
                            17.,
                            WHITE,
                        );
                        text(
                            ui,
                            764. + dx,
                            575.,
                            t("Откройте «Рисование»,", "Switch to Paint to draw,"),
                            14.,
                            MUTED,
                        );
                        text(
                            ui,
                            764. + dx,
                            598.,
                            t("чтобы рисовать или менять", "erase pixels or change"),
                            14.,
                            MUTED,
                        );
                        text(
                            ui,
                            764. + dx,
                            621.,
                            t("размер холста.", "the canvas size."),
                            14.,
                            MUTED,
                        );
                    }
                }
                self.design_view(ui);
            }
        }
        // Keep the preview texture within egui's 2048 px limit at large output sizes.
        let detail = if self.c.Layers.iter().any(|l| {
            l.visible
                && (l.motion.shape_animation.is_some()
                    || l.motion.arms.is_some()
                    || l.motion.turn != 0)
        }) {
            4.
        } else if self.c.Layers.iter().any(|l| {
            l.visible
                && ((l.smooth && l.lettering.is_none() && l.gif.is_none())
                    || l.dot_pixels.is_some())
        }) {
            16.
        } else if self
            .c
            .Layers
            .iter()
            .any(|l| l.visible && l.lettering.is_some())
        {
            4.
        } else {
            1.
        };
        let bound = crate::render::frame_extent(&self.c, &self.phase).max(extent(&self.c));
        let preview_scale = (1023. / bound).min(detail);
        if self.studio.gif_revision != self.gifs.revision
            || self.studio.last_frame != self.phase
            || self.preview.as_ref().is_none_or(|(c, _)| c != &self.c)
        {
            self.studio.gif_revision = self.gifs.revision;
            self.studio.last_frame = self.phase;
            let pix = self
                .preview_cache
                .draw_live(&self.c, preview_scale, &self.phase, &self.gifs);
            if let Some((c, tex)) = &mut self.preview
                && *c == self.c
            {
                tex.set(
                    ColorImage::from_rgba_premultiplied(
                        [pix.width() as usize, pix.height() as usize],
                        pix.data(),
                    ),
                    TextureOptions::NEAREST,
                );
            } else {
                self.preview = Some((self.c.clone(), texture(ui, &pix)));
            }
        }
        let tex = &self.preview.as_ref().unwrap().1;
        let mini = rect(42., 660. + dy, 169., 83.);
        ui.painter().rect_filled(mini, 7., BG);
        drawtex(
            ui,
            tex,
            mini,
            (75. / tex.size_vec2().y).min(4. / preview_scale.max(1.)),
        );
        if !self.studio.paint || param {
            ui.painter_at(board(ui)).image(
                tex.id(),
                Rect::from_center_size(
                    board(ui).center() + self.studio.pan,
                    tex.size_vec2() * (self.studio.zoom / preview_scale),
                ),
                rect(0., 0., 1., 1.),
                Color32::WHITE,
            );
            let mut x = board(ui).left() + 10.;
            for (trigger, label) in [
                (2, t("Удерживать ЛКМ", "Hold for LMB")),
                (3, t("Удерживать ПКМ", "Hold for RMB")),
            ] {
                if !self
                    .c
                    .Layers
                    .iter()
                    .any(|l| l.visible && l.motion.trigger == trigger)
                {
                    continue;
                }
                let r = rect(x, board(ui).top() + 10., 146., 30.);
                x += 152.;
                let held = ui
                    .interact(
                        r,
                        Id::new(("preview-trigger", trigger)),
                        Sense::click_and_drag(),
                    )
                    .on_hover_text(t(
                        "Удерживайте кнопку для проверки всех слоёв",
                        "Hold to preview all matching layers",
                    ))
                    .is_pointer_button_down_on();
                if held {
                    self.simulate = trigger;
                }
                ui.painter()
                    .rect_filled(r, 6., if held { ACTIVE } else { TILE });
                center(ui, r, label, 14., MINT);
            }
            if self.simulate == 0 {
                self.selection(ui);
            }
        }
        if self.studio.gallery {
            self.gallery(ui);
        }
    }
    pub(super) fn open_studio(&mut self) {
        let first = self.c.Mode < 2 && self.c.Layers.is_empty() && self.c.Drawing.is_empty();
        self.c.enter_editor();
        if first {
            self.c.Layers[0] = self.geometry(0);
            self.select_layer(0);
        }
    }
    fn geometry(&self, kind: i32) -> Layer {
        let en = self.c.English;
        let t = |a, b| l(en, a, b);
        let label = [
            t("Прицел", "Crosshair"),
            t("Прямоуг.", "Rectangle"),
            t("Эллипс", "Ellipse"),
            t("Треуг.", "Triangle"),
        ][kind as usize];
        let mut layer = Layer::blank(label.into());
        let c = &self.c;
        layer.design = Some(Design {
            kind,
            pattern: 0,
            color: c.Color.clone(),
            length: if kind == 0 { c.Length } else { 16 },
            width: if kind == 0 { c.Width } else { 12 },
            gap: c.Gap,
            outline: if kind == 0 { c.Outline } else { 0 },
            dot: if kind == 0 && c.Dot { c.Diameter } else { 0 },
            blur: 0,
            round: c.Round,
            top: c.Top,
        });
        layer.rebuild();
        layer
    }
    fn template(&self, id: u8) -> Layer {
        let mut layer = self.geometry(0);
        let d = layer.design.as_mut().unwrap();
        let family = (id / 3) as usize;
        let titles = [
            ("Классика", "Classic"),
            ("Клин", "Wedge"),
            ("Шеврон", "Chevron"),
            ("Уголки", "Corners"),
            ("Дуга", "Arc"),
            ("Торец", "T-bar"),
            ("Стрела", "Arrow"),
            ("Скоба", "Bracket"),
            ("Ромб", "Diamond"),
            ("Вилка", "Fork"),
            ("Рельсы", "Rails"),
            ("Штрихи", "Dashes"),
        ];
        let (ru, en) = titles[family];
        layer.name = format!("{} {}", l(self.c.English, ru, en), id % 3 + 1);
        d.pattern = id;
        d.length = if family == 4 { 16 } else { 10 };
        d.gap = match family {
            2 | 8 => 6,
            3 => 3,
            4 => 8,
            _ => 5,
        };
        d.width = match family {
            1 | 4 => 4,
            8 | 10 => 2,
            _ => 3,
        };
        d.top = !matches!(id, 1 | 4);
        d.round = false;
        d.dot = 0;
        d.outline = 0;
        layer.rebuild();
        layer.size = layer.canvas.Width.max(layer.canvas.Height);
        layer
    }
    fn gallery(&mut self, ui: &mut Ui) {
        let en = self.c.English;
        let t = |a, b| l(en, a, b);
        if self.studio.samples.is_empty() {
            #[cfg(test)]
            let mut seen = std::collections::HashSet::new();
            for id in 0..36 {
                let mut layer = self.template(id);
                layer.design.as_mut().unwrap().color = "#FFFFFF".into();
                layer.rebuild();
                let img = decode(&layer.png).unwrap();
                #[cfg(test)]
                {
                    assert!(seen.insert(layer.png.clone()), "duplicate {id}");
                    assert!(img.pixels().any(|p| p[3] > 0));
                }
                self.studio.samples.push(ui.ctx().load_texture(
                    "gallery",
                    ColorImage::from_rgba_unmultiplied(
                        [img.width() as _, img.height() as _],
                        img.as_raw(),
                    ),
                    TextureOptions::LINEAR,
                ));
            }
        }
        let mut choice = None;
        let mut close = false;
        let modal = Modal::new(Id::new("crosshair-gallery")).show(ui.ctx(), |u| {
            u.set_width(358.);
            let (r, _) = u.allocate_exact_size(vec2(358., 63.), Sense::hover());
            text(
                u,
                r.left() + 9.,
                r.top() + 16.,
                t("Пресеты прицелов", "Crosshair templates"),
                18.,
                WHITE,
            );
            text(
                u,
                r.left() + 9.,
                r.top() + 43.,
                t(
                    "Выберите форму для нового слоя",
                    "Select a shape to add a new layer",
                ),
                13.,
                MUTED,
            );
            close = btn(u, rect(r.right() - 37., r.top() + 6., 32., 32.), "×", false);
            ScrollArea::vertical()
                .id_salt("templates")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .max_height(452.)
                .show(u, |list| {
                    for row in 0..12 {
                        let (r, _) = list.allocate_exact_size(vec2(342., 107.), Sense::hover());
                        for col in 0..3 {
                            let id = row * 3 + col;
                            let tile = rect(r.left() + 6. + col as f32 * 114., r.top(), 107., 105.);
                            let response = list
                                .interact(tile, list.id().with(("sample", id)), Sense::click())
                                .on_hover_cursor(CursorIcon::PointingHand);
                            let hover = response.hovered();
                            list.painter()
                                .rect_filled(tile, 7., if hover { ACTIVE } else { TILE });
                            list.painter().rect_stroke(
                                tile,
                                7.,
                                Stroke::new(
                                    1.0f32,
                                    if hover { MINT } else { Color32::from_gray(55) },
                                ),
                                StrokeKind::Inside,
                            );
                            let tex = &self.studio.samples[id];
                            let size = tex.size_vec2() * (45. / tex.size_vec2().max_elem());
                            list.painter().image(
                                tex.id(),
                                Rect::from_center_size(tile.center(), size),
                                rect(0., 0., 1., 1.),
                                if hover { MINT } else { WHITE },
                            );
                            if response.clicked() {
                                choice = Some(id as u8);
                            }
                        }
                    }
                });
            let (footer, _) = u.allocate_exact_size(vec2(358., 42.), Sense::hover());
            text(
                u,
                footer.left() + 10.,
                footer.center().y,
                t("36 вариантов", "36 designs"),
                13.,
                MUTED,
            );
            if btn(
                u,
                rect(footer.right() - 158., footer.top() + 5., 150., 32.),
                t("Случайный", "Random"),
                false,
            ) {
                choice = Some(
                    (std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .subsec_nanos()
                        % 36) as u8,
                );
            }
        });
        if let Some(id) = choice {
            self.add_layer(self.template(id));
            self.fit();
        }
        if close || choice.is_some() || modal.should_close() {
            self.studio.gallery = false;
            ui.ctx().request_repaint();
        }
    }
    fn design_view(&mut self, ui: &mut Ui) {
        let view = board(ui);
        let en = self.c.English;
        let t = |a, b| l(en, a, b);
        if self.studio.zoom == 0. {
            self.fit();
        }
        let response = ui
            .interact(view, Id::new("design-stage"), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::Move);
        if response.hovered() {
            let wheel = ui.input(|i| i.smooth_scroll_delta.y);
            self.studio.zoom = (self.studio.zoom * (wheel / 240.).exp()).clamp(0.125, 32.);
        }
        if response.dragged_by(PointerButton::Secondary) {
            self.studio.pan += response.drag_delta();
        }
        let k = self.studio.zoom * self.c.editor_scale();
        let center = view.center() + self.studio.pan;
        let painter = ui.painter_at(view);
        painter.rect_filled(view, 8., Color32::from_rgb(19, 22, 27));
        let spacing = if k >= 12. {
            k
        } else if k >= 2. {
            k * 8.
        } else {
            32.
        };
        let grid = Stroke::new(1.0f32, Color32::from_rgb(28, 32, 39));
        let span = (view.width().max(view.height()) / spacing / 2.).ceil() as i32 + 1;
        for n in -span..=span {
            let d = n as f32 * spacing;
            painter.vline(
                view.center().x + self.studio.pan.x % spacing + d,
                view.y_range(),
                grid,
            );
            painter.hline(
                view.x_range(),
                view.center().y + self.studio.pan.y % spacing + d,
                grid,
            );
        }
        let guide = Stroke::new(1.0f32, Color32::from_gray(68));
        painter.vline(center.x, view.y_range(), guide);
        painter.hline(view.x_range(), center.y, guide);
        let layer = &mut self.c.Layers[self.c.Active];
        let id = response.id.with("start");
        if response.drag_started_by(PointerButton::Primary) {
            let p = response.interact_pointer_pos().unwrap_or(center)
                - response.total_drag_delta().unwrap_or_default();
            let delta = (p - center - vec2(layer.x as f32, layer.y as f32) * k).abs();
            let corner = (delta - layer_half(layer, k)).abs().max_elem() < 9.;
            ui.data_mut(|d| {
                d.insert_temp(id, (layer.x, layer.y, layer.size, corner, delta.length()))
            });
        }
        if response.dragged_by(PointerButton::Primary)
            && let Some((x, y, size, corner, dist)) =
                ui.data(|d| d.get_temp::<(i32, i32, i32, bool, f32)>(id))
        {
            if corner && dist > 0. {
                if let Some(p) = response.interact_pointer_pos() {
                    layer.size = ((size as f32
                        * (p - center - vec2(x as f32, y as f32) * k).length()
                        / dist)
                        .round() as i32)
                        .clamp(1, 1024);
                }
            } else {
                let d = response.total_drag_delta().unwrap_or_default() / k;
                layer.x = (x + d.x.round() as i32).clamp(-512, 512);
                layer.y = (y + d.y.round() as i32).clamp(-512, 512);
            }
        }
        let wide = extra(ui) >= 86.;
        let step = if wide { 84. } else { 68. };
        let start = board(ui).center().x - (step * 5. + 164.) / 2.;
        for (n, title) in [
            t("+ Прицел", "+ Sight"),
            t("+ Прямоуг.", "+ Rect"),
            t("+ Эллипс", "+ Ellipse"),
            t("+ Треуг.", "+ Tri"),
            t("+ Текст", "+ Text"),
        ]
        .iter()
        .enumerate()
        {
            let r = rect(start + n as f32 * step, 718. + vertical(ui), step - 4., 34.);
            let clicked = btn(ui, r, "", false);
            let p = pos2(r.left() + 11., r.center().y);
            let stroke = Stroke::new(1.5f32, MINT);
            match n {
                0 => {
                    for axis in [Vec2::X, Vec2::Y] {
                        for sign in [-1., 1.] {
                            ui.painter()
                                .line_segment([p + axis * sign * 2., p + axis * sign * 8.], stroke);
                        }
                    }
                }
                1 => {
                    ui.painter().rect_stroke(
                        Rect::from_center_size(p, vec2(14., 12.)),
                        2.,
                        stroke,
                        StrokeKind::Inside,
                    );
                }
                2 => {
                    ui.painter().circle_stroke(p, 6.5, stroke);
                }
                4 => {
                    ui.painter().text(
                        p,
                        Align2::CENTER_CENTER,
                        "T",
                        FontId::proportional(17.),
                        MINT,
                    );
                }
                _ => {
                    ui.painter().add(Shape::closed_line(
                        vec![p - vec2(0., 7.), p + vec2(7., 6.), p + vec2(-7., 6.)],
                        stroke,
                    ));
                }
            }
            text(
                ui,
                r.left() + if wide { 23. } else { 20. },
                r.center().y,
                title.trim_start_matches("+ "),
                if wide { 13. } else { 11. },
                WHITE,
            );
            if clicked {
                if n == 0 {
                    self.studio.gallery = true;
                } else if n == 4 {
                    let mut layer = Layer::blank(t("Текст", "Text").into());
                    layer.lettering = Some(Lettering {
                        natural: 1,
                        value: layer.name.clone(),
                        face: 0,
                        px: 24,
                        bold: false,
                        spacing: 0,
                        color: self.c.Color.clone(),
                    });
                    if layer.update_text() {
                        self.add_layer(layer);
                        ui.ctx().request_repaint();
                    }
                } else {
                    self.add_layer(self.geometry(n as i32));
                }
            }
        }
        if btn(
            ui,
            rect(start + step * 5., 718. + vertical(ui), 164., 34.),
            t("Отцентровать камеру", "Center camera"),
            false,
        ) {
            self.fit();
            ui.ctx().request_repaint();
        }
    }
    fn fit(&mut self) {
        self.studio.zoom = (180. / extent(&self.c)).clamp(0.125, 8.);
        self.studio.pan = Vec2::ZERO;
    }
    fn selection(&self, ui: &Ui) {
        let view = board(ui);
        let p = ui.painter_at(view);
        let layer = &self.c.Layers[self.c.Active];
        let k = self.studio.zoom * self.c.editor_scale();
        let c = view.center() + self.studio.pan + vec2(layer.x as f32, layer.y as f32) * k;
        let box_rect = Rect::from_center_size(c, layer_half(layer, k) * 2.);
        let blue = Color32::from_rgb(64, 131, 246);
        if layer.visible && !self.studio.animation {
            p.rect_stroke(box_rect, 0., Stroke::new(1.4f32, blue), StrokeKind::Outside);
            for pt in [
                box_rect.left_top(),
                box_rect.right_top(),
                box_rect.left_bottom(),
                box_rect.right_bottom(),
            ] {
                let r = Rect::from_center_size(pt, Vec2::splat(7.));
                p.rect_filled(r, 1., Color32::WHITE);
                p.rect_stroke(r, 1., Stroke::new(1.0f32, blue), StrokeKind::Inside);
            }
            let scale = self.c.editor_scale() * layer.size as f32
                / layer.canvas.Width.max(layer.canvas.Height) as f32;
            let size = format!(
                "{:.0} × {:.0} px",
                layer.canvas.Width as f32 * scale,
                layer.canvas.Height as f32 * scale
            );
            for (y, title) in [
                (box_rect.top() - 17., layer.name.as_str()),
                (box_rect.bottom() + 17., size.as_str()),
            ] {
                let galley =
                    p.layout_no_wrap(title.into(), FontId::proportional(12.), Color32::WHITE);
                let label = Rect::from_center_size(pos2(c.x, y), galley.size());
                p.rect_filled(label.expand2(vec2(6., 3.)), 3., blue);
                p.galley(label.min, galley, Color32::WHITE);
            }
        } else if !layer.visible {
            center(
                ui,
                view,
                l(self.c.English, "Слой скрыт", "Hidden layer"),
                16.,
                MUTED,
            );
        }
        ui.painter().text(
            view.right_top() - vec2(14., 25.),
            Align2::RIGHT_CENTER,
            format!("{:.0}%", self.studio.zoom * 100.),
            FontId::proportional(13.),
            MUTED,
        );
        ruler(ui, view, self.studio.zoom);
        p.text(
            view.left_bottom() + vec2(126., -10.),
            Align2::LEFT_BOTTOM,
            l(
                self.c.English,
                "Колесо — масштаб     ПКМ — холст",
                "Wheel to zoom     Right-drag to pan",
            ),
            FontId::proportional(13.),
            MUTED,
        );
    }
}
fn layer_half(layer: &Layer, k: f32) -> Vec2 {
    let (a, b) = (layer.angle as f32).to_radians().sin_cos();
    let w = layer.canvas.Width as f32;
    let h = layer.canvas.Height as f32;
    vec2(w * b.abs() + h * a.abs(), h * b.abs() + w * a.abs())
        * (layer.size as f32 * k * 0.5 / w.max(h))
}

pub(super) fn ruler(ui: &Ui, view: Rect, scale: f32) {
    let units = [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000]
        .into_iter()
        .take_while(|n| *n as f32 * scale <= 98.)
        .last()
        .unwrap_or(1);
    let p = ui.painter_at(view);
    let a = view.left_bottom() + vec2(12., -12.);
    let b = a + vec2(units as f32 * scale, 0.);
    let color = Color32::from_rgb(190, 205, 216);
    p.rect_filled(
        rect(a.x - 5., a.y - 23., b.x - a.x + 12., 30.),
        4.,
        Color32::from_black_alpha(130),
    );
    p.text(
        a - vec2(0., 4.),
        Align2::LEFT_BOTTOM,
        format!("{units} px"),
        FontId::proportional(11.),
        color,
    );
    p.line_segment([a, b], (1., color));
    for end in [a, b] {
        p.line_segment([end - vec2(0., 4.), end + vec2(0., 4.)], (1., color));
    }
}
fn text_panel(ui: &mut Ui, dx: f32, en: bool, layer: &mut Layer) {
    let t = |a, b| l(en, a, b);
    let data = layer.lettering.as_mut().unwrap();
    let old = data.clone();
    field(
        ui,
        872. + dx,
        454.,
        t("Кегль", "Font size"),
        &mut data.px,
        6..=80,
        " px",
    );
    color(ui, 510., &mut data.color);
    let edit = ui.place(
        rect(764. + dx, 555., 206., 32.),
        TextEdit::singleline(&mut data.value)
            .hint_text(t("Введите текст", "Enter text"))
            .char_limit(36),
    );
    if edit.lost_focus() && data.value.trim().is_empty() {
        data.value = t("Текст", "Text").into();
    }
    let mut fonts = ui.new_child(UiBuilder::new().max_rect(rect(764. + dx, 602., 206., 32.)));
    fonts.spacing_mut().interact_size.y = 30.;
    ComboBox::from_id_salt("font")
        .width(206.)
        .selected_text(Lettering::FONTS[data.face as usize])
        .show_ui(&mut fonts, |ui| {
            for (n, font) in Lettering::FONTS.iter().enumerate() {
                ui.selectable_value(&mut data.face, n as u8, *font);
            }
        });
    field(
        ui,
        764. + dx,
        659.,
        t("Интервал", "Spacing"),
        &mut data.spacing,
        0..=12,
        " px",
    );
    if btn(
        ui,
        rect(872. + dx, 672., 98., 28.),
        t("Жирный", "Bold"),
        data.bold,
    ) {
        data.bold = !data.bold;
    }
    if *data != old && !data.value.trim().is_empty() && !layer.update_text() {
        layer.lettering = Some(old);
    }
}
fn animation_panel(ui: &mut Ui, dx: f32, en: bool, layer: &mut Layer, simulate: &mut u8) {
    let t = |a, b| l(en, a, b);
    let x = 764. + dx;
    let m = &mut layer.motion;
    text(ui, x, 277., t("Условие запуска", "Trigger"), 15., WHITE);
    for (i, label) in [
        t("Выкл", "Off"),
        t("Авто", "Auto"),
        t("Стрельба", "Fire"),
        t("Прицеливание", "Aim"),
    ]
    .iter()
    .enumerate()
    {
        let r = rect(
            x + (i % 2) as f32 * 106.,
            294. + (i / 2) as f32 * 37.,
            100.,
            31.,
        );
        let selected = m.trigger == i as u8;
        let clicked = btn(ui, r, "", selected);
        center(ui, r, label, 13., if selected { MINT } else { WHITE });
        if clicked {
            m.trigger = i as u8;
            *simulate = 0;
        }
    }
    let hint = match m.trigger {
        1 => t("Непрерывный цикл", "Plays continuously"),
        2 => t("Удержание ЛКМ", "Hold left mouse button"),
        3 => t("Удержание ПКМ", "Hold right mouse button"),
        _ => t("Выберите условие", "Choose a trigger"),
    };
    text(ui, x, 383., hint, 13., MUTED);
    line(ui, x, 403., 206.);
    field(
        ui,
        x,
        425.,
        t("Время", "Duration"),
        &mut m.duration,
        40..=10000,
        t(" мс", " ms"),
    );
    field(
        ui,
        x + 108.,
        425.,
        t("Задержка", "Delay"),
        &mut m.delay,
        0..=5000,
        t(" мс", " ms"),
    );
    field(
        ui,
        x,
        483.,
        t("Масштаб", "Scale"),
        &mut m.scale,
        1..=300,
        "%",
    );
    field(
        ui,
        x + 108.,
        483.,
        t("Поворот", "Rotation"),
        &mut m.turn,
        -360..=360,
        "°",
    );
    field(
        ui,
        x,
        541.,
        t("Сдвиг X", "Offset X"),
        &mut m.dx,
        -512..=512,
        " px",
    );
    field(
        ui,
        x + 108.,
        541.,
        t("Сдвиг Y", "Offset Y"),
        &mut m.dy,
        -512..=512,
        " px",
    );
    field(
        ui,
        x,
        599.,
        t("Видимость", "Opacity"),
        &mut m.fade,
        0..=100,
        "%",
    );
    if m.trigger >= 2
        && btn(
            ui,
            rect(x + 108., 612., 98., 28.),
            t("Повтор", "Loop"),
            m.repeat,
        )
    {
        m.repeat = !m.repeat;
    }
    if m.trigger >= 2 {
        let r = rect(x, 678., 206., 29.);
        *simulate = if ui
            .interact(r, ui.id().with("test-motion"), Sense::click_and_drag())
            .is_pointer_button_down_on()
        {
            m.trigger
        } else {
            0
        };
        ui.painter()
            .rect_filled(r, 6., if *simulate != 0 { ACTIVE } else { TILE });
        center(
            ui,
            r,
            t("Удерживать для теста", "Hold to preview"),
            14.,
            MINT,
        );
    } else {
        *simulate = 0;
    }
    if btn(
        ui,
        rect(x, 714., 206., 30.),
        t("Сбросить анимацию", "Reset animation"),
        false,
    ) {
        *m = Default::default();
        *simulate = 0;
    }
}
