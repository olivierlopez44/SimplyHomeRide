//! Affichage : un module par écran, les mises en forme communes ici.
mod diag;
mod done;
mod home;
mod news;
mod ride;
mod settings;

use crate::app::{App, Msg, FULL};
use crate::ble::{self, Link, Role};
use crate::charts::{Profile, Trend};
use crate::library::{self, Sort, Span};
use crate::session::{correction, Guard, Sample, Session, State};
use crate::store;
use crate::style::*;
use crate::workout;
use iced::widget::{
    button, canvas, container, mouse_area, pick_list, row, scrollable, text, text_input, Column, Space,
};
use iced::{alignment, Alignment, Background, Border, Color, Element, Length};

impl App {
    pub fn view(&self) -> Element<'_, Msg> {
        match &self.ride {
            None if self.news => self.whats_new(),
            None if self.settings => self.settings(),
            None => self.diag.as_ref().map_or_else(|| self.home(), |d| self.diagnostic(d)),
            Some(r) if self.mini => self.mini_view(r),
            Some(r) if r.state == State::Done => self.done(r),
            Some(r) => self.riding(r),
        }
    }

    /// Puissance rapportée au poids, s'il est renseigné.
    fn per_kg(&self, watts: f32) -> Option<String> {
        self.set.weight.map(|kg| format!("{:.1} W/kg", watts / kg).replace('.', ","))
    }

    /// Couleur de la zone cardiaque, ou celle du cardio sans FC max.
    fn hr_color(&self, hr: Option<f32>) -> Color {
        hr.zip(self.set.hr_max).map_or(theme().heart, |(h, max)| heart_zone(h / max))
    }
}

fn num(v: Option<f32>) -> String {
    v.map_or("–".into(), |v| format!("{v:.0}"))
}

/// Écart du capteur avec le home trainer.
fn gap(meter: f32, trainer: Option<f32>) -> Option<String> {
    trainer.filter(|t| *t >= 1.0).map(|t| format!("{:+.0} %", (meter / t - 1.0) * 100.0))
}

/// Puissance du capteur et son écart avec celle du home trainer.
fn versus(meter: f32, trainer: Option<f32>) -> String {
    let gap = gap(meter, trainer).map_or(String::new(), |g| format!(" ({g})"));
    format!("{meter:.0} W{gap}")
}

fn clock(s: f32) -> String {
    let s = s.max(0.0).ceil() as u32;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Vert dans la cible, jaune à côté.
fn power_color(p: Option<f32>, target: Option<f32>) -> Color {
    match (p, target) {
        (Some(p), Some(t)) if (p - t).abs() <= (t * 0.06).max(10.0) => theme().ok,
        (Some(_), Some(_)) => theme().power,
        _ => theme().ink,
    }
}
