//! Modèle d'état commun à toutes les imprimantes, indépendant du protocole.
//!
//! Règle : une information que l'imprimante ne fournit pas vaut `None` (« indisponible »),
//! jamais une valeur par défaut qui pourrait passer pour une mesure.

use std::collections::BTreeSet;
use std::time::SystemTime;

/// Fonctions qu'une imprimante prend réellement en charge, déclarées par son adaptateur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Capacite {
    LectureTemperatures,
    LectureProgression,
    LecturePosition,
    LectureEclairage,
    LectureErreurs,
    LectureStockage,
    // Commandes (phase 2) : déclarées seulement une fois validées sur l'imprimante.
    CommandeEclairage,
    EnvoiFichier,
    DemarrageImpression,
    PauseReprise,
    Annulation,
    Camera,
}

pub type Capacites = BTreeSet<Capacite>;

/// Commande qui agit sur l'imprimante (mouvement, chauffe, impression, stockage, éclairage).
///
/// Toute action est soumise à une confirmation humaine dans `takumi-core` ; les tests
/// automatisés ne l'envoient qu'au simulateur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Eclairage(bool),
    Pause,
    Reprise,
    Annulation,
    /// Lance un fichier déjà présent sur l'imprimante.
    Imprimer { fichier: String, nivellement: bool },
    /// Valide à distance le message de fin d'impression (plateau libéré) : « completed » → « ready ».
    ValiderFin,
}

impl Action {
    /// Vrai si l'action provoque mouvement ou chauffe.
    pub fn physique(&self) -> bool {
        !matches!(self, Action::Eclairage(_) | Action::ValiderFin)
    }

    pub fn libelle(&self) -> String {
        match self {
            Action::Eclairage(true) => "Allumer l'éclairage".into(),
            Action::Eclairage(false) => "Éteindre l'éclairage".into(),
            Action::Pause => "Mettre l'impression en pause".into(),
            Action::Reprise => "Reprendre l'impression".into(),
            Action::Annulation => "Annuler l'impression".into(),
            Action::ValiderFin => "Valider la fin d'impression".into(),
            Action::Imprimer { fichier, nivellement } => {
                format!("Imprimer « {fichier} »{}", if *nivellement { " avec nivellement" } else { "" })
            }
        }
    }
}

/// Options d'envoi d'un fichier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OptionsEnvoi {
    /// Lance l'impression dès la fin du transfert.
    pub imprimer: bool,
    /// Nivellement automatique avant l'impression.
    pub nivellement: bool,
}

/// État de l'imprimante, ramené à un vocabulaire commun.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Statut {
    Prete,
    Chauffe,
    Impression,
    PauseEnCours,
    EnPause,
    AnnulationEnCours,
    Annulee,
    Terminee,
    Erreur,
    Calibration,
    /// Occupée à autre chose (transfert de fichier, préparation…). Le texte d'origine est gardé.
    Occupee(String),
    /// Valeur non reconnue, conservée telle quelle.
    Inconnu(String),
}

impl Statut {
    /// Libellé français destiné à l'utilisateur.
    pub fn libelle(&self) -> &str {
        match self {
            Statut::Prete => "Prête",
            Statut::Chauffe => "Chauffe en cours",
            Statut::Impression => "Impression en cours",
            Statut::PauseEnCours => "Mise en pause…",
            Statut::EnPause => "En pause",
            Statut::AnnulationEnCours => "Annulation…",
            Statut::Annulee => "Impression annulée",
            Statut::Terminee => "Impression terminée",
            Statut::Erreur => "Erreur",
            Statut::Calibration => "Calibration en cours",
            Statut::Occupee(_) => "Occupée",
            Statut::Inconnu(t) => t,
        }
    }

    /// Identifiant stable (pour l'interface et l'historique).
    pub fn code(&self) -> &str {
        match self {
            Statut::Prete => "prete",
            Statut::Chauffe => "chauffe",
            Statut::Impression => "impression",
            Statut::PauseEnCours => "pause_en_cours",
            Statut::EnPause => "en_pause",
            Statut::AnnulationEnCours => "annulation_en_cours",
            Statut::Annulee => "annulee",
            Statut::Terminee => "terminee",
            Statut::Erreur => "erreur",
            Statut::Calibration => "calibration",
            Statut::Occupee(_) => "occupee",
            Statut::Inconnu(_) => "inconnu",
        }
    }

    /// Vrai si un travail d'impression est en cours (y compris chauffe et pause).
    pub fn travail_en_cours(&self) -> bool {
        matches!(
            self,
            Statut::Chauffe
                | Statut::Impression
                | Statut::PauseEnCours
                | Statut::EnPause
                | Statut::AnnulationEnCours
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Temperature {
    pub actuelle: f64,
    /// Consigne ; 0 signifie qu'aucune chauffe n'est demandée.
    pub consigne: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Identite {
    pub modele: Option<String>,
    pub nom: Option<String>,
    pub firmware: Option<String>,
    pub numero_serie: Option<String>,
    pub adresse_ip: Option<String>,
    pub adresse_mac: Option<String>,
    /// Diamètre de buse en mm, si l'imprimante l'annonce.
    pub buse_mm: Option<f64>,
    pub volume_mm: Option<(f64, f64, f64)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TravailEnCours {
    pub fichier: Option<String>,
    /// Fraction de 0 à 1.
    pub progression: Option<f64>,
    pub couche: Option<u64>,
    pub couches_total: Option<u64>,
    pub duree_ecoulee_s: Option<f64>,
    /// Estimation fournie par l'imprimante.
    pub temps_restant_s: Option<f64>,
}

/// Instantané de l'état d'une imprimante.
#[derive(Debug, Clone, PartialEq)]
pub struct EtatImprimante {
    /// Moment de la lecture (sert à afficher l'ancienneté des données).
    pub horodatage: SystemTime,
    pub statut: Option<Statut>,
    pub buse: Option<Temperature>,
    pub plateau: Option<Temperature>,
    pub travail: TravailEnCours,
    pub position: Option<(f64, f64, f64)>,
    pub eclairage: Option<bool>,
    /// Code d'erreur brut de l'imprimante (absent ou vide : pas d'erreur signalée).
    pub code_erreur: Option<String>,
    pub espace_libre: Option<f64>,
    /// Champs bruts pour le panneau de diagnostic avancé (clé, valeur).
    pub brut: Vec<(String, String)>,
}

impl EtatImprimante {
    pub fn vide(horodatage: SystemTime) -> Self {
        Self {
            horodatage,
            statut: None,
            buse: None,
            plateau: None,
            travail: TravailEnCours::default(),
            position: None,
            eclairage: None,
            code_erreur: None,
            espace_libre: None,
            brut: Vec::new(),
        }
    }
}
