//! Surveillance d'une imprimante : interrogation adaptative, reconnexion, ancienneté des données.
//!
//! Une tâche par imprimante ; elle seule parle à l'imprimante (jamais deux requêtes simultanées).
//! L'état est publié par un canal `watch` (dernier état) et les changements notables par un
//! canal `broadcast` (événements). Aucune commande physique n'est envoyée.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use takumi_printer::flashforge::{Adventurer5M, Connexion};
use takumi_printer::modele::{EtatImprimante, Identite, Statut};
use tokio::sync::{Notify, broadcast, watch};
use tokio::task::JoinHandle;

use crate::config::Surveillance as Reglages;

/// Nombre de points conservés pour le graphique des températures (≈ 30 min à 2 s).
pub const POINTS_TEMPERATURE: usize = 900;

#[derive(Debug, Clone, PartialEq)]
pub enum EtatConnexion {
    /// Première tentative en cours.
    Connexion,
    Connectee,
    /// Imprimante injoignable ; les dernières données restent disponibles avec leur date.
    Injoignable { erreur: String, tentatives: u32 },
    /// Le code d'accès est refusé : action de l'utilisateur nécessaire.
    CodeRefuse,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointTemperature {
    pub instant: SystemTime,
    pub buse: Option<f64>,
    pub buse_consigne: Option<f64>,
    pub plateau: Option<f64>,
    pub plateau_consigne: Option<f64>,
}

/// Ce que l'interface affiche : toujours le dernier état connu et sa date.
#[derive(Debug, Clone)]
pub struct Vue {
    pub connexion: EtatConnexion,
    pub identite: Option<Identite>,
    /// Dernier état reçu (peut être ancien si la connexion est perdue).
    pub etat: Option<EtatImprimante>,
    pub derniere_reussite: Option<SystemTime>,
    pub temperatures: VecDeque<PointTemperature>,
}

impl Vue {
    pub fn initiale() -> Self {
        Self {
            connexion: EtatConnexion::Connexion,
            identite: None,
            etat: None,
            derniere_reussite: None,
            temperatures: VecDeque::new(),
        }
    }

    /// Ancienneté des données, en secondes.
    pub fn anciennete_s(&self, maintenant: SystemTime) -> Option<f64> {
        self.derniere_reussite
            .map(|t| maintenant.duration_since(t).unwrap_or_default().as_secs_f64())
    }
}

/// Événements notables (historique, notifications).
#[derive(Debug, Clone, PartialEq)]
pub enum Evenement {
    Connectee,
    Deconnectee { erreur: String },
    CodeRefuse,
    StatutChange { avant: Option<Statut>, apres: Statut },
    ErreurImprimante { code: String },
}

/// Intervalle avant la prochaine lecture.
pub fn intervalle(reglages: &Reglages, statut: Option<&Statut>, echecs: u32) -> Duration {
    let base = match statut {
        Some(s) if s.travail_en_cours() => reglages.intervalle_impression_s,
        _ => reglages.intervalle_repos_s,
    };
    if echecs == 0 {
        return Duration::from_secs_f64(base);
    }
    // Espacement croissant (2, 4, 8… s), plafonné à 60 s, sans descendre sous l'intervalle normal.
    let attente = (2f64.powi(echecs.min(6) as i32)).min(60.0).max(base.min(60.0));
    Duration::from_secs_f64(attente)
}

/// Tâche de surveillance d'une imprimante ; s'arrête quand elle est détruite.
pub struct Moniteur {
    pub vue: watch::Receiver<Vue>,
    evenements: broadcast::Sender<Evenement>,
    reveil: Arc<Notify>,
    tache: JoinHandle<()>,
}

impl Drop for Moniteur {
    fn drop(&mut self) {
        self.tache.abort();
    }
}

impl Moniteur {
    pub fn demarrer(connexion: Connexion, reglages: Reglages) -> Self {
        let (tx_vue, rx_vue) = watch::channel(Vue::initiale());
        let (tx_ev, _) = broadcast::channel(64);
        let reveil = Arc::new(Notify::new());
        let tache = tokio::spawn(boucle(connexion, reglages.bornee(), tx_vue, tx_ev.clone(), reveil.clone()));
        Self { vue: rx_vue, evenements: tx_ev, reveil, tache }
    }

    /// Déclenche une lecture sans attendre l'intervalle (après une commande).
    pub fn rafraichir(&self) {
        self.reveil.notify_one();
    }

    /// Poignée de réveil, utilisable sans garder le moniteur.
    pub fn reveil(&self) -> Arc<Notify> {
        self.reveil.clone()
    }

    pub fn evenements(&self) -> broadcast::Receiver<Evenement> {
        self.evenements.subscribe()
    }
}

async fn boucle(
    connexion: Connexion,
    reglages: Reglages,
    vue: watch::Sender<Vue>,
    evenements: broadcast::Sender<Evenement>,
    reveil: Arc<Notify>,
) {
    let mut imprimante = match Adventurer5M::nouvelle(connexion) {
        Ok(i) => i,
        Err(e) => {
            vue.send_modify(|v| v.connexion = EtatConnexion::Injoignable { erreur: e.to_string(), tentatives: 0 });
            return;
        }
    };
    let mut echecs: u32 = 0;
    loop {
        let resultat = imprimante.lire_etat().await;
        let statut_avant = vue.borrow().etat.as_ref().and_then(|e| e.statut.clone());
        let connexion_avant = vue.borrow().connexion.clone();
        match resultat {
            Ok((etat, identite)) => {
                echecs = 0;
                if connexion_avant != EtatConnexion::Connectee {
                    let _ = evenements.send(Evenement::Connectee);
                }
                if let Some(apres) = &etat.statut
                    && statut_avant.as_ref() != Some(apres)
                {
                    let _ = evenements.send(Evenement::StatutChange { avant: statut_avant.clone(), apres: apres.clone() });
                }
                let erreur_avant = vue.borrow().etat.as_ref().and_then(|e| e.code_erreur.clone());
                if let Some(code) = &etat.code_erreur
                    && erreur_avant.as_ref() != Some(code)
                {
                    let _ = evenements.send(Evenement::ErreurImprimante { code: code.clone() });
                }
                vue.send_modify(|v| {
                    v.temperatures.push_back(PointTemperature {
                        instant: etat.horodatage,
                        buse: etat.buse.map(|t| t.actuelle),
                        buse_consigne: etat.buse.map(|t| t.consigne),
                        plateau: etat.plateau.map(|t| t.actuelle),
                        plateau_consigne: etat.plateau.map(|t| t.consigne),
                    });
                    while v.temperatures.len() > POINTS_TEMPERATURE {
                        v.temperatures.pop_front();
                    }
                    v.connexion = EtatConnexion::Connectee;
                    v.derniere_reussite = Some(etat.horodatage);
                    v.identite = Some(identite);
                    v.etat = Some(etat);
                });
            }
            Err(takumi_printer::Erreur::CodeAccesRefuse) => {
                echecs = echecs.saturating_add(1);
                if connexion_avant != EtatConnexion::CodeRefuse {
                    let _ = evenements.send(Evenement::CodeRefuse);
                }
                vue.send_modify(|v| v.connexion = EtatConnexion::CodeRefuse);
            }
            Err(e) => {
                echecs = echecs.saturating_add(1);
                let texte = e.to_string();
                if matches!(connexion_avant, EtatConnexion::Connectee) {
                    let _ = evenements.send(Evenement::Deconnectee { erreur: texte.clone() });
                }
                tracing::debug!("lecture échouée ({echecs}) : {texte}");
                vue.send_modify(|v| v.connexion = EtatConnexion::Injoignable { erreur: texte, tentatives: echecs });
            }
        }
        let statut = vue.borrow().etat.as_ref().and_then(|e| e.statut.clone());
        let attente = if vue.borrow().connexion == EtatConnexion::CodeRefuse {
            Duration::from_secs(60)
        } else {
            intervalle(&reglages, statut.as_ref(), echecs)
        };
        tokio::select! {
            _ = tokio::time::sleep(attente) => {}
            _ = reveil.notified() => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intervalles_adaptatifs() {
        let r = Reglages::default();
        assert_eq!(intervalle(&r, Some(&Statut::Prete), 0), Duration::from_secs(10));
        assert_eq!(intervalle(&r, Some(&Statut::Impression), 0), Duration::from_secs(2));
        assert_eq!(intervalle(&r, None, 0), Duration::from_secs(10));
        // Après des échecs : jamais plus fréquent que l'intervalle normal, plafonné à 60 s.
        assert_eq!(intervalle(&r, Some(&Statut::Impression), 1), Duration::from_secs(2));
        assert_eq!(intervalle(&r, Some(&Statut::Impression), 3), Duration::from_secs(8));
        assert_eq!(intervalle(&r, Some(&Statut::Prete), 1), Duration::from_secs(10));
        assert_eq!(intervalle(&r, Some(&Statut::Prete), 50), Duration::from_secs(60));
    }
}
