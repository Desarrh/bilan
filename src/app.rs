//! État de la fenêtre, chargement en arrière-plan, commandes et menu. Le dessin de la page
//! (maquette « Relevé ») est dans `releve.rs`.

use crate::constats::un;
use crate::modele::{Semaine, lundi_de};
use crate::sources::{git, jeu, memoire, sport};
use chrono::{Duration, Local, NaiveDate};
use egui::{RichText, Ui};
use serde::{Deserialize, Serialize};
use socle::i18n::{self, txt};
use socle::icons::Icon;
use socle::theme::{self, Apparence, Habillage, ModeAccent, ModeTheme, Retour, identite};
use socle::tr;
use socle::ui::raccourcis::{Entree, Raccourci};
use socle::ui::{Command, Toasts};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

pub const ANCIEN: &str = "Bilan";
pub const NOUVEAU: &str = "Recap";
static NOM: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

fn renommage_force() -> bool {
    std::env::var_os("SOCLE_RENOMMAGE").is_some_and(|v| v == "1")
}

/// Tout au début de `main` : déplace les données de l'ancien nom Bilan (hors mode test, sauf
/// `SOCLE_RENOMMAGE=1`). Le nom renvoyé sert à tout pendant la session.
pub fn init_nom() -> &'static str {
    *NOM.get_or_init(|| if !socle::testmode::enabled() || renommage_force() { socle::instance::renommage(ANCIEN, NOUVEAU) } else { NOUVEAU })
}

/// Recap (Bilan si l'ancien tourne encore ou si la copie a échoué).
pub fn nom() -> &'static str {
    NOM.get().copied().unwrap_or(NOUVEAU)
}
const SEMAINES: usize = 12;

pub static UPDATER: socle::update::Updater = socle::update::Updater {
    repo: "Desarrh/recap",
    current: env!("CARGO_PKG_VERSION"),
    asset_suffix: "windows-x64.zip",
    exe_name: None,
};

/// Dossier des réglages et des fichiers de Recap : `RecapTest` en mode test (règle n° 0 :
/// jamais les vrais réglages ni les vraies photos de jeu pendant les tests).
pub fn dossier() -> &'static str {
    if socle::testmode::enabled() && !renommage_force() { "RecapTest" } else { nom() }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    /// Ancien thème (≤ 0.2.1), converti une fois en `apparence.theme`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dark: Option<bool>,
    /// "fr", "en", ou "" = la langue de Windows.
    pub langue: String,
    /// Tâche planifiée d'ouverture du lundi (désactivée par défaut).
    pub auto: bool,
    pub auteur: String,
    pub racines: Vec<String>,
    pub exclure: Vec<String>,
    pub memoire_exe: Option<String>,
    /// Lundi (AAAA-MM-JJ) du dernier bilan complet affiché.
    pub dernier_vu: Option<String>,
    pub window: Option<(f32, f32)>,
    pub last_update_check: u64,
    /// Fond d'image, verre, accent, thème (socle v0.2).
    pub apparence: Apparence,
    /// Raccourcis modifiés (id → texte de `Raccourci::texte`, `None` = aucun) ; absent = défaut.
    pub raccourcis: std::collections::BTreeMap<String, Option<String>>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            dark: None,
            langue: String::new(),
            auto: false,
            auteur: "Desarrh".into(),
            racines: vec![r"C:\Dev".into()],
            exclure: vec!["godot".into()],
            memoire_exe: None,
            dernier_vu: None,
            window: None,
            last_update_check: 0,
            // Le vert de Bilan plutôt qu'une couleur tirée de l'image : les barres de la semaine affichée le portent.
            apparence: Apparence { accent: ModeAccent::Appli, ..Apparence::default() },
            raccourcis: Default::default(),
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        socle::settings::load(dossier())
    }

    /// Ancien thème converti une fois ; vrai s'il faut enregistrer.
    fn convertir_theme(&mut self) -> bool {
        let Some(d) = self.dark.take() else { return false };
        self.apparence.theme.get_or_insert(if d { ModeTheme::Sombre } else { ModeTheme::Clair });
        true
    }
}

/// Ce que l'on sait des sources lues (colonne « Sources » et en-tête).
#[derive(Clone, Default)]
pub struct Infos {
    /// Dépôts git lus.
    pub depots: usize,
    /// Dossier d'Ultimate présent.
    pub jeu: bool,
    /// Nom de l'export sport lu.
    pub sport: Option<String>,
    /// Nom de l'exe de Mémoire appelé.
    pub memoire: Option<String>,
}

/// Lundi de la dernière semaine terminée.
pub fn derniere_semaine() -> NaiveDate {
    lundi_de(Local::now().date_naive()) - Duration::days(7)
}

pub fn photos_jeu() -> PathBuf {
    socle::paths::config_dir(dossier()).join("jeu-photos.json")
}

fn nom_fichier(p: &std::path::Path) -> Option<String> {
    p.file_name().map(|n| n.to_string_lossy().into_owned())
}

/// Rassemble toutes les sources (appelé hors du fil de l'interface).
pub fn charger(s: &Settings) -> (Vec<Semaine>, Infos) {
    let courant = lundi_de(Local::now().date_naive());
    let lundis: Vec<NaiveDate> = (0..SEMAINES).rev().map(|k| courant - Duration::days(7 * k as i64)).collect();
    if socle::testmode::enabled() {
        return crate::demo::semaines(&lundis);
    }
    let ult = jeu::dossier_ultimate();
    jeu::photographier(&ult, &photos_jeu(), Local::now().date_naive());
    let mexe = memoire::trouver(s.memoire_exe.as_deref());
    let fsport = sport::trouver(&sport::dossiers());
    let r = git::Reglages { racines: &s.racines, auteur: &s.auteur, exclure: &s.exclure };
    let ((d, depots), j, sp, m) = std::thread::scope(|t| {
        let d = t.spawn(|| git::charger(&lundis, &r));
        let j = t.spawn(|| jeu::charger(&lundis, &ult, &photos_jeu()));
        let sp = t.spawn(|| sport::charger(&lundis, fsport.as_deref()));
        let m = t.spawn(|| memoire::charger(&lundis, mexe.as_deref()));
        (d.join().unwrap_or_default(), j.join().unwrap_or_default(), sp.join().unwrap_or_default(), m.join().unwrap_or_default())
    });
    // Prépare `--resume` : la semaine écoulée est l'avant-dernière.
    ecrire_cache(&cache_dev(), lundis[SEMAINES - 2], d.get(SEMAINES - 2).cloned().flatten());
    ecrire_cache(&cache_semaine(), lundis[SEMAINES - 1], d.get(SEMAINES - 1).cloned().flatten());
    let infos = Infos { depots, jeu: ult.is_dir(), sport: fsport.as_deref().and_then(nom_fichier), memoire: mexe.as_deref().and_then(nom_fichier) };
    let v = lundis
        .iter()
        .enumerate()
        .map(|(i, l)| Semaine {
            lundi: *l,
            dev: d.get(i).cloned().flatten(),
            jeu: j.get(i).cloned().flatten(),
            sport: sp.get(i).cloned().flatten(),
            memoire: m.get(i).cloned().flatten(),
        })
        .collect();
    (v, infos)
}

/// `Bilan.exe --resume` : une ligne sur la semaine écoulée, sans fenêtre (pour le Lanceur).
/// Lecture seule : ni photo du temps de jeu, ni appel à Mémoire (trop lent pour ce résumé).
pub fn resume(s: &Settings) -> String {
    let lundis = [derniere_semaine()];
    let ult = jeu::dossier_ultimate();
    let fsport = sport::trouver(&sport::dossiers());
    let r = git::Reglages { racines: &s.racines, auteur: &s.auteur, exclure: &s.exclure };
    let (d, j, sp) = std::thread::scope(|t| {
        // git est la seule source lente : une semaine terminée ne bouge plus, son total est mis en cache.
        let d = t.spawn(|| match lire_cache(&cache_dev(), lundis[0]) {
            Some(c) => vec![Some(c)],
            None => {
                let d = git::charger(&lundis, &r).0;
                ecrire_cache(&cache_dev(), lundis[0], d.first().cloned().flatten());
                d
            }
        });
        let j = t.spawn(|| jeu::charger(&lundis, &ult, &photos_jeu()));
        let sp = t.spawn(|| sport::charger(&lundis, fsport.as_deref()));
        (d.join().unwrap_or_default(), j.join().unwrap_or_default(), sp.join().unwrap_or_default())
    });
    let mut parts = Vec::new();
    if let Some(j) = j.into_iter().next().flatten() {
        parts.push(tr!("{h} h de jeu (estimé)", h = un(j.minutes as f64 / 60.0)));
    }
    if let Some(d) = d.into_iter().next().flatten() {
        parts.push(tr!("{n} commit|{n} commits", n = d.commits));
    }
    if let Some(sp) = sp.into_iter().next().flatten() {
        parts.push(tr!("{n} séance|{n} séances", n = sp.seances));
    }
    if parts.is_empty() { tr!("Semaine : aucune donnée").into() } else { tr!("Semaine : {liste}", liste = parts.join(", ")) }
}

/// `Bilan.exe --chiffres` (contrat Centre → Bilan → Lanceur, v2) : lignes `clé<TAB>valeur`,
/// `ecran` (minutes de présence d'aujourd'hui, écrites par le Centre), `jeu` (minutes
/// d'aujourd'hui), `commits` (semaine en cours) ; une ligne absente = inconnu. Lecture seule.
pub fn chiffres() -> String {
    let jour = Local::now().date_naive();
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default();
    let mut out = String::new();
    // Control (anciennement Centre) d'abord, puis l'ancien dossier
    let tsv = ["Control", "Centre"].iter().find_map(|d| std::fs::read_to_string(base.join(d).join("presence.tsv")).ok()).unwrap_or_default();
    if let Some(m) = presence(&tsv, jour) {
        out.push_str(&format!("ecran\t{m}\n"));
    }
    if let Some(m) = jeu::du_jour(&jeu::dossier_ultimate(), &photos_jeu(), jour) {
        out.push_str(&format!("jeu\t{m}\n"));
    }
    // git est trop lent pour 300 ms : le total de la semaine vient d'un cache, rafraîchi en
    // arrière-plan (`--commits`, sans fenêtre, priorité basse) s'il a plus de 10 minutes.
    let lundi = lundi_de(jour);
    if let Some(d) = lire_cache(&cache_semaine(), lundi) {
        out.push_str(&format!("commits\t{}\n", d.commits));
    }
    let vieux = std::fs::metadata(cache_semaine()).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_none_or(|a| a.as_secs() > 600);
    if vieux {
        if let Ok(exe) = std::env::current_exe() {
            use std::os::windows::process::CommandExt;
            const SANS_FENETRE_PRIORITE_BASSE: u32 = 0x0800_0000 | 0x0000_4000;
            let _ = std::process::Command::new(exe).arg("--commits").creation_flags(SANS_FENETRE_PRIORITE_BASSE).spawn();
        }
    }
    out
}

/// `Bilan.exe --commits` : recompte les commits de la semaine en cours pour `--chiffres`.
pub fn compter_commits(s: &Settings) {
    let lundi = lundi_de(Local::now().date_naive());
    let r = git::Reglages { racines: &s.racines, auteur: &s.auteur, exclure: &s.exclure };
    ecrire_cache(&cache_semaine(), lundi, git::charger(&[lundi], &r).0.into_iter().next().flatten());
}

/// Minutes du jour dans presence.tsv du Centre (`AAAA-MM-JJ<TAB>minutes` par ligne).
fn presence(tsv: &str, jour: NaiveDate) -> Option<u32> {
    let j = jour.to_string();
    tsv.lines().rev().find_map(|l| {
        let (d, m) = l.trim().split_once('\t')?;
        (d == j).then(|| m.trim().parse().ok()).flatten()
    })
}

/// `Bilan.exe --photo` : photo du temps de jeu du jour (lancé par le Centre), en silence.
pub fn photo() {
    jeu::photographier(&jeu::dossier_ultimate(), &photos_jeu(), Local::now().date_naive());
}

#[derive(Serialize, Deserialize)]
struct CacheDev {
    lundi: String,
    commits: u32,
}

/// Commits de la semaine écoulée (`--resume`).
fn cache_dev() -> PathBuf {
    socle::paths::config_dir(dossier()).join("resume-dev.json")
}

/// Commits de la semaine en cours (`--chiffres`).
fn cache_semaine() -> PathBuf {
    socle::paths::config_dir(dossier()).join("chiffres-commits.json")
}

fn lire_cache(f: &std::path::Path, lundi: NaiveDate) -> Option<crate::modele::Dev> {
    let c: CacheDev = serde_json::from_slice(&std::fs::read(f).ok()?).ok()?;
    (c.lundi == lundi.to_string()).then(|| crate::modele::Dev { commits: c.commits, ..Default::default() })
}

fn ecrire_cache(f: &std::path::Path, lundi: NaiveDate, d: Option<crate::modele::Dev>) {
    // Pas de cache d'un échec (git absent un instant) : il resterait faux toute la semaine.
    let Some(d) = d else { return };
    let c = CacheDev { lundi: lundi.to_string(), commits: d.commits };
    if let Ok(b) = serde_json::to_vec(&c) {
        let _ = socle::paths::write_atomic(f, &b);
    }
}

enum Msg {
    Charge(Vec<Semaine>, Infos, u128),
    Maj(Option<socle::update::Release>),
    Installe(Result<(), String>),
}

pub struct App {
    pub ctx: egui::Context,
    pub s: Settings,
    /// Fond, verre, accent et thème ; `composer` remplit le tampon avant le rendu d'egui.
    pub hab: Habillage,
    saver: socle::settings::Saver,
    pub semaines: Vec<Semaine>,
    /// Semaine affichée (index dans `semaines`).
    pub i: usize,
    pub charge: bool,
    pub ms: u128,
    pub infos: Infos,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    toasts: Toasts,
    palette: socle::ui::Palette,
    aide: bool,
    apparence: bool,
    /// Fenêtre « Raccourcis » (éditeur) et liste en vigueur.
    edit_rac: bool,
    rac: Vec<Entree>,
    maj: Option<socle::update::Release>,
    pub quitter: bool,
}

impl App {
    pub fn new(ctx: &egui::Context, mut s: Settings) -> Self {
        theme::install_fonts_with(ctx, theme::FontOptions { bold: true, ..Default::default() });
        let converti = s.convertir_theme();
        let mut hab = Habillage::new(ctx, identite::BILAN, s.apparence.clone(), theme::system_dark(ctx));
        if socle::testmode::enabled() {
            hab.set_dossier_cache("RecapTest");
            let d = std::env::temp_dir().join("RecapTest");
            hab.set_dossier_socle(d.join("Socle"));
            hab.set_fichier_centre(d.join("niveau-ecran.txt"));
        } else if nom() != NOUVEAU {
            // ancien nom gardé pour cette session (Bilan tourne encore ou copie échouée)
            hab.set_dossier_cache(nom());
        }
        let rac = raccourcis(&s);
        let (tx, rx) = channel();
        let mut app = App {
            ctx: ctx.clone(),
            s,
            hab,
            saver: socle::settings::Saver::new(std::time::Duration::from_millis(500)),
            semaines: Vec::new(),
            i: 0,
            charge: false,
            ms: 0,
            infos: Infos::default(),
            tx,
            rx,
            toasts: Toasts::default(),
            palette: socle::ui::Palette::default(),
            aide: false,
            apparence: false,
            edit_rac: false,
            rac,
            maj: None,
            quitter: false,
        };
        if converti {
            app.saver.touch();
        }
        if let Some(msg) = socle::crash::pending_toast(nom(), "Recap") {
            app.toasts.error(msg);
        }
        app.recharger();
        if socle::update::due(app.s.last_update_check) && !socle::testmode::enabled() {
            app.s.last_update_check = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            app.saver.touch();
            let (tx, c) = (app.tx.clone(), ctx.clone());
            std::thread::spawn(move || {
                let _ = tx.send(Msg::Maj(UPDATER.check().ok().flatten()));
                c.request_repaint();
            });
        }
        // essais : `BILAN_PALETTE=1` (mode test) ouvre la palette Ctrl+K pour la capture
        if socle::testmode::enabled() && std::env::var_os("BILAN_PALETTE").is_some() {
            app.palette.open();
        }
        // `BILAN_APPARENCE=1` (mode test) ouvre l'onglet Apparence, `BILAN_RACCOURCIS=1` l'éditeur
        if socle::testmode::enabled() {
            app.apparence = std::env::var_os("BILAN_APPARENCE").is_some();
            app.edit_rac = std::env::var_os("BILAN_RACCOURCIS").is_some();
        }
        app
    }

    fn recharger(&mut self) {
        let (tx, c, s) = (self.tx.clone(), self.ctx.clone(), self.s.clone());
        std::thread::spawn(move || {
            let t = std::time::Instant::now();
            let (v, infos) = std::panic::catch_unwind(|| charger(&s)).unwrap_or_default();
            let _ = tx.send(Msg::Charge(v, infos, t.elapsed().as_millis()));
            c.request_repaint();
        });
    }

    pub fn tick(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Charge(v, infos, ms) => {
                    // Garde la même semaine à l'écran, même si la liste a glissé (rechargement un lundi).
                    let cible = self.semaines.get(self.i).map_or_else(derniere_semaine, |w| w.lundi);
                    self.i = v.iter().position(|w| w.lundi == cible).unwrap_or(v.len().saturating_sub(1));
                    self.semaines = v;
                    self.infos = infos;
                    self.charge = true;
                    self.ms = ms;
                }
                Msg::Maj(r) => {
                    if let Some(r) = &r {
                        self.toasts.info(tr!("Recap {v} est disponible (menu ⋯)", v = r.version));
                    }
                    self.maj = r;
                }
                Msg::Installe(Err(e)) => self.toasts.error(tr!(txt::MAJ_IMPOSSIBLE, e = e)),
                Msg::Installe(Ok(())) => self.quitter = true,
            }
        }
        // Le bilan de la semaine écoulée est « vu » dès qu'il est affiché.
        if let Some(w) = self.semaines.get(self.i) {
            let l = w.lundi.to_string();
            if w.lundi == derniere_semaine() && self.s.dernier_vu.as_deref() != Some(&l) {
                self.s.dernier_vu = Some(l);
                self.saver.touch();
            }
        }
        if self.hab.modifie() {
            self.s.apparence = self.hab.apparence.clone();
            self.saver.touch();
        }
        if let Some(d) = self.saver.tick(dossier(), &self.s) {
            self.ctx.request_repaint_after(d);
        }
        if let Some(e) = self.saver.take_error() {
            self.toasts.error(tr!(txt::REGLAGES_ERREUR, e = e));
        }
    }

    pub fn pret(&self) -> bool {
        self.charge
    }

    pub fn flush(&mut self, size: Option<(f32, f32)>) {
        if size.is_some() {
            self.s.window = size;
        }
        let _ = self.saver.flush(dossier(), &self.s);
    }

    fn set_auto(&mut self, on: bool) {
        let r = if on { crate::tache::activer() } else { crate::tache::desactiver() };
        match r {
            Ok(()) => {
                self.s.auto = on;
                self.saver.touch();
                self.toasts.ok(if on { tr!("Recap s'ouvrira le lundi") } else { tr!("Ouverture du lundi désactivée") });
            }
            Err(e) if !on => {
                // La tâche n'existait déjà plus : le réglage suit quand même.
                self.s.auto = false;
                self.saver.touch();
                self.toasts.info(e);
            }
            Err(e) => self.toasts.error(e),
        }
    }

    /// Touches en vigueur d'un raccourci réglable (texte affiché), vide s'il n'y en a pas.
    pub fn touches(&self, id: &str) -> String {
        self.rac.iter().find(|e| e.id == id).and_then(|e| e.raccourci).map_or(String::new(), |r| i18n::keys(&r.texte()))
    }

    fn commandes(&self) -> Vec<Command> {
        let mut v = vec![
            Command::new("prec", tr!("Semaine précédente")).keys(self.touches("prec")).icon(Icon::ArrowLeft),
            Command::new("suiv", tr!("Semaine suivante")).keys(self.touches("suiv")).icon(Icon::ArrowRight),
            Command::new("recharger", tr!("Recharger les données")).keys(self.touches("recharger")).icon(Icon::Refresh),
            Command::new("raccourcis", tr!("Modifier les raccourcis")).icon(Icon::Keyboard),
            Command::new("theme", tr!("Basculer le thème clair / sombre")).icon(if self.hab.sombre() { Icon::Sun } else { Icon::Moon }),
            Command::new("auto", if self.s.auto { tr!("Ne plus ouvrir Recap le lundi") } else { tr!("Ouvrir Recap chaque lundi") }).icon(Icon::Clock),
            Command::new("sport", tr!("Ouvrir le dossier d'export sport")).icon(Icon::Folder),
            Command::new("maj", tr!("Installer la mise à jour")).icon(Icon::Download).enabled(self.maj.is_some()),
            Command::new("palette", tr!("Palette de commandes")).keys("Ctrl+K").icon(Icon::Command),
            Command::new("aide", tr!("Raccourcis")).keys("F1").icon(Icon::Help),
        ];
        v.extend(self.hab.commandes());
        v.extend(i18n::commands());
        v
    }

    pub fn lancer(&mut self, id: &str) {
        match self.hab.executer(&self.ctx.clone(), id) {
            Some(Retour::OuvrirApparence) => {
                self.apparence = true;
                return;
            }
            Some(Retour::Fait) => return,
            None => {}
        }
        // Choix de la langue (menu ⋯ ou Ctrl+K) ; un code vide = suivre Windows.
        if let Some(code) = id.strip_prefix(i18n::COMMAND) {
            i18n::set(code);
            self.s.langue = code.into();
            self.saver.touch();
            return;
        }
        if let Some(i) = id.strip_prefix("semaine.").and_then(|i| i.parse::<usize>().ok()) {
            self.i = i.min(self.semaines.len().saturating_sub(1));
            return;
        }
        match id {
            "prec" => self.i = self.i.saturating_sub(1),
            "suiv" => self.i = (self.i + 1).min(self.semaines.len().saturating_sub(1)),
            "recharger" => self.recharger(),
            "theme" => {
                let m = if self.hab.sombre() { ModeTheme::Clair } else { ModeTheme::Sombre };
                self.hab.set_mode_theme(&self.ctx.clone(), m);
            }
            "auto" => self.set_auto(!self.s.auto),
            "sport" => {
                let d = socle::paths::config_dir(dossier()).join("sport");
                let _ = std::fs::create_dir_all(&d);
                let _ = std::process::Command::new("explorer.exe").arg(&d).spawn();
            }
            "maj" => {
                if let Some(r) = self.maj.clone() {
                    self.toasts.info(tr!("Téléchargement de la mise à jour…"));
                    let (tx, c) = (self.tx.clone(), self.ctx.clone());
                    std::thread::spawn(move || {
                        let res = UPDATER.install(&r, &|_| {}).and_then(|exe| socle::update::relaunch(&exe));
                        let _ = tx.send(Msg::Installe(res));
                        c.request_repaint();
                    });
                }
            }
            "palette" => self.palette.open(),
            "aide" => self.aide = true,
            "raccourcis" => self.edit_rac = true,
            _ => {}
        }
    }

    pub fn handle_keys(&mut self) {
        let ctx = self.ctx.clone();
        if self.palette.handle_shortcut(&ctx) || self.palette.is_open() || self.aide {
            return;
        }
        // Pendant la saisie d'un raccourci, l'éditeur prend les touches.
        if !self.edit_rac {
            let appuyes: Vec<String> = self.rac.iter().filter(|e| e.raccourci.is_some_and(|r| r.appuye(&ctx))).map(|e| e.id.clone()).collect();
            for id in appuyes {
                self.lancer(&id);
            }
        }
        let k = |key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
        if k(egui::Key::F1) {
            self.aide = true;
        }
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        let ctx = self.ctx.clone();
        self.hab.debut(&ctx);
        // Une image déposée sur la fenêtre devient le fond (déposer n'a pas d'autre sens dans Bilan).
        if !self.apparence {
            self.hab.gerer_depot(&ctx);
        }
        let p = *self.hab.palette();
        let cmds = self.commandes();
        let mut faire = crate::releve::page(ui, self);

        if let Some(plus) = faire.plus.take() {
            egui::Popup::menu(&plus).show(|ui| self.menu(ui, &mut faire.id));
        }

        if self.apparence {
            let mut ouvert = true;
            // Deux colonnes (fond | texte, disposition, nuit, thèmes) : une seule dépasse la fenêtre.
            let l = 360.0 * self.hab.apparence.taille_texte.max(1.0);
            egui::Window::new(tr!("Apparence")).open(&mut ouvert).collapsible(false).resizable(false).show(&ctx, |ui| {
                {
                    ui.horizontal_top(|ui| {
                        let a = ui.vertical(|ui| {
                            ui.set_width(l);
                            self.hab.reglages_fond(ui)
                        });
                        ui.separator();
                        let b = ui.vertical(|ui| {
                            ui.set_width(l);
                            self.hab.reglages_perso(ui)
                        });
                        if a.inner | b.inner {
                            self.s.apparence = self.hab.apparence.clone();
                            self.saver.touch();
                        }
                    });
                }
            });
            self.apparence = ouvert;
        }

        if self.edit_rac {
            let mut ouvert = true;
            egui::Window::new(tr!("Raccourcis")).open(&mut ouvert).collapsible(false).resizable(false).show(&ctx, |ui| {
                if let Some(i) = socle::ui::raccourcis::editeur(ui, &p, egui::Id::unique("bilan-rac"), "Recap", &mut self.rac) {
                    let e = &self.rac[i];
                    if e.raccourci == e.defaut {
                        self.s.raccourcis.remove(&e.id);
                    } else {
                        self.s.raccourcis.insert(e.id.clone(), e.raccourci.map(|r| r.texte()));
                    }
                    self.saver.touch();
                }
            });
            self.edit_rac = ouvert;
        }

        self.toasts.ui(ui, &p);
        if let Some(id) = self.palette.show(&ctx, &p, &cmds) {
            faire.id = Some(id);
        }
        socle::ui::help_window(&ctx, &p, &mut self.aide, &cmds);
        if let Some(id) = faire.id {
            self.lancer(&id);
        }
    }

    /// Menu ⋯ : les réglages de Bilan.
    fn menu(&self, ui: &mut Ui, faire: &mut Option<String>) {
        let p = *self.hab.palette();
        let mut auto = self.s.auto;
        if ui.checkbox(&mut auto, tr!("Ouvrir Recap chaque lundi")).changed() {
            *faire = Some("auto".into());
        }
        if ui.button(tr!("Dossier d'export sport…")).clicked() {
            *faire = Some("sport".into());
        }
        if ui.button(tr!("Apparence…")).clicked() {
            *faire = Some("apparence.ouvrir".into());
        }
        if ui.button(tr!("Raccourcis…")).clicked() {
            *faire = Some("raccourcis".into());
        }
        if let Some(r) = &self.maj {
            if ui.button(tr!("Mettre à jour vers {v}", v = r.version)).clicked() {
                *faire = Some("maj".into());
            }
        }
        ui.menu_button(tr!(txt::LANGUE), |ui| {
            for (code, nom) in std::iter::once(("", tr!(txt::AUTO))).chain(i18n::languages()) {
                if ui.selectable_label(self.s.langue == code, nom).clicked() {
                    *faire = Some(format!("{}{code}", i18n::COMMAND));
                }
            }
        });
        ui.separator();
        ui.label(RichText::new(tr!(txt::VERSIONS, app = "Recap", v = env!("CARGO_PKG_VERSION"), s = socle::VERSION)).size(theme::taille::META).color(p.muted));
    }
}

/// Raccourcis réglables (←, →, F5 par défaut), avec ceux que l'utilisateur a changés.
fn raccourcis(s: &Settings) -> Vec<Entree> {
    let mut v = vec![
        Entree::new("prec", tr!("Semaine précédente"), Raccourci::lire("←")),
        Entree::new("suiv", tr!("Semaine suivante"), Raccourci::lire("→")),
        Entree::new("recharger", tr!("Recharger les données"), Raccourci::lire("F5")),
    ];
    for e in &mut v {
        if let Some(t) = s.raccourcis.get(&e.id) {
            e.raccourci = t.as_deref().and_then(Raccourci::lire);
        }
    }
    v
}

pub const MOIS: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];

/// « 30 novembre – 6 décembre 2026 ».
pub fn dates_semaine(l: NaiveDate) -> String {
    use chrono::Datelike;
    let f = l + Duration::days(6);
    let m = |d: NaiveDate| i18n::tr(MOIS[d.month0() as usize]);
    if l.month() == f.month() {
        tr!("{a} – {b} {mois} {an}", a = l.day(), b = f.day(), mois = m(f), an = f.year())
    } else {
        tr!("{a} {m1} – {b} {m2} {an}", a = l.day(), m1 = m(l), b = f.day(), m2 = m(f), an = f.year())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presence_du_jour() {
        let j = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
        assert_eq!(presence("2026-12-10\t300\n2026-12-11\t312\n", j), Some(312));
        assert_eq!(presence("2026-12-10\t300\n", j), None);
        assert_eq!(presence("", j), None);
    }

    #[test]
    fn raccourcis_relus() {
        let mut s = Settings::default();
        assert_eq!(raccourcis(&s)[0].raccourci.map(|r| r.texte()).as_deref(), Some("←"));
        s.raccourcis.insert("recharger".into(), Some("Ctrl+R".into()));
        s.raccourcis.insert("suiv".into(), None);
        let v = raccourcis(&s);
        assert_eq!(v[2].raccourci.map(|r| r.texte()).as_deref(), Some("Ctrl+R"));
        assert_eq!(v[1].raccourci, None);
    }

    #[test]
    fn ancien_theme_converti() {
        let mut s: Settings = serde_json::from_str(r#"{"dark":true,"auteur":"x"}"#).unwrap();
        assert!(s.convertir_theme());
        assert_eq!(s.apparence.theme, Some(ModeTheme::Sombre));
        assert!(!serde_json::to_string(&s).unwrap().contains("\"dark\""));
        // Réglages d'avant l'habillage : accent de Bilan, thème de Windows.
        let s: Settings = serde_json::from_str(r#"{"dark":null}"#).unwrap();
        assert_eq!((s.apparence.accent, s.apparence.theme), (ModeAccent::Appli, None));
    }
}

#[cfg(test)]
mod tests_renommage {
    /// Faux profil : `%APPDATA%\Bilan` et `%LOCALAPPDATA%\Bilan` → Recap, ancien en `.migre`.
    #[test]
    fn migration_bilan_vers_recap() {
        let t = std::env::temp_dir().join(format!("recap-migration-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let (roam, local) = (t.join("Roaming"), t.join("Local"));
        std::fs::create_dir_all(roam.join(super::ANCIEN).join("sport")).unwrap();
        std::fs::create_dir_all(local.join(super::ANCIEN)).unwrap();
        std::fs::write(roam.join(super::ANCIEN).join("settings.json"), b"{}").unwrap();
        std::fs::write(roam.join(super::ANCIEN).join("sport").join("s.json"), b"[1]").unwrap();
        std::fs::write(local.join(super::ANCIEN).join("c.bin"), b"c").unwrap();
        let m = socle::paths::migrer_dans(&[roam.clone(), local.clone()], super::ANCIEN, super::NOUVEAU);
        assert!(!matches!(m, socle::paths::Migration::Echec(_)));
        assert_eq!(std::fs::read(roam.join("Recap").join("sport").join("s.json")).unwrap(), b"[1]");
        assert_eq!(std::fs::read(roam.join("Recap").join("settings.json")).unwrap(), b"{}");
        assert_eq!(std::fs::read(local.join("Recap").join("c.bin")).unwrap(), b"c");
        assert!(roam.join("Bilan.migre").is_dir() && local.join("Bilan.migre").is_dir() && !roam.join("Bilan").exists());
        let _ = std::fs::remove_dir_all(&t);
    }
}
