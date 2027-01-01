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
        let hr_max = store::new_hr_max(s.hr_max, self.set.hr_max, r.workout.test.is_some()).filter(|_| !self.demo);
        let card = |title: &'static str, portion: u16, facts: Vec<Element<'a, Msg>>| {
            container(column![text(title).font(BOLD).size(18), row(facts).spacing(16).wrap()].spacing(10))
                .padding(16)
                .width(Length::FillPortion(portion))
                .style(panel)
        };
        let meter = s.meter.map(|(m, t)| fact("Capteur", versus(m, Some(t))));
        container(
            column![
                text(if r.pos >= r.workout.total() { "Séance terminée" } else { "Séance arrêtée" }).font(BOLD).size(30),
                text(&r.workout.name).size(20).color(theme().dim),
                row![
                    card(
                        "Effort",
                        32,
                        vec![
                            fact("Temps pédalé", clock(s.secs)),
                            fact("Charge", format!("{:.0} TSS", s.tss)),
                            fact("Calories", format!("{:.0} kcal", s.kj)),
                        ]
                    ),
                    card(
                        "Puissance",
                        44,
                        [fact("Moyenne", format!("{:.0} W", s.power)), fact("Normalisée", format!("{:.0} W", s.np))]
                            .into_iter()
                            .chain(self.per_kg(s.power).map(|v| fact("Rapport poids", v)))
                            .chain(meter)
                            .collect()
                    ),
                    card(
                        "Cardio et cadence",
                        34,
                        vec![
                            fact("Cardio moy.", dash(s.hr, "bpm")),
                            fact("Cardio max", dash(s.hr_max, "bpm")),
                            fact("Cadence", dash(s.cadence, "tr/min")),
                        ]
                    ),
                ]
                .spacing(14),
            ]
            .push(self.comparing.then(|| comparison(&r.levels())))
            .push(r.workout.test.map(|t| self.ftp_test(t.factor, r.estimate())))
            .push(hr_max.map(|h| small(format!("Utiliser {h:.0} bpm comme FC max"), Msg::HrMax(format!("{h:.0}")))))
            .extend([
                canvas(Profile { steps: &r.workout.steps, ftp: r.ftp, bias: r.bias, samples: &r.samples, pos: None, axes: true })
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into(),
                text(saved).size(16).color(theme().dim).into(),
                row![
                    button(text("Retour aux séances").font(MEDIUM).size(17)).padding([11, 24]).style(primary).on_press(Msg::Home),
                    small("Ouvrir le dossier", Msg::OpenFolder),
                ]
                .spacing(10)
                .align_y(Alignment::Center)
                .into(),
            ])
            .spacing(16),
        )
        .padding(26)
        .into()
    }

    /// FTP estimée par un test, à appliquer d'un clic.
    fn ftp_test(&self, factor: f32, result: Option<(f32, f32)>) -> Element<'_, Msg> {
        let Some((best, ftp)) = result else {
            return text("Pas d’estimation de FTP : l’effort mesuré est trop court ou a été interrompu.").size(17).color(theme().heart).into();
        };
        let now = self.set.ftp;
        // Une démo ne change pas les réglages.
        let apply = (ftp != now && !self.demo && (50.0..=600.0).contains(&ftp))
            .then(|| small(format!("Utiliser {ftp:.0} W"), Msg::Ftp(format!("{ftp:.0}"))));
        row![
            text(format!("FTP estimée : {ftp:.0} W")).font(MEDIUM).size(23).color(theme().power),
            text(format!("{:.0} % de {best:.0} W · FTP réglée : {now:.0} W", factor * 100.0)).size(17).color(theme().dim),
        ]
        .push(apply)
        .spacing(20)
        .align_y(Alignment::Center)
        .into()
    }
}

/// Écart à chaque palier, puis la correction à saisir dans l'appli du capteur.
fn comparison<'a>(levels: &[(f32, f32)]) -> Element<'a, Msg> {
    let Some((c, spread)) = correction(levels) else {
        return text("Comparaison impossible : aucun palier n’a au moins une minute de mesures des deux appareils.").size(17).color(theme().heart).into();
    };
    let steps = levels.iter().map(|(p, m)| {
        column![text(format!("Home trainer {p:.0} W")).size(15).color(theme().dim), text(versus(*m, Some(*p))).font(MEDIUM).size(23).color(theme().meter)]
            .spacing(2)
            .into()
    });
    let mut out = column![
        row(steps).spacing(30).wrap(),
        text(format!("Correction du capteur pour l’aligner sur le home trainer : {c:+.1} %").replace('.', ",")).font(MEDIUM).size(20),
    ]
    .spacing(12);
    if levels.len() < 4 {
        out = out.push(text(format!("Mesuré sur {} palier(s) sur 4 : à confirmer.", levels.len())).size(16).color(theme().power));
    }
    if spread > 4.0 {
        out = out.push(
            text(format!("L’écart varie de {spread:.0} points selon le palier : une seule correction restera approximative."))
                .size(16)
                .color(theme().power),
        );
    }
    out.into()
}
