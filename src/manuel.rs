//! Films du manuel (`docs/manuel`) : la vraie interface, dessinée sans fenêtre avec des données
//! de démonstration, image par image. À relancer quand l'interface change :
//!
//! ```text
//! cargo test manuel -- --ignored
//! ```
//!
//! Chaque film écrit ses images et un `<film>.js` (textes, curseur, zoom) que lit
//! `docs/manuel/index.html`. `captures` refait des images du README. Même principe que dans Lucarne.
use super::*;
use crate::style;
use iced::{mouse, Event as Ui, Point, Theme, Vector};
use iced_test::selector::Candidate;
use iced_test::Simulator;
use serde_json::{json, Value};
use std::path::Path;

const TRAINER: &str = "KICKR CORE 1A2B";
const STRAP: &str = "HRM-Dual:123456";

fn root() -> PathBuf {
    env!("CARGO_MANIFEST_DIR").into()
}

fn dir() -> PathBuf {
    root().join("docs/manuel/films")
}

struct Film {
    name: &'static str,
    a: App,
    at: Point,
    zoom: f32,
    /// Centre du zoom ; sinon le curseur.
    look: Option<Point>,
    steps: Vec<Value>,
    last: Option<image::RgbImage>,
    /// Ce que mesurent les capteurs. Les mesures vieillissent : elles sont redonnées à chaque image.
    live: Live,
    time: f32,
}

impl Film {
    fn new(name: &'static str) -> Self {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            // Sûr : avant le premier moteur de rendu, et les autres films attendent ici.
            unsafe {
                std::env::set_var("ICED_TEST_BACKEND", "tiny-skia");
                std::env::set_var("SIMPLYHOMERIDE_DOSSIER", root().join("target/manuel/dossier"));
            }
            let fonts: [&[u8]; 3] = [
                include_bytes!("../assets/fonts/IBMPlexSansCondensed_400Regular.ttf"),
                include_bytes!("../assets/fonts/IBMPlexSansCondensed_500Medium.ttf"),
                include_bytes!("../assets/fonts/IBMPlexSansCondensed_600SemiBold.ttf"),
            ];
            let settings = iced::Settings { fonts: fonts.into_iter().map(Into::into).collect(), ..Default::default() };
            let _: Simulator<'_, Msg> = Simulator::with_size(settings.into(), FULL, iced::widget::Space::new());
        });
        let mut a = App::new().0;
        // Ni vrais capteurs, ni réglages laissés par un autre film.
        a.ble = ble::demo();
        a.set = Settings::default();
        a.links = links(&a.set);
        a.ftp_text = ftp_text(&a.set);
        a.news = false;
        a.list = library::read(Path::new(""));
        let _ = std::fs::remove_file(dir().join(format!("{name}.js")));
        Film { name, a, at: Point::new(620.0, 420.0), zoom: 1.0, look: None, steps: vec![], last: None, live: Live::default(), time: 0.0 }
    }

    /// FTP réglée, home trainer et ceinture reliés.
    fn ready(name: &'static str, ftp: f32) -> Self {
        let mut v = Film::new(name);
        (v.a.set.ftp, v.a.set.ftp_set, v.a.set.hr_max) = (ftp, true, Some(185.0));
        v.a.ftp_text = ftp_text(&v.a.set);
        v.a.set.trainer = Some(Device { id: "1".into(), name: TRAINER.into() });
        v.a.set.heart = Some(Device { id: "2".into(), name: STRAP.into() });
        v.a.links = [Link::Connected, Link::Connected, Link::None];
        v.a.control = true;
        v.live = Live { power: Some(0.0), cadence: Some(0.0), hr: Some(88.0), ..Default::default() };
        v
    }

    fn pick(&mut self, name: &str) {
        self.a.picked = self.a.list.iter().position(|e| e.workout.as_ref().is_ok_and(|w| w.name == name)).unwrap();
    }

    fn ride(&mut self) -> &mut Session {
        self.a.ride.as_mut().unwrap()
    }

    /// Roule `secs` secondes à cette cadence, en suivant la consigne.
    fn pedal(&mut self, secs: f32, cadence: f32) {
        let (mut p, mut h) = (self.live.power.unwrap(), self.live.hr.unwrap());
        for _ in 0..(secs * 4.0) as u32 {
            self.time += 0.25;
            let t = self.time;
            let goal = match self.ride().target() {
                _ if cadence == 0.0 => 0.0,
                Target::Erg(w) => w as f32,
                _ => 110.0,
            };
            p += (goal - p) * 0.3;
            h += (84.0 + p * 0.4 - h) * 0.01;
            let wave = if cadence > 0.0 { (t * 2.3).sin() * 2.0 + (t * 0.7).cos() * 2.0 } else { 0.0 };
            let live = Live {
                power: Some(if cadence > 0.0 { (p + wave).max(0.0) } else { 0.0 }),
                cadence: Some(if cadence > 0.0 { cadence + (t * 0.31).sin() * 1.5 } else { 0.0 }),
                hr: Some(h.round()),
                speed: Some(30.0),
                meter: None,
            };
            self.ride().tick(0.25, live);
            self.live = live;
        }
        (self.live.power, self.live.hr) = (Some(p), Some(h));
    }

    fn measures(&mut self) {
        let s = &mut self.a.sensors;
        *s = Sensors::default();
        if let Some(p) = self.live.power {
            s.power.set(p);
            s.recent.push(p);
        }
        self.live.cadence.into_iter().for_each(|c| s.cadence.set(c));
        self.live.hr.into_iter().for_each(|h| s.strap.set(h));
    }

    fn sim(&self) -> Simulator<'_, Msg> {
        let settings = iced::Settings { default_font: style::REGULAR, ..Default::default() };
        let mut s = Simulator::with_size(settings.into(), FULL, self.a.view());
        s.point_at(self.at);
        s
    }

    /// Centre du `n`-ième texte affiché.
    fn pos(&self, what: &str, n: usize) -> Point {
        let mut seen = 0;
        let found = self.sim().find(move |c: Candidate<'_>| {
            let Candidate::Text { content, visible_bounds, .. } = c else { return None };
            let at = visible_bounds?;
            if content != what {
                return None;
            }
            seen += 1;
            (seen == n + 1).then(|| at.center())
        });
        found.unwrap_or_else(|_| panic!("{} : « {what} » ({n}) introuvable", self.name))
    }

    fn render(&mut self, name: &str) -> image::RgbImage {
        self.measures();
        let tmp = root().join("target/manuel").join(name);
        let out = tmp.with_file_name(format!("{name}-tiny-skia.png"));
        let _ = std::fs::remove_file(&out);
        let c = style::theme();
        let palette = iced::theme::Palette { background: c.bg, text: c.ink, primary: c.power, success: c.ok, warning: c.power, danger: c.heart };
        let mut s = self.sim();
        s.simulate([Ui::Mouse(mouse::Event::CursorMoved { position: self.at })]);
        s.snapshot(&Theme::custom("SimplyHomeRide", palette)).unwrap().matches_image(&tmp).unwrap();
        image::open(out).unwrap().into_rgb8()
    }

    /// Une image du film, curseur en `self.at`.
    fn shot(&mut self, text: &str) -> &mut Value {
        let name = format!("{}-{}", self.name, self.steps.len() + 1);
        let png = self.render(&name);
        save(&png, self.last.as_ref(), &dir().join(format!("{name}.png")));
        self.last = Some(png);
        let part = |p: Point| [(p.x / FULL.width * 1000.0).round() as f64 / 10.0, (p.y / FULL.height * 1000.0).round() as f64 / 10.0];
        self.steps.push(json!({ "texte": text, "curseur": part(self.at), "zoom": (self.zoom as f64 * 100.0).round() / 100.0, "centre": part(self.look.unwrap_or(self.at)) }));
        self.steps.last_mut().unwrap()
    }

    /// Le curseur va sur `at` et clique, sans rien déclencher : sélecteur de fichiers, Explorateur, liste.
    fn press(&mut self, text: &str, at: Point) {
        self.at = at;
        self.shot(text)["clic"] = true.into();
    }

    fn click(&mut self, text: &str, at: Point) {
        use mouse::{Button::Left, Event::*};
        self.press(text, at);
        let mut s = self.sim();
        s.simulate([CursorMoved { position: at }, ButtonPressed(Left), ButtonReleased(Left)].map(Ui::Mouse));
        let sent: Vec<_> = s.into_messages().collect();
        assert!(!sent.is_empty(), "{} : rien sous le clic « {text} »", self.name);
        for m in sent {
            let _ = self.a.update(m);
        }
    }

    /// Image de passage : même texte que la précédente, `ms` à l'écran.
    fn quick(&mut self, ms: u32) {
        let text = self.steps.last().unwrap()["texte"].as_str().unwrap().to_string();
        self.shot(&text)["ms"] = ms.into();
    }

    fn focus(&mut self, zoom: f32, x: f32, y: f32) {
        (self.zoom, self.look) = (zoom, Some(Point::new(x, y)));
    }

    fn wide(&mut self) {
        (self.zoom, self.look) = (1.0, None);
    }

    fn saved(&mut self) {
        self.a.file = Some(r"C:\Users\toi\Documents\SimplyHomeRide\activites\2026-12-22_18h30.tcx".into());
    }

    fn end(self) {
        let js = format!("FILMS[{:?}] = {};\n", self.name, serde_json::to_string_pretty(&self.steps).unwrap());
        std::fs::write(dir().join(format!("{}.js", self.name)), js).unwrap();
        // Images d'une version plus longue du film.
        for n in self.steps.len() + 1.. {
            if std::fs::remove_file(dir().join(format!("{}-{n}.png", self.name))).is_err() {
                break;
            }
        }
    }
}

/// PNG à 255 couleurs, bien plus léger. Sauf pour la première image, ce qui n'a pas changé reste
/// transparent : la page empile les images.
fn save(img: &image::RgbImage, old: Option<&image::RgbImage>, file: &Path) {
    use std::collections::{HashMap, HashSet};
    let changed = |x, y| old.is_none_or(|o| o.get_pixel(x, y) != img.get_pixel(x, y));
    let mut count: HashMap<[u8; 3], u32> = HashMap::new();
    for (_, _, p) in img.enumerate_pixels().filter(|(x, y, _)| changed(*x, *y)) {
        *count.entry(p.0).or_default() += 1;
    }
    let mut colors: Vec<_> = count.into_iter().collect();
    colors.sort_by_key(|&(c, n)| (std::cmp::Reverse(n), c));
    // D'abord une couleur par famille, sinon les teintes rares disparaissent.
    let mut seen = HashSet::new();
    let (mut palette, rest): (Vec<_>, Vec<_>) = colors.iter().map(|c| c.0).partition(|c| seen.insert(c.map(|v| v >> 5)));
    palette.extend(rest);
    palette.truncate(255);
    let far = |a: &[u8; 3], b: &[u8; 3]| (0..3).map(|i| (a[i].abs_diff(b[i]) as u32).pow(2)).sum::<u32>();
    // 0 : transparent.
    let index: HashMap<_, _> = colors.iter().map(|(c, _)| (*c, 1 + (0..palette.len()).min_by_key(|&i| far(c, &palette[i])).unwrap() as u8)).collect();
    let data: Vec<u8> = img.enumerate_pixels().map(|(x, y, p)| if changed(x, y) { index[&p.0] } else { 0 }).collect();
    let mut e = png::Encoder::new(std::fs::File::create(file).unwrap(), img.width(), img.height());
    e.set_color(png::ColorType::Indexed);
    e.set_palette([[0; 3]].iter().chain(&palette).flatten().copied().collect::<Vec<u8>>());
    e.set_trns(vec![0]);
    e.set_compression(png::Compression::High);
    e.set_filter(png::Filter::NoFilter);
    e.write_header().unwrap().write_image_data(&data).unwrap();
}

fn demo_diag() -> Diag {
    let v = |power, cadence, speed, hr| BikeData { power, cadence, speed, hr };
    Diag::fake([
        (Radio::Ble, TRAINER, "Home trainer (FTMS), Puissance", "signal fort (-58 dBm)", v(Some(212.0), Some(88.0), Some(31.4), None)),
        (Radio::Ble, STRAP, "Cardio", "signal correct (-71 dBm)", v(None, None, None, None)),
        (Radio::Net, "KICKR 1A2B", "Home trainer (FTMS), Puissance", "192.168.1.42", v(None, None, None, None)),
        (Radio::Ant, "N° 12345", "Puissance", "", v(Some(216.0), Some(88.0), None, None)),
        (Radio::Ant, "N° 40211", "Cardio", "", v(None, None, None, Some(142.0))),
    ])
}

/// Déclare un film : un test ignoré, lancé à la demande.
macro_rules! film {
    ($name:ident, $start:expr, |$f:ident| $body:block) => {
        #[test]
        #[ignore = "écrit les images de docs/manuel"]
        fn $name() {
            let mut $f = $start;
            $body
            $f.end();
        }
    };
}

film!(seance, Film::ready("seance", 200.0), |v| {
    v.pick("Sweet spot 3 × 12");
    let at = v.pos("Démarrer", 0);
    v.click("Choisis une séance, puis clique sur « Démarrer ».", at);
    v.at = Point::new(590.0, 330.0);
    v.shot("Pédale : le chrono part tout seul.");
    v.pedal(45.0, 88.0);
    v.focus(1.5, 240.0, 190.0);
    v.shot("Ta puissance, et la cible juste en dessous. En vert, tu es dessus.");
    v.pedal(1450.0, 88.0);
    v.focus(1.5, 480.0, 190.0);
    v.shot("5 s avant la fin d'un bloc, le temps passe en jaune et la suite est annoncée. Un bip sonne à 3, 2 et 1 s.")["ms"] = 2600.into();
    for _ in 0..3 {
        v.pedal(1.0, 88.0);
        v.quick(900);
    }
    v.pedal(12.0, 88.0);
    v.wide();
    v.shot("La récupération commence toute seule : rien à toucher.");
});

film!(premiere, Film::new("premiere"), |v| {
    let at = v.pos("Régler ma FTP", 0);
    v.click("La première fois, commence par ta FTP : toutes les puissances en dépendent.", at);
    v.focus(1.4, 600.0, 220.0);
    v.press("Tu ne la connais pas ? Mets 2 fois ton poids en kg : 150 pour 75 kg.", Point::new(790.0, 174.0));
    for t in ["1", "15", "150"] {
        let _ = v.a.update(Msg::Ftp(t.into()));
        v.quick(350);
    }
    v.wide();
    let at = v.pos("Retour", 0);
    v.click("Poids et FC max sont facultatifs. Reviens à l'accueil.", at);
    v.focus(1.6, 1000.0, 200.0);
    v.a.found = vec![(Role::Trainer, Device { id: "1".into(), name: TRAINER.into() })];
    let at = v.pos(&format!("{TRAINER} (Bluetooth)"), 0);
    v.click("Donne un coup de pédale : ton home trainer apparaît à droite. Clique dessus.", at);
    v.a.links[0] = Link::Connected;
    v.a.control = true;
    v.live.power = Some(64.0);
    v.a.found.push((Role::Heart, Device { id: "2".into(), name: STRAP.into() }));
    let at = v.pos(STRAP, 0);
    v.click("Ses watts s'affichent : il est connecté. Fais pareil avec ta ceinture.", at);
    v.a.links[1] = Link::Connected;
    v.live.hr = Some(96.0);
    v.wide();
    v.at = v.pos("Démarrer", 0);
    v.shot("« Démarrer » s'allume : tu es prêt. La prochaine fois, les capteurs se connecteront tout seuls.");
});

film!(test_ftp, Film::ready("test_ftp", 180.0), |v| {
    v.press("Dans le premier menu, choisis « Test FTP ».", Point::new(104.0, 128.0));
    let _ = v.a.update(Msg::Category("Test FTP".into()));
    v.pick("Test FTP : rampe");
    let at = v.pos("Démarrer", 0);
    v.click("Pour une première fois, prends la rampe : il n'y a rien à doser.", at);
    v.pedal(720.0 + 9.0 * 60.0, 90.0);
    v.at = Point::new(590.0, 330.0);
    v.shot("La puissance monte sans cesse. Tiens le plus longtemps possible.");
    v.pedal(8.8 * 60.0, 88.0);
    v.quick(1500);
    v.pedal(4.0, 0.0);
    v.pedal(20.0, 80.0);
    v.shot("Tu lâches ? Arrête de pédaler : le retour au calme commence tout seul.");
    v.pedal(480.0, 80.0);
    v.saved();
    let (_, ftp) = v.ride().estimate().unwrap();
    let at = v.pos(&format!("Utiliser {ftp:.0} W"), 0);
    v.focus(1.3, 500.0, 260.0);
    v.click("Le bilan donne ta FTP. Un clic la met dans tes réglages.", at);
    v.shot("C'est fait : toutes les séances sont réglées sur ta nouvelle FTP.");
});

film!(erg, Film::ready("erg", 200.0), |v| {
    v.pick("Sweet spot 3 × 12");
    let _ = v.a.update(Msg::Start);
    v.pedal(900.0, 88.0);
    v.focus(1.25, 740.0, 220.0);
    v.at = Point::new(1040.0, 330.0);
    v.shot("Le home trainer tient la puissance. Toi, garde une cadence régulière, sans changer de vitesse.");
    v.pedal(5.5, 43.0);
    v.shot("Tu cales ? Sous 50 tr/min pendant 4 s, la résistance est divisée par deux.")["ms"] = 4200.into();
    v.pedal(14.0, 86.0);
    v.shot("Relance la cadence : elle revient en douceur.");
    v.focus(1.5, 560.0, 620.0);
    let at = v.pos("−", 0);
    v.click("Trop dur aujourd'hui ? Baisse l'intensité, 2 % à la fois. Ou la flèche ↓ du clavier.", at);
    for _ in 0..2 {
        v.pedal(1.0, 88.0);
        v.quick(450);
        let _ = v.a.update(Msg::Bias(-0.02));
    }
    v.pedal(10.0, 88.0);
    v.wide();
    v.shot("Toutes les cibles de la séance baissent avec elle.");
});

film!(choisir, Film::ready("choisir", 200.0), |v| {
    v.focus(1.4, 300.0, 250.0);
    v.press("37 séances t'attendent. Filtre par catégorie…", Point::new(104.0, 128.0));
    let _ = v.a.update(Msg::Category("Seuil".into()));
    v.press("… par durée…", Point::new(267.0, 128.0));
    let _ = v.a.update(Msg::Span(Span::Short));
    v.press("… ou trie-les, de la plus facile à la plus dure.", Point::new(246.0, 163.0));
    let _ = v.a.update(Msg::Span(Span::All));
    let _ = v.a.update(Msg::Sort(Sort::Load));
    v.quick(1500);
    v.wide();
    let at = v.pos("Seuil 2 × 20", 0);
    v.click("Clique sur une séance pour la voir en détail.", at);
    v.at = Point::new(620.0, 560.0);
    v.shot("Son profil, sa durée, sa charge, et les puissances calculées pour toi.");
});

film!(creer, Film::ready("creer", 200.0), |v| {
    use crate::editor::{Edit, Field::*};
    // Un vrai enregistrement, dans un dossier à part.
    let folder = root().join("target/manuel/seances");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    v.a.set.seances = Some(folder.clone());
    let at = v.pos("Créer", 0);
    v.focus(1.4, 300.0, 250.0);
    v.click("Pour ta propre séance, clique sur « Créer ».", at);
    v.wide();
    v.at = Point::new(590.0, 420.0);
    v.shot("Tu pars d'un modèle : échauffement, intervalles, retour au calme.");
    v.press("Donne-lui un nom.", Point::new(420.0, 92.0));
    let _ = v.a.update(Msg::Edit(Edit::Name("Mes 6 × 3 minutes".into())));
    v.quick(1500);
    let at = v.pos("fois", 0) - Vector::new(45.0, 0.0);
    v.focus(1.3, 400.0, 500.0);
    v.press("Change ce que tu veux : le nombre de répétitions…", at);
    let _ = v.a.update(Msg::Edit(Edit::Times(1, "6".into())));
    v.quick(1500);
    v.press("… la durée, et la puissance en % de ta FTP. À côté, ce que ça donne pour toi.", at + Vector::new(75.0, 38.0));
    let _ = v.a.update(Msg::Edit(Edit::Set(1, 0, Dur("3:00".into()))));
    v.quick(1000);
    let _ = v.a.update(Msg::Edit(Edit::Set(1, 0, From("110".into()))));
    v.quick(2500);
    v.wide();
    let at = v.pos("Enregistrer", 0);
    v.click("Le profil et la charge suivent. « Enregistrer », et c'est prêt.", at);
    let at = v.pos("Modifier", 0);
    v.click("Pour la retoucher : « Modifier ». Sur une séance fournie, tu modifies une copie.", at);
    // Le même fichier est remplacé ; une saisie non enregistrée demande confirmation.
    for m in [Msg::Edit(Edit::Times(1, "5".into())), Msg::SaveWorkout] {
        let _ = v.a.update(m);
    }
    let files = store::files(&folder);
    assert_eq!(files, [folder.join("Mes 6 × 3 minutes.json")]);
    assert_eq!(workout::load(&files[0]).unwrap().steps.len(), 12);
    assert_eq!(v.a.list[v.a.picked].path.as_ref(), files.first());
    for m in [Msg::Modify, Msg::Edit(Edit::Remove(0, None)), Msg::Leave] {
        let _ = v.a.update(m);
    }
    assert!(v.a.edit.is_some());
    let _ = v.a.update(Msg::Leave);
    assert!(v.a.edit.is_none());
});

film!(fin, Film::ready("fin", 200.0), |v| {
    v.pick("Sweet spot 3 × 12");
    let _ = v.a.update(Msg::Start);
    v.pedal(3500.0, 88.0);
    v.pedal(4.0, 0.0);
    v.at = Point::new(590.0, 330.0);
    v.shot("Arrête de pédaler : la séance se met en pause au bout de 3 s. Repars quand tu veux.");
    let at = v.pos("Terminer", 0);
    v.click("Pour arrêter avant la fin : « Terminer ». Ce bouton n'apparaît qu'à l'arrêt.", at);
    v.saved();
    v.at = Point::new(590.0, 420.0);
    v.shot("Le bilan : temps, charge, puissance, cardio, cadence.");
    let at = v.pos("Ouvrir le dossier", 0);
    v.focus(1.3, 400.0, 640.0);
    v.press("« Ouvrir le dossier », puis « activites » : c'est le fichier à donner à Strava ou à Garmin Connect.", at);
});

film!(importer, Film::ready("importer", 200.0), |v| {
    let at = v.pos("Importer", 0);
    v.focus(1.4, 300.0, 250.0);
    v.press("On t'a envoyé une séance ? Clique sur « Importer », et choisis le fichier.", at);
    let w = r#"{"nom":"Mardi du club","description":"Trois fois huit minutes au seuil, en relances.","blocs":[
        {"type":"rampe","duree":"10:00","de":45,"a":75},
        {"type":"repeter","fois":3,"blocs":[{"type":"bloc","duree":"8:00","puissance":98,"cadence":92},{"type":"bloc","duree":"4:00","puissance":55}]},
        {"type":"rampe","duree":"8:00","de":60,"a":40}]}"#;
    v.a.list.insert(0, Entry { path: Some("club.json".into()), workout: workout::parse_json(w) });
    v.a.picked = 0;
    v.at = v.pos("Mardi du club", 0);
    v.shot("Elle arrive en tête de liste, dans « Mes séances ».");
    v.wide();
    v.at = Point::new(620.0, 560.0);
    v.shot("Les puissances sont les tiennes : chacun fait la même séance, à son niveau.");
});

film!(diagnostic, Film::ready("diagnostic", 200.0), |v| {
    let at = v.pos("Diagnostic", 0);
    v.press("Un souci ? Ouvre « Diagnostic ».", at);
    v.a.diag = Some(demo_diag());
    v.a.links = [Link::None, Link::None, Link::None];
    v.at = Point::new(590.0, 560.0);
    v.shot("Attends quelques secondes : tout ce qui est à portée s'affiche, avec ses mesures.");
    let at = v.pos("Créer un fichier à envoyer", 0);
    v.focus(1.3, 800.0, 200.0);
    v.press("Clique sur « Créer un fichier à envoyer ».", at);
    v.a.report = Some(r"Fichier créé : C:\Users\toi\Documents\SimplyHomeRide\diagnostic_2026-12-22_18h30.txt. Joins-le à un message.".into());
    v.wide();
    v.at = at + Vector::new(-500.0, 90.0);
    v.shot("Le fichier est prêt, et son dossier s'ouvre. Envoie-le à la personne qui t'aide.");
});

/// Images du README.
#[test]
#[ignore = "écrit les images de docs/captures"]
fn captures() {
    let write = |v: &mut Film, name: &str| {
        let img = v.render(name);
        let half = image::imageops::resize(&img, img.width() / 2, img.height() / 2, image::imageops::FilterType::Triangle);
        save(&half, None, &root().join(format!("docs/captures/{name}.png")));
    };
    let mut v = Film::ready("captures", 250.0);
    v.a.set.weight = Some(72.0);
    v.at = Point::new(620.0, 640.0);
    v.a.demo = true;
    v.a.links = [Link::Connected, Link::Connected, Link::Connected];
    v.pick("Sweet spot 3 × 12");
    write(&mut v, "accueil");
    (v.a.demo, v.a.links) = (false, [Link::None, Link::None, Link::None]);
    v.a.diag = Some(demo_diag());
    write(&mut v, "diagnostic");
}
