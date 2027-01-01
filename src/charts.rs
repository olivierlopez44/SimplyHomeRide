//! Dessins : profil de séance et courbes glissantes.
use crate::session::Sample;
use crate::style::*;
use crate::workout::{Kind, Step};
use iced::widget::canvas::{self, Frame, Geometry, LineCap, LineJoin, Path, Stroke, Text};
use iced::{alignment, mouse, Color, Pixels, Point, Rectangle, Renderer, Theme};

pub struct Profile<'a> {
    pub steps: &'a [Step],
    pub ftp: f32,
    pub bias: f32,
    pub samples: &'a [Sample],
    pub pos: Option<f32>,
    /// Repères de puissance et de temps
    pub axes: bool,
}

impl<M> canvas::Program<M> for Profile<'_> {
    type State = ();
    fn draw(&self, _: &(), r: &Renderer, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(r, b.size());
        let total: f32 = self.steps.iter().map(|s| s.dur).sum();
        if total <= 0.0 || b.width < 4.0 || b.height < 4.0 {
            return vec![f.into_geometry()];
        }
        let (left, bottom) = if self.axes { (38.0, 20.0) } else { (0.0, 0.0) };
        let (w, h) = (b.width - left, b.height - bottom);
        let peak = self
            .steps
            .iter()
            .flat_map(|s| [s.watts(0.0, self.ftp), s.watts(1.0, self.ftp)])
            .flatten()
            .fold(self.ftp * 1.05, f32::max)
            * self.bias.max(1.0);
        let top = peak * 1.12;
        let x = |t: f32| left + t / total * w;
        let y = |p: f32| h - (p / top * h).clamp(0.0, h);

        let mut t = 0.0;
        for s in self.steps {
            let (x0, x1) = (x(t), x(t + s.dur));
            // un filet entre deux blocs, sauf s'ils sont trop fins
            let gap = if x1 - x0 > 5.0 { 1.0 } else { 0.0 };
            let past = self.pos.is_some_and(|p| p >= t + s.dur);
            let (a, c, col) = match s.kind {
                Kind::Power { .. } => {
                    let (a, c) = (s.watts(0.0, self.ftp).unwrap() * self.bias, s.watts(1.0, self.ftp).unwrap() * self.bias);
                    (a, c, zone((a + c) / 2.0 / self.ftp))
                }
                Kind::Free => (self.ftp * 0.5, self.ftp * 0.5, theme().faint),
            };
            let shape = Path::new(|p| {
                p.move_to(Point::new(x0, h));
                p.line_to(Point::new(x0, y(a)));
                p.line_to(Point::new(x1 - gap, y(c)));
                p.line_to(Point::new(x1 - gap, h));
                p.close();
            });
            f.fill(&shape, alpha(col, if past { 0.42 } else { 0.85 }));
            t += s.dur;
        }

        if self.axes {
            let yf = y(self.ftp);
            let line = Path::line(Point::new(left, yf), Point::new(b.width, yf));
            f.stroke(&line, Stroke::default().with_color(alpha(theme().ink, 0.35)).with_width(1.0));
            label(&mut f, "FTP", Point::new(0.0, yf), theme().dim, 13.0, alignment::Horizontal::Left, alignment::Vertical::Center);
            let step = [300.0, 600.0, 900.0, 1200.0, 1800.0, 3600.0].into_iter().find(|s| total / s <= 9.0).unwrap_or(7200.0);
            let mut m = 0.0;
            while m <= total {
                let al = if m == 0.0 { alignment::Horizontal::Left } else { alignment::Horizontal::Center };
                if x(m) < b.width - 14.0 {
                    label(&mut f, &format!("{:.0}′", m / 60.0), Point::new(x(m), h + 4.0), theme().dim, 13.0, al, alignment::Vertical::Top);
                }
                m += step;
            }
        }

        // Une seule courbe n'a pas besoin de légende.
        let meter = self.samples.iter().any(|s| s.live.meter.is_some());
        if meter && self.axes {
            let (right, top) = (alignment::Horizontal::Right, alignment::Vertical::Top);
            label(&mut f, "— capteur", Point::new(b.width, 0.0), theme().meter, 14.0, right, top);
            label(&mut f, "— home trainer", Point::new(b.width - 72.0, 0.0), theme().ink, 14.0, right, top);
        }
        if self.samples.len() > 1 {
            // au plus un point par pixel : la courbe reste légère sur une longue sortie
            let stride = (self.samples.len() as f32 / w).ceil().max(1.0) as usize;
            if meter {
                let pts = self.samples.chunks(stride).map(|c| {
                    let v: Vec<f32> = c.iter().filter_map(|s| s.live.meter).collect();
                    (c[0].pos, (!v.is_empty()).then(|| v.iter().sum::<f32>() / v.len() as f32))
                });
                curve(&mut f, pts, &x, &y, 8.0 * stride as f32, theme().meter, 1.6);
            }
            let pts = self.samples.chunks(stride).map(|c| {
                let p = c.iter().map(|s| s.live.power.unwrap_or(0.0)).sum::<f32>() / c.len() as f32;
                (c[0].pos, Some(p))
            });
            curve(&mut f, pts, &x, &y, 8.0 * stride as f32, theme().ink, 1.4);
        }
        if let Some(p) = self.pos {
            let px = x(p).clamp(left + 1.0, b.width - 1.0);
            f.stroke(&Path::line(Point::new(px, 0.0), Point::new(px, h)), Stroke::default().with_color(theme().ink).with_width(2.0));
        }
        vec![f.into_geometry()]
    }
}

fn label(f: &mut Frame, s: &str, at: Point, c: Color, size: f32, ha: alignment::Horizontal, va: alignment::Vertical) {
    f.fill_text(Text {
        content: s.into(),
        position: at,
        color: c,
        size: Pixels(size),
        font: REGULAR,
        align_x: ha.into(),
        align_y: va,
        ..Default::default()
    });
}

/// Trace une courbe et la coupe aux trous de mesure ou aux retours en arrière.
fn curve(
    f: &mut Frame,
    pts: impl Iterator<Item = (f32, Option<f32>)>,
    x: &dyn Fn(f32) -> f32,
    y: &dyn Fn(f32) -> f32,
    max_gap: f32,
    style: impl Into<canvas::Style>,
    width: f32,
) {
    let path = Path::new(|b| {
        let mut prev: Option<f32> = None;
        for (t, v) in pts {
            match v {
                Some(v) => {
                    let p = Point::new(x(t), y(v));
                    match prev {
                        Some(q) if t >= q && t - q <= max_gap => b.line_to(p),
                        _ => b.move_to(p),
                    }
                    prev = Some(t);
                }
                None => prev = None,
            }
        }
    });
    f.stroke(&path, Stroke { style: style.into(), line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default().with_width(width) });
}

/// Courbe glissante d'un capteur sur les dernières minutes.
pub struct Trend<'a> {
    pub title: String,
    /// Moyennes de la seconde mesure, à droite du titre et dans sa couleur.
    pub other_title: Option<String>,
    /// Agrandissement des textes, pour le plein écran.
    pub k: f32,
    pub samples: &'a [Sample],
    pub get: fn(&Sample) -> Option<f32>,
    /// Seconde mesure à comparer, tracée sur la même échelle.
    pub other: Option<fn(&Sample) -> Option<f32>>,
    pub color: Color,
    pub window: f32,
    /// étendue minimale de l'échelle
    pub span: f32,
    /// Repères bas et haut, toujours visibles ; sans eux, trois lignes suivent l'échelle.
    pub limits: Option<(f32, f32)>,
    /// FC max : la courbe prend la couleur des zones cardiaques.
    pub hr_max: Option<f32>,
}

impl<M> canvas::Program<M> for Trend<'_> {
    type State = ();
    fn draw(&self, _: &(), r: &Renderer, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(r, b.size());
        let k = self.k;
        let (head, right) = (24.0 * k, 38.0 * k);
        let (w, h) = (b.width - right, b.height - head);
        label(&mut f, &self.title, Point::ORIGIN, theme().dim, 15.0 * k, alignment::Horizontal::Left, alignment::Vertical::Top);
        if let Some(t) = &self.other_title {
            label(&mut f, t, Point::new(b.width, 0.0), theme().meter, 15.0 * k, alignment::Horizontal::Right, alignment::Vertical::Top);
        }
        if w < 10.0 || h < 10.0 {
            return vec![f.into_geometry()];
        }
        let end = self.samples.last().map_or(0.0, |s| s.wall).max(self.window);
        let from = end - self.window;
        let i = self.samples.partition_point(|s| s.wall < from);
        let part = &self.samples[i..];
        let vals: Vec<f32> = part.iter().filter_map(self.get).collect();
        let others: Vec<f32> = self.other.map_or(vec![], |g| part.iter().filter_map(g).collect());
        let bounds: Vec<f32> = self.limits.map_or(vec![], |(a, z)| vec![a, z]);
        let (mut lo, mut hi) = vals.iter().chain(&others).chain(&bounds).fold((f32::MAX, f32::MIN), |(a, z), v| (a.min(*v), z.max(*v)));
        if vals.is_empty() {
            if bounds.is_empty() {
                (lo, hi) = (0.0, self.span);
            }
            label(&mut f, "en attente de mesures", Point::new(w / 2.0, head + h / 2.0), alpha(theme().dim, 0.7), 14.0 * k, alignment::Horizontal::Center, alignment::Vertical::Center);
        }
        let mid = (lo + hi) / 2.0;
        let half = ((hi - lo) / 2.0 * 1.1).max(self.span / 2.0);
        lo = (mid - half).max(0.0);
        hi = lo + 2.0 * half;
        let x = |t: f32| (t - from) / self.window * w;
        let y = |v: f32| head + h - (v - lo) / (hi - lo) * (h - 6.0) - 3.0;
        for v in &bounds {
            f.stroke(&Path::line(Point::new(0.0, y(*v)), Point::new(w, y(*v))), Stroke::default().with_color(alpha(theme().dim, 0.6)).with_width(1.0));
            label(&mut f, &format!("{v:.0}"), Point::new(b.width, y(*v)), theme().ink, 13.0 * k, alignment::Horizontal::Right, alignment::Vertical::Center);
        }
        for n in 0..if bounds.is_empty() { 3 } else { 0 } {
            let v = lo + (hi - lo) * n as f32 / 2.0;
            f.stroke(&Path::line(Point::new(0.0, y(v)), Point::new(w, y(v))), Stroke::default().with_color(theme().faint).with_width(1.0));
            let va = [alignment::Vertical::Bottom, alignment::Vertical::Center, alignment::Vertical::Top][n];
            label(&mut f, &format!("{v:.0}"), Point::new(b.width, y(v)), theme().dim, 13.0 * k, alignment::Horizontal::Right, va);
        }
        if let Some(g) = self.other.filter(|_| !vals.is_empty()) {
            curve(&mut f, part.iter().map(|s| (s.wall, g(s))), &x, &y, 5.0, theme().meter, 2.0);
        }
        let style = self.hr_max.map_or(canvas::Style::from(self.color), |m| {
            // de 50 à 100 % de la FC max ; deux arrêts au même endroit se remplaceraient, d'où le léger écart
            let g = canvas::gradient::Linear::new(Point::new(0.0, y(m * 0.5)), Point::new(0.0, y(m)));
            let g = [0.6, 0.7, 0.8, 0.9].into_iter().fold(g, |g, z| {
                let at = (z - 0.5) * 2.0;
                g.add_stop(at - 0.005, heart_zone(z - 0.01)).add_stop(at + 0.005, heart_zone(z + 0.01))
            });
            canvas::Gradient::from(g).into()
        });
        curve(&mut f, part.iter().map(|s| (s.wall, (self.get)(s))), &x, &y, 5.0, style, 2.0);
        vec![f.into_geometry()]
    }
}
