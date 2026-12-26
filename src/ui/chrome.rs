use super::*;

#[derive(Debug, PartialEq)]
pub enum Command {
    Minimize,
    ToggleSize,
    Tray,
    Drag,
}

#[derive(Default)]
pub struct WindowState {
    pub maximized: bool,
    pub command: Option<Command>,
    pub prompt: bool,
    remember: bool,
}

impl App {
    pub fn request_close(&mut self) {
        if self.choice {
            self.quit = true;
            return;
        }
        self.capture = false;
        match self.c.CloseAction {
            CloseAction::Ask => {
                self.window.remember = false;
                self.window.prompt = true;
            }
            CloseAction::Tray => self.window.command = Some(Command::Tray),
            CloseAction::Exit => self.quit = true,
        }
    }

    pub(super) fn window_buttons(&mut self, ui: &mut Ui) {
        let en = self.c.English;
        let t = |a, b| l(en, a, b);
        let max = self.window.maximized;
        let (start, y, w) = if self.choice {
            (339., 4., 35.)
        } else {
            (860. + layers::extra(ui), 6., 43.)
        };
        let drag = if !max {
            ui.clip_rect()
        } else if self.choice {
            rect(0., 0., 330., 60.)
        } else {
            rect(24., 14., 260., 58.)
        };
        let handle = ui.interact(drag, Id::new("window-drag"), Sense::click_and_drag());
        if handle.double_clicked() {
            self.window.command = Some(Command::ToggleSize);
        } else if handle.drag_started_by(PointerButton::Primary) {
            self.window.command = Some(Command::Drag);
        }
        let labels = [
            t("Свернуть", "Minimize"),
            if max {
                t("Восстановить", "Restore")
            } else {
                t("Развернуть", "Maximize")
            },
            t("Закрыть", "Close"),
        ];
        for (i, label) in labels.into_iter().enumerate() {
            let r = rect(
                start + i as f32 * w,
                y,
                w - 2.,
                if self.choice { 28. } else { 38. },
            );
            let b = hit(ui, r).on_hover_text(label);
            let p = ui.painter();
            if b.hovered() {
                p.rect_filled(
                    r,
                    6.,
                    if i == 2 {
                        Color32::from_rgb(196, 48, 66)
                    } else {
                        TILE
                    },
                );
            }
            let c = r.center();
            let stroke = Stroke::new(1.6_f32, WHITE);
            let v = vec2(6., 6.);
            match i {
                0 => {
                    p.line_segment([c - vec2(6., 0.), c + vec2(6., 0.)], stroke);
                }
                1 => {
                    let sq = Rect::from_center_size(c, vec2(12., 12.));
                    if max {
                        p.add(Shape::line(
                            vec![
                                c + vec2(-3., -4.),
                                c + vec2(-3., -7.),
                                c + vec2(7., -7.),
                                c + vec2(7., 3.),
                                c + vec2(4., 3.),
                            ],
                            stroke,
                        ));
                    }
                    p.rect_stroke(
                        if max {
                            sq.shrink(1.).translate(vec2(-1., 1.))
                        } else {
                            sq
                        },
                        1.,
                        stroke,
                        StrokeKind::Middle,
                    );
                }
                _ => {
                    p.line_segment([c - v, c + v], stroke);
                    p.line_segment([c - v.rot90(), c + v.rot90()], stroke);
                }
            }
            if b.clicked() {
                match i {
                    0 => self.window.command = Some(Command::Minimize),
                    1 => self.window.command = Some(Command::ToggleSize),
                    _ => self.request_close(),
                }
            }
        }
    }

    pub(super) fn close_dialog(&mut self, ui: &mut Ui) {
        if !self.window.prompt {
            return;
        }
        let en = self.c.English;
        let t = |a, b| l(en, a, b);
        let mut action = None;
        let modal = Modal::new(Id::new("close-mira")).show(ui.ctx(), |u| {
            u.set_width(410.);
            u.heading(t("Закрыть Crosshair Mira?", "Close Crosshair Mira?"));
            u.add_space(8.);
            u.label(t(
                "В трее прицел и горячая клавиша продолжат работать.",
                "The crosshair and hotkey stay active in the system tray.",
            ));
            u.add_space(12.);
            u.checkbox(
                &mut self.window.remember,
                t("Запомнить выбор", "Remember my choice"),
            );
            u.add_space(12.);
            u.horizontal(|u| {
                if u.add_sized(
                    [199., 38.],
                    Button::new(t("Скрыть в трее", "Hide in tray")).fill(ACTIVE),
                )
                .clicked()
                {
                    action = Some(CloseAction::Tray);
                }
                if u.add_sized(
                    [199., 38.],
                    Button::new(t("Закрыть приложение", "Exit application")),
                )
                .clicked()
                {
                    action = Some(CloseAction::Exit);
                }
            });
        });
        if let Some(choice) = action {
            self.window.prompt = false;
            if self.window.remember {
                self.c.CloseAction = choice;
            }
            if choice == CloseAction::Tray {
                self.window.command = Some(Command::Tray);
            } else {
                self.quit = true;
            }
        } else if modal.should_close() {
            self.window.prompt = false;
        }
    }

    pub(super) fn close_settings(&mut self, ui: &Ui, y: f32) {
        let en = self.c.English;
        let t = |a, b| l(en, a, b);
        line(ui, 72., y, 876.);
        text(
            ui,
            74.,
            y + 30.,
            t("При закрытии окна", "When closing the window"),
            17.,
            WHITE,
        );
        text(
            ui,
            74.,
            y + 55.,
            t(
                "Здесь можно изменить запомненный выбор.",
                "Change your remembered choice here.",
            ),
            14.,
            MUTED,
        );
        for (i, (action, title)) in [
            (CloseAction::Ask, t("Спрашивать", "Always ask")),
            (CloseAction::Tray, t("В трей", "Hide in tray")),
            (CloseAction::Exit, t("Выйти", "Exit")),
        ]
        .into_iter()
        .enumerate()
        {
            if btn(
                ui,
                rect(540. + i as f32 * 137., y + 22., 131., 36.),
                title,
                self.c.CloseAction == action,
            ) {
                self.c.CloseAction = action;
            }
        }
    }
}
