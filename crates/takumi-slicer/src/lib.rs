//! Takumi Slicer : préparation d'une impression sans logiciel tiers à ouvrir.
//!
//! - [`maillage`] : lecture des modèles STL, 3MF et OBJ ;
//! - [`plateau`] : placement des objets sur le plateau de l'Adventurer 5M et vérifications ;
//! - [`profils`] : profils Flashforge d'OrcaSlicer et réglages du mode Simple ;
//! - [`orca`] : découpage par le moteur OrcaSlicer en sous-processus (paquet `takumi-orca`).

pub mod maillage;
pub mod orca;
pub mod plateau;
pub mod profils;
