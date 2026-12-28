//! Découpage par le moteur OrcaSlicer lancé en sous-processus, sans interface (décision D3).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;
use thiserror::Error;

use crate::plateau::Plateau;
use crate::profils::{ErreurProfils, Profils, Reglages, SurchargeFilament};

/// Emplacements installés par le paquet `takumi-orca`.
pub const MOTEUR_INSTALLE: &str = "/usr/lib/takumi-orca/AppRun";
pub const PROFILS_INSTALLES: &str = "/usr/share/takumi-orca/profils";
/// Durée maximale d'un découpage.
pub const DUREE_MAX: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, Error)]
pub enum ErreurDecoupe {
    #[error("moteur de découpage introuvable ({0}) : installez le paquet takumi-orca")]
    MoteurAbsent(PathBuf),
    #[error(transparent)]
    Profils(#[from] ErreurProfils),
    #[error("{0}")]
    Plateau(String),
    #[error("préparation du découpage impossible : {0}")]
    Fichiers(#[from] std::io::Error),
    #[error("découpage annulé")]
    Annule,
    #[error("découpage trop long (plus de 30 minutes), arrêté")]
    TropLong,
    #[error("le moteur de découpage a échoué : {0}")]
    Echec(String),
}

#[derive(Debug, Clone)]
pub struct Moteur {
    pub executable: PathBuf,
    pub profils: PathBuf,
}

/// Résultat d'un découpage réussi.
#[derive(Debug, Clone, Serialize)]
pub struct Resultat {
    /// Fichier à envoyer (`.gcode.3mf`), nommé d'après l'objet, la matière et la durée.
    pub fichier: PathBuf,
    pub duree_s: Option<f64>,
    pub filament_g: Option<f64>,
    pub filament_m: Option<f64>,
    pub couches: Option<u32>,
    pub avertissements: Vec<String>,
}

impl Moteur {
    /// Moteur installé, ou désigné par `TAKUMI_ORCA` (AppRun) et `TAKUMI_PROFILS`.
    pub fn trouver() -> Result<Moteur, ErreurDecoupe> {
        let executable = std::env::var_os("TAKUMI_ORCA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(MOTEUR_INSTALLE));
        let profils = std::env::var_os("TAKUMI_PROFILS").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(PROFILS_INSTALLES));
        if !executable.is_file() {
            return Err(ErreurDecoupe::MoteurAbsent(executable));
        }
        Ok(Moteur { executable, profils })
    }

    pub fn charger_profils(&self) -> Result<Profils, ErreurProfils> {
        Profils::charger(&self.profils)
    }

    /// Découpe le plateau dans `travail` (dossier vide, créé au besoin). `annuler` arrête le moteur.
    pub fn decouper(&self, plateau: &Plateau, profils: &Profils, reglages: &Reglages, travail: &Path, annuler: &AtomicBool) -> Result<Resultat, ErreurDecoupe> {
        self.decouper_avec(plateau, profils, reglages, &SurchargeFilament::default(), travail, annuler)
    }

    /// Comme [`Moteur::decouper`], avec les températures propres à une bobine.
    pub fn decouper_avec(&self, plateau: &Plateau, profils: &Profils, reglages: &Reglages, surcharge: &SurchargeFilament, travail: &Path, annuler: &AtomicBool) -> Result<Resultat, ErreurDecoupe> {
        if let Some(p) = plateau.verifier().first() {
            return Err(ErreurDecoupe::Plateau(p.message.clone()));
        }
        let reglages = profils.valider(reglages);
        std::fs::create_dir_all(travail)?;
        let jeu = profils.ecrire_jeu_avec(&reglages, surcharge, travail)?;
        let modeles = plateau.ecrire_stl(travail)?;
        let sortie = travail.join("resultat");
        let journal = std::fs::File::create(travail.join("orca.log"))?;
        let mut commande = Command::new(&self.executable);
        commande
            .current_dir(travail)
            .arg("--datadir")
            .arg(travail.join("donnees-orca"))
            .args(["--slice", "0", "--arrange", "0", "--orient", "0"])
            .arg("--load-settings")
            .arg(format!("{};{}", jeu.machine.display(), jeu.processus.display()))
            .arg("--load-filaments")
            .arg(&jeu.filament)
            .arg("--outputdir")
            .arg(&sortie)
            .args(["--export-3mf", "plateau.gcode.3mf"])
            .args(&modeles)
            // Sans affichage : le moteur reste en ligne de commande (sous Wayland, il tente
            // d'ouvrir une fenêtre OpenGL pour les vignettes et peut échouer).
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DISPLAY")
            .stdin(Stdio::null())
            .stdout(journal.try_clone()?)
            .stderr(journal);
        tracing::info!("découpage : {} objet(s), {}", modeles.len(), reglages.qualite);
        let debut = Instant::now();
        let mut enfant = commande.spawn().map_err(|e| ErreurDecoupe::Echec(format!("lancement impossible : {e}")))?;
        let statut = loop {
            if let Some(s) = enfant.try_wait()? {
                break s;
            }
            if annuler.load(Ordering::Relaxed) || debut.elapsed() > DUREE_MAX {
                let _ = enfant.kill();
                let _ = enfant.wait();
                return Err(if annuler.load(Ordering::Relaxed) { ErreurDecoupe::Annule } else { ErreurDecoupe::TropLong });
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let rapport: Option<serde_json::Value> = std::fs::read(sortie.join("result.json")).ok().and_then(|o| serde_json::from_slice(&o).ok());
        let code = rapport.as_ref().and_then(|r| r["return_code"].as_i64());
        let produit = sortie.join("plateau.gcode.3mf");
        if !statut.success() || code != Some(0) || !produit.is_file() {
            let message = rapport
                .as_ref()
                .and_then(|r| r["error_string"].as_str().map(String::from))
                .filter(|m| !m.is_empty() && m != "Success.")
                .unwrap_or_else(|| derniere_ligne(&travail.join("orca.log")).unwrap_or_else(|| format!("code de sortie {:?}", statut.code())));
            return Err(ErreurDecoupe::Echec(message));
        }
        let mut avertissements = Vec::new();
        if let Some(r) = &rapport {
            for w in r["warnings"].as_array().into_iter().flatten() {
                let t = w.get("msg").and_then(|m| m.as_str()).or(w.as_str()).unwrap_or_default();
                if !t.is_empty() {
                    avertissements.push(t.to_string());
                }
            }
            for p in r["sliced_plates"].as_array().into_iter().flatten() {
                if let Some(t) = p["warning_message"].as_str().filter(|t| !t.is_empty()) {
                    avertissements.push(t.to_string());
                }
            }
        }
        let gcode = std::fs::read_to_string(sortie.join("plate_1.gcode")).unwrap_or_default();
        let stats = statistiques(&gcode);
        let matiere = profils.filament(&reglages.filament).map(|f| f.matiere.clone()).unwrap_or_default();
        let nom = nom_resultat(plateau, &matiere, stats.duree_s);
        let fichier = travail.join(&nom);
        std::fs::rename(&produit, &fichier)?;
        tracing::info!("découpage terminé en {:.1} s : {nom}", debut.elapsed().as_secs_f64());
        let noms: Vec<String> = plateau.objets().iter().map(|o| o.nom.clone()).collect();
        let mut avertissements: Vec<String> = avertissements.iter().flat_map(|a| a.lines().map(str::trim).filter(|l| !l.is_empty()).map(|l| traduire(l, &noms)).collect::<Vec<_>>()).collect();
        avertissements.dedup();
        Ok(Resultat { fichier, duree_s: stats.duree_s, filament_g: stats.filament_g, filament_m: stats.filament_m, couches: stats.couches, avertissements })
    }
}

/// Avertissements connus du moteur (sources d'OrcaSlicer 2.5.4), en français et avec un conseil.
/// `{}` : nom de l'objet. Un message inconnu reste en anglais, signalé comme tel.
const TRADUCTIONS: &[(&str, &str, &str)] = &[
    ("It seems object ", " has floating regions. Please re-orient the object or enable support generation.", "« {} » a des parties qui commencent dans le vide : elles s'imprimeraient en l'air. Tournez l'objet pour les poser sur le plateau, ou activez les supports."),
    ("It seems object ", " has a floating cantilever. Please re-orient the object or enable support generation.", "« {} » a une partie en porte-à-faux, qui avance dans le vide sans appui : elle risque de s'affaisser. Tournez l'objet pour la poser sur le plateau, ou activez les supports."),
    ("It seems object ", " has large overhangs. Please re-orient the object or enable support generation.", "« {} » a de grands surplombs : ils risquent de s'affaisser ou d'être irréguliers. Tournez l'objet ou activez les supports."),
    ("", " is too close to others, and collisions may be caused.", "« {} » est trop près d'un autre objet : la buse pourrait les heurter. Écartez-les ou cliquez sur « Disposer »."),
    ("", " is too close to exclusion area. There may be collisions when printing.", "« {} » est trop près d'une zone interdite du plateau : risque de collision pendant l'impression."),
    ("", " is too close to the clumping detection area. There may be collisions when printing.", "« {} » est trop près de la zone de détection du plateau : risque de collision pendant l'impression."),
];

/// Traduit un avertissement du moteur ; les fichiers « objet-N.stl » redeviennent les noms des objets.
pub fn traduire(message: &str, noms: &[String]) -> String {
    let nom_objet = |s: &str| -> String {
        s.strip_prefix("objet-")
            .and_then(|r| r.strip_suffix(".stl"))
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|n| noms.get(n.wrapping_sub(1)))
            .cloned()
            .unwrap_or_else(|| s.to_string())
    };
    for (debut, fin, fr) in TRADUCTIONS {
        if let Some(milieu) = message.strip_prefix(debut).and_then(|r| r.strip_suffix(fin)) {
            return fr.replace("{}", &nom_objet(milieu.trim()));
        }
    }
    let mut texte = message.to_string();
    for (i, n) in noms.iter().enumerate() {
        texte = texte.replace(&format!("objet-{}.stl", i + 1), &format!("« {n} »"));
    }
    format!("{texte} (message du moteur, non traduit)")
}

fn derniere_ligne(journal: &Path) -> Option<String> {
    let t = std::fs::read_to_string(journal).ok()?;
    t.lines().rev().map(str::trim).find(|l| !l.is_empty()).map(|l| l.chars().take(300).collect())
}

#[derive(Debug, Default, PartialEq)]
pub struct Statistiques {
    pub duree_s: Option<f64>,
    pub filament_g: Option<f64>,
    pub filament_m: Option<f64>,
    pub couches: Option<u32>,
}

/// Statistiques annoncées dans les commentaires du G-code d'Orca.
pub fn statistiques(gcode: &str) -> Statistiques {
    let mut s = Statistiques::default();
    let valeur = |l: &str| l.split_once('=').map(|(_, v)| v.trim().to_string());
    for l in gcode.lines().filter(|l| l.starts_with(';')) {
        let l = l.trim_start_matches(';').trim();
        if l.starts_with("estimated printing time (normal mode)") {
            s.duree_s = valeur(l).and_then(|v| duree(&v));
        } else if l.starts_with("total filament used [g]") {
            s.filament_g = valeur(l).and_then(|v| v.split(',').next().and_then(|x| x.trim().parse().ok()));
        } else if l.starts_with("filament used [mm]") {
            s.filament_m = valeur(l).and_then(|v| v.split(',').next().and_then(|x| x.trim().parse::<f64>().ok())).map(|mm| mm / 1000.0);
        } else if l.starts_with("total layers count") {
            s.couches = valeur(l).and_then(|v| v.parse().ok());
        }
    }
    s
}

/// « 1d 2h 3m 4s » → secondes.
fn duree(t: &str) -> Option<f64> {
    let mut total = 0.0;
    let mut vu = false;
    for m in t.split_whitespace() {
        let (n, u) = m.split_at(m.find(|c: char| c.is_alphabetic())?);
        let n: f64 = n.parse().ok()?;
        total += n * match u {
            "d" => 86400.0,
            "h" => 3600.0,
            "m" => 60.0,
            "s" => 1.0,
            _ => return None,
        };
        vu = true;
    }
    vu.then_some(total)
}

/// Nom du fichier produit, à la manière d'Orca : `Objet_PLA_1h2m.gcode.3mf`.
pub fn nom_resultat(plateau: &Plateau, matiere: &str, duree_s: Option<f64>) -> String {
    let objets = plateau.objets();
    let mut base: String = objets.first().map(|o| o.nom.as_str()).unwrap_or("Plateau").chars().map(|c| if c.is_alphanumeric() || "-_ ".contains(c) { c } else { '_' }).collect();
    base = base.trim().chars().take(60).collect();
    if base.is_empty() {
        base = "Plateau".into();
    }
    if objets.len() > 1 {
        base.push_str(&format!("_et_{}_autres", objets.len() - 1));
    }
    let mut nom = base;
    if !matiere.is_empty() {
        nom.push('_');
        nom.push_str(&matiere.replace(|c: char| !c.is_alphanumeric() && c != '-', ""));
    }
    if let Some(d) = duree_s {
        let d = d.round() as u64;
        let (h, m, s) = (d / 3600, d % 3600 / 60, d % 60);
        nom.push('_');
        nom.push_str(&if h > 0 { format!("{h}h{m}m") } else { format!("{m}m{s}s") });
    }
    format!("{nom}.gcode.3mf")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maillage::{Maillage, ObjetImporte};

    #[test]
    fn statistiques_du_gcode_orca() {
        let g = "; HEADER\n; total layers count = 100\n; filament used [mm] = 1234.5\n; total filament used [g] = 3.68\n; estimated printing time (normal mode) = 1h 2m 4s\nG1 X0\n";
        let s = statistiques(g);
        assert_eq!(s, Statistiques { duree_s: Some(3724.0), filament_g: Some(3.68), filament_m: Some(1.2345), couches: Some(100) });
        assert_eq!(duree("12m 4s"), Some(724.0));
        assert_eq!(duree(""), None);
    }

    #[test]
    fn avertissements_traduits() {
        let noms = vec!["Fractal_North_AirGuide_140mm".to_string()];
        let t = traduire("It seems object objet-1.stl has a floating cantilever. Please re-orient the object or enable support generation.", &noms);
        assert!(t.starts_with("« Fractal_North_AirGuide_140mm » a une partie en porte-à-faux"), "{t}");
        assert_eq!(traduire("Something new about objet-1.stl", &noms), "Something new about « Fractal_North_AirGuide_140mm » (message du moteur, non traduit)");
        assert!(traduire("objet-9.stl is too close to others, and collisions may be caused.", &noms).starts_with("« objet-9.stl » est trop près"));
    }

    #[test]
    fn nom_du_fichier_produit() {
        let mut p = Plateau::default();
        let tri = Maillage { sommets: vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 1.]] };
        p.ajouter(vec![ObjetImporte { nom: "Boat/v2".into(), maillage: tri.clone() }]);
        assert_eq!(nom_resultat(&p, "PLA", Some(843.0)), "Boat_v2_PLA_14m3s.gcode.3mf");
        p.ajouter(vec![ObjetImporte { nom: "x".into(), maillage: tri }]);
        assert_eq!(nom_resultat(&p, "PLA-CF", Some(3725.0)), "Boat_v2_et_1_autres_PLA-CF_1h2m.gcode.3mf");
    }

    #[test]
    fn moteur_absent_signale() {
        let m = Moteur { executable: "/nulle/part/AppRun".into(), profils: "/nulle/part".into() };
        assert!(m.charger_profils().is_err());
        // SAFETY (test) : variable propre au processus de test, lue juste après.
        unsafe { std::env::set_var("TAKUMI_ORCA", "/nulle/part/AppRun") };
        assert!(matches!(Moteur::trouver(), Err(ErreurDecoupe::MoteurAbsent(_))));
        unsafe { std::env::remove_var("TAKUMI_ORCA") };
    }
}
