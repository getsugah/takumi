//! Cœur de Takumi, indépendant de l'interface graphique.
//!
//! - [`config`] : configuration et codes d'accès ;
//! - [`surveillance`] : interrogation adaptative d'une imprimante, reconnexion, événements ;
//! - [`historique`] : historique local des impressions (SQLite) ;
//! - [`jumeau`] : vue 3D de l'impression en cours d'après le G-code ;
//! - [`notifications`] : notifications de bureau (quoi et quand) ;
//! - [`pilotage`] : actions sur l'imprimante, confirmées, vérifiées et observées ;
//! - [`aide`] : contenus pédagogiques ;
//! - [`format`] : présentation des valeurs en français ;
//! - [`presentation`] : modèle du tableau de bord pour l'interface.

pub mod aide;
pub mod application;
pub mod config;
pub mod erreur;
pub mod filaments;
pub mod format;
pub mod historique;
pub mod jumeau;
pub mod notifications;
pub mod pilotage;
pub mod preparation;
pub mod presentation;
pub mod surveillance;

pub use erreur::{Erreur, Resultat};
pub use takumi_printer;
