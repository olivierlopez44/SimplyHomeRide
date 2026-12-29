//! Accueil : séances, aperçu, capteurs et réglages.
use super::*;
use iced::widget::column;

impl App {
    pub fn home(&self) -> Element<'_, Msg> {
        let mut items = Column::new().spacing(6);
        let shown = self.filter.apply(&self.list, self.set.ftp);
        if shown.is_empty() {
            items = items.push(text("Aucune séance avec ces filtres.").size(16).color(DIM));
        }
        for &(i, (tss, intensity)) in &shown {
            let e = &self.list[i];
            let on = i == self.picked;
            let body: Element<Msg> = match &e.workout {
                Ok(w) => column![
                    row![
                        text(&w.name).font(MEDIUM).size(17).width(Length::Fill),
                        text(clock(w.total())).size(15).color(DIM),
                    ]
                    .spacing(8),
                    row![
                        text(w.category.as_deref().unwrap_or(library::MINE)).size(14).color(DIM).width(Length::Fill),
                        text(if w.test.is_some() { "selon ton effort".into() } else { format!("{tss:.0} TSS · {:.0} %", intensity * 100.0) })
                            .size(14)
                            .color(DIM),
                    ]
                    .spacing(8),
                    canvas(Profile { steps: &w.steps, ftp: self.set.ftp, bias: 1.0, samples: &[], pos: None, axes: false })
                        .width(Length::Fill)
                        .height(34),
                ]
                .spacing(6)
                .into(),
                Err(err) => column![
                    text(e.path.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy()).collect::<String>()).font(MEDIUM).size(16),
                    text(err.clone()).size(14).color(HEART),
                ]
                .spacing(4)
                .into(),
            };
            items = items.push(
                button(body).width(Length::Fill).padding([10, 12]).on_press(Msg::Pick(i)).style(move |_, s| button::Style {
                    background: Some(Background::Color(if on {
                        rgb(0x232D36)
                    } else if s == button::Status::Hovered {
                        PANEL
                    } else {
                        Color::TRANSPARENT
                    })),
                    text_color: INK,
                    border: Border { radius: 6.0.into(), ..Default::default() },
                    ..Default::default()
                }),
            );
        }
        let left = column![
            row![
                text("Séances").font(BOLD).size(22).width(Length::Fill),
                text(format!("{} sur {}", shown.len(), self.list.len())).size(15).color(DIM),
            ]
            .align_y(Alignment::Center),
            column![
                row![
                    pick_list(library::categories(&self.list), Some(&self.filter.category), Msg::Category).width(Length::Fill).text_size(15),
                    pick_list(Span::LIST, Some(self.filter.span), Msg::Span).width(Length::Fill).text_size(15),
                ]
                .spacing(6),
                pick_list(Sort::LIST, Some(self.filter.sort), Msg::Sort).width(Length::Fill).text_size(15),
            ]
            .spacing(6),
            scrollable(container(items).padding(iced::Padding::ZERO.right(12))).height(Length::Fill),
            column![
                text(self.set.folder().display().to_string()).size(13).color(DIM).wrapping(text::Wrapping::Glyph),
                row![small("Importer", Msg::Import), small("Changer de dossier", Msg::ChangeFolder), small("Relire", Msg::Reload)]
                    .spacing(6),
                small("Dossier de l'appli", Msg::OpenFolder),
            ]
            .spacing(6),
        ]
        .spacing(14)
        .width(320);

        let centre: Element<Msg> = match self.list.get(self.picked).map(|e| &e.workout) {
            Some(Ok(w)) => {
                let (tss, i) = w.load(self.set.ftp);
                let mut steps = Column::new().spacing(5);
                for (n, s) in groups(&w.steps, self.set.ftp) {
                    steps = steps.push(
                        row![
                            text(n).size(16).color(DIM).width(56).align_x(alignment::Horizontal::Right),
                            text(s).size(16),
                        ]
                        .spacing(14),
                    );
                }
                let mut start = button(text("Démarrer").font(BOLD).size(20)).padding([13, 34]).style(primary);
                if self.ready() {
                    start = start.on_press(Msg::Start);
                }
                column![
                    text(&w.name).font(BOLD).size(34),
                    text(&w.description).size(17).color(DIM),
                    row![
                        fact("Durée", clock(w.total())),
                    ]
                    .extend(w.test.is_none().then(|| [fact("Charge", format!("{tss:.0} TSS")), fact("Intensité", format!("{:.0} %", i * 100.0))]).into_iter().flatten())
                    .spacing(36),
                    canvas(Profile { steps: &w.steps, ftp: self.set.ftp, bias: 1.0, samples: &[], pos: None, axes: true })
                        .width(Length::Fill)
                        .height(Length::FillPortion(3)),
                    scrollable(steps.width(Length::Fill)).height(Length::FillPortion(2)),
                    row![
                        start,
                        text(if self.ready() { "" } else { "Connecte le home trainer pour démarrer, ou essaie la démo." })
                            .size(15)
                            .color(DIM),
                    ]
                    .spacing(16)
                    .align_y(Alignment::Center),
                ]
                .spacing(16)
                .into()
            }
            Some(Err(e)) => column![text("Séance illisible").font(BOLD).size(28), text(e.clone()).size(17).color(HEART)]
                .spacing(10)
                .into(),
            None => text("Aucune séance. Importe un fichier .json ou .zwo.").size(18).color(DIM).into(),
        };

        let mut right = column![
            text("Capteurs").font(BOLD).size(22),
            self.sensor(Role::Trainer, "Home trainer"),
            self.sensor(Role::Heart, "Cardio"),
            self.sensor(Role::Meter, "Capteur de puissance"),
        ]
        .spacing(16);
        if self.ready() && (self.demo || self.set.meter.is_some()) {
            right = right.push(small("Comparer les capteurs", Msg::Compare));
        }
        if let Some(e) = &self.ble_error {
            right = right.push(text(e.clone()).size(15).color(HEART));
        }
        if let Some(e) = &self.notice {
            right = right.push(text(e.clone()).size(15).color(HEART));
        }
        let right = right
            .push(Space::new().height(Length::Fill))
            .push(
                row![
                    text("FTP").size(16).color(DIM),
                    text_input("250", &self.ftp_text).on_input(Msg::Ftp).size(18).width(70).align_x(alignment::Horizontal::Right),
                    text("W").size(16).color(DIM),
                ]
                .push(self.per_kg(self.set.ftp).map(|v| text(v).size(16)))
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .push(
                row![
                    text("Poids").size(16).color(DIM),
                    text_input("facultatif", &self.weight_text).on_input(Msg::Weight).size(18).width(90).align_x(alignment::Horizontal::Right),
                    text("kg").size(16).color(DIM),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .push(
                row![
                    text("FC max").size(16).color(DIM),
                    text_input("facultatif", &self.hr_max_text).on_input(Msg::HrMax).size(18).width(90).align_x(alignment::Horizontal::Right),
                    text("bpm").size(16).color(DIM),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .push(
                row![small(if self.demo { "Quitter la démo" } else { "Mode démo" }, Msg::Demo), small("Diagnostic", Msg::Diag)]
                    .spacing(6),
            );

        container(
            row![
                left,
                container(centre).width(Length::Fill).height(Length::Fill),
                container(right.width(Length::Fill)).width(260).height(Length::Fill).padding(18).style(panel),
            ]
            .spacing(30),
        )
        .padding(26)
        .into()
    }

    pub fn sensor(&self, r: Role, title: &'static str) -> Element<'_, Msg> {
        let link = &self.links[r as usize];
        let (saved, value, unit, hint) = match r {
            Role::Trainer => (self.trainer(), &self.sensors.power, "W", "Donne un coup de pédale pour le réveiller."),
            Role::Heart => (self.set.heart.as_ref(), &self.sensors.strap, "bpm", "Mets la ceinture, électrodes humides."),
            Role::Meter => (self.set.meter.as_ref(), &self.sensors.meter, "W", "Facultatif, pour comparer. Fais tourner les manivelles."),
        };
        let ant = self.backup(r).is_some();
        let (state, col) = match link {
            Link::Connected => ("Connecté", OK),
            _ if ant && r != Role::Trainer => ("ANT+", OK),
            Link::Connecting => ("Connexion…", POWER),
            Link::Searching => ("Recherche…", POWER),
            Link::None => ("Non choisi", DIM),
        };
        let mut c = column![row![
            text(title).font(MEDIUM).size(17),
            Space::new().width(Length::Fill),
            text(state).size(15).color(col)
        ]]
        .spacing(7);
        if self.demo {
            return c.push(text("Simulé").size(15).color(DIM)).into();
        }
        if let Some(d) = saved {
            let v = value.get().map(|v| format!("{v:.0} {unit}"));
            c = c.push(row![text(label(r, d)).size(15).color(DIM).width(Length::Fill), text(v.unwrap_or_default()).size(15)]);
            let other = if self.spare { &self.set.trainer } else { &self.set.secours };
            let other = other.as_ref().filter(|_| r == Role::Trainer).map(|d| if d.wifi() { "Wi-Fi" } else { "Bluetooth" });
            let spares: Vec<_> = other.into_iter().chain((ant && state != "ANT+").then_some("ANT+")).collect();
            if !spares.is_empty() {
                c = c.push(text(format!("En secours : {}", spares.join(", "))).size(14).color(DIM));
            }
            c = c.push(small("Changer", Msg::Sensor(r, None)));
        } else {
            let mut any = false;
            for (_, d) in self.found.iter().filter(|f| f.0 == r) {
                any = true;
                c = c.push(small(label(r, d), Msg::Sensor(r, Some(d.clone()))));
            }
            if !any {
                c = c.push(text(hint).size(15).color(DIM));
            }
        }
        c.into()
    }
}

/// Un home trainer peut être proposé deux fois : on précise par où il passe.
fn label(r: Role, d: &ble::Device) -> String {
    match r {
        Role::Trainer if d.wifi() => format!("{} (Wi-Fi)", d.name),
        Role::Trainer => format!("{} (Bluetooth)", d.name),
        _ => d.name.clone(),
    }
}

/// Résumé lisible de la séance : les motifs « effort / récup » répétés sont regroupés.
fn groups(steps: &[workout::Step], ftp: f32) -> Vec<(String, String)> {
    let d = |s: &workout::Step| format!("{} à {}", clock(s.dur), s.label(ftp)).replace("à libre", "libre");
    let mut out = vec![];
    let mut i = 0;
    while i < steps.len() {
        let mut n = 1;
        while i + 2 * n + 1 < steps.len() && steps[i + 2 * n..i + 2 * n + 2] == steps[i..i + 2] {
            n += 1;
        }
        if n > 1 {
            out.push((format!("{n} ×"), format!("{}, puis {}", d(&steps[i]), d(&steps[i + 1]))));
            i += 2 * n;
        } else {
            out.push((String::new(), d(&steps[i])));
            i += 1;
        }
    }
    out
}
