//! Temps de jeu estimé depuis les photos quotidiennes des cumuls du launcher Ultimate
//! (`history.json`) complétées par les nôtres, prises à chaque lancement de Bilan.

use crate::modele::Jeu;
use chrono::{Duration, NaiveDate};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

type Photos = BTreeMap<NaiveDate, HashMap<String, u32>>;
/// Le même, tel qu'écrit dans le fichier.
type Brut = BTreeMap<String, HashMap<String, u32>>;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Entree {
    id: String,
    name: String,
    playtime_min: u32,
}

pub fn dossier_ultimate() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default();
    base.join("dev.local.launcher")
}

/// Lit un fichier JSON de photos ({jour: {id: minutes}}) ; les jours illisibles sont ignorés.
fn lire_photos(p: &Path) -> Photos {
    let brut: Brut =
        std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    brut.into_iter().filter_map(|(j, m)| Some((j.parse().ok()?, m))).collect()
}

fn lire_bibliotheque(dossier: &Path) -> Vec<Entree> {
    std::fs::read(dossier.join("library.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Photographie les cumuls actuels de library.json dans `photos` (clé = jour local),
/// seulement si quelque chose a changé ; garde 400 jours. Erreurs ignorées.
pub fn photographier(dossier_ultimate: &Path, photos: &Path, aujourdhui: NaiveDate) {
    let jour: HashMap<String, u32> = lire_bibliotheque(dossier_ultimate)
        .into_iter()
        .filter(|g| g.playtime_min > 0 && !g.id.is_empty())
        .map(|g| (g.id, g.playtime_min))
        .collect();
    if jour.is_empty() {
        return; // bibliothèque absente ou vide : on n'écrase rien
    }
    // Ne jamais écraser un historique qu'on n'a pas su lire : abîmé, il est mis de côté ; verrouillé, on attend.
    match std::fs::read(photos) {
        Ok(b) if serde_json::from_slice::<Brut>(&b).is_err() => {
            if std::fs::rename(photos, photos.with_extension("bad")).is_err() {
                return;
            }
        }
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return,
        _ => {}
    }
    let mut p = lire_photos(photos);
    if p.get(&aujourdhui) == Some(&jour) {
        return;
    }
    p.insert(aujourdhui, jour);
    while p.len() > 400 {
        p.pop_first();
    }
    let sortie: BTreeMap<String, &HashMap<String, u32>> = p.iter().map(|(j, m)| (j.to_string(), m)).collect();
    if let Ok(b) = serde_json::to_vec(&sortie) {
        let _ = socle::paths::write_atomic(photos, &b);
    }
}

/// Une entrée par lundi. None si pas assez de photos pour estimer la semaine.
pub fn charger(lundis: &[NaiveDate], dossier_ultimate: &Path, photos: &Path) -> Vec<Option<Jeu>> {
    let tout = toutes_photos(dossier_ultimate, photos);
    let noms: HashMap<String, String> =
        lire_bibliotheque(dossier_ultimate).into_iter().map(|g| (g.id, g.name)).collect();
    lundis.iter().map(|&l| semaine(l, &tout, &noms)).collect()
}

/// Photos d'Ultimate (`history.json`) et les nôtres, fusionnées (le plus grand cumul gagne).
fn toutes_photos(dossier_ultimate: &Path, photos: &Path) -> Photos {
    let mut tout = lire_photos(&dossier_ultimate.join("history.json"));
    for (j, m) in lire_photos(photos) {
        let e = tout.entry(j).or_default();
        for (id, v) in m {
            let c = e.entry(id).or_default();
            *c = (*c).max(v);
        }
    }
    tout
}

/// Minutes de jeu de `jour` (pour `--chiffres`) : cumuls actuels de library.json moins la photo
/// de la veille. Lecture seule. `None` sans photo de la veille (l'écart couvrirait plusieurs jours).
pub fn du_jour(dossier_ultimate: &Path, photos: &Path, jour: NaiveDate) -> Option<u32> {
    let actuel: HashMap<String, u32> = lire_bibliotheque(dossier_ultimate).into_iter().filter(|g| !g.id.is_empty()).map(|g| (g.id, g.playtime_min)).collect();
    if actuel.is_empty() {
        return None;
    }
    let tout = toutes_photos(dossier_ultimate, photos);
    let (jb, base) = tout.range(..jour).next_back()?;
    if *jb != jour - Duration::days(1) {
        return None;
    }
    // Comme pour une semaine : un jeu ajouté avec un vieux cumul ne compte pas.
    let possible = 2 * 24 * 60;
    Some(actuel.iter().map(|(id, &f)| match base.get(id) {
        Some(&b) => f.saturating_sub(b),
        None if f <= possible => f,
        None => 0,
    }).sum())
}

/// Estimation d'une semaine [lundi, dimanche] à partir des cumuls photographiés.
fn semaine(lundi: NaiveDate, photos: &Photos, noms: &HashMap<String, String>) -> Option<Jeu> {
    let dimanche = lundi + Duration::days(6);
    let (jb, base) = photos
        .range(..lundi)
        .next_back()
        .or_else(|| photos.range(lundi..=dimanche).next())?;
    let (jf, fin) = photos.range(..=dimanche).next_back()?;
    if jf <= jb {
        return None;
    }
    // Un jeu absent de la photo de départ avec plus de temps que l'intervalle n'en contient vient
    // d'être ajouté à la bibliothèque : son cumul est ancien, on ne le compte pas.
    let possible = ((*jf - *jb).num_days() + 1) * 24 * 60;
    let mut v: Vec<(String, u32)> = fin
        .iter()
        .map(|(id, &f)| match base.get(id) {
            Some(&b) => (id, f.saturating_sub(b)),
            None => (id, if i64::from(f) <= possible { f } else { 0 }),
        })
        .filter(|(_, m)| *m > 0)
        .map(|(id, m)| (noms.get(id).filter(|n| !n.is_empty()).unwrap_or(id).clone(), m))
        .collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Some(Jeu { minutes: v.iter().map(|x| x.1).sum(), top: v.into_iter().take(3).collect() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, j).unwrap()
    }
    fn ph(l: &[(u32, &[(&str, u32)])]) -> Photos {
        l.iter().map(|(j, m)| (d(*j), m.iter().map(|(i, v)| (i.to_string(), *v)).collect())).collect()
    }

    #[test]
    fn calcul_de_semaine() {
        let noms: HashMap<String, String> = [("a".to_string(), "Alpha".to_string())].into();
        // Semaine du lundi 16 au dimanche 22.
        let p = ph(&[(10, &[("a", 100), ("b", 50)]), (18, &[("a", 160), ("b", 50)]), (21, &[("a", 190), ("b", 55), ("c", 7)]), (25, &[("a", 999)])]);
        let j = semaine(d(16), &p, &noms).unwrap();
        assert_eq!(j.minutes, 90 + 5 + 7);
        assert_eq!(j.top, vec![("Alpha".into(), 90), ("c".into(), 7), ("b".into(), 5)]);
        // Jeu importé avec 500 h de cumul : ce n'est pas du temps de la semaine.
        let p2 = ph(&[(15, &[("a", 100)]), (21, &[("a", 130), ("vieux", 30_000)])]);
        assert_eq!(semaine(d(16), &p2, &noms).unwrap().minutes, 30);
        // Sans photo avant : base = première photo de la semaine.
        let p = ph(&[(18, &[("a", 160)]), (21, &[("a", 190)])]);
        assert_eq!(semaine(d(16), &p, &noms).unwrap().minutes, 30);
        // Une seule photo, ou aucune : pas d'estimation.
        assert_eq!(semaine(d(16), &ph(&[(18, &[("a", 1)])]), &noms), None);
        assert_eq!(semaine(d(16), &ph(&[(10, &[("a", 1)])]), &noms), None);
        assert_eq!(semaine(d(16), &ph(&[]), &noms), None);
    }

    #[test]
    fn minutes_du_jour() {
        let t = std::env::temp_dir().join(format!("bilan_jour_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(&t).unwrap();
        std::fs::write(t.join("library.json"), r#"[{"id":"a","playtimeMin":130},{"id":"neuf","playtimeMin":20},{"id":"vieux","playtimeMin":90000}]"#).unwrap();
        let f = t.join("photos.json");
        std::fs::write(&f, r#"{"2026-11-19":{"a":100}}"#).unwrap();
        assert_eq!(du_jour(&t, &f, d(20)), Some(30 + 20));
        // Dernière photo trop ancienne : inconnu.
        assert_eq!(du_jour(&t, &f, d(22)), None);
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn photo_ecrite_une_fois() {
        let t = std::env::temp_dir().join(format!("bilan_jeu_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(&t).unwrap();
        std::fs::write(t.join("library.json"), r#"[{"id":"a","name":"Alpha","playtimeMin":30,"x":1},{"id":"z","playtimeMin":0}]"#).unwrap();
        let f = t.join("photos.json");
        photographier(&t, &f, d(20));
        let p = lire_photos(&f);
        assert_eq!(p[&d(20)], HashMap::from([("a".to_string(), 30)]));
        // Fichier abîmé : mis de côté, pas écrasé.
        std::fs::write(&f, "{abîmé").unwrap();
        photographier(&t, &f, d(21));
        assert_eq!(std::fs::read_to_string(f.with_extension("bad")).unwrap(), "{abîmé");
        assert!(lire_photos(&f).contains_key(&d(21)));
        let _ = std::fs::remove_dir_all(&t);
    }
}
