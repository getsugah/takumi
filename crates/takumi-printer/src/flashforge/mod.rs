//! Protocole réseau des imprimantes Flashforge de la série Adventurer 5M.
//!
//! Sources : essais réels sur une Adventurer 5M (firmware v5.2.1) et la bibliothèque
//! communautaire `ff-5mp-api-ts` (licence ISC). Voir `docs/PROTOCOLE-AD5M.md`.

pub mod adventurer5m;
pub mod client;
pub mod decouverte;
pub mod http;
pub mod reponses;

pub use client::{ClientTcp, CommandeLecture, PORT_TCP};
pub use adventurer5m::{Adventurer5M, Connexion};
pub use decouverte::{ImprimanteDecouverte, decouvrir};
pub use http::{ClientHttp, Identifiants, PORT_HTTP};
