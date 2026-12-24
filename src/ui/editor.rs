use super::*;
fn row(ui: &mut Ui, name: &str, v: &mut i32, min: i32, max: i32, unit: &str) -> bool {
    let before = *v;
    ui.push_id(name, |u| {
        u.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(8., 4.);
            ui.add_sized([154., 30.], Label::new(name).halign(Align::Min));
            ui.spacing_mut().slider_width = 201.;
            ui.scope(|ui| {
                ui.visuals_mut().selection.bg_fill = MINT;
                ui.add(
                    Slider::new(v, min..=max)
                        .trailing_fill(true)
                        .show_value(false)
                        .clamping(SliderClamping::Always)
                        .handle_shape(egui::style::HandleShape::Circle),
                );
            });
            ui.add_sized([58., 27.], DragValue::new(v).range(min..=max).speed(1.))
                .on_hover_text(format!("{min} – {max}"));
            ui.label(unit);
        })
    });
    *v != before
}
fn toggle(ui: &mut Ui, name: &str, b: &mut bool, en: bool) {
    let (r, _) = ui.allocate_exact_size(vec2(453., 34.), Sense::hover());
    text(ui, r.left(), r.center().y, name, 14., WHITE);
    if btn(
        ui,
        rect(r.right() - 72., r.top() + 2., 72., 30.),
        if *b {
            l(en, "Вкл", "On")
        } else {
            l(en, "Выкл", "Off")
        },
        *b,
    ) {
        *b = !*b
    }
}
fn color(ui: &mut Ui, name: &str, hexstr: &mut String) {
    ui.horizontal(|u| {
        u.add_sized([175., 30.], Label::new(name).halign(Align::Min));
        let mut val = rgb(hexstr);
        if u.color_edit_button_srgb(&mut val).changed() {
            *hexstr = hex(val)
        }
        u.label(hexstr.as_str());
    });
}
fn section(ui: &mut Ui, c: &mut Config, page: i32) {
    let en = c.English;
    let t = |a, b| l(en, a, b);
    let adv = c.Mode == 1;
    if page == 0 || adv && page == 1 {
        let outer = page == 1;
        let (enabled, split, alpha, len, vertical, width, gap, angle, top, round) = if outer {
            (
                &mut c.Outer,
                &mut c.OuterSplit,
                &mut c.OuterAlpha,
                &mut c.OuterLength,
                &mut c.OuterVertical,
                &mut c.OuterWidth,
                &mut c.OuterGap,
                &mut c.OuterAngle,
                &mut c.OuterTop,
                &mut c.OuterRound,
            )
        } else {
            (
                &mut c.Lines,
                &mut c.Split,
                &mut c.InnerAlpha,
                &mut c.Length,
                &mut c.Vertical,
                &mut c.Width,
                &mut c.Gap,
                &mut c.Angle,
                &mut c.Top,
                &mut c.Round,
            )
        };
        toggle(
            ui,
            if outer {
                t("Внешние линии", "Outer lines")
            } else if adv {
                t("Внутренние линии", "Inner lines")
            } else {
                t("Показывать линии", "Show lines")
            },
            enabled,
            en,
        );
        if outer {
            color(
                ui,
                t("Цвет внешних линий", "Outer line color"),
                &mut c.OuterColor,
            );
        }
        if adv {
            row(ui, t("Непрозрачность", "Opacity"), alpha, 0, 100, "%");
            toggle(
                ui,
                t(
                    "Раздельная длина по осям",
                    "Separate horizontal and vertical lengths",
                ),
                split,
                en,
            );
        }
        row(
            ui,
            if adv && *split {
                t("Длина по X", "Horizontal length")
            } else {
                t("Длина", "Length")
            },
            len,
            1,
            40,
            "px",
        );
        if adv && *split {
            row(
                ui,
                t("Длина по Y", "Vertical length"),
                vertical,
                1,
                40,
                "px",
            );
        }
        row(ui, t("Толщина", "Thickness"), width, 1, 16, "px");
        row(
            ui,
            t("Зазор", "Gap"),
            gap,
            0,
            if outer { 48 } else { 30 },
            "px",
        );
        row(
            ui,
            t("Поворот", "Rotation"),
            angle,
            0,
            if adv && !outer { 360 } else { 180 },
            "°",
        );
        ui.horizontal(|u| {
            u.toggle_value(top, t("Верхняя линия", "Top line"));
            if !adv || outer || !c.Chevron {
                u.toggle_value(round, t("Скругление", "Rounded ends"));
            }
        });
        if adv && !outer {
            toggle(
                ui,
                t("Шеврон наружу", "Outward chevron"),
                &mut c.Chevron,
                en,
            );
            if c.Chevron {
                row(
                    ui,
                    t("Угол шеврона", "Chevron angle"),
                    &mut c.ChevronAngle,
                    5,
                    180,
                    "°",
                );
                row(
                    ui,
                    t("Скругление", "Roundness"),
                    &mut c.ChevronRound,
                    0,
                    100,
                    "%",
                );
            }
        }
    } else {
        if adv || page == 1 {
            toggle(ui, t("Показывать точку", "Show dot"), &mut c.Dot, en);
            row(ui, t("Диаметр", "Diameter"), &mut c.Diameter, 1, 36, "px");
            if adv {
                row(
                    ui,
                    t("Размытие точки", "Dot blur"),
                    &mut c.DotBlur,
                    0,
                    12,
                    "px",
                );
                let mut own = !c.DotColor.is_empty();
                toggle(
                    ui,
                    t("Отдельный цвет точки", "Custom dot color"),
                    &mut own,
                    en,
                );
                if own {
                    if c.DotColor.is_empty() {
                        c.DotColor = c.Color.clone();
                    }
                    color(ui, t("Цвет точки", "Dot color"), &mut c.DotColor);
                } else {
                    c.DotColor.clear();
                }
                toggle(ui, t("Квадратная точка", "Square dot"), &mut c.Square, en);
                row(
                    ui,
                    t("Видимость точки", "Dot opacity"),
                    &mut c.DotAlpha,
                    0,
                    100,
                    "%",
                );
            }
        }
        if page == 2 {
            toggle(ui, t("Показывать кольцо", "Show ring"), &mut c.Ring, en);
            row(ui, t("Радиус", "Radius"), &mut c.Radius, 2, 60, "px");
            row(ui, t("Толщина", "Thickness"), &mut c.Rim, 1, 14, "px");
            if adv {
                row(
                    ui,
                    t("Видимость кольца", "Ring opacity"),
                    &mut c.RingAlpha,
                    0,
                    100,
                    "%",
                );
                color(ui, t("Цвет обводки", "Outline color"), &mut c.EdgeColor);
                row(
                    ui,
                    t("Видимость контура", "Outline opacity"),
                    &mut c.EdgeAlpha,
                    0,
                    100,
                    "%",
                );
            }
        }
    }
}
impl App {
    pub(super) fn editor(&mut self, ui: &mut Ui) {
        let en = self.c.English;
        let t = |a, b| l(en, a, b);
        card(ui, rect(462., 136., 528., 568.));
        for (n, title) in [
            t("Простой", "Simple"),
            t("Расширенный", "Advanced"),
            t("Рисунок", "Draw"),
            t("Картинка", "Image"),
        ]
        .iter()
        .enumerate()
        {
            if btn(
                ui,
                rect(480. + 124. * n as f32, 154., 119., 35.),
                title,
                self.c.Mode == n as i32,
            ) {
                self.c.Mode = n as i32;
                self.page = 0;
            }
        }
        if self.c.Mode != 3 {
            for (n, s) in [
                "#5EF2BA", "#45DFFF", "#987BFF", "#FF659B", "#FF4949", "#FFCE42", "#FFFFFF",
                "#111111",
            ]
            .iter()
            .enumerate()
            {
                let r = rect(482. + 36. * n as f32, 204., 29., 29.);
                let [a, b, c] = rgb(s);
                ui.painter().rect_filled(r, 6., Color32::from_rgb(a, b, c));
                if *s == self.c.Color {
                    let c = r.center();
                    ui.painter().add(Shape::line(
                        vec![c + vec2(-5., 0.), c + vec2(-1., 4.), c + vec2(6., -4.)],
                        Stroke::new(2_f32, if n == 7 { WHITE } else { BG }),
                    ));
                }
                if hit(ui, r).clicked() {
                    self.c.Color = s.to_string()
                }
            }
            text(ui, 831., 218., &self.c.Color, 15., WHITE);
            let mut clr = rgb(&self.c.Color);
            let mut child = ui.new_child(UiBuilder::new().max_rect(rect(923., 204., 46., 32.)));
            child.spacing_mut().interact_size = vec2(46., 29.);
            if child.color_edit_button_srgb(&mut clr).changed() {
                self.c.Color = hex(clr)
            }
        }
        let c = &mut self.c;
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect(482., 244., 486., 137.)));
        child.spacing_mut().item_spacing.y = 6.;
        row(
            &mut child,
            t("Непрозрачность", "Opacity"),
            &mut c.Alpha,
            0,
            100,
            "%",
        );
        if c.Mode < 2 {
            let base = bounds(c).0;
            let max = (base * 10.24).round() as i32;
            let mut px = (base as f64 * c.Scale / 100.).round() as i32;
            if row(
                &mut child,
                t("Размер", "Size"),
                &mut px,
                if max == 0 { 0 } else { 1 },
                max,
                "px",
            ) && max > 0
            {
                c.Scale = if px == max {
                    1024.
                } else {
                    px as f64 * 100. / base as f64
                }
            }
            row(
                &mut child,
                t("Обводка", "Outline"),
                &mut c.Outline,
                0,
                5,
                "px",
            );
        } else {
            row(
                &mut child,
                t("Размер", "Size"),
                &mut c.ArtSize,
                4,
                1024,
                "px",
            );
            if c.Mode == 3 {
                row(
                    &mut child,
                    t("Поворот", "Rotation"),
                    &mut c.ArtAngle,
                    0,
                    360,
                    "°",
                );
            }
        }
        if c.Mode < 2 {
            line(ui, 482., 358., 484.);
            let titles = if c.Mode == 1 {
                [
                    t("Внутренние", "Inner lines"),
                    t("Внешние", "Outer lines"),
                    t("Центр и контур", "Center & outline"),
                ]
            } else {
                [t("Линии", "Lines"), t("Точка", "Dot"), t("Кольцо", "Ring")]
            };
            for (n, s) in titles.iter().enumerate() {
                if btn(
                    ui,
                    rect(480. + 165. * n as f32, 373., 160., 33.),
                    s,
                    self.page == n as i32,
                ) {
                    self.page = n as i32
                }
            }
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(rect(482., 415., 489., 273.))
                    .id_salt(("controls", c.Mode, self.page)),
            );
            ScrollArea::vertical().show(&mut child, |u| section(u, c, self.page));
        } else if c.Mode == 2 {
            self.canvas.ui(ui, c);
        } else {
            if btn(
                ui,
                rect(480., 202., 490., 34.),
                t("Выбрать картинку…", "Choose image…"),
                true,
            ) {
                if let Some(path) = win::pick(self.hwnd) {
                    match import(&path) {
                        Some(img) => {
                            c.Picture = encode(&img);
                            self.photo = Some(img);
                            self.notice.clear()
                        }
                        None => {
                            self.notice =
                                t("Не удалось открыть изображение", "Could not load image").into()
                        }
                    }
                }
            }
            if self.photo.is_none() {
                self.photo = decode(&c.Picture)
            }
            if let Some(img) = &self.photo {
                let s = 195. / img.width().max(img.height()) as f32;
                let mut tmp = c.clone();
                tmp.ArtSize = (s * img.width().max(img.height()) as f32) as i32;
                tmp.ArtAngle = 0;
                tmp.Alpha = 100;
                let tex = texture(ui, &render(&tmp, Some(img), 1.));
                drawtex(ui, &tex, rect(492., 365., 455., 202.), 1.);
                if btn(
                    ui,
                    rect(483., 615., 484., 35.),
                    t("Убрать картинку", "Remove image"),
                    false,
                ) {
                    c.Picture.clear();
                    self.photo = None;
                }
            }
            text(
                ui,
                487.,
                590.,
                "PNG · JPEG · BMP · GIF    /    20 MB · 32 MP",
                14.,
                MUTED,
            );
        }
        let scene = rect(30., 136., 416., 344.);
        let bg = [
            Color32::from_rgb(25, 38, 47),
            Color32::from_gray(224),
            Color32::from_gray(9),
        ][self.c.Background as usize];
        ui.painter().rect_filled(scene, 13., bg);
        if self.c.Background == 0 {
            let stroke = Stroke::new(1.0f32, Color32::from_rgb(33, 48, 57));
            for n in -8i32..=8 {
                let p = scene.center() + Vec2::splat(n as f32 * 24.);
                ui.painter().vline(p.x, scene.y_range(), stroke);
                if n.abs() <= 6 {
                    ui.painter().hline(scene.x_range(), p.y, stroke);
                }
            }
            for r in [74., 114.] {
                ui.painter().circle_stroke(scene.center(), r, stroke);
            }
        }
        if self.preview.as_ref().is_none_or(|(c, _)| c != &self.c) {
            let pix = self.raster();
            self.preview = Some((self.c.clone(), texture(ui, &pix)));
        }
        drawtex(
            ui,
            &self.preview.as_ref().unwrap().1,
            scene,
            self.c.Zoom as f32,
        );
        text(
            ui,
            48.,
            160.,
            t("ПРЕДПРОСМОТР", "PREVIEW"),
            12.,
            if self.c.Background == 1 { BG } else { MUTED },
        );
        let backs = [
            t("Сетка", "Grid"),
            t("Светлый", "Light"),
            t("Тёмный", "Dark"),
        ];
        if btn(
            ui,
            rect(343., 147., 92., 28.),
            backs[self.c.Background as usize],
            false,
        ) {
            self.c.Background = (self.c.Background + 1) % 3
        }
        for (i, n) in [1, 2, 4, 8].iter().enumerate() {
            if btn(
                ui,
                rect(120. + 46. * i as f32, 436., 42., 31.),
                &format!("{n}×"),
                self.c.Zoom == *n,
            ) {
                self.c.Zoom = *n
            }
        }
        ui.place(
            rect(308., 436., 50., 31.),
            DragValue::new(&mut self.c.Zoom).range(1..=8).suffix("×"),
        );
        card(ui, rect(30., 492., 416., 108.));
        text(
            ui,
            48.,
            516.,
            t("Готовые формы", "Quick shapes"),
            17.,
            WHITE,
        );
        if self.icons.is_empty() {
            for n in 0..6 {
                self.icons.push(texture(ui, &render(&preset(n), None, 1.)))
            }
        }
        for i in 0..6 {
            let r = rect(48. + 64. * i as f32, 537., 57., 46.);
            if btn(ui, r, "", false) {
                let mut a = preset(i);
                a.Color = self.c.Color.clone();
                a.Alpha = self.c.Alpha;
                self.c.apply(a);
                self.page = if i == 1 {
                    1
                } else if i == 2 {
                    2
                } else {
                    0
                };
            }
            drawtex(ui, &self.icons[i], r, 1.);
        }
        card(ui, rect(30., 612., 416., 92.));
        text(
            ui,
            48.,
            638.,
            t("Экран и положение", "Display and position"),
            17.,
            WHITE,
        );
        let mut screen = ui.new_child(UiBuilder::new().max_rect(rect(48., 652., 232., 36.)));
        screen.spacing_mut().interact_size.y = 34.;
        let label = |n: usize, m: Screen| {
            format!(
                "{}   {}    {} × {}",
                n + 1,
                if m.primary {
                    t("Основной", "Primary")
                } else {
                    t("Экран", "Display")
                },
                m.w,
                m.h
            )
        };
        ComboBox::from_id_salt("mon")
            .width(231.)
            .selected_text(label(self.c.Monitor as usize, self.monitor()))
            .show_ui(&mut screen, |u| {
                for (n, m) in self.screens.iter().enumerate() {
                    u.selectable_value(&mut self.c.Monitor, n as i32, label(n, *m));
                }
            });
        if btn(
            ui,
            rect(290., 652., 137., 35.),
            t("Положение", "Position"),
            false,
        ) {
            self.position = Some((self.c.X, self.c.Y));
        }
    }
    pub(super) fn position_window(&mut self, ui: &mut Ui) {
        let m = self.monitor();
        let t = |a, b| l(self.c.English, a, b);
        let mut accept = false;
        let mut cancel = false;
        let result = Modal::new(Id::new("position")).show(ui.ctx(), |u| {
            u.set_width(600.);
            u.heading(t("Положение прицела", "Crosshair position"));
            u.label(t(
                "Нажмите или потяните маркер. Координаты отсчитываются от центра.",
                "Click or drag the marker. Offsets are measured from the center.",
            ));
            let k = (576. / m.w as f32).min(314. / m.h as f32);
            let (area, r) = u.allocate_exact_size(vec2(600., 332.), Sense::click_and_drag());
            let field = Rect::from_center_size(area.center(), vec2(m.w as f32, m.h as f32) * k);
            u.painter()
                .rect_filled(field, 3., Color32::from_rgb(32, 45, 53));
            for i in 1..10 {
                let stroke = Stroke::new(
                    1.0f32,
                    if i == 5 {
                        MUTED
                    } else {
                        Color32::from_gray(65)
                    },
                );
                u.painter().hline(
                    field.x_range(),
                    field.top() + field.height() * i as f32 / 10.,
                    stroke,
                );
                u.painter().vline(
                    field.left() + field.width() * i as f32 / 10.,
                    field.y_range(),
                    stroke,
                );
            }
            if (r.clicked() || r.dragged())
                && let Some(p) = r.interact_pointer_pos()
            {
                let d = (field.clamp(p) - area.center()) / k;
                self.c.X = d.x.round() as i32;
                self.c.Y = d.y.round() as i32;
            }
            u.painter().circle_stroke(
                area.center() + vec2(self.c.X as f32, self.c.Y as f32) * k,
                9.,
                Stroke::new(2.0f32, MINT),
            );
            u.horizontal(|u| {
                u.label("X");
                u.add(DragValue::new(&mut self.c.X).range(-m.w / 2..=(m.w - 1) / 2));
                u.label("Y");
                u.add(DragValue::new(&mut self.c.Y).range(-m.h / 2..=(m.h - 1) / 2));
                if u.button(t("Вернуть в центр", "Recenter")).clicked() {
                    self.c.X = 0;
                    self.c.Y = 0;
                }
            });
            u.add_space(12.);
            u.horizontal(|u| {
                if u.button(t("Перетащить на экране", "Drag on screen"))
                    .clicked()
                {
                    self.move_start = (self.c.X, self.c.Y);
                    self.moving = true;
                }
                cancel = u.button(t("Отмена", "Cancel")).clicked();
                accept = u.button(t("Применить", "Apply")).clicked();
            });
            u.label(t(
                "Перетащите мятный круг. Esc отменяет перенос.",
                "Drag the mint circle. Esc cancels the move.",
            ));
        });
        if accept {
            self.position = None;
            self.save()
        } else if cancel || result.should_close() {
            (self.c.X, self.c.Y) = self.position.take().unwrap()
        }
    }
}
fn import(p: &std::path::Path) -> Option<RgbaImage> {
    if p.metadata().ok()?.len() > 20 * 1024 * 1024 {
        return None;
    }
    let mut reader = image::ImageReader::open(p)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let (w, h) = image::ImageReader::open(p)
        .ok()?
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()?;
    if u64::from(w) * u64::from(h) > 32_000_000 {
        return None;
    }
    let mut lim = image::Limits::default();
    lim.max_alloc = Some(256_000_000);
    reader.limits(lim);
    let img = reader.decode().ok()?;
    Some(
        if w.max(h) > 1024 {
            img.thumbnail(1024, 1024)
        } else {
            img
        }
        .into_rgba8(),
    )
}
