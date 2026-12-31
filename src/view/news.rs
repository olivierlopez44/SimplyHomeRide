//! Page « Quoi de neuf ».
use super::*;
use crate::update;
use iced::widget::column;

impl App {
    pub fn whats_new(&self) -> Element<'_, Msg> {
        let mut body = Column::new().spacing(10);
        for l in update::NEWS.lines().skip_while(|l| !l.starts_with("## ")) {
            if let Some(v) = l.strip_prefix("## ") {
                let title = row![text(format!("Version {v}")).font(BOLD).size(22)]
                    .push((v == update::VERSION).then(|| text("installée").size(15).color(theme().ok)))
                    .spacing(12)
                    .align_y(Alignment::Center);
                body = body.push(container(title).padding(iced::Padding::ZERO.top(14)));
            } else if let Some(t) = l.strip_prefix("- ") {
                body = body.push(row![text("•").size(17).color(theme().power), text(t).size(17).width(Length::Fill)].spacing(10));
            }
        }
        container(
            column![
                row![text("Quoi de neuf").font(BOLD).size(28).width(Length::Fill), small("Continuer", Msg::News)]
                    .align_y(Alignment::Center),
                scrollable(body.padding(iced::Padding::ZERO.right(14))).height(Length::Fill),
            ]
            .spacing(8)
            .max_width(820),
        )
        .center_x(Length::Fill)
        .padding(26)
        .into()
    }
}
