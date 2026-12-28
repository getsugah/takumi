//! Takumi Printer : communication avec les imprimantes 3D.
//!
//! Phase actuelle : **lecture seule** pour la Flashforge Adventurer 5M.
//! Aucune commande de mouvement, de chauffage, d'éclairage ou d'impression n'est exposée.
//!
//! - [`modele`] : état commun à toutes les imprimantes et capacités.
//! - [`flashforge::Adventurer5M`] : adaptateur (HTTP 8898 + TCP 8899).
//! - [`flashforge::ClientHttp`] : API HTTP (`/checkCode`, `/product`, `/detail`).
//! - [`flashforge::ClientTcp`] : protocole texte du port TCP 8899 (commandes `~Mxxx`).
//! - [`flashforge::decouverte`] : découverte des imprimantes par UDP (ports 48899 et 19000).
//! - [`flashforge::reponses`] : analyse des réponses, sans accès réseau (testée hors ligne).

pub mod erreur;
pub mod flashforge;
pub mod modele;

pub use erreur::{Erreur, Resultat};
