//! Écran des réglages.
use super::*;
use iced::widget::{column, toggler};

impl App {
    pub fn settings(&self) -> Element<'_, Msg> {
        let number = |hint: &'static str, value: &str, msg: fn(String) -> Msg, unit: &'static str| {
            row![
                text_input(hint, value).on_input(msg).size(18).width(100).align_x(alignment::Horizontal::Right),
                text(unit).size(16).color(DIM),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
        };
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
                                    "De 50 à 600 W. Règle l’intensité des séances et la charge (TSS).",
                                    number("250", &self.ftp_text, Msg::Ftp, "W").push(self.per_kg(self.set.ftp).map(|v| text(v).size(16))),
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
                            "Pendant la séance",
                            [line(
                                "Bip avant un changement de bloc",
                                "À 3, 2 et 1 s de la fin du bloc.",
                                toggler(self.set.beep).on_toggle(Msg::Beep).size(24),
                            )],
                        ),
                        section(
                            "Séances",
                            [
                                line("Dossier des séances", self.set.folder().display().to_string(), small("Changer de dossier", Msg::ChangeFolder)),
                                line("Dossier de l’appli", "Activités enregistrées et réglages.", small("Ouvrir", Msg::OpenFolder)),
                            ],
                        ),
                    ]
                    .spacing(18),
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

/// Un réglage : son nom et son explication à gauche, de quoi le changer à droite.
fn line<'a>(name: &'a str, hint: impl text::IntoFragment<'a>, control: impl Into<Element<'a, Msg>>) -> Element<'a, Msg> {
    row![
        column![text(name).font(MEDIUM).size(17), text(hint).size(15).color(DIM).wrapping(text::Wrapping::WordOrGlyph)]
            .spacing(3)
            .width(Length::Fill),
        container(control).width(230),
    ]
    .spacing(20)
    .align_y(Alignment::Center)
    .into()
}
