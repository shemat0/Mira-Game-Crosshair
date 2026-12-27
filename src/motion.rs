use crate::model::{Config, MAX_LAYERS, Motion};

pub type Frame = [f32; MAX_LAYERS];
#[derive(Default, Clone, Copy)]
struct Track {
    trigger: u8,
    down: bool,
    start: f64,
    from: f32,
    amount: f32,
}
impl Track {
    fn step(&mut self, m: &Motion, now: f64, down: bool) -> f32 {
        if self.trigger != m.trigger {
            *self = Self {
                trigger: m.trigger,
                ..Self::default()
            };
        }
        if down != self.down {
            self.down = down;
            self.start = now;
            self.from = self.amount;
        }
        let elapsed = (now - self.start - if down { m.delay as f64 } else { 0. }).max(0.);
        let t = elapsed / m.duration.max(1) as f64;
        let ease = |v: f64| {
            let v = v.clamp(0., 1.) as f32;
            if m.shape_animation.as_ref().is_some_and(|e| e.bounce) {
                let x = 1. - v;
                let (offset, base) = if x < 1. / 2.75 {
                    (0., 0.)
                } else if x < 2. / 2.75 {
                    (1.5 / 2.75, 0.75)
                } else if x < 2.5 / 2.75 {
                    (2.25 / 2.75, 0.9375)
                } else {
                    (2.625 / 2.75, 0.984375)
                };
                (1. - base - 7.5625 * (x - offset).powi(2)).clamp(0., 1.)
            } else if m.sine == 1 {
                1. - (v * std::f32::consts::FRAC_PI_2).cos()
            } else if m.sine == -1 {
                (v * std::f32::consts::FRAC_PI_2).sin()
            } else if m.linear {
                v
            } else {
                v * v * (3. - 2. * v)
            }
        };
        self.amount = if !down {
            if m.reset_on_release {
                0.
            } else {
                self.from * (1. - ease(t))
            }
        } else if m.repeat || m.trigger == 1 {
            if m.forward_loop {
                ease(t % 1.)
            } else {
                ease(1. - (t % 2. - 1.).abs())
            }
        } else {
            self.from + (1. - self.from) * ease(t)
        };
        self.amount
    }
}
#[derive(Default)]
pub struct Player {
    tracks: [Track; MAX_LAYERS],
}
impl Player {
    pub fn tick(&mut self, c: &Config, now: f64, left: bool, right: bool) -> Frame {
        std::array::from_fn(|i| {
            let Some(l) = c
                .Layers
                .get(i)
                .filter(|l| c.Mode == 4 && l.visible && l.motion.trigger != 0)
            else {
                self.tracks[i] = Track::default();
                return 0.;
            };
            let down = match l.motion.trigger {
                1 => true,
                2 => left,
                3 => right,
                _ => false,
            };
            self.tracks[i].step(&l.motion, now, down)
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn automatic_hold_repeat_and_release() {
        let mut c = Config {
            Mode: 4,
            ..Default::default()
        };
        for trigger in 1..=3 {
            let mut layer = crate::model::Layer::blank("Test".into());
            layer.motion = Motion {
                trigger,
                duration: 200,
                delay: 100,
                ..Default::default()
            };
            c.Layers.push(layer);
        }
        let mut player = Player::default();
        let mut step = |now, left, right| player.tick(&c, now, left, right);
        assert_eq!(step(0., true, false)[0], 0.);
        assert_eq!(step(100., true, false)[1], 0.);
        assert_eq!(&step(300., true, false)[..3], &[1., 1., 0.]);
        assert_eq!(&step(500., false, true)[..3], &[0., 1., 0.]);
        assert_eq!(&step(600., false, true)[..3], &[0.5, 0.5, 0.]);
        assert_eq!(step(800., false, true)[2], 1.);
        assert_eq!(step(800., false, true)[1], 0.);
    }
}

#[test]
#[ignore = "Set MIRA_TEST_FADE to a saved preset with eight staggered red dots"]
fn staggered_dots() {
    let path = std::path::PathBuf::from(std::env::var_os("MIRA_TEST_FADE").unwrap());
    let (_, c) = crate::presets::import(&path)
        .unwrap()
        .pop()
        .unwrap()
        .unwrap();
    let mut player = Player::default();
    let mut cache = crate::render::FrameCache::default();
    for (time, held, expected) in [
        (0., true, 8),
        (500., true, 4),
        (950., true, 0),
        (1000., false, 8),
    ] {
        let phase = player.tick(&c, time, held, false);
        let pix = cache.draw(&c, 2., &phase);
        let mut rows = 0;
        let mut last = false;
        for row in pix.pixels().chunks(pix.width() as usize) {
            let on = row.iter().any(|p| p.red() > 100 && p.green() < 30);
            if on && !last {
                rows += 1;
            }
            last = on;
        }
        println!("{time} ms: {rows} red dots");
        assert_eq!(rows, expected);
    }
}
