//! Bilan de fin de séance.
use super::*;
use iced::widget::column;

impl App {
    pub fn done<'a>(&'a self, r: &'a Session) -> Element<'a, Msg> {
        let s = r.summary();
        let dash = |v: Option<f32>, u: &str| v.map_or("–".to_string(), |v| format!("{v:.0} {u}"));
        let saved = if let Some(e) = &self.notice {
            e.clone()
        } else if self.demo {
            "Démo : rien n’a été enregistré.".into()
        } else if let Some(p) = &self.file {
            format!("Enregistré : {}", p.display())
        } else {
            "Trop court, rien n’a été enregistré.".into()
        };
        let meter = s.meter.map(|(m, t)| fact("Capteur moy.", versus(m, Some(t))));
        container(
            column![
                text(if r.pos >= r.workout.total() { "Séance terminée" } else { "Séance arrêtée" }).font(BOLD).size(38),
                text(&r.workout.name).size(20).color(DIM),
                row![
                    fact("Temps pédalé", clock(s.secs)),
                    fact("Puissance moy.", format!("{:.0} W", s.power)),
                ]
                .push(self.per_kg(s.power).map(|v| fact("Rapport poids", v)))
                .push(meter)
                .extend([
                    fact("Normalisée", format!("{:.0} W", s.np)),
                    fact("Charge", format!("{:.0} TSS", s.tss)),
                    fact("Travail", format!("{:.0} kJ", s.kj)),
                    fact("Calories", format!("{:.0} kcal", s.kj)),
                    fact("Cardio moy.", dash(s.hr, "bpm")),
                    fact("Cardio max", dash(s.hr_max, "bpm")),
                    fact("Cadence", dash(s.cadence, "tr/min")),
                ])
                .spacing(30)
                .wrap(),
                canvas(Profile { steps: &r.workout.steps, ftp: r.ftp, bias: r.bias, samples: &r.samples, pos: None, axes: true })
                    .width(Length::Fill)
                    .height(Length::Fill),
                text(saved).size(16).color(DIM),
                row![
                    button(text("Retour aux séances").font(MEDIUM).size(17)).padding([11, 24]).style(primary).on_press(Msg::Home),
                    small("Ouvrir le dossier", Msg::OpenFolder),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            ]
            .spacing(20),
        )
        .padding(34)
        .into()
    }
}
