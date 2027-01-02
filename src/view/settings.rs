//! Écran des réglages.
use super::*;
use crate::update;
use iced::widget::{column, toggler};

impl App {
    pub fn settings(&self) -> Element<'_, Msg> {
        let number = |hint: &'static str, value: &str, msg: fn(String) -> Msg, unit: &'static str| {
            row![
                text_input(hint, value).on_input(msg).size(18).width(100).align_x(alignment::Horizontal::Right),
                text(unit).size(16).color(theme().dim),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
        };
        let g = self.set.guard;
        let mut guard = vec![line(
            "Alléger la résistance",
            "En ERG, quand la cadence s’effondre.",
            toggler(g.on).on_toggle(move |on| Msg::Guard(Guard { on, ..g })).size(24),
        )];
        if g.on {
            guard.extend([
                line(
                    "Cadence de déclenchement",
                    "Agit quand tu restes en dessous. Par défaut : 50.",
                    steps(format!("{:.0} tr/min", g.low), Guard { low: g.low - 5.0, ..g }, Guard { low: g.low + 5.0, ..g }),
                ),
                line(
                    "Délai",
                    "Temps passé sous cette cadence avant d’agir. Par défaut : 4.",
                    steps(format!("{:.0} s", g.delay), Guard { delay: g.delay - 1.0, ..g }, Guard { delay: g.delay + 1.0, ..g }),
                ),
                line(
                    "Résistance gardée",
                    "En % de la cible. Par défaut : 50.",
                    steps(format!("{:.0} %", g.keep), Guard { keep: g.keep - 5.0, ..g }, Guard { keep: g.keep + 5.0, ..g }),
                ),
                line(
                    "Cadence de reprise",
                    "La résistance remonte en douceur à partir de là. Par défaut : 65.",
                    steps(format!("{:.0} tr/min", g.resume), Guard { resume: g.resume - 5.0, ..g }, Guard { resume: g.resume + 5.0, ..g }),
                ),
            ]);
        }
        container(
            column![
                row![text("Réglages").font(BOLD).size(28).width(Length::Fill), small("Retour", Msg::Settings)]
                    .align_y(Alignment::Center),
                scrollable(
                    column![
                        section(
                            "Profil",
                            [
                                line(
                                    "FTP",
                                    "De 50 à 600 W. Règle toutes les séances. Inconnue ? Mets 2 fois ton poids en kg, puis fais un test FTP.",
                                    number("à remplir", &self.ftp_text, Msg::Ftp, "W").push(self.per_kg(self.set.ftp).filter(|_| self.set.ftp_set).map(|v| text(v).size(16))),
                                ),
                                line(
                                    "Poids",
                                    "Facultatif, de 30 à 250 kg. Affiche les W/kg.",
                                    number("facultatif", &self.weight_text, Msg::Weight, "kg"),
                                ),
                                line(
                                    "FC max",
                                    "Facultative, de 100 à 230 bpm. Donne les zones et les couleurs du cardio.",
                                    number("facultatif", &self.hr_max_text, Msg::HrMax, "bpm"),
                                ),
                            ],
                        ),
                        section(
                            "Affichage",
                            [line(
                                "Thème",
                                "Noir : le plus contrasté, pour lire de loin.",
                                pick_list(Look::LIST, Some(self.set.look), Msg::Look).width(150).text_size(16),
                            )],
                        ),
                        section(
                            "Pendant la séance",
                            [line(
                                "Bip avant un changement de bloc",
                                "À 3, 2 et 1 s de la fin du bloc.",
                                toggler(self.set.beep).on_toggle(Msg::Beep).size(24),
                            )],
                        ),
                        section("Protection anti-blocage", guard),
                        section(
                            "Séances",
                            [
                                line("Dossier des séances", self.set.folder().display().to_string(), small("Changer de dossier", Msg::ChangeFolder)),
                                line("Dossier de l’appli", "Activités enregistrées et réglages.", small("Ouvrir", Msg::OpenFolder)),
                            ],
                        ),
                        section(
                            "Mises à jour",
                            [
                                line(
                                    "Chercher au démarrage",
                                    "Interroge GitHub. Rien ne s’installe sans ton accord.",
                                    toggler(self.set.updates).on_toggle(Msg::Updates).size(24),
                                ),
                                line("Version installée", update::VERSION, small("Quoi de neuf", Msg::News)),
                            ],
                        ),
                    ]
                    .spacing(18)
                    .padding(iced::Padding::ZERO.right(14)),
                )
                .height(Length::Fill),
            ]
            .spacing(18)
            .max_width(820),
        )
        .center_x(Length::Fill)
        .padding(26)
        .into()
    }
}

fn section<'a>(title: &'a str, lines: impl IntoIterator<Item = Element<'a, Msg>>) -> Element<'a, Msg> {
    container(column![text(title).font(BOLD).size(20)].extend(lines).spacing(18)).width(Length::Fill).padding(18).style(panel).into()
}

/// Valeur encadrée par − et +.
fn steps<'a>(value: String, less: Guard, more: Guard) -> Element<'a, Msg> {
    row![
        small("−", Msg::Guard(less)),
        text(value).size(17).width(80).align_x(alignment::Horizontal::Center),
        small("+", Msg::Guard(more)),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

/// Un réglage : son nom et son explication à gauche, de quoi le changer à droite.
fn line<'a>(name: &'a str, hint: impl text::IntoFragment<'a>, control: impl Into<Element<'a, Msg>>) -> Element<'a, Msg> {
    row![
        column![text(name).font(MEDIUM).size(17), text(hint).size(15).color(theme().dim).wrapping(text::Wrapping::WordOrGlyph)]
            .spacing(3)
            .width(Length::Fill),
        container(control).width(230),
    ]
    .spacing(20)
    .align_y(Alignment::Center)
    .into()
}
