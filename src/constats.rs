//! Constats factuels d'une semaine, comparée aux 4 précédentes et croisée entre sources.

use crate::modele::Semaine;
use chrono::Datelike;
use socle::i18n::{current, tr};
use socle::tr;

pub const JOURS: [&str; 7] = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];

/// `semaines` va de la plus ancienne à la plus récente ; `i` est la semaine affichée.
/// Les passages entre `*` sont les chiffres à mettre en gras.
pub fn constats(semaines: &[Semaine], i: usize) -> Vec<String> {
    let Some(s) = semaines.get(i) else { return Vec::new() };
    let avant = &semaines[i.saturating_sub(4)..i];
    let mut out = Vec::new();
    let mut fin = Vec::new();

    if let Some(sp) = &s.sport {
        let moy = moyenne(avant.iter().filter_map(|w| w.sport.as_ref().map(|x| x.seances as f64)));
        out.push(match (moy, avant.first(), avant.last()) {
            (Some(m), Some(a), Some(b)) => tr!("*{n} séance*, contre {m} en moyenne ({de}–{a}).|*{n} séances*, contre {m} en moyenne ({de}–{a}).", n = sp.seances, m = un(m), de = format!("S{}", a.lundi.iso_week().week()), a = format!("S{}", b.lundi.iso_week().week())),
            _ => tr!("*{n} séance* de sport.|*{n} séances* de sport.", n = sp.seances),
        });
        if !sp.progres.is_empty() {
            let p: Vec<String> = sp.progres.iter().take(3).map(|p| format!("{} {} → {} kg", minuscule(tr(&p.0)), un(p.1), un(p.2))).collect();
            fin.push(tr!("Charge en hausse : {liste}.", liste = p.join(", ")));
        }
        let sous: Vec<String> = sp.muscles.iter().filter(|m| m.2 > 0 && m.1 < m.2).map(|m| format!("{} {}/{}", minuscule(tr(&m.0)), m.1, m.2)).collect();
        if !sous.is_empty() && sp.seances > 0 {
            fin.push(tr!("Sous l'objectif de séries : {liste}.", liste = sous.join(", ")));
        }
    }
    if let Some(j) = &s.jeu {
        let moy = moyenne(avant.iter().filter_map(|w| w.jeu.as_ref().map(|x| x.minutes as f64 / 60.0)));
        let h = j.minutes as f64 / 60.0;
        if let Some(m) = moy.filter(|m| *m > 0.5 && ((h - m) / m).abs() >= 0.25) {
            let phrase = if h > m { tr("Environ *{h} h* de jeu, plus que d'habitude ({m} h).") } else { tr("Environ *{h} h* de jeu, moins que d'habitude ({m} h).") };
            out.push(socle::i18n::fill(phrase, &[("h", &un(h)), ("m", &un(m))]));
        }
    }
    if let Some(d) = &s.dev {
        let actifs = d.par_jour.iter().filter(|n| **n > 0).count();
        if d.commits > 0 {
            let (jour, _) = d.par_jour.iter().enumerate().max_by_key(|(_, n)| **n).unwrap_or((0, &0));
            let commits = tr!("{n} commit|{n} commits", n = d.commits);
            let jours = tr!("{n} jour|{n} jours", n = actifs);
            out.push(tr!("*{commits}* sur {jours}, surtout le {jour}.", commits = commits, jours = jours, jour = tr(JOURS[jour])));
        }
    }

    // Croisements sur tout l'historique connu jusqu'à la semaine affichée.
    let passe = &semaines[..=i];
    if let Some(t) = croiser(passe, |w| w.sport.as_ref().map(|x| x.seances as f64)) {
        out.push(tr!("Plus de {h} h de jeu : *{a} séance* en moyenne, contre {b}.|Plus de {h} h de jeu : *{a} séances* en moyenne, contre {b}.", n = t.1.round() as u32, h = un(t.0), a = un(t.1), b = un(t.2)));
    }
    if let Some(t) = croiser(passe, |w| w.dev.as_ref().map(|x| x.commits as f64)) {
        out.push(tr!("Plus de {h} h de jeu : *{a} commits* en moyenne, contre {b}.", h = un(t.0), a = un(t.1.round()), b = un(t.2.round())));
    }
    out.extend(fin);
    out
}

/// Sépare les points (heures de jeu, valeur) à la médiane des heures : (seuil, moyenne au-dessus,
/// moyenne au-dessous). Au moins 4 points.
pub fn separer(pts: &mut [(f64, f64)]) -> Option<(f64, f64, f64)> {
    if pts.len() < 4 {
        return None;
    }
    pts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let seuil = pts[pts.len() / 2 - 1].0;
    let haut = moyenne(pts.iter().filter(|p| p.0 > seuil).map(|p| p.1))?;
    let bas = moyenne(pts.iter().filter(|p| p.0 <= seuil).map(|p| p.1))?;
    Some((seuil, haut, bas))
}

/// [`separer`] sur les semaines, seulement si l'écart est net.
fn croiser(semaines: &[Semaine], f: impl Fn(&Semaine) -> Option<f64>) -> Option<(f64, f64, f64)> {
    let mut pts: Vec<(f64, f64)> = semaines.iter().filter_map(|w| Some((w.jeu.as_ref()?.minutes as f64 / 60.0, f(w)?))).collect();
    let (seuil, haut, bas) = separer(&mut pts)?;
    let ecart = (haut - bas).abs();
    (ecart >= 1.0 && ecart >= 0.3 * haut.max(bas)).then_some((seuil, haut, bas))
}

pub fn moyenne(v: impl Iterator<Item = f64>) -> Option<f64> {
    let (s, n) = v.fold((0.0, 0), |(s, n), x| (s + x, n + 1));
    (n > 0).then(|| s / n as f64)
}

/// Nom pris dans une phrase : « Tirage vertical » → « tirage vertical ».
fn minuscule(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |p| p.to_lowercase().chain(c).collect())
}

/// Nombre à une décimale au plus, avec la virgule en français.
pub fn un(x: f64) -> String {
    let r = (x * 10.0).round() / 10.0;
    if r.fract() == 0.0 { format!("{r:.0}") } else { let t = format!("{r:.1}"); if current() == "fr" { t.replace('.', ",") } else { t } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modele::{Jeu, Sport};

    #[test]
    fn croisement_jeu_sport() {
        let w = |h: u32, s: u32| Semaine {
            jeu: Some(Jeu { minutes: h * 60, top: vec![] }),
            sport: Some(Sport { seances: s, ..Default::default() }),
            ..Default::default()
        };
        let v = vec![w(20, 0), w(5, 3), w(18, 0), w(4, 3)];
        let c = constats(&v, 3);
        assert!(c.iter().any(|l| l.contains("Plus de 5 h de jeu : *0 séance*")), "{c:?}");
        assert_eq!(un(2.25), "2,3");
    }
}
