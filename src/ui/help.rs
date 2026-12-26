use super::*;
use std::time::Duration;

#[derive(Clone, Copy, Hash, Debug)]
pub(super) enum Effect {
    Alpha,
    Size,
    Outline,
    Lines(bool),
    LineAlpha(bool),
    OuterColor,
    Split(bool),
    Length(bool, bool),
    Vertical(bool),
    Width(bool),
    Gap(bool),
    Rotation(bool),
    Top(bool),
    Rounded(bool),
    Chevron,
    ChevronAngle,
    ChevronRound,
    Dot,
    Diameter,
    DotBlur,
    DotColor,
    SquareDot,
    DotAlpha,
    Ring,
    Radius,
    Rim,
    RingAlpha,
    EdgeColor,
    EdgeAlpha,
}

impl Effect {
    fn sample(self, phase: f32) -> Config {
        use Effect::*;
        let mut c = preset(6);
        c.Mode = 1;
        let v = |from: i32, to: i32| from + ((to - from) as f32 * phase).round() as i32;
        let on = phase >= 0.5;
        let color = || hex([v(94, 255) as u8, v(242, 87) as u8, v(186, 142) as u8]);
        c.Outer = matches!(
            self,
            Lines(true)
                | LineAlpha(true)
                | OuterColor
                | Split(true)
                | Length(true, _)
                | Vertical(true)
                | Width(true)
                | Gap(true)
                | Rotation(true)
                | Top(true)
                | Rounded(true)
        );
        c.OuterAlpha = 100;
        c.OuterColor = "#FFCF64".into();
        c.Ring = matches!(self, Ring | Radius | Rim | RingAlpha);
        c.Radius = 18;
        c.Chevron = matches!(self, ChevronAngle | ChevronRound);
        match self {
            Alpha => c.Alpha = v(5, 100),
            Size => c.Scale = v(45, 150) as f64,
            Outline => c.Outline = v(0, 4),
            OuterColor => c.OuterColor = color(),
            Lines(o)
            | LineAlpha(o)
            | Split(o)
            | Length(o, _)
            | Vertical(o)
            | Width(o)
            | Gap(o)
            | Rotation(o)
            | Top(o)
            | Rounded(o) => {
                let (enabled, opacity, split, len, vertical, width, gap, rotation, top, round) =
                    if o {
                        (
                            &mut c.Outer,
                            &mut c.OuterAlpha,
                            &mut c.OuterSplit,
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
                            &mut c.InnerAlpha,
                            &mut c.Split,
                            &mut c.Length,
                            &mut c.Vertical,
                            &mut c.Width,
                            &mut c.Gap,
                            &mut c.Angle,
                            &mut c.Top,
                            &mut c.Round,
                        )
                    };
                match self {
                    Lines(_) => *enabled = on,
                    LineAlpha(_) => *opacity = v(0, 100),
                    Split(_) => {
                        *split = on;
                        *vertical = 13;
                    }
                    Length(_, separate) => {
                        *split = separate;
                        *vertical = 6;
                        *len = v(1, 13);
                    }
                    Vertical(_) => {
                        *split = true;
                        *vertical = v(1, 13);
                    }
                    Width(_) => *width = v(1, 8),
                    Gap(_) => *gap = if o { v(16, 26) } else { v(3, 16) },
                    Rotation(_) => *rotation = v(0, 45),
                    Top(_) => *top = on,
                    Rounded(_) => {
                        *width = 6;
                        *round = on;
                    }
                    _ => unreachable!(),
                }
            }
            Chevron => c.Chevron = on,
            ChevronAngle => c.ChevronAngle = v(20, 170),
            ChevronRound => {
                c.Width = 4;
                c.ChevronRound = v(0, 100);
            }
            Dot => c.Dot = on,
            Diameter => c.Diameter = v(1, 14),
            DotBlur => c.DotBlur = v(0, 7),
            DotColor => {
                c.Diameter = 9;
                c.DotColor = color();
            }
            SquareDot => {
                c.Diameter = 10;
                c.Square = on;
            }
            DotAlpha => {
                c.Diameter = 8;
                c.DotAlpha = v(0, 100);
            }
            Ring => c.Ring = on,
            Radius => c.Radius = v(5, 21),
            Rim => c.Rim = v(1, 7),
            RingAlpha => c.RingAlpha = v(0, 100),
            EdgeColor => {
                c.Outline = 3;
                c.EdgeColor = color();
            }
            EdgeAlpha => {
                c.Outline = 3;
                c.EdgeAlpha = v(0, 100);
            }
        }
        c
    }
}

pub(super) fn label(ui: &mut Ui, name: &str, effect: Effect, width: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(width, 30.), Sense::hover());
    caption(ui, r.left_center(), name, effect);
}
pub(super) fn caption(ui: &Ui, start: Pos2, name: &str, effect: Effect) {
    let title = ui.painter().text(
        start,
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(14.),
        WHITE,
    );
    question(ui, title, name, effect);
}
pub(super) fn option(ui: &mut Ui, value: &mut bool, name: &str, effect: Effect) {
    let title = ui.toggle_value(value, name).rect;
    ui.allocate_space(vec2(17., 18.));
    question(ui, title, name, effect);
}
fn question(ui: &Ui, title: Rect, name: &str, effect: Effect) {
    let mark = title.right_center() + vec2(13., 0.);
    let r = Rect::from_min_max(title.min, mark + vec2(10., 10.)).expand2(vec2(0., 3.));
    let hovered = ui.rect_contains_pointer(r) && ui.input(|i| !i.pointer.any_down());
    let color = if hovered { MINT } else { MUTED };
    ui.painter()
        .circle_stroke(mark, 7., Stroke::new(1_f32, color));
    center(
        ui,
        Rect::from_center_size(mark, vec2(16., 16.)),
        "?",
        12.,
        color,
    );
    if !hovered {
        return;
    }
    let ctx = ui.ctx();
    let now = ui.input(|i| i.time);
    let frame = ctx.cumulative_frame_nr();
    let id = ui.id().with((name, effect));
    let start = ctx.data_mut(|d| {
        let start = d
            .get_temp::<(u64, f64)>(id)
            .filter(|(last, _)| last + 1 >= frame)
            .map_or(now, |(_, start)| start);
        d.insert_temp(id, (frame, start));
        start
    });
    let elapsed = now - start - 1.5;
    if elapsed < 0. {
        ctx.request_repaint_after(Duration::from_secs_f64(-elapsed));
        return;
    }
    ctx.request_repaint_after(Duration::from_millis(50));
    let phase = 0.5 - 0.5 * (elapsed as f32 * std::f32::consts::TAU / 3.).cos();
    let sample = effect.sample(phase);
    let pix = render(&sample, None, if sample.Outer { 1.8 } else { 2.6 });
    let tex = texture(ui, &pix);
    let key = Id::new("live-help");
    let p = ctx.layer_painter(LayerId::new(Order::Tooltip, key));
    let width = (title.width() + 44.).max(216.);
    let rect = Rect::from_min_size(
        pos2(
            ctx.content_rect().right() - 552. - width,
            (mark.y - 86.).clamp(8., ctx.content_rect().bottom() - 184.),
        ),
        vec2(width, 176.),
    );
    p.rect_filled(rect, 10., Color32::from_rgb(28, 38, 47));
    p.rect_stroke(
        rect,
        10.,
        Stroke::new(1_f32, Color32::from_rgb(64, 112, 99)),
        StrokeKind::Inside,
    );
    p.text(
        rect.center_top() + vec2(0., 18.),
        Align2::CENTER_CENTER,
        name,
        FontId::proportional(14.),
        MINT,
    );
    let area = rect.shrink(8.).with_min_y(rect.top() + 36.);
    p.rect_filled(area, 6., Color32::from_rgb(42, 56, 66));
    p.with_clip_rect(area).image(
        tex.id(),
        Rect::from_center_size(area.center(), tex.size_vec2()),
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        WHITE,
    );
    ctx.data_mut(|d| d.insert_temp(key, tex));
}

#[cfg(test)]
mod tests {
    use super::{Effect::*, *};

    #[test]
    fn previews_change_the_rendered_crosshair() {
        let changes = |effect: Effect| {
            let frame = |phase| render(&effect.sample(phase), None, 2.).take();
            assert!(frame(0.) != frame(1.), "static preview for {effect:?}");
        };
        for outer in [false, true] {
            for effect in [
                Lines(outer),
                LineAlpha(outer),
                Split(outer),
                Length(outer, false),
                Length(outer, true),
                Vertical(outer),
                Width(outer),
                Gap(outer),
                Rotation(outer),
                Top(outer),
                Rounded(outer),
            ] {
                changes(effect);
            }
        }
        for effect in [
            Alpha,
            Size,
            Outline,
            OuterColor,
            Chevron,
            ChevronAngle,
            ChevronRound,
            Dot,
            Diameter,
            DotBlur,
            DotColor,
            SquareDot,
            DotAlpha,
            Ring,
            Radius,
            Rim,
            RingAlpha,
            EdgeColor,
            EdgeAlpha,
        ] {
            changes(effect);
        }
    }
}
