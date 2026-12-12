# Bilan — stack technique (document de référence)

Version 0.6.0 (12/12) : nouvelle icône (symbole en relief sur un paysage vert, icônes D2 `C:\Dev\maquettes\icones\final-D2\bilan\`), socle v0.4.0 (thème Personnalisé, le fond retrouve l'image ou le dossier choisi). Version 0.5.0 : nouvelle icône (carte en verre sur un paysage vert, `C:\Dev\maquettes\icones\final.py`), contour du texte retiré (socle v0.3.2). Version 0.4.0 : socle v0.3.0 (police, taille du texte, densité, coins, profil Nuit, thèmes partagés ; le relevé suit taille, densité et coins), raccourcis ←, →, F5 réglables (menu ⋯ → Raccourcis…). Avant : habillage du socle v0.2.4 (flou du verre réglable, verre invisible avec texte détouré, fenêtres posées par-dessus toujours opaques), mise en page « Relevé » (maquette B) ; contrat Centre → Bilan → Lanceur v2 (`--photo`, `--chiffres`).

## 1. But et direction
- **Rôle** : chaque semaine (lundi → dimanche, heure locale), une page qui croise sport, jeu, dev et vidéos, avec des constats factuels.
- **Principes** : lecture seule de toutes les sources, toutes facultatives (règle 4) ; rien ne sort du PC ; seulement des compteurs, des noms de jeux, de dépôts et de chaînes (jamais de titre de vidéo ni de contenu de Mémoire).
- **Hors périmètre v1** : bloc vidéos (Tube n'a pas d'historique local daté), sessions de jeu exactes (Ultimate ne les garde pas).

## 2. Stack
| Domaine | Choix |
|---|---|
| Langage | Rust 2024, rustc 1.99.1 MSVC |
| UI | egui 0.37 + winit 0.30 + rendu CPU (`hdrshot-egui-backend` + `softbuffer`), boucle copiée de l'explorateur |
| Socle | v0.2.2, features `ui habillage settings crash instance update testmode` |
| Dates | `chrono` 0.4 (heure locale) |
| Outils externes | `git` (dev), `schtasks` (tâche du lundi), `Memoire.exe` (facultatif) |

## 3. Architecture
| Fichier | Rôle |
|---|---|
| `src/main.rs` | boucle winit, `hab.composer` puis rendu, `--auto`, `--resume`, `--chiffres`, capture de test (`BILAN_CAPTURE`, `BILAN_TAILLE`, `BILAN_PALETTE`) |
| `lang/en.txt` | table anglaise (`socle::i18n`), vérifiée par le test `anglais_complet` |
| `src/app.rs` | réglages (dont `apparence`), chargement en thread, commandes Ctrl+K, menu ⋯, fenêtre Apparence, F1, mise à jour |
| `src/releve.rs` | la page « Relevé » : tableau des semaines, 3 séries sur un axe commun, nuage jeu × sport, constats ; détail d'une semaine au survol des barres |
| `src/demo.rs` | données de démonstration du mode test (mêmes chiffres que la maquette) |
| `src/modele.rs` | semaine (bornes locales), structures `Sport`, `Jeu`, `Dev`, `Memoire`, `Semaine` |
| `src/constats.rs` | phrases (chiffres en gras entre `*`) : tendance sur 4 semaines, croisement jeu × sport et jeu × dev par médiane (`separer`, aussi pour le nuage) |
| `src/tache.rs` | tâche planifiée « Bilan (ouverture du lundi) » par XML, sans admin |
| `src/sources/git.rs` | dépôts (dossier `.git`, 2 niveaux, worktrees ignorés, préfixes exclus : `godot`), `git log --all --no-merges --author --since` en parallèle |
| `src/sources/jeu.rs` | photos `history.json` d'Ultimate + photos de `library.json` prises par Bilan (`%APPDATA%\Bilan\jeu-photos.json`) ; minutes = écart entre la dernière photo avant le lundi et la dernière du dimanche |
| `src/sources/sport.rs` | export `appli-sport-*.json` le plus récent ; catalogue recopié de l'appli ; séances = jours distincts ; séries par muscle (unilatéral = max G/D) vs objectif |
| `src/sources/memoire.rs` | `Memoire.exe --stats-semaine --json --semaine AAAA-MM-JJ`, 3 s max |

## 4. Direction artistique
Maquette B « Relevé » du socle (`examples/maquettes_bilan.rs`), reprise avec les mêmes nombres : deux panneaux de verre seulement (tableau 300 pt à gauche, zone principale), arrondi 12, marges 16, filets fins, un accent (vert de Bilan, `ModeAccent::Appli` par défaut) sur la semaine affichée, le reste en gris neutre ; barres sur un axe des semaines commun ; semaine en cours en contour. Textes courts : unités en une ou deux mots, définitions et détails en infobulles. Thème Sombre / Clair / Comme Windows, fond d'image (Spotlight par défaut), opacité du verre jusqu'à 0 % (menu ⋯ > Apparence, Ctrl+K).

## 5. Conventions
Réglages `%APPDATA%\Bilan\settings.json` (`langue`, `auteur`, `racines`, `exclure`, `memoire_exe`, `auto`, `dernier_vu`, `apparence`) ; en mode test `%APPDATA%\BilanTest` et données de démonstration. Chaque texte visible passe par `tr!` ; les noms tenus dans des tableaux (mois, jours, muscles, exercices) passent par `tr` et le test les vérifie. Ctrl+K, F1, ←/→, F5. Processus externes sans console (`CREATE_NO_WINDOW`) et avec délai.

## 6. Fonctionnalités
- 12 semaines chargées en un passage (threads), semaine terminée affichée par défaut, semaine en cours marquée « provisoire ».
- `--auto` : photo du temps de jeu, puis fenêtre ouverte sans focus seulement si le bilan de la semaine écoulée n'a pas été vu.
- Tâche planifiée quotidienne à 10 h (`StartWhenAvailable`), activable dans le menu ⋯, désactivée par défaut.
- Mise à jour `socle::update` (Desarrh/bilan).
- `--resume` : une ligne sur la semaine écoulée. `--chiffres` (≈ 100 ms) : `ecran<TAB>minutes` (aujourd'hui, `%APPDATA%\Centre\presence.tsv` écrit par le Centre), `jeu<TAB>minutes` (aujourd'hui : cumuls actuels d'Ultimate moins la photo de la veille), `commits<TAB>n` (semaine en cours, cache `chiffres-commits.json` rafraîchi en arrière-plan par `--commits` s'il a plus de 10 min) ; ligne absente = inconnu. `--photo` : photo du temps de jeu du jour, lancée une fois par jour par le Centre. Marqueur d'exe `BilanCli = "resume chiffres photo commits"`.

## 7. Mesures (12/12, mode test invisible, APPDATA redirigé, médiane de 3)
| Mesure | 0.2.1 | 0.3.0 |
|---|---|---|
| 1re image | 53 ms | 55 ms |
| CPU au repos (15 s, fenêtre ouverte) | 14 s (boucle d'images du mode test, corrigée) | 0 ms |
| RAM privée après chargement | 20,0 Mo | 24,4 Mo (fond d'image et verre) |
| Exe release | 5,7 Mo | 8,0 Mo (feature `habillage` : décodeurs d'images) |
| `--chiffres` (lancement compris) | — | ≈ 100 ms |

0.4.0 (socle v0.3.0, rien de personnalisé), 7 essais alternés avec 0.3.5 : 1re image 118 ms contre 108 ms (machine chargée, bruit de ±100 ms) ; CPU au repos 0 ms / 15 s ; RAM 24,4 Mo (inchangée) ; exe 8,4 Mo (+0,3 Mo).

## 8. Limites connues
- Jeu **approximatif** : Ultimate ne photographie qu'au rafraîchissement de sa bibliothèque (jour UTC) ; Bilan ajoute une photo à chaque lancement. Un écart entre deux photos éloignées est attribué à la semaine de la photo finale.
- Sport : dépend d'un export manuel ; une semaine après la date du fichier reste vide.
- Tâche planifiée jamais créée pendant les tests (§0) : non vérifiée sur la machine.
- Pas de tests d'interface ; `cargo test` : 16 tests (sources, constats, semaine, échelles, ancien thème, raccourcis relus, présence et jeu du jour, anglais complet).

## 9. Pistes (à valider)
- Ultimate : `sessions.jsonl` (sessions datées) pour un temps de jeu exact.
- Tube : `vues.jsonl` pour le bloc vidéos.
- Comparaison avec la même semaine du mois précédent, export HTML de la page.
