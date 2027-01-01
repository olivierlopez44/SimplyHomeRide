//! Séance en cours, en grand et en mini.
use super::*;
use iced::widget::column;

impl App {
    /// État d'un capteur, seulement s'il demande de l'attention : quand tout va bien, sa mesure suffit.
    pub fn chip(&self, r: Role, name: &'static str) -> Option<Element<'_, Msg>> {
        let (t, c) = match self.links[r as usize] {
            Link::Connected if r == Role::Trainer && !self.control => ("attend le contrôle", theme().power),
            Link::Connected | Link::None => return None,
            _ if r != Role::Trainer && self.backup(r).is_some() => ("ANT+", theme().dim),
            _ => ("reconnexion…", theme().heart),
        };
        Some(text(format!("{name} : {t}")).size(15).color(c).into())
    }

    pub fn status<'a>(&self, r: &'a Session) -> (String, Color) {
        match r.state {
            State::Ready => ("Pédale pour démarrer".into(), theme().power),
            State::AutoPause if self.live().power.is_none() => ("Home trainer perdu, reconnexion…".into(), theme().heart),
            State::AutoPause => ("En pause, pédale pour reprendre".into(), theme().power),
            State::Paused => ("En pause".into(), theme().power),
            _ if r.relieving => ("Résistance allégée, relance la cadence".into(), theme().cadence),
            _ if !r.erg => ("ERG coupé".into(), theme().dim),
            _ => {
                let t = r.workout.locate(r.pos).and_then(|(i, _)| r.workout.steps[i].text.clone());
                (t.unwrap_or_default(), theme().ink)
            }
        }
    }

    pub fn riding<'a>(&'a self, r: &'a Session) -> Element<'a, Msg> {
        // Les chiffres suivent la taille de la fenêtre : lisibles de loin en plein écran.
        let k = (self.size.width / FULL.width).min(self.size.height / FULL.height).clamp(0.6, 2.4);
        let live = self.live();
        let (i, t) = r.workout.locate(r.pos).unwrap_or((r.workout.steps.len() - 1, 0.0));
        let step = &r.workout.steps[i];
        let planned = r.planned();
        let power = self.sensors.recent.get();
        let sum = r.summary();
        let ending = r.ending();

        // Quatre cartes de même forme : le nom, la mesure, ce qu'il faut viser, puis un complément.
        let cell = |title: &'static str, v: String, unit: &'static str, size: f32, c: Color, sub: text::Text<'a>, more: Element<'a, Msg>, portion: u16| {
            let value = row![
                text(v).font(BOLD).size(size * k).line_height(1.0).color(c),
                container(text(unit).size(20.0 * k).color(theme().dim)).padding(iced::Padding::ZERO.bottom(size * k * 0.12)),
            ]
            .spacing(8.0 * k)
            .align_y(Alignment::End);
            container(
                column![
                    text(title).size(16.0 * k).color(theme().dim),
                    container(value).height(104.0 * k).align_y(alignment::Vertical::Bottom),
                    sub.size(22.0 * k).font(MEDIUM).wrapping(text::Wrapping::None),
                    more,
                ]
                .spacing(4.0 * k),
            )
            .padding([12.0 * k, 18.0 * k])
            .width(Length::FillPortion(portion))
            .height(218.0 * k)
            .clip(true)
            .style(panel)
        };
        let detail = |t: String| text(t).size(16.0 * k).color(theme().dim);
        let meter_now = self.sensors.meter_recent.get();
        let left = step.dur - t;
        let after = r.workout.steps.get(i + 1);
        let numbers = row![
            cell(
                "Puissance",
                num(power),
                "W",
                104.0,
                power_color(power, planned.map(|p| p * r.relief)),
                text(match (planned, r.block_average()) {
                    (Some(p), _) => format!("cible {p:.0} W"),
                    (None, Some(a)) => format!("moyenne du bloc {a:.0} W"),
                    _ => "sans cible".into(),
                }),
                // Le home trainer en grand, puisqu'il règle l'ERG ; le capteur dessous, dans sa couleur.
                row![]
                    .push(power.and_then(|p| self.per_kg(p)).map(detail))
                    .push(meter_now.map(|m| text(format!("capteur {}", versus(m, power))).size(16.0 * k).color(theme().meter)))
                    .spacing(14.0 * k)
                    .into(),
                4
            ),
            cell(
                "Reste du bloc",
                clock(left),
                "",
                // au-delà d'une heure, le temps ne tiendrait pas dans la carte
                if left > 3599.0 { 72.0 } else { 104.0 },
                if ending.is_some() { theme().power } else { theme().ink },
                text(after.map_or("dernier bloc".into(), |s| format!("puis {} · {}", s.label(r.ftp * r.bias), clock(s.dur))))
                    .color(if ending.is_some() { theme().power } else { theme().ink }),
                detail(format!("bloc {} sur {}", i + 1, r.workout.steps.len())).into(),
                4
            ),
            cell(
                "Cardio",
                num(live.hr),
                "bpm",
                72.0,
                self.hr_color(live.hr),
                text(sum.hr_max.map_or(String::new(), |m| format!("max {m:.0}"))),
                Space::new().into(),
                3
            ),
            cell(
                "Cadence",
                num(live.cadence),
                "tr/min",
                72.0,
                theme().cadence,
                text(step.cadence.map_or(String::new(), |c| format!("vise {c}"))),
                Space::new().into(),
                3
            ),
        ]
        .spacing(14.0 * k);

        let (msg, col) = self.status(r);
        let meter: Option<fn(&Sample) -> Option<f32>> =
            r.samples.iter().any(|s| s.live.meter.is_some()).then_some(|s| s.live.meter);
        let hr_max = self.set.hr_max;
        // la cible du bloc à ± 5, sinon une plage de pédalage courante
        let cadence = step.cadence.map_or((80.0, 100.0), |c| (c as f32 - 5.0, c as f32 + 5.0));
        // Mêmes règles que le bilan, pour retrouver les mêmes chiffres à la fin.
        let means = |name: &str, get: fn(&Sample) -> Option<f32>, total: Option<f32>| {
            format!("{name} : 5 min {} · séance {}", num(r.recent(get)), num(total))
        };
        let meter_means = sum.meter.map(|(m, _)| format!("capteur {} · {m:.0}", num(r.recent(|s| s.live.power.and(s.live.meter)))));
        let trend = |title, other_title, get: fn(&Sample) -> Option<f32>, other, color, span, limits, hr_max| {
            canvas(Trend { title, other_title, k, samples: &r.samples, get, other, color, window: 300.0, span, limits, hr_max })
                .width(Length::Fill)
                .height(Length::Fill)
        };

        let mut top = row![
            // Un nom trop long est coupé, pour garder le reste à l'écran.
            container(text(&r.workout.name).font(BOLD).size(22).wrapping(text::Wrapping::None)).width(Length::Fill).clip(true),
            text(format!("{} / {}", clock(r.pos), clock(r.workout.total()))).size(18),
            text(format!("{:.0} TSS · {:.0} kcal", sum.tss, sum.kj)).size(18).color(theme().dim),
        ]
        .spacing(18)
        .align_y(Alignment::Center);
        if self.demo {
            top = top.push(text("Démo").size(15).color(theme().power));
        }
        top = top.push(self.chip(Role::Trainer, "Home trainer")).push(self.chip(Role::Heart, "Cardio"));
        top = top.push(self.chip(Role::Meter, "Capteur")).push(
            row![
                small("Mini", Msg::Mini).style(ghost),
                small(if self.fullscreen { "Fenêtre" } else { "Plein écran" }, Msg::Fullscreen).style(ghost),
            ]
            .spacing(4),
        );

        let paused = matches!(r.state, State::Paused);
        let controls = row![
            button(text(if paused { "Reprendre" } else { "Pause" }).font(MEDIUM).size(17)).padding([10, 22]).style(primary).on_press(Msg::Pause),
            small("Bloc précédent", Msg::Skip(true)),
            small("Bloc suivant", Msg::Skip(false)),
            Space::new().width(20),
            text("Intensité").size(15).color(theme().dim),
            small("−", Msg::Bias(-0.02)),
            text(format!("{:.0} %", r.bias * 100.0)).size(17).width(58).align_x(alignment::Horizontal::Center),
            small("+", Msg::Bias(0.02)),
            Space::new().width(20),
            small(if r.erg { "Couper l’ERG" } else { "Remettre l’ERG" }, Msg::Erg),
            Space::new().width(Length::Fill),
        ]
        // Seulement à l'arrêt : un clic de travers en plein effort ne doit pas finir la séance.
        .push((!r.active()).then(|| small("Terminer", Msg::Stop)))
        .spacing(8)
        .align_y(Alignment::Center);

        container(
            column![
                top,
                numbers,
                text(msg).font(MEDIUM).size(20.0 * k).color(col),
                canvas(Profile { steps: &r.workout.steps, ftp: r.ftp, bias: r.bias, samples: &r.samples, pos: Some(r.pos), axes: true })
                    .width(Length::Fill)
                    .height(Length::FillPortion(5)),
                row![
                    trend(
                        means("Puissance", |s| Some(s.live.power.unwrap_or(0.0)), (!r.samples.is_empty()).then_some(sum.power)),
                        meter_means,
                        |s| s.live.power,
                        meter,
                        theme().power,
                        60.0,
                        None,
                        None
                    ),
                    trend(means("Cardio", |s| s.live.hr, sum.hr), None, |s| s.live.hr, None, theme().heart, 30.0, hr_max.map(|m| (m * 0.6, m)), hr_max),
                    trend(means("Cadence", |s| s.live.cadence.filter(|c| *c > 0.0), sum.cadence), None, |s| s.live.cadence, None, theme().cadence, 30.0, Some(cadence), None),
                ]
                .spacing(30)
                .height(Length::FillPortion(4)),
                controls,
            ]
            .spacing(16.0 * k),
        )
        .padding(26)
        .into()
    }

    pub fn mini_view<'a>(&'a self, r: &'a Session) -> Element<'a, Msg> {
        let live = self.live();
        let (i, t) = r.workout.locate(r.pos).unwrap_or((r.workout.steps.len() - 1, 0.0));
        let power = self.sensors.recent.get();
        let planned = r.planned();
        let num_w = |v: String, unit: String, c: Color, w: f32| {
            column![text(v).font(BOLD).size(40).line_height(1.0).color(c), text(unit).size(14).color(theme().dim)].spacing(2).width(w)
        };
        let paused = r.state == State::Paused;
        let alert = match r.state {
            State::Ready => Some("pédale !"),
            State::Paused | State::AutoPause => Some("en pause"),
            _ => None,
        };
        let next = match alert {
            Some(a) => a.to_string(),
            None => r.workout.steps.get(i + 1).map_or("dernier bloc".into(), |s| format!("puis {}", s.label(r.ftp * r.bias))),
        };
        let done = r.state == State::Done;
        let body = row![
            num_w(
                num(power),
                planned.map_or("W".into(), |p| format!("cible {p:.0} W")),
                power_color(power, planned.map(|p| p * r.relief)),
                98.0
            ),
            num_w(if done { "Fini".into() } else { clock(r.workout.steps[i].dur - t) }, next, if r.ending().is_some() { theme().power } else { theme().ink }, 126.0),
            num_w(num(live.hr), "bpm".into(), self.hr_color(live.hr), 72.0),
            num_w(num(live.cadence), "tr/min".into(), theme().cadence, 72.0),
            Space::new().width(Length::Fill),
            column![
                small("Agrandir", Msg::Mini).width(94),
                small(if paused { "Reprendre" } else { "Pause" }, Msg::Pause).width(94)
            ]
            .spacing(4),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        mouse_area(
            container(
                column![
                    body,
                    canvas(Profile { steps: &r.workout.steps, ftp: r.ftp, bias: r.bias, samples: &[], pos: Some(r.pos), axes: false })
                        .width(Length::Fill)
                        .height(Length::Fill),
                ]
                .spacing(8),
            )
            .padding([10, 14])
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(theme().bg)),
                border: Border { color: theme().faint, width: 1.0, radius: 0.0.into() },
                ..Default::default()
            }),
        )
        .on_press(Msg::Drag)
        .into()
    }
}
