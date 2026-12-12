//! Tâche planifiée Windows « Bilan (ouverture du lundi) » (nom gardé) : chaque jour à 10 h (ou dès que le PC est allumé),
//! lance `Recap.exe --auto`, qui photographie le temps de jeu et n'ouvre la fenêtre
//! que si le bilan de la semaine écoulée n'a pas encore été vu. Pas d'admin : déclencheur horaire.
//! Activée seulement depuis les réglages, jamais pendant les tests (règle §0).

use crate::sources::{commande, sortie};
use socle::tr;
use std::time::Duration;

const NOM: &str = "Bilan (ouverture du lundi)";

fn xml(exe: &str) -> String {
    let exe = exe.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers><CalendarTrigger><StartBoundary>2026-01-05T10:00:00</StartBoundary><ScheduleByDay><DaysInterval>1</DaysInterval></ScheduleByDay></CalendarTrigger></Triggers>
  <Principals><Principal id="Author"><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings><StartWhenAvailable>true</StartWhenAvailable><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>7</Priority></Settings>
  <Actions Context="Author"><Exec><Command>{exe}</Command><Arguments>--auto</Arguments></Exec></Actions>
</Task>"#
    )
}

/// Crée (ou remplace) la tâche pour l'exe courant.
pub fn activer() -> Result<(), String> {
    if socle::testmode::enabled() {
        return Err(tr!("mode test : tâche non créée").into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let f = std::env::temp_dir().join("bilan-tache.xml");
    // schtasks attend de l'UTF-16 avec BOM quand l'en-tête l'annonce.
    let mut b = vec![0xFF, 0xFE];
    for u in xml(&exe.to_string_lossy()).encode_utf16() {
        b.extend_from_slice(&u.to_le_bytes());
    }
    std::fs::write(&f, b).map_err(|e| e.to_string())?;
    let mut c = commande("schtasks");
    c.args(["/Create", "/F", "/TN", NOM, "/XML"]).arg(&f);
    let ok = sortie(c, Duration::from_secs(10)).is_some();
    let _ = std::fs::remove_file(&f);
    if ok { Ok(()) } else { Err(tr!("le Planificateur de tâches a refusé de créer la tâche").into()) }
}

/// Renommage Bilan → Recap : la tâche existante qui lance encore l'ancien `Bilan.exe` est
/// recréée (même nom) vers l'exe courant. Rien si elle n'existe pas.
pub fn migrer() {
    let Ok(exe) = std::env::current_exe() else { return };
    let mut c = commande("schtasks");
    c.args(["/Query", "/TN", NOM, "/XML"]);
    let Some(o) = sortie(c, Duration::from_secs(10)) else { return };
    if vise_ancien(&String::from_utf8_lossy(&o), &exe.to_string_lossy()) {
        let _ = activer();
    }
}

fn vise_ancien(xml: &str, exe: &str) -> bool {
    let x = xml.replace('\0', "").to_lowercase();
    x.contains("\\bilan.exe</command>") && !x.contains(&format!("{}</command>", exe.to_lowercase()))
}

pub fn desactiver() -> Result<(), String> {
    let mut c = commande("schtasks");
    c.args(["/Delete", "/F", "/TN", NOM]);
    sortie(c, Duration::from_secs(10)).map(|_| ()).ok_or_else(|| tr!("tâche introuvable ou suppression refusée").into())
}

#[cfg(test)]
mod tests_migrer {
    #[test]
    fn tache_vers_recap() {
        let x = super::xml(r"C:\Dev\bilan\dist\Bilan.exe");
        assert!(super::vise_ancien(&x, r"C:\Dev\bilan\dist\Recap.exe"));
        assert!(!super::vise_ancien(&x, r"C:\Dev\bilan\dist\Bilan.exe"));
        assert!(!super::vise_ancien(&super::xml(r"C:\Dev\bilan\dist\Recap.exe"), r"C:\Dev\bilan\dist\Recap.exe"));
    }
}
