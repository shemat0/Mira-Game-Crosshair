use super::*;
use serde::{Deserialize, Serialize};
use windows_sys::Win32::UI::Input::{
    KeyboardAndMouse::{GetAsyncKeyState, UnregisterHotKey},
    XboxController::*,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
enum Action {
    #[default]
    Off,
    Toggle,
    Hide,
    Show,
    Only,
    Select,
    Preview,
}
impl Action {
    fn preset(self) -> bool {
        matches!(self, Self::Select | Self::Preview)
    }
    fn label(self, en: bool) -> &'static str {
        match self {
            Self::Off => l(en, "Нет действия", "No action"),
            Self::Toggle => l(
                en,
                "Переключить видимость · нажатие",
                "Toggle visibility · press",
            ),
            Self::Hide => l(en, "Скрыть · удержание", "Hide · hold"),
            Self::Show => l(en, "Показать · удержание", "Show · hold"),
            Self::Only => l(en, "Только при удержании", "Only while held"),
            Self::Select => l(en, "Выбрать пресет · нажатие", "Select preset · press"),
            Self::Preview => l(en, "Показать пресет · удержание", "Show preset · hold"),
        }
    }
}
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
struct Binding {
    key: i32,
    mods: i32,
    pad: u32,
    action: Action,
    preset: String,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Settings {
    enabled: bool,
    pad: u32,
    rows: Vec<Binding>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            pad: 0,
            rows: [2, 1, 82]
                .into_iter()
                .map(|key| Binding {
                    key,
                    ..Default::default()
                })
                .collect(),
        }
    }
}
const PADS: &[(u32, &str)] = &[
    (0, "—"),
    (65536, "LT"),
    (131072, "RT"),
    (256, "LB"),
    (512, "RB"),
    (4096, "A"),
    (8192, "B"),
    (16384, "X"),
    (32768, "Y"),
    (64, "LS"),
    (128, "RS"),
    (1, "D-pad ↑"),
    (2, "D-pad ↓"),
    (4, "D-pad ←"),
    (8, "D-pad →"),
    (16, "Start"),
    (32, "Back"),
];
fn pad_state(retry: &mut [Option<std::time::Instant>; 4]) -> u32 {
    let now = std::time::Instant::now();
    let mut bits = 0;
    for (i, next) in retry.iter_mut().enumerate() {
        if next.is_some_and(|t| t > now) {
            continue;
        }
        let mut state: XINPUT_STATE = unsafe { std::mem::zeroed() };
        if unsafe { XInputGetState(i as u32, &mut state) } != 0 {
            *next = Some(now + std::time::Duration::from_secs(1));
            continue;
        } else {
            *next = None;
            let p = state.Gamepad;
            bits |= p.wButtons as u32;
            if p.bLeftTrigger > 30 {
                bits |= 65536;
            }
            if p.bRightTrigger > 30 {
                bits |= 131072;
            }
        }
    }
    bits
}
fn chord(key: i32, mods: i32, en: bool) -> String {
    let name = match key {
        0 => "—",
        1 => l(en, "ЛКМ", "LMB"),
        2 => l(en, "ПКМ", "RMB"),
        4 => l(en, "СКМ", "MMB"),
        5 => "Mouse 4",
        6 => "Mouse 5",
        _ => &win::key_name(key),
    };
    format!(
        "{}{}{}{}",
        if mods & 2 != 0 { "Ctrl + " } else { "" },
        if mods & 1 != 0 { "Alt + " } else { "" },
        if mods & 4 != 0 { "Shift + " } else { "" },
        name
    )
}
#[derive(Default)]
pub(super) struct Keys {
    settings: Settings,
    pub(super) record: Option<usize>,
    down: u64,
    wait_release: i32,
    holds: Vec<usize>,
    applied: Option<usize>,
    retry: [Option<std::time::Instant>; 4],
    cached: Option<Entry>,
}
impl Keys {
    pub(super) fn load(dir: &std::path::Path) -> Self {
        let mut settings: Settings = load(&dir.join("hotkeys.xml")).unwrap_or_default();
        if !(3..=35).contains(&settings.rows.len()) {
            settings = Settings::default();
        }
        for row in &mut settings.rows {
            if !(0..=254).contains(&row.key) || !(0..=7).contains(&row.mods) {
                row.key = 0;
            }
            if !presets::valid(&row.preset) {
                row.preset.clear();
            }
        }
        Self {
            settings,
            ..Default::default()
        }
    }
    pub(super) fn conflict(&self, key: i32, mods: i32, except: Option<usize>) -> bool {
        self.settings
            .rows
            .iter()
            .enumerate()
            .any(|(i, r)| Some(i) != except && r.key == key && r.mods == mods)
    }
    fn preset(&mut self, i: usize, dir: &std::path::Path) -> Option<Entry> {
        let name = &self.settings.rows[i].preset;
        if name.is_empty() {
            return None;
        }
        if self.cached.as_ref().is_none_or(|e| e.Name != *name) {
            self.cached = Store::open(dir).and_then(|store| store.named(name)).ok();
        }
        self.cached.clone()
    }
    // Process edges once. The last held binding takes priority until released.
    fn step(&mut self, mask: u64, active: bool) -> Vec<usize> {
        let pressed = mask & !self.down;
        self.down = mask;
        if !active {
            self.holds.clear();
            return vec![];
        }
        self.holds.retain(|i| mask & (1 << i) != 0);
        let mut actions = vec![];
        for (i, b) in self.settings.rows.iter().enumerate() {
            if pressed & (1 << i) == 0 {
                continue;
            }
            match b.action {
                Action::Off | Action::Only => {}
                Action::Hide | Action::Show | Action::Preview => self.holds.push(i),
                _ => actions.push(i),
            }
        }
        actions
    }
}
impl App {
    pub fn global_enabled(&self) -> bool {
        self.keys.settings.enabled
    }
    pub fn recording_input(&self) -> bool {
        self.capture && self.keys.record.is_some()
    }
    pub fn overlay_config(&self) -> &Config {
        self.held.as_ref().unwrap_or(&self.c)
    }
    pub fn mouse_bindings(&self) -> bool {
        self.keys
            .settings
            .rows
            .iter()
            .any(|b| matches!(b.key, 1 | 2 | 4..=6) && b.action != Action::Off)
    }
    pub fn waiting_for_hold(&self) -> bool {
        let mut gated = false;
        for (i, b) in self.keys.settings.rows.iter().enumerate() {
            if b.action == Action::Only && (b.key != 0 || b.pad != 0) {
                if self.keys.down & (1 << i) != 0
                    && !self.capture
                    && !self.window.prompt
                    && self.position.is_none()
                    && !self.moving
                {
                    return false;
                }
                gated = true;
            }
        }
        gated
    }
    pub fn needs_inputs(&self) -> bool {
        let s = &self.keys.settings;
        self.keys.wait_release != 0
            || s.enabled && s.pad != 0
            || s.rows
                .iter()
                .any(|b| b.action != Action::Off && (b.key != 0 || b.pad != 0))
            || self.held.is_some()
    }
    pub(super) fn global_label(&self) -> String {
        let en = self.c.English;
        if !self.global_enabled() {
            return l(
                en,
                "Глобальное переключение выключено",
                "Global toggle disabled",
            )
            .into();
        }
        if self.tried && self.hot == 0 {
            return l(
                en,
                "Сочетание занято. Выберите другое.",
                "Shortcut unavailable. Choose another.",
            )
            .into();
        }
        format!(
            "{}   ·   {}",
            chord(self.c.Vk, self.c.Mods, en),
            l(en, "Скрыть / показать прицел", "Toggle crosshair")
        )
    }
    fn save_keys(&mut self) {
        if let Err(e) = save(&self.dir.join("hotkeys.xml"), &self.keys.settings) {
            self.notice = e;
        }
    }
    pub(super) fn record_key(&mut self, key: i32, m: Modifiers) {
        if matches!(key,16..=18|91|92|160..=165) {
            return;
        }
        let Some(i) = self.keys.record.take() else {
            return;
        };
        self.capture = false;
        if key == 27 {
            return;
        }
        let (key, mods) = if key == 8 {
            (0, 0)
        } else {
            (key, m.alt as i32 + 2 * m.ctrl as i32 + 4 * m.shift as i32)
        };
        if key != 0
            && ((key, mods) == (self.c.Vk, self.c.Mods) || self.keys.conflict(key, mods, Some(i)))
        {
            self.notice = l(
                self.c.English,
                "Сочетание уже назначено",
                "Shortcut already assigned",
            )
            .into();
            return;
        }
        if let Some(b) = self.keys.settings.rows.get_mut(i) {
            self.keys.wait_release = key;
            b.key = key;
            b.mods = mods;
            self.save_keys();
        }
    }
    pub fn pressed_bindings(&self) -> u64 {
        self.keys.down
    }
    pub fn poll_bindings(
        &mut self,
        external: bool,
        right_event: Option<bool>,
        raw_buttons: u8,
    ) -> Option<String> {
        let settings = &self.keys.settings;
        let down = |k| {
            if k == 2
                && let Some(pressed) = right_event
            {
                return pressed;
            }
            if matches!(k, 1 | 2 | 4..=6) && raw_buttons & (1 << k) != 0 {
                return true;
            }
            unsafe { GetAsyncKeyState(k) < 0 }
        };
        let mods = down(18) as i32 + 2 * down(17) as i32 + 4 * down(16) as i32;
        let pad = if settings.pad != 0 || settings.rows.iter().any(|r| r.pad != 0) {
            pad_state(&mut self.keys.retry)
        } else {
            0
        };
        self.input_state(external, mods, pad, down)
    }
    pub(super) fn input_state(
        &mut self,
        external: bool,
        mods: i32,
        pad: u32,
        down: impl Fn(i32) -> bool,
    ) -> Option<String> {
        let settings = &self.keys.settings;
        if self.keys.wait_release != 0 && !down(self.keys.wait_release) {
            self.keys.wait_release = 0;
        }
        if !external && self.keys.applied.is_none() {
            self.keys.cached = None;
        }
        let mut mask = 0u64;
        for (i, b) in settings.rows.iter().enumerate() {
            if b.action == Action::Off || (b.action.preset() && b.preset.is_empty()) {
                continue;
            }
            // Allow non-primary mouse buttons in Mira without triggering bindings
            // while typing, selecting menu items or panning the drawing canvas.
            let in_app =
                matches!(b.key, 2 | 4..=6) && !(b.key == 2 && self.tab == 0 && self.c.Mode >= 2);
            if external && pad & b.pad != 0
                || (external || in_app)
                    && b.key != self.keys.wait_release
                    && b.key != 0
                    && down(b.key)
                    && !(settings.enabled && self.c.Vk == b.key && self.c.Mods == mods)
                    && (mods == b.mods
                        || b.mods == 0
                            && !settings.rows.iter().any(|other| {
                                other.key == b.key
                                    && other.mods == mods
                                    && other.action != Action::Off
                            }))
            {
                mask |= 1 << i;
            }
        }
        let allowed = !self.choice
            && !self.capture
            && !self.moving
            && self.position.is_none()
            && !self.window.prompt;
        if pad & settings.pad != 0 {
            mask |= 1 << 63;
            if allowed && settings.enabled && self.keys.down & (1 << 63) == 0 {
                self.c.Visible = !self.c.Visible;
            }
        }
        self.apply_inputs(mask, allowed)
    }
    fn apply_inputs(&mut self, mask: u64, active: bool) -> Option<String> {
        if !active {
            self.keys.cached = None;
        }
        let mut selected = None;
        let actions = self.keys.step(mask, active);
        for i in actions {
            let b = &self.keys.settings.rows[i];
            if b.action == Action::Toggle {
                self.c.Visible = !self.c.Visible;
            } else if let Some(entry) = self.keys.preset(i, &self.dir) {
                selected = Some(entry.Name.clone());
                self.activate_entry(entry);
                self.c.Visible = true;
            } else {
                self.notice = l(
                    self.c.English,
                    "Выбранный пресет не найден",
                    "Selected preset not found",
                )
                .into();
            }
        }
        let top = self.keys.holds.last().copied();
        if top != self.keys.applied || selected.is_some() {
            self.keys.applied = top;
            self.held = top.and_then(|i| {
                let action = self.keys.settings.rows[i].action;
                let mut c = self.c.clone();
                if action == Action::Preview {
                    let Some(entry) = self.keys.preset(i, &self.dir) else {
                        self.notice = l(
                            self.c.English,
                            "Выбранный пресет не найден",
                            "Selected preset not found",
                        )
                        .into();
                        return None;
                    };
                    c.apply(entry.Style);
                }
                c.Visible = action != Action::Hide;
                Some(c)
            });
        }
        selected
    }
}

fn select(
    ui: &mut Ui,
    r: Rect,
    id: impl std::hash::Hash,
    label: &str,
    items: impl FnOnce(&mut Ui),
) {
    let mut child = ui.new_child(UiBuilder::new().max_rect(r));
    child.spacing_mut().interact_size.y = r.height();
    child.spacing_mut().button_padding = vec2(9., 4.);
    let w = &mut child.visuals_mut().widgets;
    w.inactive.weak_bg_fill = TILE;
    w.inactive.bg_fill = TILE;
    w.inactive.bg_stroke = Stroke::NONE;
    w.inactive.corner_radius = CornerRadius::same(6);
    w.hovered.corner_radius = CornerRadius::same(6);
    w.active.corner_radius = CornerRadius::same(6);
    ComboBox::from_id_salt(id)
        .width(r.width())
        .truncate()
        .selected_text(label)
        .show_ui(&mut child, items);
}
fn pad_picker(ui: &mut Ui, r: Rect, id: usize, pad: &mut u32) {
    let label = PADS.iter().find(|p| p.0 == *pad).map_or("—", |p| p.1);
    select(ui, r, ("pad", id), label, |u| {
        for &(value, name) in PADS {
            u.selectable_value(pad, value, name);
        }
    });
}
impl App {
    pub(super) fn hotkey_menu(&mut self, ui: &mut Ui) {
        let en = self.c.English;
        let t = |a, b| l(en, a, b);
        let dy = layers::vertical(ui);
        let dx = layers::extra(ui).min(300.);
        if self.lib.is_none() {
            self.lib = Store::open(&self.dir)
                .and_then(|s| s.list())
                .ok()
                .map(|(lib, _)| lib);
        }
        text(ui, 52., 167., t("Горячие клавиши", "Hotkeys"), 24., WHITE);
        if btn(
            ui,
            rect(788. + dx, 151., 180., 32.),
            t("К настройкам", "Back to settings"),
            false,
        ) {
            self.go(4);
            return;
        }
        text(
            ui,
            52.,
            201.,
            t(
                "ПКМ можно проверить здесь. Нажмите на поле для замены. Backspace — очистить, Esc — отменить.",
                "Test right-click here. Click a key to rebind it. Backspace clears, Esc cancels.",
            ),
            14.,
            MUTED,
        );
        let mut settings = self.keys.settings.clone();
        let mut remove = None;
        let mut capture = None;
        let mut global = false;
        let rows = rect(50., 222., 926. + dx, 462. + dy);
        let mut child = ui.new_child(UiBuilder::new().max_rect(rows));
        ScrollArea::vertical()
            .id_salt("hotkeys")
            .show(&mut child, |u| {
                let height = 224. + 53. * settings.rows.len() as f32;
                let (bounds, _) =
                    u.allocate_exact_size(vec2(rows.width() - 20., height), Sense::hover());
                let x = bounds.left();
                let mut y = bounds.top();
                let key_x = x + 584. + dx;
                let pad_x = key_x + 168.;
                for (offset, label) in [
                    (0., t("ДЕЙСТВИЕ", "CONTROL")),
                    (144., t("ПРИ НАЖАТИИ", "BEHAVIOR")),
                    (402., t("ПРЕСЕТ", "PRESET")),
                    (584. + dx, t("КЛАВИАТУРА / МЫШЬ", "KEYBOARD / MOUSE")),
                    (752. + dx, t("ГЕЙМПАД", "GAMEPAD")),
                ] {
                    text(u, x + offset, y + 14., label, 12., MUTED);
                }
                y += 33.;
                text(
                    u,
                    x,
                    y + 17.,
                    t("Глобальное переключение", "Global toggle"),
                    15.,
                    WHITE,
                );
                if btn(
                    u,
                    rect(x + 226., y, 75., 34.),
                    if settings.enabled {
                        t("Вкл", "On")
                    } else {
                        t("Выкл", "Off")
                    },
                    settings.enabled,
                ) {
                    settings.enabled = !settings.enabled;
                    if !settings.enabled && self.hot != 0 {
                        unsafe {
                            UnregisterHotKey(self.hwnd, self.hot);
                        }
                        self.hot = 0;
                    }
                    self.tried = false;
                }
                if self.tried && self.hot == 0 && settings.enabled {
                    text(
                        u,
                        x + 318.,
                        y + 17.,
                        t("Сочетание занято", "Shortcut unavailable"),
                        14.,
                        MUTED,
                    );
                }
                let listening = self.capture && self.keys.record.is_none();
                let label = chord(self.c.Vk, self.c.Mods, en);
                global = btn(
                    u,
                    rect(key_x, y, 158., 34.),
                    if listening {
                        t("Нажмите…", "Press…")
                    } else {
                        &label
                    },
                    listening,
                );
                pad_picker(u, rect(pad_x, y, 107., 34.), usize::MAX, &mut settings.pad);
                y += 52.;
                let mut add = false;
                for i in 0..=settings.rows.len() {
                    if i == 3 {
                        y += 6.;
                        text(
                            u,
                            x,
                            y + 17.,
                            t("Быстрый доступ к прицелам", "Quick access to crosshairs"),
                            19.,
                            WHITE,
                        );
                        if settings.rows.len() < 35
                            && btn(
                                u,
                                rect(x + 746. + dx, y, 153., 34.),
                                t("+  Новый", "+  New"),
                                true,
                            )
                        {
                            add = true;
                        }
                        y += 51.;
                    }
                    let Some(b) = settings.rows.get_mut(i) else {
                        break;
                    };
                    u.painter()
                        .hline(x..=x + 898. + dx, y - 9., Stroke::new(1_f32, TILE));
                    let name = match i {
                        0 => t("Прицеливание", "Aim"),
                        1 => t("Стрельба", "Fire"),
                        2 => t("Перезарядка", "Reload"),
                        _ => t("Прицел", "Crosshair"),
                    };
                    text(
                        u,
                        x,
                        y + 17.,
                        &if i >= 3 {
                            format!("{name} {}", i - 2)
                        } else {
                            name.into()
                        },
                        15.,
                        WHITE,
                    );
                    select(
                        u,
                        rect(x + 144., y, 248., 34.),
                        ("action", i),
                        b.action.label(en),
                        |u| {
                            for a in [
                                Action::Off,
                                Action::Toggle,
                                Action::Hide,
                                Action::Show,
                                Action::Only,
                                Action::Select,
                                Action::Preview,
                            ] {
                                if i < 3 || a.preset() {
                                    u.selectable_value(&mut b.action, a, a.label(en));
                                }
                            }
                        },
                    );
                    if b.action.preset() {
                        let entries = self
                            .lib
                            .as_ref()
                            .map_or(&[][..], |lib| lib.Items.Entry.as_slice());
                        let label = if b.preset.is_empty() {
                            t("Выберите пресет", "Select preset").to_owned()
                        } else if entries.iter().any(|e| e.Name == b.preset) {
                            b.preset.clone()
                        } else {
                            format!("! {}", b.preset)
                        };
                        select(
                            u,
                            rect(x + 402., y, 172. + dx, 34.),
                            ("preset", i),
                            &label,
                            |u| {
                                if entries.is_empty() {
                                    u.label(t(
                                        "Сначала сохраните прицел",
                                        "Save a crosshair first",
                                    ));
                                }
                                for e in entries {
                                    u.selectable_value(&mut b.preset, e.Name.clone(), &e.Name);
                                }
                            },
                        );
                    } else {
                        text(u, x + 410., y + 17., "—", 15., MUTED);
                    }
                    let listening = self.capture && self.keys.record == Some(i);
                    let label = chord(b.key, b.mods, en);
                    if btn(
                        u,
                        rect(key_x, y, 158., 34.),
                        if listening {
                            t("Нажмите…", "Press…")
                        } else {
                            &label
                        },
                        listening || self.keys.down & (1 << i) != 0,
                    ) {
                        capture = Some(i);
                    }
                    pad_picker(u, rect(pad_x, y, 107., 34.), i, &mut b.pad);
                    if i >= 3 && btn(u, rect(pad_x + 114., y, 32., 34.), "×", false) {
                        remove = Some(i);
                    }
                    y += 53.;
                }
                if add {
                    settings.rows.push(Binding {
                        action: Action::Select,
                        ..Default::default()
                    });
                    u.scroll_to_cursor(Some(Align::BOTTOM));
                }
            });
        if let Some(i) = remove {
            settings.rows.remove(i);
        }
        if global || capture.is_some() {
            self.keys.record = capture;
            self.capture = true;
            self.notice.clear();
        }
        if self.capture {
            text(
                ui,
                50.,
                730. + dy,
                if self.keys.record.is_some() {
                    t(
                        "Нажмите клавишу или кнопку мыши. Esc — отмена.",
                        "Press a key or mouse button. Esc cancels.",
                    )
                } else {
                    t(
                        "Ctrl, Alt или Shift + клавиша либо F1–F24. Esc — отмена.",
                        "Ctrl, Alt or Shift + key or F1–F24. Esc cancels.",
                    )
                },
                15.,
                MINT,
            );
        } else {
            text(
                ui,
                50.,
                730. + dy,
                t(
                    "Удержание временно заменяет прицел. После отпускания вернётся предыдущий.",
                    "Hold to temporarily change the crosshair. Release to restore the previous one.",
                ),
                14.,
                MUTED,
            );
        }
        if settings != self.keys.settings {
            let mut used = settings.pad;
            if settings.rows.iter().any(|b| {
                let duplicate = used & b.pad != 0;
                used |= b.pad;
                duplicate
            }) {
                self.notice = t(
                    "Кнопка геймпада уже назначена",
                    "Gamepad button already assigned",
                )
                .into();
            } else {
                if settings
                    .rows
                    .iter()
                    .zip(&self.keys.settings.rows)
                    .any(|(new, old)| new.action == Action::Only && old.action != Action::Only)
                {
                    self.c.Visible = true;
                }
                self.keys.settings = settings;
                self.keys.holds.clear();
                self.keys.applied = None;
                self.held = None;
                self.keys.down = 0;
                self.notice.clear();
                self.save_keys();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hotkeys_roundtrip_and_overlapping_holds() {
        let dir = std::env::temp_dir().join(format!(
            "mira-hotkeys-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut a = App::from_dir(std::ptr::null_mut(), false, false, dir.clone()).unwrap();
        let mut other = Config::default();
        other.Scale = 155.;
        Store::open(&dir)
            .unwrap()
            .put("Scope", &other, None)
            .unwrap();
        a.choice = false;
        a.c.Visible = true;
        let base = a.c.clone();
        a.keys.settings.rows[0].action = Action::Hide;
        a.keys.settings.rows[1].action = Action::Preview;
        a.keys.settings.rows[1].preset = "Scope".into();
        a.keys.settings.rows[2].action = Action::Toggle;
        a.keys.settings.rows.push(Binding {
            key: 112,
            action: Action::Select,
            preset: "Scope".into(),
            pad: 4096,
            ..Default::default()
        });
        a.capture = true;
        a.keys.record = Some(0);
        a.shortcut(1, Modifiers::NONE);
        assert_eq!(a.keys.settings.rows[0].key, 2);
        assert!(!a.notice.is_empty());
        a.save_keys();
        assert!(Keys::load(&dir).settings == a.keys.settings);
        a.apply_inputs(1, true);
        assert!(!a.held.as_ref().unwrap().Visible);
        a.apply_inputs(3, true);
        assert_eq!(a.held.as_ref().unwrap().Scale, 155.);
        assert!(a.held.as_ref().unwrap().Visible);
        a.save();
        assert!(load::<Config>(&dir.join("config.xml")).unwrap() == base);
        a.apply_inputs(1, true);
        assert!(!a.held.as_ref().unwrap().Visible);
        a.apply_inputs(0, true);
        assert!(a.held.is_none() && a.c == base);
        for _ in 0..3 {
            a.apply_inputs(4, true);
        }
        assert!(!a.c.Visible);
        a.apply_inputs(8, false);
        assert!(
            a.c == Config {
                Visible: false,
                ..base
            }
        );
        a.apply_inputs(0, true);
        assert_eq!(a.apply_inputs(8, true).as_deref(), Some("Scope"));
        assert_eq!(a.c.Scale, 155.);
        assert!(a.c.Visible);
        a.input_state(true, 0, 0, |_| false);
        a.c.Visible = false;
        assert_eq!(
            a.input_state(true, 0, 4096, |_| false).as_deref(),
            Some("Scope")
        );
        assert!(a.c.Visible);
        assert!(a.input_state(true, 0, 4096, |_| false).is_none());
        a.input_state(true, 0, 0, |key| key == 2);
        assert!(!a.held.as_ref().unwrap().Visible);
        a.go(5);
        a.input_state(false, 0, 0, |key| key == 2);
        assert!(!a.held.as_ref().unwrap().Visible);
        a.input_state(false, 0, 0, |_| false);
        assert!(a.held.is_none());
        a.input_state(false, 0, 0, |key| key == 2);
        assert!(!a.held.as_ref().unwrap().Visible);
        a.input_state(false, 0, 0, |key| key == 1);
        assert!(a.held.is_none());
        a.input_state(false, 0, 0, |_| false);
        a.capture = true;
        a.keys.record = Some(0);
        a.shortcut(2, Modifiers::NONE);
        a.input_state(false, 0, 0, |key| key == 2);
        assert!(a.held.is_none());
        a.input_state(false, 0, 0, |_| false);
        a.input_state(false, 0, 0, |key| key == 2);
        assert!(!a.held.as_ref().unwrap().Visible);
        a.input_state(true, 0, 0, |_| false);
        a.keys.settings.rows[0].action = Action::Show;
        a.c.Visible = false;
        a.input_state(true, 4, 0, |key| key == 2);
        assert!(a.held.as_ref().unwrap().Visible);
        a.input_state(true, 0, 0, |_| false);
        assert!(a.held.is_none() && !a.c.Visible);
        // Game Bar must receive transient frames even with global toggle disabled.
        a.keys.settings.enabled = false;
        assert!(a.needs_inputs());
        let path = dir.join("widget.bin");
        std::fs::File::create_new(&path)
            .unwrap()
            .set_len(256 + 1024 * 1024 * 4)
            .unwrap();
        let bar = crate::gamebar::Bridge::open(&path).unwrap();
        let mut rev = 0;
        for (key, pad, visible) in [
            (0, 0, false),
            (2, 0, true),
            (0, 0, false),
            (1, 0, true),
            (0, 0, false),
            (82, 0, true),
            (0, 0, true),
            (82, 0, false),
            (0, 4096, true),
        ] {
            a.input_state(true, 0, pad, |k| k == key);
            let output = a.overlay_config();
            let pix = output
                .Visible
                .then(|| crate::render::render(output, None, 1.));
            bar.publish(output, "", pix.as_ref());
            let (next, side, flag) = bar.frame_state();
            assert!(next > rev && next % 2 == 0);
            rev = next;
            assert_eq!(flag, visible);
            assert_eq!(side > 0, visible);
        }
        a.keys.settings.rows[0].action = Action::Only;
        a.input_state(true, 0, 0, |_| false);
        assert!(a.c.Visible && a.waiting_for_hold());
        a.input_state(true, 0, 0, |k| k == 2);
        assert!(a.c.Visible && !a.waiting_for_hold());
        a.input_state(true, 0, 0, |_| false);
        assert!(a.c.Visible && a.waiting_for_hold());
        drop(bar);
        drop(a);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
