use super::*;
#[derive(Default)]
pub(super) struct Document {
    pub active: Option<Entry>,
    pub draft: Option<String>,
    pub new: bool,
    error: String,
}
#[derive(Clone, Copy)]
enum Action {
    New,
    Open,
    Import,
    Share,
    Save,
    Copy,
}
impl App {
    pub(super) fn import_file(&mut self) {
        let Some(path) = win::pick_preset(self.hwnd) else {
            return;
        };
        self.import_path(&path);
    }
    pub(super) fn import_path(&mut self, path: &std::path::Path) {
        let en = self.c.English;
        let t = |a, b| l(en, a, b);
        let Some(batch) = presets::import(path) else {
            self.notice = t(
                "Файл повреждён, небезопасен или превышает лимит",
                "Invalid, unsafe or oversized file",
            )
            .into();
            return;
        };
        self.import_batch(path, batch);
    }
    pub(super) fn import_batch(&mut self, path: &std::path::Path, batch: crate::import::Batch) {
        let en = self.c.English;
        let t = |a, b| l(en, a, b);
        let total = batch.len();
        let mut imported = 0;
        let mut first = None;
        let mut failed = false;
        for (base, mut style) in batch.into_iter().flatten() {
            style.normalize();
            let result = Store::open(&self.dir).and_then(|store| {
                for n in 1..=999 {
                    let name = if n == 1 {
                        base.clone()
                    } else {
                        format!("{} {}", base.chars().take(32).collect::<String>(), n)
                    };
                    match store.put(&name, &style, None) {
                        Ok(()) => return Ok(name),
                        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                        Err(e) => return Err(e),
                    }
                }
                Err(std::io::ErrorKind::AlreadyExists.into())
            });
            if let Ok(name) = result {
                imported += 1;
                first.get_or_insert((name, style));
            } else {
                failed = true;
            }
        }
        if let Some((name, style)) = first {
            self.history.open_document();
            self.c.apply(style.clone());
            self.document.active = Some(Entry {
                Name: name.clone(),
                Style: style,
            });
            self.page = 0;
            self.canvas = Canvas::default();
            self.studio = Default::default();
            self.photo = None;
            self.go(0);
            self.notice = format!(
                "{} {imported}/{total} · {} {name}",
                t("Импортировано", "Imported"),
                t("Применён", "Applied")
            );
            if self.c.Mode == 4 && self.c.Layers.iter().any(|l| l.motion.trigger != 0) {
                self.notice.push_str(t(" · Анимация", " · Animation"));
            } else if self.c.Mode == 4 && self.c.Layers.iter().any(|l| l.gif.is_some()) {
                self.notice.push_str(t(" · Анимация", " · Animation"));
            } else if path
                .extension()
                .is_some_and(|ext| !ext.eq_ignore_ascii_case("mira"))
            {
                self.notice
                    .push_str(t(" · Статичный вид", " · Static appearance"));
            }
        } else if !failed {
            self.notice = t(
                "Нет поддерживаемых прицелов. Проверьте слои и формат изображений.",
                "No compatible crosshairs. Check layer types and image formats.",
            )
            .into();
        } else {
            self.notice = t(
                "Не удалось сохранить импортированный пресет",
                "Could not save imported preset",
            )
            .into();
        }
    }
    fn save_document(&mut self, name: &str, replace: bool) -> Result<(), &'static str> {
        let t = |a, b| l(self.c.English, a, b);
        if !presets::valid(name) {
            return Err(t(
                "Используйте буквы, цифры, пробел, - или _",
                "Use letters, numbers, spaces, - or _",
            ));
        }
        let mut style = snapshot(&self.c);
        style.normalize();
        if style.Mode == 4 && style.Layers.iter().all(|l| l.png.is_empty()) {
            return Err(t(
                "Сначала добавьте рисунок или фигуру",
                "Draw or add a shape first",
            ));
        }
        let old = if replace {
            self.document.active.as_ref()
        } else {
            None
        };
        Store::open(&self.dir)
            .and_then(|store| store.put(name, &style, old))
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::AlreadyExists {
                    t(
                        "Название занято. Выберите другое.",
                        "Name already taken. Choose another.",
                    )
                } else {
                    t(
                        "Не удалось записать файл. Проверьте размер и сохраните копию.",
                        "Cannot write file. Check its size and save a copy.",
                    )
                }
            })?;
        self.document.active = Some(Entry {
            Name: name.into(),
            Style: style,
        });
        self.notice = format!("{} {name}", t("Сохранено", "Saved"));
        Ok(())
    }
    pub(super) fn file_bar(&mut self, ui: &mut Ui) {
        let en = self.c.English;
        let t = |a, b| l(en, a, b);
        let half = layers::extra(ui) / 2.;
        let mut action = None;
        let name = self
            .document
            .active
            .as_ref()
            .map(|e| e.Name.as_str())
            .unwrap_or(t("Без имени", "Untitled"));
        let compact = half < 230.;
        let title = rect(
            292.,
            28.,
            if compact {
                101. + half
            } else {
                (half - 113.).min(300.)
            },
            34.,
        );
        let resp = hit(ui, title);
        ui.painter()
            .rect_filled(title, 6., if resp.hovered() { TILE } else { PANEL });
        ui.painter_at(title.shrink(5.)).text(
            title.left_center() + vec2(9., 0.),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(14.),
            WHITE,
        );
        if resp
            .on_hover_text(format!("{name} · {}", t("Сохранить как", "Save as")))
            .clicked()
        {
            action = Some(Action::Copy);
        }
        let r = rect(
            if compact {
                544. + half
            } else {
                title.right() + 7.
            },
            28.,
            77.,
            34.,
        );
        let menu = hit(ui, r);
        ui.painter()
            .rect_filled(r, 6., if menu.hovered() { ACTIVE } else { TILE });
        center(
            ui,
            r.translate(vec2(-6., 0.)),
            t("Файл", "File"),
            14.,
            WHITE,
        );
        let arrow = r.right_center() - vec2(13., 0.);
        ui.painter().add(Shape::line(
            vec![
                arrow + vec2(-4., -2.),
                arrow + vec2(0., 2.),
                arrow + vec2(4., -2.),
            ],
            Stroke::new(1.3f32, MUTED),
        ));
        Popup::from_toggle_button_response(&menu).show(|u| {
            u.set_width(235.);
            for (cmd, label, key) in [
                (Action::New, t("Новый пресет", "New preset"), ""),
                (Action::Open, t("Открыть", "Open"), "Ctrl+O"),
                (Action::Import, t("Импорт", "Import"), ""),
                (Action::Share, t("Поделиться", "Share"), ".mira"),
                (Action::Save, t("Сохранить", "Save"), "Ctrl+S"),
                (
                    Action::Copy,
                    t("Сохранить как…", "Save as…"),
                    "Ctrl+Shift+S",
                ),
            ] {
                if matches!(cmd, Action::Share | Action::Save) {
                    u.separator();
                }
                let (row, response) = u.allocate_exact_size(vec2(235., 34.), Sense::click());
                if response.hovered() {
                    u.painter().rect_filled(row, 5., ACTIVE);
                }
                text(u, row.left() + 9., row.center().y, label, 14., WHITE);
                u.painter().text(
                    row.right_center() - vec2(9., 0.),
                    Align2::RIGHT_CENTER,
                    key,
                    FontId::proportional(12.),
                    MUTED,
                );
                if response.clicked() {
                    action = Some(cmd);
                    u.close();
                }
            }
        });
        let share_x = r.right() + 7.;
        if btn(
            ui,
            rect(share_x, 28., 104., 34.),
            t("Поделиться", "Share"),
            false,
        ) {
            action = Some(Action::Share);
        }
        if btn(
            ui,
            rect(share_x + 111., 28., 94., 34.),
            t("Сохранить", "Save"),
            true,
        ) {
            action = Some(Action::Save);
        }
        if !self.capture
            && !self.moving
            && self.position.is_none()
            && !self.studio.gallery
            && self.canvas.prefs.is_none()
            && !self.document.new
            && self.document.draft.is_none()
            && !ui.ctx().egui_wants_keyboard_input()
        {
            ui.input(|inp| {
                for event in &inp.events {
                    if let Event::Key {
                        key,
                        modifiers,
                        pressed: true,
                        repeat: false,
                        ..
                    } = event
                        && modifiers.ctrl
                        && !modifiers.alt
                    {
                        match key {
                            Key::S => {
                                action = Some(if modifiers.shift {
                                    Action::Copy
                                } else {
                                    Action::Save
                                })
                            }
                            Key::O => action = Some(Action::Open),
                            _ => {}
                        }
                    }
                }
            });
        }
        if let Some(cmd) = action {
            self.document.error.clear();
            match cmd {
                Action::Open => self.go(1),
                Action::Import => self.import_file(),
                Action::New => self.document.new = true,
                Action::Share => {
                    if let Some(path) = win::export_path(self.hwnd, name) {
                        self.notice = match presets::export(&path, &snapshot(&self.c)) {
                            Ok(()) => t(
                                "Файл .mira готов к отправке",
                                "Saved a .mira file for sharing",
                            ),
                            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => t(
                                "Файл уже есть. Выберите другое имя.",
                                "File exists. Choose a different name.",
                            ),
                            Err(_) => t(
                                "Не удалось экспортировать пресет",
                                "Could not export preset",
                            ),
                        }
                        .into();
                    }
                }
                Action::Save | Action::Copy => {
                    if matches!(cmd, Action::Save)
                        && let Some(entry) = &self.document.active
                    {
                        let target = entry.Name.clone();
                        if let Err(message) = self.save_document(&target, true) {
                            self.notice = message.into();
                        }
                    } else {
                        self.document.draft = Some(
                            self.document
                                .active
                                .as_ref()
                                .map(|e| e.Name.clone())
                                .unwrap_or_default(),
                        );
                    }
                }
            }
            ui.ctx().request_repaint();
        }
    }
    pub(super) fn file_dialog(&mut self, ui: &Ui) {
        let en = self.c.English;
        let t = |a, b| l(en, a, b);
        if self.document.new {
            let mut ok = false;
            let mut cancel = false;
            let response = Modal::new(Id::new("new-document")).show(ui.ctx(), |u| {
                u.set_width(360.);
                u.heading(t("Новый пресет", "New preset"));
                u.label(t(
                    "Открыть пустой холст без сохранения текущих изменений?",
                    "Start with a blank canvas without saving current changes?",
                ));
                u.horizontal(|u| {
                    cancel = u.button(t("Отмена", "Cancel")).clicked();
                    ok = u.button(t("Создать", "Create")).clicked();
                });
            });
            if ok {
                self.history.open_document();
                self.document = Document::default();
                let mut blank = Config {
                    Mode: 4,
                    ..Default::default()
                };
                blank
                    .Layers
                    .push(Layer::blank(t("Рисунок", "Drawing").into()));
                self.c.apply(blank);
                self.studio = Default::default();
                self.studio.paint = true;
                self.canvas = Canvas::default();
                self.notice.clear();
            } else if cancel || response.should_close() {
                self.document.new = false;
            }
        }
        if let Some(mut name) = self.document.draft.take() {
            let mut save = false;
            let mut cancel = false;
            let response = Modal::new(Id::new("save-document")).show(ui.ctx(), |u| {
                u.set_width(390.);
                u.heading(t("Сохранить как", "Save as"));
                u.add_space(8.);
                let edit = u.add(
                    TextEdit::singleline(&mut name)
                        .desired_width(380.)
                        .char_limit(36)
                        .hint_text(t("Название пресета", "Preset name")),
                );
                if edit.lost_focus() && u.input(|i| i.key_pressed(Key::Enter)) {
                    save = true;
                }
                if !self.document.error.is_empty() {
                    u.colored_label(MINT, &self.document.error);
                }
                u.add_space(8.);
                u.horizontal(|u| {
                    cancel = u.button(t("Отмена", "Cancel")).clicked();
                    save |= u.button(t("Сохранить", "Save")).clicked();
                });
            });
            if save {
                if let Err(err) = self.save_document(&name, false) {
                    self.document.error = err.into();
                    self.document.draft = Some(name);
                }
            } else if !cancel && !response.should_close() {
                self.document.draft = Some(name);
            }
        }
    }
}
