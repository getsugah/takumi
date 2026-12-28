//! Découpage réel par le moteur Orca. Exécuté seulement si `TAKUMI_ORCA` (AppRun) et
//! `TAKUMI_PROFILS` (profils préparés par `outils/orca-profils-ad5m.py`) sont définis.

use std::sync::atomic::AtomicBool;

use takumi_slicer::maillage::{Maillage, ObjetImporte};
use takumi_slicer::orca::Moteur;
use takumi_slicer::plateau::Plateau;
use takumi_slicer::profils::{Reglages, SurchargeFilament, Supports};

fn cube(c: f32) -> Maillage {
    let v = |x: f32, y: f32, z: f32| [x * c, y * c, z * c];
    let p = [v(0., 0., 0.), v(1., 0., 0.), v(1., 1., 0.), v(0., 1., 0.), v(0., 0., 1.), v(1., 0., 1.), v(1., 1., 1.), v(0., 1., 1.)];
    let f = [[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7], [0, 1, 5], [0, 5, 4], [1, 2, 6], [1, 6, 5], [2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7]];
    Maillage { sommets: f.iter().flat_map(|t| t.iter().map(|&i| p[i])).collect() }
}

#[test]
fn decoupe_de_deux_objets_places() {
    if std::env::var_os("TAKUMI_ORCA").is_none() || std::env::var_os("TAKUMI_PROFILS").is_none() {
        eprintln!("TAKUMI_ORCA / TAKUMI_PROFILS absents : essai ignoré");
        return;
    }
    let moteur = Moteur::trouver().expect("moteur");
    let profils = moteur.charger_profils().expect("profils");
    assert_eq!(profils.index.qualites.len(), 3);
    let mut plateau = Plateau::default();
    let ids = plateau.ajouter(vec![ObjetImporte { nom: "Cube".into(), maillage: cube(20.0) }, ObjetImporte { nom: "Petit".into(), maillage: cube(10.0) }]);
    plateau.deplacer(ids[0], 50.0, 30.0);
    plateau.deplacer(ids[1], -60.0, -40.0);
    let travail = std::env::temp_dir().join(format!("takumi-decoupe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&travail);
    let r = Reglages { remplissage: 20, supports: Supports::Aucun, bordure: false, ..Reglages::default() };
    // Températures d'une bobine (étiquette) à la place de celles du profil.
    let s = SurchargeFilament { buse_c: Some(212), plateau_c: Some(58) };
    let res = moteur.decouper_avec(&plateau, &profils, &r, &s, &travail, &AtomicBool::new(false)).expect("découpage");
    assert!(res.fichier.file_name().unwrap().to_string_lossy().starts_with("Cube_et_1_autres_PLA_"), "{:?}", res.fichier);
    assert_eq!(res.couches, Some(100));
    assert!(res.duree_s.unwrap() > 60.0 && res.filament_g.unwrap() > 1.0);
    // Positions respectées : le G-code (hors purge et bordure) couvre les deux emplacements.
    let t = takumi_gcode::lire(&std::fs::read(&res.fichier).unwrap()).expect("G-code");
    assert!((t.min[0] - -65.0).abs() < 1.5 && (t.max[0] - 60.0).abs() < 1.5, "x {:?} {:?}", t.min, t.max);
    assert!((t.min[1] - -45.0).abs() < 1.5 && (t.max[1] - 40.0).abs() < 1.5, "y {:?} {:?}", t.min, t.max);
    let g = std::fs::read_to_string(travail.join("resultat/plate_1.gcode")).unwrap();
    assert!(g.contains("; sparse_infill_density = 20%") && g.contains("; brim_type = no_brim"));
    assert!(g.contains("; nozzle_temperature = 212") && g.contains("; hot_plate_temp = 58"), "températures de la bobine absentes");
    // Plateau de l'AD5M (PEI texturé) et température de la bobine dès la première couche.
    assert!(g.contains("; curr_bed_type = Textured PEI Plate"), "type de plateau");
    assert!(g.contains("; initial_layer_speed = 30") && g.contains("; slow_down_layers = 3"), "première couche lente");
    assert!(g.contains("M190 S58") && g.contains("M140 S58"), "consignes du plateau");
    assert!(!g.lines().any(|l| (l.starts_with("M140 S") || l.starts_with("M190 S")) && !l.starts_with("M140 S58") && !l.starts_with("M190 S58") && !l.starts_with("M140 S0")), "autre consigne de plateau");
    std::fs::remove_dir_all(&travail).ok();
}
