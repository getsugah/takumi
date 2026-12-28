//! Pilotage de l'imprimante : actions physiques sous contrôle.
//!
//! Règles appliquées à chaque action :
//! 1. une [`Confirmation`] humaine est exigée (créée par l'interface après un choix explicite) ;
//! 2. les conditions préalables sont vérifiées sur un état récent (connexion active, état
//!    compatible, pas d'erreur signalée) ;
//! 3. la réponse de l'imprimante ne prouve rien : l'effet est vérifié en observant l'état, et
//!    l'interface est informée honnêtement s'il n'est pas observé.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use takumi_printer::flashforge::ClientHttp;
use takumi_printer::modele::{Action, EtatImprimante, OptionsEnvoi, Statut};
use tokio::sync::{Notify, watch};

use crate::surveillance::{EtatConnexion, Vue};

/// Âge maximal de l'état sur lequel une décision de pilotage peut s'appuyer.
pub const ANCIENNETE_MAX_S: f64 = 15.0;
/// Taille maximale d'un fichier envoyé.
pub const TAILLE_MAX_FICHIER: u64 = 512 * 1024 * 1024;
/// Extensions acceptées par l'Adventurer 5M.
pub const EXTENSIONS: &[&str] = &[".gcode", ".gx", ".g", ".3mf"];

/// Preuve qu'une personne a confirmé l'action. Seule l'interface en crée, après un clic explicite
/// dans une fenêtre de confirmation qui décrit l'action.
#[derive(Debug, Clone)]
pub struct Confirmation {
    pub libelle: String,
}

impl Confirmation {
    pub fn par_l_utilisateur(libelle: impl Into<String>) -> Self {
        Self { libelle: libelle.into() }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ErreurPilotage {
    #[error("l'imprimante n'est pas connectée")]
    NonConnectee,
    #[error("les dernières informations de l'imprimante datent de plus de {0:.0} s ; attendez une nouvelle lecture")]
    EtatAncien(f64),
    #[error("{0}")]
    Interdit(String),
    #[error("fichier : {0}")]
    Fichier(String),
    #[error(transparent)]
    Imprimante(#[from] takumi_printer::Erreur),
}

/// Issue d'une action envoyée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Issue {
    /// L'effet attendu a été observé.
    Confirmee,
    /// L'imprimante a accepté la commande, mais l'effet n'a pas été observé dans le délai.
    NonObservee,
}

fn interdit(texte: &str) -> ErreurPilotage {
    ErreurPilotage::Interdit(texte.into())
}

/// Vérifie qu'une action est permise dans l'état observé.
pub fn verifier(action: &Action, vue: &Vue, maintenant: SystemTime) -> Result<(), ErreurPilotage> {
    if vue.connexion != EtatConnexion::Connectee {
        return Err(ErreurPilotage::NonConnectee);
    }
    match vue.anciennete_s(maintenant) {
        Some(a) if a <= ANCIENNETE_MAX_S => {}
        Some(a) => return Err(ErreurPilotage::EtatAncien(a)),
        None => return Err(ErreurPilotage::NonConnectee),
    }
    let etat = vue.etat.as_ref().ok_or(ErreurPilotage::NonConnectee)?;
    let statut = etat.statut.as_ref().ok_or_else(|| interdit("état de l'imprimante inconnu"))?;
    match action {
        Action::Eclairage(_) => Ok(()),
        Action::Pause => match statut {
            Statut::Impression => Ok(()),
            _ => Err(interdit("la pause n'est possible que pendant une impression")),
        },
        Action::Reprise => match statut {
            Statut::EnPause => Ok(()),
            Statut::PauseEnCours => Err(interdit("la mise en pause n'est pas terminée ; patientez quelques secondes")),
            _ => Err(interdit("aucune impression en pause")),
        },
        Action::Annulation => match statut {
            Statut::Impression | Statut::Chauffe | Statut::PauseEnCours | Statut::EnPause => Ok(()),
            _ => Err(interdit("aucune impression à annuler")),
        },
        Action::Imprimer { .. } => imprimante_libre(etat, statut),
        Action::ValiderFin => match statut {
            Statut::Terminee | Statut::Annulee => Ok(()),
            _ => Err(interdit("aucun message de fin d'impression à valider")),
        },
    }
}

fn imprimante_libre(etat: &EtatImprimante, statut: &Statut) -> Result<(), ErreurPilotage> {
    if let Some(code) = &etat.code_erreur {
        return Err(ErreurPilotage::Interdit(format!(
            "l'imprimante signale l'erreur « {code} » : vérifiez son écran avant de lancer une impression"
        )));
    }
    match statut {
        Statut::Prete | Statut::Terminee | Statut::Annulee => Ok(()),
        _ => Err(ErreurPilotage::Interdit(format!("l'imprimante n'est pas libre (état : {})", statut.libelle().to_lowercase()))),
    }
}

/// Vrai quand l'état montre que l'action a pris effet.
pub fn effet_observe(action: &Action, etat: &EtatImprimante) -> bool {
    let s = etat.statut.as_ref();
    match action {
        Action::Eclairage(allume) => etat.eclairage == Some(*allume),
        Action::Pause => matches!(s, Some(Statut::PauseEnCours | Statut::EnPause)),
        // À la reprise, l'Adventurer 5M réchauffe d'abord la buse (état « heating », relevé réel).
        Action::Reprise => matches!(s, Some(Statut::Impression | Statut::Chauffe)),
        Action::Annulation => matches!(s, Some(Statut::AnnulationEnCours | Statut::Annulee | Statut::Prete)),
        Action::Imprimer { .. } => s.is_some_and(Statut::travail_en_cours),
        Action::ValiderFin => matches!(s, Some(Statut::Prete)),
    }
}

/// Délai d'observation de l'effet : une pause attend la fin du mouvement en cours.
pub fn delai_effet(action: &Action) -> Duration {
    match action {
        Action::Eclairage(_) => Duration::from_secs(10),
        Action::ValiderFin => Duration::from_secs(15),
        Action::Reprise | Action::Imprimer { .. } => Duration::from_secs(30),
        Action::Pause | Action::Annulation => Duration::from_secs(60),
    }
}

/// Vérifie un fichier local avant envoi ; renvoie le nom sous lequel il sera enregistré.
pub fn verifier_fichier(chemin: &Path) -> Result<String, ErreurPilotage> {
    let nom = chemin
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| ErreurPilotage::Fichier("nom de fichier illisible".into()))?
        .to_string();
    let minuscule = nom.to_lowercase();
    if !EXTENSIONS.iter().any(|e| minuscule.ends_with(e)) {
        return Err(ErreurPilotage::Fichier(format!(
            "« {nom} » n'est pas un fichier d'impression (G-code ou 3MF découpé attendu)"
        )));
    }
    let taille = std::fs::metadata(chemin).map_err(|e| ErreurPilotage::Fichier(format!("{nom} : {e}")))?.len();
    if taille == 0 {
        return Err(ErreurPilotage::Fichier(format!("« {nom} » est vide")));
    }
    if taille > TAILLE_MAX_FICHIER {
        return Err(ErreurPilotage::Fichier(format!("« {nom} » dépasse {} Mo", TAILLE_MAX_FICHIER / 1024 / 1024)));
    }
    Ok(nom)
}

/// Accès au pilotage d'une imprimante surveillée ; clonable, utilisable hors de l'application.
#[derive(Clone)]
pub struct Pilote {
    client: ClientHttp,
    vue: watch::Receiver<Vue>,
    reveil: Arc<Notify>,
}

impl Pilote {
    pub fn nouveau(client: ClientHttp, vue: watch::Receiver<Vue>, reveil: Arc<Notify>) -> Self {
        Self { client, vue, reveil }
    }

    /// Fichiers de l'imprimante (lecture seule).
    pub async fn fichiers(&self) -> Result<Vec<String>, ErreurPilotage> {
        Ok(self.client.fichiers().await?)
    }

    /// Miniature PNG d'un fichier de l'imprimante (lecture seule).
    pub async fn miniature(&self, fichier: &str) -> Result<Option<Vec<u8>>, ErreurPilotage> {
        Ok(self.client.miniature(fichier).await?)
    }

    /// Envoie une action confirmée, puis attend d'en observer l'effet.
    pub async fn executer(&self, action: Action, confirmation: Confirmation) -> Result<Issue, ErreurPilotage> {
        self.etat_recent().await;
        if matches!(action, Action::Imprimer { .. }) {
            verifier(&action, &self.vue.borrow(), SystemTime::now())?;
            self.liberer_plateau(&confirmation).await?;
        }
        verifier(&action, &self.vue.borrow(), SystemTime::now())?;
        tracing::info!("action confirmée par l'utilisateur : {} ({})", action.libelle(), confirmation.libelle);
        self.client.executer(&action).await?;
        Ok(self.attendre_effet(&action, delai_effet(&action)).await)
    }

    /// Envoie un fichier confirmé ; s'il doit être imprimé, attend le début de l'impression.
    pub async fn envoyer(
        &self,
        chemin: &Path,
        options: OptionsEnvoi,
        confirmation: Confirmation,
    ) -> Result<Issue, ErreurPilotage> {
        let nom = verifier_fichier(chemin)?;
        let action = Action::Imprimer { fichier: nom.clone(), nivellement: options.nivellement };
        self.etat_recent().await;
        if options.imprimer {
            verifier(&action, &self.vue.borrow(), SystemTime::now())?;
            self.liberer_plateau(&confirmation).await?;
        } else if self.vue.borrow().connexion != EtatConnexion::Connectee {
            return Err(ErreurPilotage::NonConnectee);
        }
        let contenu = tokio::fs::read(chemin).await.map_err(|e| ErreurPilotage::Fichier(format!("{nom} : {e}")))?;
        // ≈ 1 Mo/s au pire en Wi-Fi, avec une marge.
        let delai = Duration::from_secs(60 + contenu.len() as u64 / 500_000);
        tracing::info!("envoi confirmé par l'utilisateur : {nom}, {} octets ({})", contenu.len(), confirmation.libelle);
        self.client.envoyer(&nom, contenu, options, delai).await?;
        if !options.imprimer {
            return Ok(Issue::Confirmee);
        }
        Ok(self.attendre_effet(&action, delai_effet(&action)).await)
    }

    /// Avant une impression confirmée (plateau vide coché par l'utilisateur) : si l'imprimante
    /// affiche encore le message de fin de la précédente, le valide à distance, sinon elle refuse
    /// de lancer le travail.
    async fn liberer_plateau(&self, confirmation: &Confirmation) -> Result<(), ErreurPilotage> {
        let statut = self.vue.borrow().etat.as_ref().and_then(|e| e.statut.clone());
        if !matches!(statut, Some(Statut::Terminee | Statut::Annulee)) {
            return Ok(());
        }
        tracing::info!("validation de la fin précédente avant impression ({})", confirmation.libelle);
        self.client.executer(&Action::ValiderFin).await?;
        match self.attendre_effet(&Action::ValiderFin, delai_effet(&Action::ValiderFin)).await {
            Issue::Confirmee => Ok(()),
            Issue::NonObservee => Err(ErreurPilotage::Interdit(
                "l'imprimante affiche encore le message de fin de l'impression précédente : validez-le sur son écran, puis réessayez".into(),
            )),
        }
    }

    /// Si l'état connu est trop ancien pour décider, demande une lecture et l'attend (≤ 10 s).
    async fn etat_recent(&self) {
        let recent = |v: &Vue| v.anciennete_s(SystemTime::now()).is_some_and(|a| a <= ANCIENNETE_MAX_S / 2.0);
        if recent(&self.vue.borrow()) {
            return;
        }
        self.reveil.notify_one();
        let mut vue = self.vue.clone();
        let _ = tokio::time::timeout(Duration::from_secs(10), async {
            while !recent(&vue.borrow_and_update()) {
                if vue.changed().await.is_err() {
                    return;
                }
            }
        })
        .await;
    }

    async fn attendre_effet(&self, action: &Action, delai: Duration) -> Issue {
        self.reveil.notify_one();
        let mut vue = self.vue.clone();
        let observe = tokio::time::timeout(delai, async {
            loop {
                if vue.borrow_and_update().etat.as_ref().is_some_and(|e| effet_observe(action, e)) {
                    return;
                }
                if vue.changed().await.is_err() {
                    std::future::pending::<()>().await;
                }
            }
        })
        .await;
        if observe.is_ok() { Issue::Confirmee } else { Issue::NonObservee }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    fn vue(statut: Statut, age_s: u64) -> (Vue, SystemTime) {
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(10_000);
        let mut e = EtatImprimante::vide(t);
        e.statut = Some(statut);
        let v = Vue {
            connexion: EtatConnexion::Connectee,
            identite: None,
            etat: Some(e),
            derniere_reussite: Some(t),
            temperatures: VecDeque::new(),
        };
        (v, t + Duration::from_secs(age_s))
    }

    fn imprimer() -> Action {
        Action::Imprimer { fichier: "a.gcode".into(), nivellement: false }
    }

    #[test]
    fn conditions_prealables() {
        let (v, t) = vue(Statut::Prete, 1);
        assert!(verifier(&imprimer(), &v, t).is_ok());
        assert!(verifier(&Action::Eclairage(true), &v, t).is_ok());
        assert!(matches!(verifier(&Action::Pause, &v, t), Err(ErreurPilotage::Interdit(_))));
        assert!(matches!(verifier(&Action::Annulation, &v, t), Err(ErreurPilotage::Interdit(_))));

        let (v, t) = vue(Statut::Impression, 1);
        assert!(verifier(&Action::Pause, &v, t).is_ok());
        assert!(verifier(&Action::Annulation, &v, t).is_ok());
        assert!(verifier(&imprimer(), &v, t).is_err(), "jamais deux impressions");
        assert!(verifier(&Action::Reprise, &v, t).is_err());

        let (v, t) = vue(Statut::EnPause, 1);
        assert!(verifier(&Action::Reprise, &v, t).is_ok());
    }

    #[test]
    fn etat_ancien_deconnecte_ou_en_erreur_refuse() {
        let (v, t) = vue(Statut::Prete, 60);
        assert!(matches!(verifier(&Action::Eclairage(false), &v, t), Err(ErreurPilotage::EtatAncien(_))));
        let (mut v, t) = vue(Statut::Prete, 1);
        v.connexion = EtatConnexion::Injoignable { erreur: "x".into(), tentatives: 1 };
        assert!(matches!(verifier(&Action::Eclairage(false), &v, t), Err(ErreurPilotage::NonConnectee)));
        let (mut v, t) = vue(Statut::Prete, 1);
        v.etat.as_mut().unwrap().code_erreur = Some("E0012".into());
        let e = verifier(&imprimer(), &v, t).unwrap_err().to_string();
        assert!(e.contains("E0012"), "{e}");
    }

    #[test]
    fn effets_observes() {
        let (v, _) = vue(Statut::EnPause, 0);
        assert!(effet_observe(&Action::Pause, v.etat.as_ref().unwrap()));
        assert!(!effet_observe(&Action::Reprise, v.etat.as_ref().unwrap()));
        let (mut v, _) = vue(Statut::Prete, 0);
        v.etat.as_mut().unwrap().eclairage = Some(false);
        assert!(effet_observe(&Action::Eclairage(false), v.etat.as_ref().unwrap()));
        assert!(effet_observe(&Action::Annulation, v.etat.as_ref().unwrap()));
    }

    #[test]
    fn fichiers_verifies_avant_envoi() {
        let d = std::env::temp_dir().join(format!("takumi-envoi-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let ok = d.join("Pièce.gcode.3mf");
        std::fs::write(&ok, b"PK").unwrap();
        assert_eq!(verifier_fichier(&ok).unwrap(), "Pièce.gcode.3mf");
        let stl = d.join("modele.stl");
        std::fs::write(&stl, b"solid").unwrap();
        assert!(verifier_fichier(&stl).unwrap_err().to_string().contains("n'est pas un fichier d'impression"));
        let vide = d.join("vide.gcode");
        std::fs::write(&vide, b"").unwrap();
        assert!(verifier_fichier(&vide).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
