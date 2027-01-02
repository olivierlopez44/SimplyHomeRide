//! Écran de diagnostic des capteurs.
use super::*;
use iced::widget::column;
use crate::diag::{Diag, Radio};
use crate::proto::BikeData;

impl App {
    pub fn diagnostic<'a>(&'a self, d: &'a Diag) -> Element<'a, Msg> {
        let line = |name: String, kind: &'a str, info: String, v: BikeData, c: Color| {
            let v = v.text();
            column![text(name).font(MEDIUM).size(17).color(c), text(kind).size(15).color(c)]
                .push((!v.is_empty()).then(|| text(v).font(BOLD).size(22).color(theme().cadence)))
                .push((!info.is_empty()).then(|| text(info).size(14).color(theme().dim)))
                .spacing(3)
        };
        let block = |radio: Radio, title: &'static str, empty: &'static str| {
            let (state, col) = match &d.states[radio as usize] {
                None => ("Démarrage…", theme().dim),
                Some(Ok(())) => ("À l’écoute", theme().ok),
                Some(Err(e)) => (e.as_str(), theme().power),
            };
            let mut list = Column::new().spacing(14);
            let mut any = false;
            // Un appareil connecté n'émet plus d'annonce : sans cela il manquerait à la liste.
            let mut saved = self.set.devices();
            saved[Role::Trainer as usize] = self.trainer().cloned();
            let ours = ble::ROLES.into_iter().filter(|r| !self.demo && self.links[*r as usize] == Link::Connected);
            let ours: Vec<_> = ours
                .filter_map(|r| saved[r as usize].clone().map(|s| (r, s)))
                .filter(|(_, s)| radio == if s.wifi() { Radio::Net } else { Radio::Ble })
                .collect();
            for (r, s) in &ours {
                any = true;
                let kind = match r {
                    Role::Trainer => "Home trainer",
                    Role::Heart => "Cardio",
                    Role::Meter => "Puissance",
                };
                let x = &self.sensors;
                let v = match r {
                    Role::Trainer => BikeData { power: x.power.get(), cadence: x.cadence.get(), speed: x.speed.get(), hr: x.trainer_hr.get() },
                    Role::Heart => BikeData { hr: x.strap.get(), ..Default::default() },
                    Role::Meter => BikeData { power: x.meter.get(), ..Default::default() },
                };
                list = list.push(line(s.name.clone(), kind, "relié à SimplyHomeRide".into(), v, theme().ok));
            }
            for e in d.seen.iter().filter(|e| e.seen.radio == radio && !ours.iter().any(|o| o.1.id == e.seen.id)) {
                any = true;
                let (s, v) = (&e.seen, e.values());
                let age = s.at.elapsed().as_secs();
                let waiting = e.reading() && v.text().is_empty();
                let (info, col) = match &e.error {
                    Some(why) => (why.clone(), theme().ink),
                    None if waiting => ("Lecture en cours, en attente d’une mesure…".into(), theme().ink),
                    None if age < 10 => (s.info.clone(), theme().ink),
                    None => (format!("vu il y a {age} s"), theme().dim),
                };
                let mut l = line(s.name.clone(), &s.kind, info, v, col);
                // L'ANT+ diffuse ses valeurs à tous : rien à demander.
                if radio != Radio::Ant {
                    let what = if e.reading() { "Arrêter" } else { "Voir les valeurs" };
                    l = l.push(small(what, Msg::Read(radio, s.id.clone())));
                }
                list = list.push(l);
            }
            if !any {
                list = list.push(text(empty).size(15).color(theme().dim));
            }
            container(
                column![text(title).font(BOLD).size(20), text(state).size(15).color(col), scrollable(list.width(Length::Fill)).height(Length::Fill)]
                    .spacing(12),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(18)
            .style(panel)
        };
        container(
            column![
                row![
                    text("Diagnostic des capteurs").font(BOLD).size(28).width(Length::Fill),
                    small("Créer un fichier à envoyer", Msg::Report),
                    small("Retour", Msg::Diag),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                text("Appareils de sport à portée. Donne un coup de pédale et mets la ceinture pour les réveiller. « Voir les valeurs » s’y connecte le temps de la lecture.").size(16).color(theme().dim),
                text(self.report.as_deref().unwrap_or("Un souci ? Attends quelques secondes que la liste se remplisse, puis crée le fichier. Il contient ce que montre cet écran, ta FTP, les derniers événements et le nom des appareils Bluetooth proches. Rien n’est envoyé : c’est toi qui le transmets."))
                    .size(15)
                    .color(if self.report.is_some() { theme().ink } else { theme().dim }),
                row![
                    block(
                        Radio::Ble,
                        "Bluetooth",
                        "Rien pour l’instant. Un appareil déjà relié à une autre appli, une montre ou un compteur reste invisible."
                    ),
                    block(
                        Radio::Net,
                        "Wi-Fi",
                        "Aucun home trainer Wi-Fi (Direct Connect). Il doit être sur le même réseau que ce PC."
                    ),
                    block(Radio::Ant, "ANT+", "Aucun capteur ANT+ reçu. Il faut une clé USB ANT+ à moins de 2 m du vélo."),
                ]
                .spacing(18),
            ]
            .spacing(16),
        )
        .padding(26)
        .into()
    }
}
