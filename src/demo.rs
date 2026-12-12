//! Données de démonstration du mode test (règle n° 0) : 12 semaines plausibles, sans rien lire
//! ni écrire chez l'utilisateur. Mêmes chiffres que la maquette « Relevé » du socle
//! (examples/maquettes_bilan.rs), pour comparer les captures.

use crate::app::Infos;
use crate::modele::{Dev, Jeu, Memoire, Semaine, Sport};
use chrono::NaiveDate;

const JEU_H: [f64; 12] = [14.5, 18.0, 9.5, 21.0, 16.5, 7.0, 12.0, 19.5, 8.5, 11.0, 6.5, 2.0];
const SEANCES: [Option<u32>; 12] = [Some(3), Some(1), None, Some(0), Some(2), Some(4), Some(3), Some(1), Some(3), Some(3), Some(4), Some(2)];
const COMMITS: [u32; 12] = [42, 18, 61, 12, 35, 74, 58, 22, 80, 66, 71, 38];
const COPIES: [u32; 12] = [180, 150, 230, 120, 200, 260, 190, 140, 240, 210, 214, 90];
const DEPOTS: [&str; 6] = ["socle", "bilan", "memoire", "lanceur", "explorateur", "centre"];
/// (muscle, séries, objectif) de la semaine détaillée.
const MUSCLES: [(&str, u32, u32); 12] = [
    ("Dos", 12, 10),
    ("Biceps", 8, 8),
    ("Avant-bras", 14, 12),
    ("Pectoraux", 6, 8),
    ("Triceps", 7, 8),
    ("Épaules", 9, 8),
    ("Quadriceps", 4, 6),
    ("Ischio-jambiers", 3, 6),
    ("Adducteurs", 2, 4),
    ("Fessiers", 4, 4),
    ("Mollets", 3, 4),
    ("Abdos", 5, 4),
];

/// Répartit `total` sur les jours `actifs` (lundi = 0), le reste sur le premier.
fn repartir(total: u32, actifs: &[usize]) -> [u32; 7] {
    let mut v = [0; 7];
    if actifs.is_empty() {
        return v;
    }
    let n = actifs.len() as u32;
    for &j in actifs {
        v[j] = total / n;
    }
    v[actifs[0]] += total % n;
    v
}

pub fn semaines(lundis: &[NaiveDate]) -> (Vec<Semaine>, Infos) {
    let v = lundis
        .iter()
        .enumerate()
        .map(|(i, &lundi)| {
            let k = i % 12;
            let detail = k == 10;
            let jeu = Jeu {
                minutes: (JEU_H[k] * 60.0) as u32,
                top: if detail {
                    vec![("Star Racer".into(), 210), ("Card Quest".into(), 120), ("Factory Builder".into(), 60)]
                } else {
                    vec![("Star Racer".into(), (JEU_H[k] * 36.0) as u32), ("Card Quest".into(), (JEU_H[k] * 24.0) as u32)]
                },
            };
            let sport = SEANCES[k].map(|n| {
                let jours: Vec<usize> = [0, 2, 4, 5, 1, 3].into_iter().take(n as usize).collect();
                Sport {
                    seances: n,
                    par_jour: if detail { [22, 0, 19, 0, 21, 15, 0] } else { repartir(n * 19, &jours) },
                    muscles: MUSCLES.iter().map(|(m, s, o)| (m.to_string(), if detail { *s } else { s * n / 4 }, *o)).collect(),
                    volume_kg: if detail { 18640.0 } else { 4600.0 * n as f64 },
                    progres: if detail { vec![("Tirage vertical".into(), 55.0, 57.5), ("Hip thrust".into(), 80.0, 85.0)] } else { Vec::new() },
                }
            });
            let par_jour = if detail { [9, 14, 6, 0, 22, 13, 7] } else { repartir(COMMITS[k], &[0, 1, 2, 3, 4]) };
            let dev = Dev {
                commits: COMMITS[k],
                par_jour,
                projets: DEPOTS.iter().enumerate().map(|(r, d)| (d.to_string(), COMMITS[k] / (r as u32 + 2))).filter(|p| p.1 > 0).collect(),
            };
            let memoire = Memoire { copies: COPIES[k], captures: COPIES[k] / 6, par_jour: if detail { [41, 38, 29, 12, 52, 30, 12] } else { repartir(COPIES[k], &[0, 1, 2, 3, 4, 5, 6]) } };
            Semaine { lundi, sport, jeu: Some(jeu), dev: Some(dev), memoire: Some(memoire) }
        })
        .collect();
    let infos = Infos { depots: 9, jeu: true, sport: Some("appli-sport-2026-12-07.json".into()), memoire: Some("Memoire.exe".into()) };
    (v, infos)
}
