//! Page « Relevé » (maquette B du socle, examples/maquettes_bilan.rs) : 12 semaines côte à côte.
//! Tableau des semaines à gauche (verre 1) ; à droite (verre 2), trois séries alignées sur le même
//! axe des semaines, le croisement jeu × sport en nuage de points et les constats de la semaine.
//! Coordonnées en points, mêmes nombres que la maquette (1280 × 800 points).

use crate::app::{App, Infos, dates_semaine, derniere_semaine};
use crate::constats::{constats, moyenne, separer, un};
use crate::modele::Semaine;
use chrono::{Datelike, NaiveDate};
use egui::text::{LayoutJob, TextFormat};
use egui::{Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use socle::i18n::tr;
use socle::icons::{self, Icon};
use socle::theme::{self, Habillage, Palette, anim};
use socle::tr;

/// Ce que la page demande à l'appli.
#[derive(Default)]
pub struct Faire {
    pub id: Option<String>,
    /// Bouton ⋯ (le menu est ouvert par l'appli).
    pub plus: Option<Response>,
}

// ---------------------------------------------------------------------------------------------
// Petits outils de dessin (ceux de la maquette)
// ---------------------------------------------------------------------------------------------

fn f(t: f32) -> FontId {
    FontId::proportional(t)
}
fn fb(t: f32) -> FontId {
    FontId::new(t, theme::bold())
}
fn cr(r: f32) -> CornerRadius {
    CornerRadius::same(r as u8)
}
fn texte(ui: &Ui, pos: Pos2, al: Align2, s: &str, font: FontId, c: Color32) -> Rect {
    ui.painter().text(pos, al, s, font, c)
}
fn filet(ui: &Ui, a: Pos2, b: Pos2, c: Color32) {
    ui.painter().line_segment([a, b], Stroke::new(1.0, c));
}
fn pointilles(ui: &Ui, a: Pos2, b: Pos2, c: Color32) {
    ui.painter().extend(Shape::dashed_line(&[a, b], Stroke::new(1.0, c), 3.0, 3.0));
}
fn icone(ui: &Ui, c: Pos2, t: f32, ic: Icon, col: Color32) {
    icons::paint(ui.painter(), Rect::from_center_size(c, vec2(t, t)), ic, col);
}

/// Mesures de la page selon l'apparence : `k` = taille du texte (au moins 1 : les positions
/// suivent un texte agrandi, jamais rétréci), `d` = densité, `r` = rayon des panneaux (12 si
/// l'utilisateur n'a rien choisi, comme la maquette). Tout vaut 1 / 12 sans personnalisation.
#[derive(Clone, Copy)]
struct Mise {
    k: f32,
    d: f32,
    r: f32,
}

impl Mise {
    fn de(hab: &Habillage) -> Mise {
        Mise { k: hab.apparence.taille_texte.max(1.0), d: hab.densite(), r: hab.apparence.arrondi.map_or(12.0, f32::from) }
    }
    /// Rayon des petits éléments (boutons, lignes) : moitié de celui des panneaux.
    fn petit(self) -> f32 {
        (self.r / 2.0).round()
    }
}

/// Élément cliquable : survol animé (anim::fond).
fn zone(ui: &Ui, id: Id, r: Rect, sel: bool, p: &Palette, rayon: f32) -> Response {
    let resp = ui.interact(r, id, Sense::click());
    anim::fond(ui, r, &resp, sel, p.hover_bg, p.sel_bg, cr(rayon));
    resp
}

/// Panneau de verre peint à la main (zone déclarée + liseré).
fn verre(ui: &Ui, hab: &Habillage, r: Rect, rayon: f32) {
    let p = hab.palette();
    hab.marquer(ui.ctx(), r, rayon);
    if !hab.avec_image() {
        ui.painter().rect_filled(r, cr(rayon), hab.palette_base().surface);
    }
    let reflet = if hab.sombre() { Color32::WHITE.gamma_multiply(0.14) } else { Color32::WHITE.gamma_multiply(0.75) };
    ui.painter().rect_stroke(r, cr(rayon), Stroke::new(1.0, if hab.avec_image() { reflet } else { p.border }), StrokeKind::Inside);
}

/// Phrase avec des passages en gras (`*…*`), repliée à `largeur`.
fn job(s: &str, largeur: f32, taille: f32, k: f32, c: Color32, fort: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = largeur;
    for (i, morceau) in s.split('*').enumerate() {
        if morceau.is_empty() {
            continue;
        }
        let gras = i % 2 == 1;
        let fmt = TextFormat { font_id: if gras { fb(taille) } else { f(taille) }, color: if gras { fort } else { c }, line_height: Some(taille * 1.42 * k), ..Default::default() };
        job.append(morceau, 0.0, fmt);
    }
    job
}

/// « S49 » (« W49 » en anglais).
fn sem(l: NaiveDate) -> String {
    tr!("S{n}", n = l.iso_week().week())
}

/// « 30/11 » (« 11/30 » en anglais).
fn jour_mois(l: NaiveDate) -> String {
    tr!("{j}/{m}", j = l.day(), m = l.month())
}

/// Échelle d'un graphique : (maximum, pas) pour 3 graduations environ (24 h par pas de 8, 90 commits par 30).
fn echelle(vmax: f64) -> (f64, f64) {
    let brut = vmax.max(3.0) / 3.0;
    let p10 = 10f64.powf(brut.log10().floor());
    let pas = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0].iter().map(|k| k * p10).find(|x| *x >= brut - 1e-9).unwrap_or(10.0 * p10);
    ((vmax / pas).ceil().max(3.0) * pas, pas)
}

/// Séances : de 0 à 5 au moins, une graduation par séance.
fn echelle_seances(vmax: f64) -> (f64, f64) {
    let m = vmax.max(5.0).ceil();
    let pas = if m <= 6.0 { 1.0 } else { 2.0 };
    ((m / pas).ceil() * pas, pas)
}

fn heures(w: &Semaine) -> Option<f64> {
    w.jeu.as_ref().map(|j| j.minutes as f64 / 60.0)
}
fn seances(w: &Semaine) -> Option<f64> {
    w.sport.as_ref().map(|s| s.seances as f64)
}
fn commits(w: &Semaine) -> Option<f64> {
    w.dev.as_ref().map(|d| d.commits as f64)
}

// ---------------------------------------------------------------------------------------------
// La page
// ---------------------------------------------------------------------------------------------

pub fn page(ui: &mut Ui, app: &App) -> Faire {
    let mut faire = Faire::default();
    let hab = &app.hab;
    let p = *hab.palette();
    let mi = Mise::de(hab);
    let s = ui.max_rect();
    let m = (16.0 * mi.d).round();
    let top = s.top() + m;
    let side = Rect::from_min_max(pos2(s.left() + m, top), pos2(s.left() + m + (300.0 * mi.k).round(), s.bottom() - m));
    let main = Rect::from_min_max(pos2(side.right() + (12.0 * mi.d).round(), top), pos2(s.right() - m, s.bottom() - m));
    verre(ui, hab, side, mi.r);
    verre(ui, hab, main, mi.r);
    tableau(ui, app, &p, mi, side, &mut faire);
    principal(ui, app, &p, mi, main, &mut faire);
    faire
}

/// Tableau des semaines, moyennes et sources (verre 1).
fn tableau(ui: &Ui, app: &App, p: &Palette, mi: Mise, side: Rect, faire: &mut Faire) {
    let trait_ = p.border;
    let k = mi.k;
    let cols = [side.left() + 18.0, side.left() + 150.0 * k, side.left() + 214.0 * k, side.right() - 18.0];
    icone(ui, pos2(cols[0] + 9.0 * k, side.top() + 28.0 * k), 18.0 * k, Icon::Chart, p.accent);
    texte(ui, pos2(cols[0] + 28.0 * k, side.top() + 28.0 * k), Align2::LEFT_CENTER, "Bilan", fb(16.0), p.text);
    let ck = pos2(cols[3] - 10.0 * k, side.top() + 28.0 * k);
    let rk = zone(ui, Id::unique("ctrl-k"), Rect::from_center_size(ck, vec2(28.0 * k, 28.0 * k)), false, p, mi.petit());
    icone(ui, ck, 15.0 * k, Icon::Command, p.muted);
    if rk.on_hover_text(tr!("Palette de commandes (Ctrl+K)")).clicked() {
        faire.id = Some("palette".into());
    }
    let mut y = side.top() + 68.0 * k;
    texte(ui, pos2(cols[0], y), Align2::LEFT_CENTER, tr!("Semaine"), fb(11.5), p.muted);
    texte(ui, pos2(cols[1], y), Align2::RIGHT_CENTER, tr!("Jeu h"), fb(11.5), p.muted);
    texte(ui, pos2(cols[2], y), Align2::RIGHT_CENTER, tr!("Séances"), fb(11.5), p.muted);
    texte(ui, pos2(cols[3], y), Align2::RIGHT_CENTER, tr!("Commits"), fb(11.5), p.muted);
    y += 16.0 * k;
    filet(ui, pos2(side.left() + 12.0, y), pos2(side.right() - 12.0, y), trait_);
    let n = app.semaines.len();
    // 33 points par ligne comme la maquette (× densité, × taille du texte), moins si la fenêtre est basse.
    let rh = ((side.height() - 250.0 * k) / n.max(1) as f32).clamp(24.0 * k, (33.0 * mi.d * k).round().max(24.0 * k));
    let courant = derniere_semaine();
    for i in (0..n).rev() {
        let w = &app.semaines[i];
        let en_cours = w.lundi > courant;
        let sel = i == app.i;
        let r = Rect::from_min_size(pos2(side.left() + 6.0, y + 2.0), vec2(side.width() - 12.0, rh - 4.0));
        if zone(ui, Id::unique("sem").with(i), r, sel, p, mi.petit()).clicked() {
            faire.id = Some(format!("semaine.{i}"));
        }
        if sel {
            ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(3.0, r.height())), cr(1.5), p.accent);
        }
        let cy = y + rh / 2.0;
        let c = if en_cours { p.muted } else { p.text };
        texte(ui, pos2(cols[0], cy), Align2::LEFT_CENTER, &sem(w.lundi), if sel { fb(13.5) } else { f(13.5) }, c);
        texte(ui, pos2(cols[0] + 40.0 * k, cy), Align2::LEFT_CENTER, &if en_cours { tr!("en cours").to_string() } else { jour_mois(w.lundi) }, f(12.0), p.muted);
        let val = |v: Option<f64>| v.map_or("—".to_string(), un);
        texte(ui, pos2(cols[1], cy), Align2::RIGHT_CENTER, &val(heures(w)), f(13.5), c);
        texte(ui, pos2(cols[2], cy), Align2::RIGHT_CENTER, &val(seances(w)), f(13.5), c);
        texte(ui, pos2(cols[3], cy), Align2::RIGHT_CENTER, &val(commits(w)), f(13.5), c);
        y += rh;
    }
    filet(ui, pos2(side.left() + 12.0, y + 2.0), pos2(side.right() - 12.0, y + 2.0), trait_);
    // Moyennes des semaines terminées.
    let finies: Vec<&Semaine> = app.semaines.iter().filter(|w| w.lundi <= courant).collect();
    y += 18.0 * k;
    if let (Some(a), Some(b)) = (finies.first(), finies.last()) {
        texte(ui, pos2(cols[0], y), Align2::LEFT_CENTER, &tr!("Moy. {a}–{b}", a = sem(a.lundi), b = sem(b.lundi)), f(12.5), p.muted);
        let moy = |g: fn(&Semaine) -> Option<f64>| moyenne(finies.iter().filter_map(|w| g(w)));
        texte(ui, pos2(cols[1], y), Align2::RIGHT_CENTER, &moy(heures).map_or("—".into(), un), fb(12.5), p.text);
        texte(ui, pos2(cols[2], y), Align2::RIGHT_CENTER, &moy(seances).map_or("—".into(), un), fb(12.5), p.text);
        texte(ui, pos2(cols[3], y), Align2::RIGHT_CENTER, &moy(commits).map_or("—".into(), |v| un(v.round())), fb(12.5), p.text);
    }
    y += 30.0 * k;
    if y + 100.0 * k > side.bottom() {
        return;
    }
    texte(ui, pos2(cols[0], y), Align2::LEFT_CENTER, tr!("SOURCES"), fb(11.0), p.muted);
    let i = &app.infos;
    let sources = sources(i, &app.s.racines);
    let w = app.semaines.get(app.i);
    for (j, (a, b)) in sources.iter().enumerate() {
        let yy = y + (22.0 + j as f32 * 20.0) * k;
        texte(ui, pos2(cols[0], yy), Align2::LEFT_CENTER, a, f(12.0), p.text);
        let ok = b.is_some();
        let r = texte(ui, pos2(cols[0] + 100.0 * k, yy), Align2::LEFT_CENTER, b.as_deref().unwrap_or(tr!("absente")), f(11.5), p.muted);
        // Presse-papiers : le détail de la semaine affichée au survol (pas de place dans le relevé).
        if j == 3 && ok {
            if let Some(m) = w.and_then(|w| w.memoire.as_ref()) {
                let r = Rect::from_min_max(pos2(cols[0], r.top()), pos2(cols[3], r.bottom()));
                ui.interact(r, Id::unique("src-memoire"), Sense::hover()).on_hover_ui(|ui| {
                    ui.label(RichText::new(tr!("{c} copies · {k} captures", c = m.copies, k = m.captures)).color(p.text));
                    jours(ui, p, &m.par_jour);
                });
            }
        }
    }
}

/// Lignes de la colonne « Sources » : (nom, détail ou `None` si absente).
fn sources(i: &Infos, racines: &[String]) -> [(&'static str, Option<String>); 4] {
    [
        (tr!("Dev"), (i.depots > 0).then(|| tr!("git, {n} dépôt sous {r}|git, {n} dépôts sous {r}", n = i.depots, r = racines.join(", ")))),
        (tr!("Jeu"), i.jeu.then(|| tr!("relevés d'Ultimate (estimation)").to_string())),
        (tr!("Sport"), i.sport.clone()),
        (tr!("Presse-papiers"), i.memoire.as_ref().map(|m| format!("{m} --stats-semaine"))),
    ]
}

/// Une ligne « L 9 · M 14 · … » des valeurs par jour.
fn jours(ui: &mut Ui, p: &Palette, v: &[u32; 7]) {
    let noms: Vec<&str> = tr!("L M M J V S D").split(' ').collect();
    let t: Vec<String> = v.iter().enumerate().map(|(k, n)| format!("{} {n}", noms.get(k).copied().unwrap_or(""))).collect();
    ui.label(RichText::new(t.join("  ")).size(12.0).color(p.muted));
}

/// Zone principale (verre 2).
fn principal(ui: &Ui, app: &App, p: &Palette, mi: Mise, main: Rect, faire: &mut Faire) {
    let e = mi.k;
    let trait_ = p.border;
    let neutre = p.text.gamma_multiply(0.42);
    let v = &app.semaines;
    let sel = app.i;
    let courant = derniere_semaine();

    // --- en-tête : semaine affichée
    let yb = main.top() + 28.0 * e;
    let bulle = |nom: &str, id: &str| match app.touches(id) {
        k if k.is_empty() => nom.to_string(),
        k => format!("{nom} ({k})"),
    };
    let tips = [bulle(tr!("Semaine précédente"), "prec"), bulle(tr!("Semaine suivante"), "suiv")];
    let actifs = [sel > 0, sel + 1 < v.len()];
    for (k, ic) in [Icon::ChevronLeft, Icon::ChevronRight].into_iter().enumerate() {
        let c = pos2(main.left() + (30.0 + k as f32 * 30.0) * e, yb);
        let r = zone(ui, Id::unique("nav").with(k), Rect::from_center_size(c, vec2(28.0 * e, 28.0 * e)), false, p, mi.petit()).on_hover_text(&tips[k]);
        icone(ui, c, 15.0 * e, ic, if actifs[k] { p.text } else { p.muted.gamma_multiply(0.5) });
        if r.clicked() && actifs[k] {
            faire.id = Some(if k == 0 { "prec" } else { "suiv" }.into());
        }
    }
    let dr = main.right() - 20.0;
    let plus = zone(ui, Id::unique("plus"), Rect::from_center_size(pos2(dr - 8.0 * e, yb), vec2(28.0 * e, 28.0 * e)), false, p, mi.petit()).on_hover_text(tr!("Menu"));
    icone(ui, pos2(dr - 8.0 * e, yb), 17.0 * e, Icon::More, p.text);
    faire.plus = Some(plus);
    let rr = zone(ui, Id::unique("recharger"), Rect::from_center_size(pos2(dr - 40.0 * e, yb), vec2(28.0 * e, 28.0 * e)), false, p, mi.petit()).on_hover_text(bulle(tr!("Recharger les données"), "recharger"));
    icone(ui, pos2(dr - 40.0 * e, yb), 16.0 * e, Icon::Refresh, p.text);
    if rr.clicked() {
        faire.id = Some("recharger".into());
    }
    let Some(w) = v.get(sel).filter(|_| app.charge) else {
        texte(ui, pos2(main.left() + 82.0 * e, yb), Align2::LEFT_CENTER, tr!("Lecture des données…"), f(15.0), p.muted);
        return;
    };
    let gs = texte(ui, pos2(main.left() + 82.0 * e, yb), Align2::LEFT_CENTER, &sem(w.lundi), fb(22.0), p.text);
    let gd = texte(ui, pos2(gs.right() + 12.0, yb + 1.0), Align2::LEFT_CENTER, &dates_semaine(w.lundi), f(15.0), p.text);
    let n_sources = [v.iter().any(|w| w.dev.is_some()), v.iter().any(|w| w.jeu.is_some()), v.iter().any(|w| w.sport.is_some()), v.iter().any(|w| w.memoire.is_some())].iter().filter(|b| **b).count();
    let info = tr!("{n} source, {d} dépôts lus en {ms} ms|{n} sources, {d} dépôts lus en {ms} ms", n = n_sources, d = app.infos.depots, ms = app.ms);
    let g = ui.painter().layout_no_wrap(info, f(12.0), p.muted);
    if dr - 62.0 * e - g.size().x > gd.right() + 16.0 {
        ui.painter().galley(pos2(dr - 62.0 * e - g.size().x, yb - g.size().y / 2.0), g, p.muted);
    }
    filet(ui, pos2(main.left() + 16.0, main.top() + 54.0 * e), pos2(main.right() - 16.0, main.top() + 54.0 * e), trait_);

    // --- titre et légende
    let ht = main.top() + 76.0 * e;
    if let (Some(a), Some(b)) = (v.first(), v.last()) {
        texte(ui, pos2(main.left() + 20.0, ht), Align2::LEFT_CENTER, &tr!("{n} semaines, de {a} à {b}", n = v.len(), a = sem(a.lundi), b = sem(b.lundi)), fb(14.0), p.text);
    }
    let lx = main.right() - 20.0;
    let g1 = texte(ui, pos2(lx, ht), Align2::RIGHT_CENTER, tr!("en cours (provisoire)"), f(12.0), p.muted);
    let rr = Rect::from_center_size(pos2(g1.left() - 12.0, ht), vec2(10.0, 10.0));
    ui.painter().rect_stroke(rr, cr(1.0), Stroke::new(1.0, p.muted), StrokeKind::Inside);
    let g2 = texte(ui, pos2(rr.left() - 18.0, ht), Align2::RIGHT_CENTER, tr!("semaine affichée"), f(12.0), p.muted);
    ui.painter().rect_filled(Rect::from_center_size(pos2(g2.left() - 12.0, ht), vec2(10.0, 10.0)), cr(1.0), p.accent);

    // --- trois séries sur le même axe des semaines
    let (ax0, ax1) = (main.left() + 74.0 * e, main.right() - 22.0);
    let n = v.len().max(1);
    let cw = (ax1 - ax0) / n as f32;
    let cx = |i: usize| ax0 + cw * (i as f32 + 0.5);
    let max_de = |g: fn(&Semaine) -> Option<f64>| v.iter().filter_map(g).fold(0.0, f64::max);
    let ej = echelle(max_de(heures));
    let es = echelle_seances(max_de(seances));
    let ed = echelle(max_de(commits));
    let panneaux: [(&str, &str, &str, fn(&Semaine) -> Option<f64>, (f64, f64)); 3] = [
        (tr!("Jeu"), tr!("heures, estimées"), tr!("Écarts entre les relevés de la bibliothèque d'Ultimate (pas des sessions exactes)."), heures, ej),
        (tr!("Sport"), tr!("séances"), tr!("Jours avec au moins une série notée dans l'appli sport."), seances, es),
        (tr!("Dev"), tr!("commits"), tr!("Commits git de l'auteur, sans les fusions."), commits, ed),
    ];
    // 86 points par graphique dans la maquette (fenêtre de 800 points) ; suit la hauteur.
    // Écart entre graphiques : 40 points (× taille du texte, × densité).
    let ecart = 40.0 * e * mi.d;
    let ph = ((main.height() - 510.0 * e - 3.0 * (ecart - 40.0)) / 3.0).clamp(40.0, 130.0);
    let p0 = main.top() + 100.0 * e;
    let bande_bas = p0 + 3.0 * (ph + ecart) - 18.0 * e;
    ui.painter().rect_filled(Rect::from_min_max(pos2(cx(sel) - cw / 2.0, p0), pos2(cx(sel) + cw / 2.0, bande_bas)), cr(3.0), p.accent.gamma_multiply(0.09));
    let mut bas_dernier = 0.0;
    for (k, (titre, unite, aide, g, (max, pas))) in panneaux.iter().enumerate() {
        let t = p0 + k as f32 * (ph + ecart);
        let tt = texte(ui, pos2(main.left() + 20.0, t + 8.0 * e), Align2::LEFT_CENTER, titre, fb(13.5), p.text);
        let tu = texte(ui, pos2(tt.right() + 8.0, t + 8.0 * e), Align2::LEFT_CENTER, unite, f(12.0), p.muted);
        ui.interact(tt.union(tu), Id::unique("unite").with(k), Sense::hover()).on_hover_text(*aide);
        let (yh, yb) = (t + 26.0 * e, t + 26.0 * e + ph);
        bas_dernier = yb;
        let yv = |x: f64| yb - (yb - yh) * (x / max) as f32;
        // Fenêtre basse : graduations serrées, seulement 0 et le haut sont écrits.
        let serre = (yb - yh) * ((*pas / *max) as f32) < 13.0 * e;
        let mut tk = 0.0;
        while tk <= *max + 1e-9 {
            let yy = yv(tk);
            filet(ui, pos2(ax0, yy), pos2(ax1, yy), if tk == 0.0 { p.muted.gamma_multiply(0.8) } else { trait_.gamma_multiply(0.6) });
            if !serre || tk == 0.0 || tk + pas > *max + 1e-9 {
                texte(ui, pos2(ax0 - 10.0, yy), Align2::RIGHT_CENTER, &un(tk), f(11.0), p.muted);
            }
            tk += pas;
        }
        let mut note = k == 1;
        for (i, w) in v.iter().enumerate() {
            let x = cx(i);
            let col = Rect::from_min_max(pos2(x - cw / 2.0, yh - 12.0 * e), pos2(x + cw / 2.0, yb));
            let survol = ui.interact(col, Id::unique("barre").with((k, i)), Sense::click());
            if survol.clicked() {
                faire.id = Some(format!("semaine.{i}"));
            }
            survol.on_hover_ui(|ui| detail(ui, p, w, k));
            let Some(val) = g(w) else {
                texte(ui, pos2(x, yb - 9.0 * e), Align2::CENTER_CENTER, "—", f(12.0), p.muted);
                // Sport : la première semaine sans export est nommée, une fois.
                if std::mem::take(&mut note) {
                    texte(ui, pos2(x, yb - 26.0 * e), Align2::CENTER_CENTER, tr!("pas d'export"), f(10.5), p.muted);
                }
                continue;
            };
            let bw = (cw * 0.46).min(30.0);
            let r = Rect::from_min_max(pos2(x - bw / 2.0, yv(val)), pos2(x + bw / 2.0, yb));
            if w.lundi > courant {
                ui.painter().rect_stroke(r, cr(1.0), Stroke::new(1.0, p.muted), StrokeKind::Inside);
            } else {
                ui.painter().rect_filled(r, cr(1.0), if i == sel { p.accent } else { neutre });
            }
            let lab = if k == 0 { un(val) } else { format!("{}", val as u32) };
            texte(ui, pos2(x, r.top() - 8.0 * e), Align2::CENTER_CENTER, &lab, if i == sel { fb(11.5) } else { f(11.0) }, if i == sel { p.text } else { p.muted });
        }
    }
    // axe des semaines
    for (i, w) in v.iter().enumerate() {
        let fort = i == sel;
        texte(ui, pos2(cx(i), bas_dernier + 14.0 * e), Align2::CENTER_CENTER, &sem(w.lundi), if fort { fb(12.0) } else { f(12.0) }, if fort { p.text } else { p.muted });
        texte(ui, pos2(cx(i), bas_dernier + 30.0 * e), Align2::CENTER_CENTER, &jour_mois(w.lundi), f(10.5), p.muted);
    }

    // --- bas : nuage jeu × séances, et constats
    let yb0 = bas_dernier + 50.0 * e;
    filet(ui, pos2(main.left() + 16.0, yb0), pos2(main.right() - 16.0, yb0), trait_);
    let large = 420.0 * (main.width() / 936.0).min(1.0);
    let nuage = Rect::from_min_max(pos2(main.left() + 20.0, yb0 + 14.0), pos2(main.left() + 20.0 + large, main.bottom() - 14.0));
    croisement(ui, p, e, v, sel, courant, nuage, ej, es, neutre);

    let cx0 = nuage.right() + 28.0;
    filet(ui, pos2(cx0 - 14.0, yb0 + 14.0), pos2(cx0 - 14.0, main.bottom() - 14.0), trait_);
    texte(ui, pos2(cx0, yb0 + 22.0 * e), Align2::LEFT_CENTER, &tr!("Constats {s}", s = sem(w.lundi)), fb(13.5), p.text);
    let mut yc = yb0 + 40.0 * e;
    let largeur = main.right() - 20.0 - cx0;
    for c in constats(v, sel) {
        let g = ui.painter().layout_job(job(&c, largeur, 13.0, app.hab.apparence.taille_texte, p.muted, p.text));
        // Ce qui ne tient pas est coupé (les plus importants viennent d'abord).
        if yc + g.size().y > main.bottom() - 10.0 {
            break;
        }
        let h = g.size().y;
        ui.painter().galley(pos2(cx0, yc), g, p.muted);
        yc += h + 6.0;
    }
}

/// Nuage de points heures de jeu × séances des semaines terminées jusqu'à la semaine affichée,
/// avec la médiane des heures et la moyenne des séances de part et d'autre (comme les constats).
#[allow(clippy::too_many_arguments)]
fn croisement(ui: &Ui, p: &Palette, e: f32, v: &[Semaine], sel: usize, courant: NaiveDate, nuage: Rect, ej: (f64, f64), es: (f64, f64), neutre: Color32) {
    let trait_ = p.border;
    let finies: Vec<(usize, &Semaine)> = v.iter().enumerate().take(sel + 1).filter(|(_, w)| w.lundi <= courant).collect();
    let pts: Vec<(usize, f64, f64)> = finies.iter().filter_map(|(i, w)| Some((*i, heures(w)?, seances(w)?))).collect();
    let tt = texte(ui, pos2(nuage.left(), nuage.top() + 8.0 * e), Align2::LEFT_CENTER, tr!("Jeu × sport"), fb(13.5), p.text);
    let manque: Vec<String> = finies.iter().filter(|(_, w)| heures(w).is_none() || seances(w).is_none()).map(|(_, w)| sem(w.lundi)).collect();
    let mut sous = tr!("{n} semaine terminée|{n} semaines terminées", n = pts.len());
    if !manque.is_empty() {
        sous = format!("{sous} {}", tr!("({liste} sans export)", liste = manque.join(", ")));
    }
    let g = ui.painter().layout_no_wrap(sous, f(12.0), p.muted);
    // Pas de place (fenêtre étroite) : le titre seul.
    if tt.right() + 15.0 + g.size().x < nuage.right() + 8.0 {
        ui.painter().galley(pos2(tt.right() + 15.0, nuage.top() + 8.0 * e - g.size().y / 2.0), g, p.muted);
    }
    let pl = Rect::from_min_max(pos2(nuage.left() + 34.0 * e, nuage.top() + 46.0 * e), pos2(nuage.right() - 6.0, nuage.bottom() - 30.0 * e));
    if pl.height() < 30.0 {
        return;
    }
    let (xmax, ymax) = (ej.0 as f32, es.0 as f32);
    let px = |h: f64| pl.left() + pl.width() * h as f32 / xmax;
    let py = |n: f64| pl.bottom() - pl.height() * n as f32 / ymax;
    for k in 0..=4 {
        let h = ej.0 * k as f64 / 4.0;
        filet(ui, pos2(px(h), pl.top()), pos2(px(h), pl.bottom()), trait_.gamma_multiply(0.5));
        texte(ui, pos2(px(h), pl.bottom() + 10.0 * e), Align2::CENTER_CENTER, &un(h), f(11.0), p.muted);
    }
    let mut n = 0.0;
    while n <= es.0 + 1e-9 {
        filet(ui, pos2(pl.left(), py(n)), pos2(pl.right(), py(n)), if n == 0.0 { p.muted.gamma_multiply(0.8) } else { trait_.gamma_multiply(0.5) });
        texte(ui, pos2(pl.left() - 8.0, py(n)), Align2::RIGHT_CENTER, &un(n), f(11.0), p.muted);
        n += es.1;
    }
    texte(ui, pos2(pl.right(), pl.bottom() + 24.0 * e), Align2::RIGHT_CENTER, tr!("heures de jeu →"), f(11.0), p.muted);
    texte(ui, pos2(pl.left() - 30.0 * e, pl.top() - 16.0 * e), Align2::LEFT_CENTER, tr!("séances"), f(11.0), p.muted);
    let mut xy: Vec<(f64, f64)> = pts.iter().map(|q| (q.1, q.2)).collect();
    if let Some((seuil, haut, bas)) = separer(&mut xy) {
        let trait_fort = Stroke::new(1.5, p.text.gamma_multiply(0.75));
        pointilles(ui, pos2(px(seuil), pl.top()), pos2(px(seuil), pl.bottom()), p.text.gamma_multiply(0.7));
        texte(ui, pos2(px(seuil) + 4.0, pl.top() + 6.0), Align2::LEFT_CENTER, &tr!("médiane {h} h", h = un(seuil)), f(11.0), p.text);
        ui.painter().line_segment([pos2(px(0.0), py(bas)), pos2(px(seuil), py(bas))], trait_fort);
        texte(ui, pos2(px(ej.0 / 60.0), py(bas) - 8.0), Align2::LEFT_CENTER, &tr!("moy. {m}", m = un(bas)), f(11.0), p.text);
        ui.painter().line_segment([pos2(px(seuil), py(haut)), pos2(px(ej.0), py(haut))], trait_fort);
        texte(ui, pos2(px(ej.0 * 0.992), py(haut) - 8.0), Align2::RIGHT_CENTER, &tr!("moy. {m}", m = un(haut)), f(11.0), p.text);
    }
    for (_, h, s) in pts.iter().filter(|q| q.0 != sel) {
        ui.painter().circle_filled(pos2(px(*h), py(*s)), 4.0, neutre);
    }
    // Le point de la semaine affichée par-dessus les autres, avec son nom.
    if let Some((_, h, s)) = pts.iter().find(|q| q.0 == sel) {
        let c = pos2(px(*h), py(*s));
        ui.painter().circle_filled(c, 5.5, p.accent);
        texte(ui, c + vec2(0.0, -13.0), Align2::CENTER_CENTER, &sem(v[sel].lundi), fb(11.5), p.text);
    }
}

/// Infobulle d'une barre : le détail de la semaine pour cette source (ce que les anciennes cartes montraient).
fn detail(ui: &mut Ui, p: &Palette, w: &Semaine, k: usize) {
    ui.label(RichText::new(format!("{} · {}", sem(w.lundi), dates_semaine(w.lundi))).strong().color(p.text));
    match k {
        0 => match &w.jeu {
            None => {
                ui.label(RichText::new(tr!("Pas assez de relevés d'Ultimate pour estimer cette semaine.")).color(p.muted));
            }
            Some(j) => {
                ui.label(RichText::new(tr!("≈ {h} h de jeu", h = un(j.minutes as f64 / 60.0))).color(p.text));
                for (nom, m) in &j.top {
                    ui.label(RichText::new(format!("{nom}  {} h", un(*m as f64 / 60.0))).color(p.muted));
                }
            }
        },
        1 => match &w.sport {
            None => {
                ui.label(RichText::new(tr!("Pas de données pour cette semaine. Dans l'appli sport, touche « Exporter », puis dépose le fichier dans Téléchargements (ou le dossier d'export sport du menu ⋯).")).color(p.muted));
            }
            Some(sp) => {
                let series: u32 = sp.par_jour.iter().sum();
                ui.label(RichText::new(tr!("{n} séance · {s} séries · {kg} kg|{n} séances · {s} séries · {kg} kg", n = sp.seances, s = series, kg = un(sp.volume_kg))).color(p.text));
                jours(ui, p, &sp.par_jour);
                let muscles: Vec<String> = sp.muscles.iter().filter(|m| m.1 > 0 || m.2 > 0).map(|m| format!("{} {}/{}", tr(&m.0), m.1, m.2)).collect();
                for l in muscles.chunks(4) {
                    ui.label(RichText::new(l.join("   ")).size(12.0).color(p.muted));
                }
                for (nom, a, b) in &sp.progres {
                    ui.label(RichText::new(tr!("↑ {nom} : {a} → {b} kg", nom = tr(nom), a = un(*a), b = un(*b))).size(12.0).color(p.text));
                }
            }
        },
        _ => match &w.dev {
            None => {
                ui.label(RichText::new(tr!("Git introuvable ou aucun dépôt.")).color(p.muted));
            }
            Some(d) => {
                ui.label(RichText::new(tr!("{n} commit|{n} commits", n = d.commits)).color(p.text));
                jours(ui, p, &d.par_jour);
                for (nom, n) in d.projets.iter().take(6) {
                    ui.label(RichText::new(format!("{nom}  {n}")).size(12.0).color(p.muted));
                }
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echelles_de_la_maquette() {
        assert_eq!(echelle(21.0), (24.0, 8.0));
        assert_eq!(echelle(80.0), (90.0, 30.0));
        assert_eq!(echelle_seances(4.0), (5.0, 1.0));
        assert_eq!(echelle(0.0), (3.0, 1.0));
    }
}
