use super::*;
fn field(
    ui: &mut Ui,
    x: f32,
    y: f32,
    label: &str,
    v: &mut i32,
    range: std::ops::RangeInclusive<i32>,
    unit: &str,
) {
    text(ui, x, y + 13., label, 13., MUTED);
    ui.place(
        rect(x + 68., y, 81., 27.),
        DragValue::new(v).range(range).suffix(unit),
    );
}
impl App {
    pub(super) fn edit_pixels(&mut self, ui: Option<&mut Ui>) {
        let l = &mut self.c.Layers[self.c.Active];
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
        l.png = tmp.Drawing;
        l.canvas = tmp.Canvas;
    }
    fn select_layer(&mut self, i: usize) {
        self.c.Active = i;
        self.remove_layer = None;
        self.canvas = Canvas::default();
    }
    fn add_layer(&mut self, layer: Layer) {
        if self.c.Layers.len() >= MAX_LAYERS {
            self.notice = l(self.c.English, "Максимум 16 слоёв", "Maximum 16 layers").into();
            return;
        }
        self.c.Layers.push(layer);
        self.select_layer(self.c.Layers.len() - 1);
        self.notice.clear();
    }
    pub(super) fn layer_panel(&mut self, ui: &mut Ui) {
        let en = self.c.English;
        let t = |a, b| l(en, a, b);
        let len = self.c.Layers.len();
        let i = self.c.Active;
        card(ui, rect(30., 378., 416., 222.));
        text(
            ui,
            46.,
            401.,
            &format!("{}   {len}/16", t("Слои", "Layers")),
            16.,
            WHITE,
        );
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
                rect(158. + n as f32 * 68., 387., 64., 29.),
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
                            format!("{} +", layer.name.chars().take(24).collect::<String>());
                        self.add_layer(layer);
                    }
                    3 if confirm => {
                        self.c.Layers.remove(i);
                        if self.c.Layers.is_empty() {
                            self.c
                                .Layers
                                .push(Layer::blank(t("Рисунок", "Drawing").into()));
                        }
                        self.select_layer(i.saturating_sub(1));
                    }
                    3 => self.remove_layer = Some(i),
                    _ => {}
                }
            }
        }
        let mut panel = ui.new_child(
            UiBuilder::new()
                .max_rect(rect(44., 425., 389., 161.))
                .id_salt("layer-list"),
        );
        let mut select = None;
        ScrollArea::vertical().show(&mut panel, |u| {
            for (index, layer) in self.c.Layers.iter_mut().enumerate().rev() {
                let (r, _) = u.allocate_exact_size(vec2(371., 36.), Sense::hover());
                if index == self.c.Active
                    && self.c.Active + 1 == len
                    && ui.input(|inp| inp.pointer.any_click())
                    && ui.input(|inp| {
                        inp.pointer
                            .interact_pos()
                            .is_some_and(|p| p.y < 240. && p.x > 475.)
                    })
                {
                    u.scroll_to_rect(r, Some(Align::Min));
                }
                u.push_id(index, |u| {
                    if btn(
                        u,
                        rect(r.left(), r.top(), 302., 34.),
                        &format!("{:02}    {}", index + 1, layer.name),
                        index == self.c.Active,
                    ) {
                        select = Some(index);
                    }
                    if btn(
                        u,
                        rect(r.left() + 308., r.top(), 63., 34.),
                        if layer.visible {
                            t("Вкл", "On")
                        } else {
                            t("Выкл", "Off")
                        },
                        layer.visible,
                    ) {
                        layer.visible = !layer.visible;
                    }
                });
            }
        });
        if let Some(index) = select {
            self.select_layer(index)
        }
        if btn(
            ui,
            rect(480., 201., 153., 32.),
            t("+ Рисунок", "+ Drawing"),
            false,
        ) {
            let mut layer = Layer::blank(format!(
                "{} {}",
                t("Рисунок", "Drawing"),
                self.c.Layers.len() + 1
            ));
            layer.canvas = self.c.Layers[self.c.Active].canvas.clone();
            layer.size = self.c.Layers[self.c.Active].size;
            self.add_layer(layer);
        }
        if btn(
            ui,
            rect(640., 201., 157., 32.),
            t("+ Картинка", "+ Image"),
            false,
        ) && let Some(path) = win::pick(self.hwnd)
        {
            if let Some(im) = super::editor::import(&path) {
                let mut layer = Layer::image(t("Картинка", "Image").into(), &im);
                layer.size = layer.size.min(128);
                self.add_layer(layer);
            } else {
                self.notice = t("Не удалось открыть изображение", "Cannot load image").into();
            }
        }
        if btn(
            ui,
            rect(804., 201., 165., 32.),
            t("+ Прицел", "+ Crosshair"),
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
        let layer = &mut self.c.Layers[self.c.Active];
        ui.place(
            rect(481., 244., 148., 28.),
            TextEdit::singleline(&mut layer.name)
                .char_limit(24)
                .hint_text(t("Имя слоя", "Layer name")),
        );
        field(
            ui,
            644.,
            244.,
            t("Размер", "Size"),
            &mut layer.size,
            1..=1024,
            " px",
        );
        field(
            ui,
            811.,
            244.,
            t("Поворот", "Angle"),
            &mut layer.angle,
            0..=360,
            "°",
        );
        field(ui, 481., 282., "X", &mut layer.x, -512..=512, " px");
        field(ui, 644., 282., "Y", &mut layer.y, -512..=512, " px");
        field(
            ui,
            811.,
            282.,
            t("Альфа", "Opacity"),
            &mut layer.opacity,
            0..=100,
            "%",
        );
        self.edit_pixels(Some(ui));
        let mut color = rgb(&self.c.Color);
        let mut picker = ui.new_child(UiBuilder::new().max_rect(rect(789., 594., 165., 19.)));
        picker.spacing_mut().interact_size = vec2(164., 18.);
        if picker.color_edit_button_srgb(&mut color).changed() {
            self.c.Color = hex(color);
        }
    }
}
