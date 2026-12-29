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
            ]
            .push(r.workout.test.map(|t| self.ftp_test(t.factor, r.estimate())))
            .extend([
                canvas(Profile { steps: &r.workout.steps, ftp: r.ftp, bias: r.bias, samples: &r.samples, pos: None, axes: true })
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into(),
                text(saved).size(16).color(DIM).into(),
                row![
                    button(text("Retour aux séances").font(MEDIUM).size(17)).padding([11, 24]).style(primary).on_press(Msg::Home),
                    small("Ouvrir le dossier", Msg::OpenFolder),
                ]
                .spacing(10)
                .align_y(Alignment::Center)
                .into(),
            ])
            .spacing(20),
        )
        .padding(34)
        .into()
    }

    /// FTP estimée par un test, à appliquer d'un clic.
    fn ftp_test(&self, factor: f32, result: Option<(f32, f32)>) -> Element<'_, Msg> {
        let Some((best, ftp)) = result else {
            return text("Pas d’estimation de FTP : l’effort mesuré est trop court ou a été interrompu.").size(17).color(HEART).into();
        };
        let now = self.set.ftp;
        // Une démo ne change pas les réglages.
        let apply = (ftp != now && !self.demo && (50.0..=600.0).contains(&ftp))
            .then(|| small(format!("Utiliser {ftp:.0} W"), Msg::Ftp(format!("{ftp:.0}"))));
        row![
            text(format!("FTP estimée : {ftp:.0} W")).font(MEDIUM).size(23).color(POWER),
            text(format!("{:.0} % de {best:.0} W · FTP réglée : {now:.0} W", factor * 100.0)).size(17).color(DIM),
        ]
        .push(apply)
        .spacing(20)
        .align_y(Alignment::Center)
        .into()
    }
}
