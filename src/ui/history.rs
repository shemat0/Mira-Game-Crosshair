use super::*;

fn history_arrow(ui: &Ui, center: Pos2, redo: bool, color: Color32) {
    let sign = if redo { -1. } else { 1. };
    let point = |x, y| center + vec2(sign * x, y);
    let arc = (0..=24)
        .map(|i| {
            let angle = std::f32::consts::PI * (0.62 - 1.62 * i as f32 / 24.);
            point(5.5 * angle.cos(), 5.5 * angle.sin())
        })
        .collect();
    let stroke = Stroke::new(1.6_f32, color);
    ui.painter().add(Shape::line(arc, stroke));
    ui.painter().add(Shape::line(
        vec![point(-8.5, -2.), point(-5.5, 1.), point(-2.5, -2.)],
        stroke,
    ));
}

struct Step {
    document: u64,
    config: Config,
    paint: bool,
    label: (&'static str, &'static str),
    bytes: usize,
}
#[derive(Default)]
pub(super) struct History {
    document: u64,
    next_document: u64,
    steps: Vec<Step>,
    cursor: usize,
    open: bool,
    scroll: bool,
}

fn preferences(dst: &mut Config, src: &Config) {
    dst.UiZoom = src.UiZoom;
    dst.WindowZoom = src.WindowZoom;
    dst.CloseAction = src.CloseAction;
    dst.English = src.English;
    dst.Visible = src.Visible;
    dst.Vk = src.Vk;
    dst.Mods = src.Mods;
    dst.Zoom = src.Zoom;
    dst.Background = src.Background;
}
fn change(a: &Config, b: &Config) -> (&'static str, &'static str) {
    if a.Mode != b.Mode {
        return ("Режим прицела", "Crosshair mode");
    }
    if (a.X, a.Y, a.Monitor) != (b.X, b.Y, b.Monitor) {
        return ("Положение прицела", "Crosshair position");
    }
    if b.Mode != 4 {
        return ("Настройка прицела", "Crosshair settings");
    }
    if a.EditorScale != b.EditorScale {
        return ("Размер прицела", "Crosshair size");
    }
    if a.Layers.len() < b.Layers.len() {
        return ("Добавление слоя", "Add layer");
    }
    if a.Layers.len() > b.Layers.len() {
        return ("Удаление слоя", "Delete layer");
    }
    if a.Layers
        .iter()
        .zip(&b.Layers)
        .filter(|(p, q)| p != q)
        .count()
        > 1
    {
        return ("Порядок слоёв", "Layer order");
    }
    for (p, q) in a.Layers.iter().zip(&b.Layers) {
        if p == q {
            continue;
        }
        if p.visible != q.visible {
            return ("Видимость слоя", "Layer visibility");
        }
        if b.Layers.len() == 1 && q.png.is_empty() && !p.png.is_empty() {
            return ("Удаление слоя", "Delete layer");
        }
        if p.name != q.name {
            return ("Имя слоя", "Rename layer");
        }
        if (p.x, p.y) != (q.x, q.y) {
            return ("Перемещение", "Move layer");
        }
        if p.angle != q.angle {
            return ("Поворот", "Rotate layer");
        }
        if p.opacity != q.opacity {
            return ("Прозрачность", "Layer opacity");
        }
        if p.design != q.design {
            return ("Форма и цвет", "Shape and color");
        }
        if p.size != q.size {
            return ("Размер слоя", "Resize layer");
        }
        if p.canvas != q.canvas {
            return ("Настройки холста", "Canvas settings");
        }
        if p.png != q.png {
            return ("Рисование", "Paint");
        }
    }
    ("Цвет кисти", "Brush color")
}

impl History {
    pub(super) fn open_document(&mut self) {
        self.next_document += 1;
        self.document = self.next_document;
    }
    fn record(&mut self, c: &Config, paint: bool) {
        let mut label = ("Начало", "Start");
        if let Some(current) = self.steps.get_mut(self.cursor) {
            let prev = &mut current.config;
            preferences(prev, c);
            if prev.Layers.len() == c.Layers.len() {
                for (p, q) in prev.Layers.iter_mut().zip(&c.Layers) {
                    if p.name == q.name && p.canvas.Huge == q.canvas.Huge {
                        p.canvas.Zoom = q.canvas.Zoom;
                    }
                }
            }
            if prev.Layers == c.Layers {
                prev.Active = c.Active;
            }
            if prev == c && self.document == current.document {
                current.paint = paint;
                return;
            }
            label = if current.document != self.document {
                ("Смена пресета", "Switch preset")
            } else {
                change(prev, c)
            };
        }
        let bytes = c.Drawing.len()
            + c.Picture.len()
            + c.Layers.iter().map(|l| l.media_bytes()).sum::<usize>();
        self.steps.truncate(self.cursor + 1);
        self.steps.push(Step {
            document: self.document,
            config: c.clone(),
            paint,
            label,
            bytes,
        });
        let mut total = self.steps.iter().map(|s| s.bytes).sum::<usize>();
        while self.steps.len() > 101 || (total > 64 * 1024 * 1024 && self.steps.len() > 2) {
            total -= self.steps.remove(0).bytes;
        }
        self.cursor = self.steps.len() - 1;
        self.scroll = true;
    }
}
impl App {
    fn jump(&mut self, index: usize) {
        let Some(step) = self.history.steps.get(index) else {
            return;
        };
        if index == self.history.cursor {
            return;
        }
        // Old snapshots are never a write target for a different file.
        if step.document != self.history.steps[self.history.cursor].document {
            self.document.active = None;
        }
        let mut target = step.config.clone();
        preferences(&mut target, &self.c);
        self.c = target;
        self.history.document = step.document;
        self.history.cursor = index;
        self.history.scroll = true;
        self.studio.paint = step.paint;
        self.studio.scroll = true;
        self.canvas.reload();
        self.photo = None;
        self.remove_layer = None;
        self.notice.clear();
        self.page = 0;
        self.clamp_position();
    }
    pub(super) fn edits(&mut self, ui: &mut Ui) {
        let en = self.c.English;
        let t = |a, b| l(en, a, b);
        let busy = self.position.is_some()
            || self.document.new
            || self.document.draft.is_some()
            || self.moving
            || self.capture
            || self.studio.gallery
            || self.canvas.prefs.is_some();
        let held = ui.input(|i| i.pointer.any_down());
        let typing = ui.ctx().egui_wants_keyboard_input();
        if !busy && !held && !typing {
            self.history.record(&self.c, self.studio.paint);
        }
        let mut direction: i8 = 0;
        let mut create = false;
        let mut delete = false;
        if !busy && !typing && !held {
            ui.input(|input| {
                for event in &input.events {
                    if let Event::Key {
                        key,
                        modifiers,
                        pressed: true,
                        repeat: false,
                        ..
                    } = event
                    {
                        match key {
                            Key::Z if modifiers.ctrl && !modifiers.alt => {
                                direction = if modifiers.shift { 1 } else { -1 }
                            }
                            Key::Y if modifiers.ctrl && !modifiers.alt => direction = 1,
                            Key::Delete if modifiers.is_none() => delete = true,
                            Key::N if modifiers.ctrl && !modifiers.alt && !modifiers.shift => {
                                create = true
                            }
                            _ => {}
                        }
                    }
                }
            });
        }
        if (create || delete) && self.c.Mode == 4 && !self.c.Layers.is_empty() {
            if create {
                self.new_layer();
            } else {
                self.delete_layer();
            }
            self.history.record(&self.c, self.studio.paint);
            ui.ctx().request_repaint();
        }
        let cursor = self.history.cursor;
        let count = self.history.steps.len();
        for (i, (title, available)) in [
            (t("Назад", "Undo"), cursor > 0),
            (t("Вперёд", "Redo"), cursor + 1 < count),
        ]
        .into_iter()
        .enumerate()
        {
            let r = if self.c.Mode == 4 {
                let origin = layers::board(ui).left_top() + vec2(12., -41.);
                rect(origin.x + i as f32 * 94., origin.y, 88., 32.)
            } else {
                rect(150. + i as f32 * 94., 146., 88., 29.)
            };
            let color = if available {
                if btn(ui, r, "", false) {
                    direction = if i == 0 { -1 } else { 1 };
                }
                WHITE
            } else {
                ui.painter().rect_filled(r, 7., PANEL);
                Color32::from_gray(135)
            };
            history_arrow(ui, pos2(r.left() + 18., r.center().y), i == 1, color);
            center(ui, r.translate(vec2(10., 0.)), title, 14., color);
        }
        if btn(
            ui,
            if layers::extra(ui) < 460. {
                rect(400. + layers::extra(ui) / 2., 28., 77., 34.)
            } else {
                rect(548. + layers::extra(ui) / 2., 28., 116., 34.)
            },
            t("История", "History"),
            self.history.open,
        ) {
            self.history.open = !self.history.open;
            self.history.scroll = true;
        }
        let mut dest = None;
        if self.history.open {
            let history = &mut self.history;
            let mut open = true;
            Window::new(t("История", "History"))
                .id(Id::new("edit-history"))
                .open(&mut open)
                .default_pos(pos2(244., 262.))
                .resizable([false, true])
                .default_height(408.)
                .min_height(140.)
                .max_height((ui.ctx().content_rect().height() - 64.).max(140.))
                .collapsible(false)
                .show(ui.ctx(), |u| {
                    u.set_width(268.);
                    u.label(
                        RichText::new("Ctrl+Z    /    Ctrl+Shift+Z")
                            .small()
                            .color(MUTED),
                    );
                    u.separator();
                    let area = ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .max_height(u.available_height())
                        .scroll_bar_visibility(
                            egui::scroll_area::ScrollBarVisibility::AlwaysVisible,
                        );
                    let area = if history.scroll {
                        area.vertical_scroll_offset(
                            (cursor as f32 * (32. + u.spacing().item_spacing.y)
                                - u.available_height() / 2.
                                + 16.)
                                .max(0.),
                        )
                    } else {
                        area
                    };
                    area.show(u, |list| {
                        for (i, step) in history.steps.iter().enumerate() {
                            let (row, response) =
                                list.allocate_exact_size(vec2(254., 32.), Sense::click());
                            let active = i == cursor;
                            list.painter().rect_filled(
                                row,
                                5.,
                                if active {
                                    ACTIVE
                                } else if response.hovered() {
                                    TILE
                                } else {
                                    PANEL
                                },
                            );
                            let col = if active {
                                MINT
                            } else if i > cursor {
                                Color32::from_gray(130)
                            } else {
                                WHITE
                            };
                            text(
                                list,
                                row.left() + 10.,
                                row.center().y,
                                &format!("{i:02}    {}", t(step.label.0, step.label.1)),
                                14.,
                                col,
                            );
                            if response.clicked() {
                                dest = Some(i);
                            }
                        }
                    });
                    history.scroll = false;
                });
            history.open = open;
        }
        if direction != 0 {
            dest = cursor.checked_add_signed(direction as isize);
        }
        if let Some(i) = dest
            && !busy
        {
            self.jump(i);
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_limits_and_forks() {
        let mut c = Config::default();
        let mut h = History::default();
        for n in 0..140 {
            c.X = n;
            h.record(&c, false);
        }
        assert_eq!(h.steps.len(), 101);
        assert_eq!(h.cursor, 100);
        h.cursor = 34;
        c = h.steps[34].config.clone();
        c.UiZoom = 65;
        c.English = true;
        c.Visible = false;
        h.record(&c, false);
        assert_eq!(h.steps.len(), 101);
        c.Y = 45;
        h.record(&c, false);
        assert_eq!(h.steps.len(), 36);
        assert_eq!(h.cursor, 35);
    }
}
