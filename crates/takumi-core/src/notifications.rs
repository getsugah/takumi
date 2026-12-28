//! Notifications de bureau : ce qui mérite d'interrompre l'utilisateur, et avec quel texte.
//!
//! Le cœur décide ; l'interface affiche (service de notifications du bureau). Aucune
//! notification à la première connexion : seuls les changements observés ensuite comptent.

use takumi_printer::modele::Statut;

use crate::format;
use crate::surveillance::{Evenement, Vue};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Urgence {
    Basse,
    Normale,
    Critique,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Notification {
    /// Identifiant stable du type de notification (remplacement, tests).
    pub cle: &'static str,
    pub titre: String,
    pub texte: String,
    pub urgence: Urgence,
}

/// Mémoire nécessaire pour ne pas répéter les notifications.
#[derive(Debug, Default)]
pub struct Notifieur {
    /// Fichier dont la première couche a déjà été annoncée.
    premiere_couche: Option<String>,
    /// Perte de connexion déjà signalée (jusqu'à la reconnexion).
    deconnexion_signalee: bool,
}

fn fichier(vue: &Vue) -> String {
    vue.etat
        .as_ref()
        .and_then(|e| e.travail.fichier.clone())
        .filter(|f| !f.is_empty())
        .unwrap_or_else(|| "l'impression".into())
}

impl Notifieur {
    /// Notification éventuelle pour un événement de la surveillance. `vue` : état après l'événement.
    pub fn evenement(&mut self, ev: &Evenement, vue: &Vue, imprimante: &str) -> Option<Notification> {
        let n = |cle, titre: String, texte: String, urgence| Some(Notification { cle, titre, texte, urgence });
        match ev {
            Evenement::Connectee => {
                self.deconnexion_signalee = false;
                None
            }
            Evenement::StatutChange { avant: None, .. } => None,
            Evenement::StatutChange { avant: Some(_), apres } => match apres {
                Statut::Terminee => {
                    let duree = vue
                        .etat
                        .as_ref()
                        .and_then(|e| e.travail.duree_ecoulee_s)
                        .filter(|d| *d > 0.0)
                        .map(|d| format!(" en {}", format::duree(d)))
                        .unwrap_or_default();
                    n(
                        "terminee",
                        format!("{imprimante} : impression terminée"),
                        format!(
                            "« {} » est terminée{duree}. Laissez refroidir le plateau, retirez l'objet, puis validez le message sur l'écran de l'imprimante.",
                            fichier(vue)
                        ),
                        Urgence::Normale,
                    )
                }
                Statut::EnPause => n(
                    "pause",
                    format!("{imprimante} : impression en pause"),
                    format!(
                        "« {} » est en pause. Si vous ne l'avez pas demandée, vérifiez le filament et l'écran de l'imprimante. La buse refroidit pendant la pause.",
                        fichier(vue)
                    ),
                    Urgence::Normale,
                ),
                Statut::Annulee => n(
                    "annulee",
                    format!("{imprimante} : impression annulée"),
                    format!("« {} » a été annulée.", fichier(vue)),
                    Urgence::Normale,
                ),
                // Avec un code, l'événement ErreurImprimante porte déjà la notification.
                Statut::Erreur if vue.etat.as_ref().is_none_or(|e| e.code_erreur.is_none()) => n(
                    "erreur",
                    format!("{imprimante} : erreur"),
                    "L'imprimante signale une erreur. Consultez son écran avant toute nouvelle action.".into(),
                    Urgence::Critique,
                ),
                _ => None,
            },
            Evenement::ErreurImprimante { code } => n(
                "erreur",
                format!("{imprimante} : erreur {code}"),
                format!("L'imprimante signale l'erreur « {code} ». Consultez son écran avant toute nouvelle action."),
                Urgence::Critique,
            ),
            Evenement::Deconnectee { .. } => {
                let en_cours = vue.etat.as_ref().and_then(|e| e.statut.as_ref()).is_some_and(Statut::travail_en_cours);
                if !en_cours || self.deconnexion_signalee {
                    return None;
                }
                self.deconnexion_signalee = true;
                n(
                    "deconnectee",
                    format!("{imprimante} : connexion perdue"),
                    format!(
                        "Takumi ne reçoit plus d'informations pendant « {} ». L'impression continue normalement sur l'imprimante ; nouvel essai automatique.",
                        fichier(vue)
                    ),
                    Urgence::Normale,
                )
            }
            Evenement::CodeRefuse => n(
                "code_refuse",
                format!("{imprimante} : code d'accès refusé"),
                "L'imprimante n'accepte plus le code enregistré. Saisissez le « Printer ID » affiché par l'imprimante dans Paramètres.".into(),
                Urgence::Critique,
            ),
        }
    }

    /// Notification éventuelle tirée de l'état courant : début de la première couche.
    pub fn etat(&mut self, vue: &Vue, imprimante: &str) -> Option<Notification> {
        let e = vue.etat.as_ref()?;
        if e.statut != Some(Statut::Impression) || !e.travail.progression.is_some_and(|p| p > 0.0) {
            return None;
        }
        let f = fichier(vue);
        if self.premiere_couche.as_deref() == Some(f.as_str()) {
            return None;
        }
        // Démarrage observé en cours de route : rien à annoncer, mais mémoriser le fichier.
        let debut = e.travail.couche.is_some_and(|c| c <= 2);
        self.premiere_couche = Some(f.clone());
        debut.then(|| Notification {
            cle: "premiere_couche",
            titre: format!("{imprimante} : l'impression commence"),
            texte: format!(
                "Première couche de « {f} ». C'est le bon moment pour vérifier qu'elle colle bien au plateau : un défaut se voit tout de suite."
            ),
            urgence: Urgence::Basse,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surveillance::EtatConnexion;
    use std::collections::VecDeque;
    use std::time::SystemTime;
    use takumi_printer::modele::{EtatImprimante, TravailEnCours};

    fn vue(statut: Statut, progression: f64, couche: u64) -> Vue {
        let mut e = EtatImprimante::vide(SystemTime::UNIX_EPOCH);
        e.statut = Some(statut);
        e.travail = TravailEnCours {
            fichier: Some("pièce.3mf".into()),
            progression: Some(progression),
            couche: Some(couche),
            duree_ecoulee_s: Some(486.0),
            ..Default::default()
        };
        Vue { connexion: EtatConnexion::Connectee, identite: None, etat: Some(e), derniere_reussite: None, temperatures: VecDeque::new() }
    }

    fn change(avant: Option<Statut>, apres: Statut) -> Evenement {
        Evenement::StatutChange { avant, apres }
    }

    #[test]
    fn fin_pause_annulation_et_pas_a_la_connexion() {
        let mut n = Notifieur::default();
        assert_eq!(n.evenement(&change(None, Statut::Terminee), &vue(Statut::Terminee, 1.0, 60), "AD5M"), None);
        let fin = n.evenement(&change(Some(Statut::Impression), Statut::Terminee), &vue(Statut::Terminee, 1.0, 60), "AD5M").unwrap();
        assert_eq!(fin.cle, "terminee");
        assert!(fin.texte.contains("« pièce.3mf » est terminée en 8 min 06 s"), "{}", fin.texte);
        assert!(fin.texte.contains("validez le message"));
        let p = n.evenement(&change(Some(Statut::PauseEnCours), Statut::EnPause), &vue(Statut::EnPause, 0.1, 6), "AD5M").unwrap();
        assert_eq!(p.cle, "pause");
        assert_eq!(n.evenement(&change(Some(Statut::Prete), Statut::Impression), &vue(Statut::Impression, 0.0, 0), "AD5M"), None);
    }

    #[test]
    fn erreur_sans_doublon_et_critique() {
        let mut n = Notifieur::default();
        let mut v = vue(Statut::Erreur, 0.3, 20);
        v.etat.as_mut().unwrap().code_erreur = Some("E0012".into());
        assert_eq!(n.evenement(&change(Some(Statut::Impression), Statut::Erreur), &v, "AD5M"), None);
        let e = n.evenement(&Evenement::ErreurImprimante { code: "E0012".into() }, &v, "AD5M").unwrap();
        assert_eq!(e.urgence, Urgence::Critique);
        assert!(e.titre.contains("E0012"));
    }

    #[test]
    fn deconnexion_signalee_une_fois_et_seulement_pendant_une_impression() {
        let mut n = Notifieur::default();
        let ev = Evenement::Deconnectee { erreur: "délai".into() };
        assert_eq!(n.evenement(&ev, &vue(Statut::Prete, 0.0, 0), "AD5M"), None);
        assert!(n.evenement(&ev, &vue(Statut::Impression, 0.5, 30), "AD5M").is_some());
        assert_eq!(n.evenement(&ev, &vue(Statut::Impression, 0.5, 30), "AD5M"), None);
        n.evenement(&Evenement::Connectee, &vue(Statut::Impression, 0.5, 30), "AD5M");
        assert!(n.evenement(&ev, &vue(Statut::Impression, 0.5, 30), "AD5M").is_some());
    }

    #[test]
    fn premiere_couche_annoncee_une_seule_fois() {
        let mut n = Notifieur::default();
        assert_eq!(n.etat(&vue(Statut::Impression, 0.0, 0), "AD5M"), None, "préparation");
        assert_eq!(n.etat(&vue(Statut::Impression, 0.02, 1), "AD5M").unwrap().cle, "premiere_couche");
        assert_eq!(n.etat(&vue(Statut::Impression, 0.05, 3), "AD5M"), None);
        // Takumi démarré en pleine impression : pas d'annonce tardive.
        let mut n = Notifieur::default();
        assert_eq!(n.etat(&vue(Statut::Impression, 0.5, 30), "AD5M"), None);
    }
}
