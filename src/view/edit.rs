//! Création et modification d'une séance.
use super::*;
use crate::editor::{Edit, Editor, Field, Item, Line, Shape};
use iced::widget::{column, tooltip};

/// Identifiant de la liste des blocs, pour défiler jusqu'à un ajout.
pub const BLOCKS: &str = "blocs";

const TYPE: f32 = 118.0;
const DUR: f32 = 82.0;
const POWER: f32 = 66.0;
const UNIT: f32 = 66.0;
const RESULT: f32 = 132.0;
const CADENCE: f32 = 66.0;
const ICONS: f32 = 165.0;

impl App {
    pub fn editing<'a>(&'a self, e: &'a Editor) -> Element<'a, Msg> {
        let steps = e.steps();
        let valid = e.json();
        let w = workout::Workout { name: String::new(), description: String::new(), category: None, test: None, steps };
        let (tss, intensity) = if w.steps.is_empty() { (0.0, 0.0) } else { w.load(self.set.ftp) };
        let title = if e.path.is_some() { "Modifier la séance" } else if e.copied.is_some() { "Modifier une copie" } else { "Nouvelle séance" };
        let mut save = button(text("Enregistrer").font(BOLD).size(17)).padding([9, 22]).style(primary);
        if valid.is_ok() {
            save = save.on_press(Msg::SaveWorkout);
        }
        // Toujours à la même place : ajouter un élément ferait perdre le curseur pendant la frappe.
        let why = text(e.error.clone().or(valid.err()).unwrap_or_default()).size(16).color(theme().heart).width(Length::Fill).align_x(alignment::Horizontal::Right);
        let top = if e.leaving {
            row![
                text("Abandonner les modifications ?").font(MEDIUM).size(19).color(theme().power).width(Length::Fill),
                // « Continuer » prend la place d'« Annuler » : un double-clic ne perd rien.
                small("Continuer", Msg::Stay),
                small("Abandonner", Msg::Leave),
            ]
        } else {
            row![text(title).font(BOLD).size(28), why, small("Annuler", Msg::Leave).style(ghost), save]
        }
        .spacing(12)
        .align_y(Alignment::Center);
        let copy = e.copied.as_ref().map(|n| text(format!("« {n} » ne change pas : ta version ira dans « {} ».", library::MINE)).size(15).color(theme().dim));

        let field = |name: &'static str, hint: &'static str, value: &'a str, msg: fn(String) -> Edit| {
            row![
                text(name).size(16).color(theme().dim).width(90),
                text_input(hint, value).on_input(move |s| Msg::Edit(msg(s))).size(17),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
        };
        let about = row![
            column![field("Nom", "à remplir", &e.name, Edit::Name), field("Description", "facultative", &e.description, Edit::Description)].spacing(8).width(Length::Fill),
            fact("Durée", clock(w.total())),
            fact("Charge", format!("{tss:.0} TSS")),
            fact("Intensité", format!("{:.0} %", intensity * 100.0)),
        ]
        .spacing(30)
        .align_y(Alignment::Center);

        let head = |t: &'static str, w: f32| text(t).size(14).color(theme().dim).width(w);
        let heads = row![
            head("Type", TYPE),
            head("Durée (min:s)", DUR),
            head("Puissance", POWER * 2.0 + 26.0),
            head("Unité", UNIT),
            head("Pour toi", RESULT),
            head("Cadence", CADENCE),
            text("Message affiché").size(14).color(theme().dim).width(Length::Fill),
            Space::new().width(ICONS),
        ]
        .spacing(8)
        .padding(iced::Padding::ZERO.left(12).right(26));
        let blocks = Column::with_children(e.items.iter().enumerate().map(|(i, it)| item(i, it, self.set.ftp)))
            .push(
                row![small("+ Bloc", Msg::Edit(Edit::AddBlock)), small("+ Intervalles", Msg::Edit(Edit::AddIntervals))].spacing(8),
            )
            .spacing(6)
            .padding(iced::Padding::ZERO.right(14));
        container(
            column![top]
                .push(copy)
                .push(about)
                .push(canvas(OwnProfile { steps: w.steps, ftp: self.set.ftp }).width(Length::Fill).height(150))
                .push(column![heads, scrollable(blocks).id(BLOCKS).height(Length::Fill)].spacing(6))
                .spacing(14),
        )
        .padding(iced::Padding::new(26.0).top(16))
        .into()
    }
}

/// Les blocs changent à chaque frappe : ce profil garde les siens.
struct OwnProfile {
    steps: Vec<workout::Step>,
    ftp: f32,
}
impl<M> canvas::Program<M> for OwnProfile {
    type State = ();
    fn draw(&self, s: &(), r: &iced::Renderer, t: &iced::Theme, b: iced::Rectangle, c: iced::mouse::Cursor) -> Vec<canvas::Geometry> {
        canvas::Program::<M>::draw(&Profile { steps: &self.steps, ftp: self.ftp, bias: 1.0, samples: &[], pos: None, axes: true }, s, r, t, b, c)
    }
}

fn icon<'a>(i: char, hint: &'a str, e: Edit) -> Element<'a, Msg> {
    let b = button(text(i).font(SYMBOLS).size(14)).padding([7, 8]).on_press(Msg::Edit(e)).style(ghost);
    tooltip(b, container(text(hint).size(14)).padding([4, 8]).style(bubble), tooltip::Position::Top).into()
}

fn tools<'a>(i: usize, j: Option<usize>) -> row::Row<'a, Msg> {
    row![
        icon(UP, "Monter", Edit::Move(i, j, true)),
        icon(DOWN, "Descendre", Edit::Move(i, j, false)),
        icon(COPY, "Dupliquer", Edit::Copy(i, j)),
        icon(DELETE, "Supprimer", Edit::Remove(i, j)),
    ]
}

fn item<'a>(i: usize, it: &'a Item, ftp: f32) -> Element<'a, Msg> {
    let Some(times) = &it.times else {
        return container(line(i, 0, &it.lines[0], ftp, tools(i, None).push(icon(REPEAT, "Répéter", Edit::Repeat(i))))).padding([5, 12]).style(panel).into();
    };
    let head = row![
        text("Répéter").font(MEDIUM).size(16),
        text_input("", times).on_input(move |s| Msg::Edit(Edit::Times(i, s))).size(16).width(50).align_x(alignment::Horizontal::Center),
        text("fois").font(MEDIUM).size(16),
        small("+ Bloc", Msg::Edit(Edit::Extend(i))),
        text(it.count().err().unwrap_or_default()).size(15).color(theme().heart).width(Length::Fill),
        container(tools(i, None)).width(ICONS),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    let lines = it.lines.iter().enumerate().map(|(j, l)| line(i, j, l, ftp, tools(i, Some(j))));
    container(column![head].extend(lines).spacing(5)).padding([8, 12]).style(panel).into()
}

fn line<'a>(i: usize, j: usize, l: &'a Line, ftp: f32, tools: row::Row<'a, Msg>) -> Element<'a, Msg> {
    let set = move |f: Field| Msg::Edit(Edit::Set(i, j, f));
    let input = |value: &'a str, w: f32, f: fn(String) -> Field| text_input("", value).on_input(move |s| set(f(s))).size(16).width(w);
    let arrow = |t| text(t).size(16).color(theme().dim).width(10);
    let power: Element<Msg> = match l.shape {
        Shape::Free => Space::new().width(POWER * 2.0 + 26.0 + 8.0 + UNIT).into(),
        _ => row![
            input(&l.from, POWER, Field::From),
            arrow(if l.shape == Shape::Ramp { "→" } else { "" }),
            if l.shape == Shape::Ramp { Element::from(input(&l.to, POWER, Field::To)) } else { Space::new().width(POWER).into() },
            small(if l.watts { "W" } else { "% FTP" }, set(Field::Unit)).width(UNIT),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into(),
    };
    let result = match l.step() {
        Err(e) => text(e).color(theme().heart),
        Ok(s) if l.watts => text(s.percent(ftp)).color(theme().dim),
        Ok(s) => text(s.label(ftp)).color(theme().dim),
    };
    row![
        pick_list(Shape::LIST, Some(l.shape), move |s| set(Field::Shape(s))).width(TYPE).text_size(15),
        input(&l.dur, DUR, Field::Dur),
        power,
        result.size(15).width(RESULT),
        text_input("libre", &l.cadence).on_input(move |s| set(Field::Cadence(s))).size(16).width(CADENCE),
        text_input("facultatif", &l.text).on_input(move |s| set(Field::Text(s))).size(16),
        container(tools).width(ICONS),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}
