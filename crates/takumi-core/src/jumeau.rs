//! Jumeau 3D : copie virtuelle de l'impression en cours, d'après le G-code et l'état observé.
//!
//! L'Adventurer 5M ne permet pas de récupérer un fichier qu'elle contient : le jumeau n'est
//! possible que pour un fichier dont Takumi a une copie locale (envoyé par Takumi, conservé
//! dans `donnees/fichiers`) ou que l'utilisateur ouvre depuis l'ordinateur.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;
use takumi_gcode::{Maillage, Trajets};
use takumi_printer::modele::Statut;

use crate::surveillance::Vue;

/// Nombre de copies locales conservées (les plus anciennes sont supprimées).
pub const COPIES_MAX: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// Copie conservée lors d'un envoi par Takumi.
    CopieEnvoi,
    /// Fichier ouvert par l'utilisateur.
    Ouvert,
}

/// G-code analysé et prêt à dessiner.
pub struct ModeleJumeau {
    /// Nom du fichier (comparé au nom du travail annoncé par l'imprimante).
    pub nom: String,
    pub source: Source,
    pub couches_z: Vec<f32>,
    pub couches_annoncees: Option<u32>,
    pub duree_annoncee_s: Option<f64>,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub maillage: Maillage,
}

impl std::fmt::Debug for ModeleJumeau {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ModeleJumeau").field("nom", &self.nom).field("couches", &self.couches_z.len()).finish()
    }
}

impl ModeleJumeau {
    pub fn depuis_octets(nom: &str, octets: &[u8], source: Source) -> Result<Self, takumi_gcode::ErreurGcode> {
        let t: Trajets = takumi_gcode::lire(octets)?;
        let maillage = takumi_gcode::maillage(&t);
        Ok(Self {
            nom: nom.to_string(),
            source,
            couches_z: t.couches.iter().map(|c| c.z).collect(),
            couches_annoncees: t.entete.couches,
            duree_annoncee_s: t.entete.duree_s,
            min: t.min,
            max: t.max,
            maillage,
        })
    }

    pub fn depuis_fichier(chemin: &Path, source: Source) -> Result<Self, String> {
        let nom = chemin.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let taille = std::fs::metadata(chemin).map_err(|e| format!("« {nom} » illisible : {e}"))?.len();
        if taille > takumi_gcode::TAILLE_MAX {
            return Err(format!("« {nom} » est trop volumineux pour la vue 3D."));
        }
        let octets = std::fs::read(chemin).map_err(|e| format!("« {nom} » illisible : {e}"))?;
        Self::depuis_octets(&nom, &octets, source).map_err(|e| format!("« {nom} » : {e}"))
    }
}

/// Dossier des copies locales des fichiers envoyés.
pub fn dossier_copies(donnees: &Path) -> PathBuf {
    donnees.join("fichiers")
}

/// Nom de fichier sûr (pas de chemin, pas de fichier caché).
fn nom_sur(nom: &str) -> Option<&str> {
    let n = Path::new(nom).file_name()?.to_str()?;
    (!n.starts_with('.') && n == nom).then_some(n)
}

/// Conserve une copie locale d'un fichier envoyé, puis supprime les plus anciennes.
pub fn conserver_copie(donnees: &Path, source: &Path) -> std::io::Result<PathBuf> {
    let dossier = dossier_copies(donnees);
    std::fs::create_dir_all(&dossier)?;
    let nom = source.file_name().and_then(|n| n.to_str()).and_then(nom_sur).ok_or_else(|| std::io::Error::other("nom de fichier invalide"))?;
    let cible = dossier.join(nom);
    let temporaire = dossier.join(format!(".{nom}.partiel"));
    std::fs::copy(source, &temporaire)?;
    std::fs::rename(&temporaire, &cible)?;
    let mut copies: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(&dossier)?
        .filter_map(|e| e.ok())
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    copies.sort_by_key(|c| std::cmp::Reverse(c.0));
    for (_, ancien) in copies.into_iter().skip(COPIES_MAX) {
        let _ = std::fs::remove_file(ancien);
    }
    Ok(cible)
}

/// Copie locale correspondant au nom annoncé par l'imprimante, si elle existe.
pub fn copie_pour(donnees: &Path, nom: &str) -> Option<PathBuf> {
    let p = dossier_copies(donnees).join(nom_sur(nom)?);
    p.is_file().then_some(p)
}

/// Ce que la vue 3D doit afficher (JSON pour l'interface).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct JumeauUi {
    /// « aucun », « apercu », « preparation », « impression », « pause », « terminee », « autre_fichier »
    pub phase: &'static str,
    pub message: String,
    pub fichier: Option<String>,
    pub source: Option<Source>,
    pub travail: Option<String>,
    pub couches: usize,
    pub couches_annoncees: Option<u32>,
    /// Couche en cours (à partir de 1), si connue.
    pub couche: Option<usize>,
    /// Sommets : couches terminées [0, imprime) ; couche en cours [imprime, courant) ; reste.
    pub imprime: u32,
    pub courant: u32,
    pub total: u32,
    /// Position de la buse dans le repère de la scène (x, z, −y), si connue.
    pub buse: Option<[f64; 3]>,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub simplifie: bool,
}

fn meme_nom(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// Calcule l'affichage. `derniere` : dernière couche fiable (conservée entre deux appels, car
/// l'imprimante annonce une couche fantôme pendant le réchauffage de reprise).
pub fn affichage(modele: Option<&Arc<ModeleJumeau>>, vue: &Vue, derniere: &mut Option<usize>) -> JumeauUi {
    let etat = vue.etat.as_ref();
    let statut = etat.and_then(|e| e.statut.clone());
    let en_travail = statut.as_ref().is_some_and(|s| s.travail_en_cours() || *s == Statut::Terminee);
    let travail = etat.and_then(|e| e.travail.fichier.clone()).filter(|f| en_travail && !f.is_empty());
    let Some(m) = modele else {
        let message = match &travail {
            Some(f) => format!(
                "Aucune copie locale de « {f} ». L'imprimante ne permet pas de récupérer ses fichiers : la vue 3D est disponible pour les fichiers envoyés par Takumi, ou en ouvrant le même fichier depuis l'ordinateur."
            ),
            None => "Ouvrez un fichier G-code ou 3MF découpé pour le voir en 3D. Pendant une impression envoyée par Takumi, la vue suit l'avancement couche par couche.".into(),
        };
        return JumeauUi {
            phase: "aucun",
            message,
            fichier: None,
            source: None,
            travail,
            couches: 0,
            couches_annoncees: None,
            couche: None,
            imprime: 0,
            courant: 0,
            total: 0,
            buse: None,
            min: [0.0; 3],
            max: [0.0; 3],
            simplifie: false,
        };
    };
    let n = m.couches_z.len();
    let debuts = &m.maillage.debuts;
    let total = m.maillage.nombre_sommets();
    let base = |phase, message: String, couche: Option<usize>, imprime: u32, courant: u32| JumeauUi {
        phase,
        message,
        fichier: Some(m.nom.clone()),
        source: Some(m.source),
        travail: travail.clone(),
        couches: n,
        couches_annoncees: m.couches_annoncees,
        couche,
        imprime,
        courant,
        total,
        buse: None,
        min: m.min,
        max: m.max,
        simplifie: m.maillage.simplifie,
    };
    let correspond = travail.as_deref().is_some_and(|t| meme_nom(t, &m.nom));
    if !correspond {
        *derniere = None;
        let message = match &travail {
            Some(t) => format!("Aperçu de « {} » : ce n'est pas le fichier en cours d'impression (« {t} »).", m.nom),
            None => format!("Aperçu de « {} » ({n} couches).", m.nom),
        };
        let phase = if travail.is_some() { "autre_fichier" } else { "apercu" };
        return base(phase, message, None, total, total);
    }
    let e = etat.expect("travail en cours");
    let statut = statut.expect("statut");
    let progression = e.travail.progression.unwrap_or(0.0);
    let couche_imprimante = e.travail.couche.filter(|c| *c > 0).map(|c| (c as usize - 1).min(n.saturating_sub(1)));
    let mut ui = match statut {
        Statut::Terminee => base("terminee", format!("Impression terminée : {n} couches."), Some(n), total, total),
        _ if progression <= 0.0 && couche_imprimante.is_none() => {
            *derniere = None;
            base("preparation", "Préparation : chauffe et nivellement, l'impression n'a pas commencé.".into(), None, 0, 0)
        }
        _ => {
            // Réchauffage de reprise : couche fantôme ignorée, dernière couche fiable conservée.
            let k = if statut == Statut::Chauffe { derniere.or(couche_imprimante) } else { couche_imprimante.or(*derniere) };
            let k = k.unwrap_or(0);
            if statut != Statut::Chauffe {
                *derniere = Some(k);
            }
            let (phase, message) = if matches!(statut, Statut::EnPause | Statut::PauseEnCours) {
                ("pause", format!("En pause à la couche {} sur {n}.", k + 1))
            } else {
                ("impression", format!("Couche {} sur {n}.", k + 1))
            };
            base(phase, message, Some(k + 1), debuts[k], debuts[k + 1])
        }
    };
    ui.buse = e.position.map(|(x, y, z)| [x, z, -y]);
    ui
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surveillance::EtatConnexion;
    use std::collections::VecDeque;
    use std::time::SystemTime;
    use takumi_printer::modele::{EtatImprimante, TravailEnCours};

    const GCODE: &str = "G90\nM83\nG1 Z.2\nG1 X0 Y0\nG1 X10 E1\nG1 Z.4\nG1 X0 E1\nG1 Z.6\nG1 X10 E1\n";

    fn modele() -> Arc<ModeleJumeau> {
        Arc::new(ModeleJumeau::depuis_octets("cube.gcode", GCODE.as_bytes(), Source::CopieEnvoi).unwrap())
    }

    fn vue(statut: Statut, fichier: &str, progression: f64, couche: u64) -> Vue {
        let mut e = EtatImprimante::vide(SystemTime::UNIX_EPOCH);
        e.statut = Some(statut);
        e.position = Some((1.0, 2.0, 3.0));
        e.travail = TravailEnCours { fichier: Some(fichier.into()), progression: Some(progression), couche: Some(couche), couches_total: Some(3), ..Default::default() };
        Vue { connexion: EtatConnexion::Connectee, identite: None, etat: Some(e), derniere_reussite: None, temperatures: VecDeque::new() }
    }

    #[test]
    fn suit_les_couches_et_ignore_la_couche_fantome() {
        let m = modele();
        let d = &m.maillage.debuts;
        let mut der = None;
        let p = affichage(Some(&m), &vue(Statut::Impression, "cube.gcode", 0.0, 0), &mut der);
        assert_eq!((p.phase, p.imprime, p.courant), ("preparation", 0, 0));
        let i = affichage(Some(&m), &vue(Statut::Impression, "CUBE.gcode", 0.4, 2), &mut der);
        assert_eq!((i.phase, i.couche, i.imprime, i.courant), ("impression", Some(2), d[1], d[2]));
        assert_eq!(i.buse, Some([1.0, 3.0, -2.0]));
        let pause = affichage(Some(&m), &vue(Statut::EnPause, "cube.gcode", 0.4, 2), &mut der);
        assert_eq!(pause.phase, "pause");
        // Reprise : l'imprimante annonce la dernière couche (3), la vue reste à la couche 2.
        let r = affichage(Some(&m), &vue(Statut::Chauffe, "cube.gcode", 0.4, 3), &mut der);
        assert_eq!(r.couche, Some(2));
        let f = affichage(Some(&m), &vue(Statut::Terminee, "cube.gcode", 1.0, 3), &mut der);
        assert_eq!((f.phase, f.imprime), ("terminee", m.maillage.nombre_sommets()));
    }

    #[test]
    fn autre_fichier_et_sans_modele() {
        let m = modele();
        let mut der = None;
        let a = affichage(Some(&m), &vue(Statut::Impression, "autre.3mf", 0.5, 2), &mut der);
        assert_eq!(a.phase, "autre_fichier");
        assert!(a.message.contains("autre.3mf"));
        let mut repos = vue(Statut::Prete, "", 0.0, 0);
        repos.etat.as_mut().unwrap().travail.fichier = None;
        assert_eq!(affichage(Some(&m), &repos, &mut der).phase, "apercu");
        let s = affichage(None, &vue(Statut::Impression, "obj.3mf", 0.5, 2), &mut der);
        assert_eq!(s.phase, "aucun");
        assert!(s.message.contains("Aucune copie locale de « obj.3mf »"));
    }

    #[test]
    fn copies_conservees_et_limitees() {
        let dir = std::env::temp_dir().join(format!("takumi-copies-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("a.gcode");
        std::fs::write(&src, GCODE).unwrap();
        let c = conserver_copie(&dir.join("donnees"), &src).unwrap();
        assert_eq!(copie_pour(&dir.join("donnees"), "a.gcode"), Some(c));
        assert_eq!(copie_pour(&dir.join("donnees"), "../a.gcode"), None);
        assert_eq!(copie_pour(&dir.join("donnees"), "b.gcode"), None);
        for i in 0..COPIES_MAX + 3 {
            let s = dir.join(format!("f{i}.gcode"));
            std::fs::write(&s, GCODE).unwrap();
            conserver_copie(&dir.join("donnees"), &s).unwrap();
        }
        assert_eq!(std::fs::read_dir(dossier_copies(&dir.join("donnees"))).unwrap().count(), COPIES_MAX);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
