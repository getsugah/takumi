//! Plateau de préparation : objets importés, placement (position, rotation, échelle),
//! disposition automatique et vérification du volume d'impression.
//!
//! Repère de l'imprimante : origine au centre du plateau, x et y de −110 à 110 mm, z vers le haut.
//! Transformation d'un objet : `R · (échelle · p) + (x, y, dz)`, où `p` est le maillage centré,
//! `R = Rz · Ry · Rx` (degrés) et `dz` pose l'objet sur le plateau.

use std::path::Path;
use std::sync::Arc;

use serde::Serialize;

use crate::maillage::{Maillage, ObjetImporte, ecrire_stl};

/// Demi-largeur du plateau de l'Adventurer 5M (mm).
pub const DEMI_PLATEAU: f32 = 110.0;
/// Hauteur d'impression maximale (mm).
pub const HAUTEUR_MAX: f32 = 220.0;
/// Écart entre objets disposés automatiquement (mm).
pub const ECART: f32 = 6.0;
/// Tolérance de dépassement (mm).
const TOLERANCE: f32 = 0.05;

/// Encombrement d'un objet transformé, relatif à sa position (x, y).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Etendue {
    pub min_x: f32,
    pub max_x: f32,
    pub min_y: f32,
    pub max_y: f32,
    pub hauteur: f32,
    /// Élévation à appliquer pour poser l'objet sur le plateau.
    pub dz: f32,
}

#[derive(Debug, Clone)]
pub struct Objet {
    pub id: u64,
    pub nom: String,
    /// Maillage centré sur l'origine, partagé entre les copies.
    pub maillage: Arc<Maillage>,
    pub x: f32,
    pub y: f32,
    /// Rotations autour de x, y puis z (degrés, dans [0, 360)).
    pub rotation: [f32; 3],
    /// Échelle uniforme (1 = taille d'origine).
    pub echelle: f32,
    etendue: Etendue,
}

impl Objet {
    fn nouveau(id: u64, nom: String, maillage: Arc<Maillage>) -> Self {
        let mut o = Objet { id, nom, maillage, x: 0.0, y: 0.0, rotation: [0.0; 3], echelle: 1.0, etendue: Etendue { min_x: 0., max_x: 0., min_y: 0., max_y: 0., hauteur: 0., dz: 0. } };
        o.recalculer();
        o
    }

    pub fn etendue(&self) -> Etendue {
        self.etendue
    }

    /// Matrice R (lignes) de la rotation Rz · Ry · Rx.
    pub fn matrice(&self) -> [[f32; 3]; 3] {
        let [a, b, c] = self.rotation.map(|d| d.to_radians());
        let (sa, ca) = a.sin_cos();
        let (sb, cb) = b.sin_cos();
        let (sc, cc) = c.sin_cos();
        [
            [cc * cb, cc * sb * sa - sc * ca, cc * sb * ca + sc * sa],
            [sc * cb, sc * sb * sa + cc * ca, sc * sb * ca - cc * sa],
            [-sb, cb * sa, cb * ca],
        ]
    }

    /// Quaternion (w, x, y, z) de la rotation, exprimé dans le repère de la scène Qt Quick 3D
    /// (x, z, −y de l'imprimante).
    pub fn quaternion_scene(&self) -> [f32; 4] {
        let q = |angle: f32, axe: [f32; 3]| {
            let (s, c) = (angle.to_radians() / 2.0).sin_cos();
            [c, axe[0] * s, axe[1] * s, axe[2] * s]
        };
        let mul = |a: [f32; 4], b: [f32; 4]| {
            [
                a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
                a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
                a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1],
                a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0],
            ]
        };
        let [rx, ry, rz] = self.rotation;
        let r = mul(mul(q(rz, [0., 0., 1.]), q(ry, [0., 1., 0.])), q(rx, [1., 0., 0.]));
        // Changement de repère (rotation propre) : la partie vectorielle suit (x, z, −y).
        [r[0], r[1], r[3], -r[2]]
    }

    fn transformer(&self, m: &[[f32; 3]; 3], p: [f32; 3]) -> [f32; 3] {
        let s = self.echelle;
        let p = [p[0] * s, p[1] * s, p[2] * s];
        [
            m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2],
            m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2],
            m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2],
        ]
    }

    fn recalculer(&mut self) {
        let m = self.matrice();
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for p in &self.maillage.sommets {
            let w = self.transformer(&m, *p);
            for i in 0..3 {
                min[i] = min[i].min(w[i]);
                max[i] = max[i].max(w[i]);
            }
        }
        if !min[0].is_finite() {
            min = [0.0; 3];
            max = [0.0; 3];
        }
        self.etendue = Etendue { min_x: min[0], max_x: max[0], min_y: min[1], max_y: max[1], hauteur: max[2] - min[2], dz: -min[2] };
    }

    /// Sommets transformés dans le repère de l'imprimante (objet posé sur le plateau).
    pub fn sommets_places(&self) -> impl ExactSizeIterator<Item = [f32; 3]> + '_ {
        let m = self.matrice();
        let (x, y, dz) = (self.x, self.y, self.etendue.dz);
        self.maillage.sommets.iter().map(move |p| {
            let w = self.transformer(&m, *p);
            [w[0] + x, w[1] + y, w[2] + dz]
        })
    }

    /// L'objet déborde-t-il du volume d'impression ?
    pub fn hors_plateau(&self) -> bool {
        let e = &self.etendue;
        self.x + e.min_x < -DEMI_PLATEAU - TOLERANCE
            || self.x + e.max_x > DEMI_PLATEAU + TOLERANCE
            || self.y + e.min_y < -DEMI_PLATEAU - TOLERANCE
            || self.y + e.max_y > DEMI_PLATEAU + TOLERANCE
            || e.hauteur > HAUTEUR_MAX + TOLERANCE
    }
}

/// Octets d'affichage d'un maillage centré : 6 f32 par sommet (position puis normale), dans le
/// repère de la scène (x, z, −y), format attendu par `GeometrieTrajets`.
pub fn octets_affichage(m: &Maillage) -> Vec<u8> {
    let mut o = Vec::with_capacity(m.sommets.len() * 24);
    for t in m.sommets.chunks_exact(3) {
        let (a, b, c) = (t[0], t[1], t[2]);
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let mut n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if l > 0.0 {
            n = [n[0] / l, n[1] / l, n[2] / l];
        }
        for p in [a, b, c] {
            for f in [p[0], p[2], -p[1], n[0], n[2], -n[1]] {
                o.extend_from_slice(&f.to_le_bytes());
            }
        }
    }
    o
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axe {
    X,
    Y,
    Z,
}

#[derive(Debug, Default, Clone)]
pub struct Plateau {
    objets: Vec<Objet>,
    suivant: u64,
}

/// Problème empêchant le découpage.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Probleme {
    pub id: Option<u64>,
    pub message: String,
}

impl Plateau {
    pub fn objets(&self) -> &[Objet] {
        &self.objets
    }

    pub fn objet(&self, id: u64) -> Option<&Objet> {
        self.objets.iter().find(|o| o.id == id)
    }

    fn objet_mut(&mut self, id: u64) -> Option<&mut Objet> {
        self.objets.iter_mut().find(|o| o.id == id)
    }

    fn nouvel_id(&mut self) -> u64 {
        self.suivant += 1;
        self.suivant
    }

    /// Ajoute des objets importés (maillages recentrés), puis redispose le plateau.
    pub fn ajouter(&mut self, importes: Vec<ObjetImporte>) -> Vec<u64> {
        let mut ids = Vec::new();
        for mut o in importes {
            o.maillage.centrer();
            let id = self.nouvel_id();
            self.objets.push(Objet::nouveau(id, o.nom, Arc::new(o.maillage)));
            ids.push(id);
        }
        self.disposer();
        ids
    }

    pub fn dupliquer(&mut self, id: u64) -> Option<u64> {
        let mut copie = self.objet(id)?.clone();
        copie.id = self.nouvel_id();
        self.objets.push(copie);
        self.disposer();
        Some(self.suivant)
    }

    pub fn retirer(&mut self, id: u64) -> bool {
        let n = self.objets.len();
        self.objets.retain(|o| o.id != id);
        n != self.objets.len()
    }

    pub fn vider(&mut self) {
        self.objets.clear();
    }

    pub fn deplacer(&mut self, id: u64, x: f32, y: f32) -> bool {
        let Some(o) = self.objet_mut(id) else { return false };
        if !x.is_finite() || !y.is_finite() {
            return false;
        }
        o.x = x.clamp(-500.0, 500.0);
        o.y = y.clamp(-500.0, 500.0);
        true
    }

    /// Ajoute `degres` à la rotation autour d'un axe.
    pub fn tourner(&mut self, id: u64, axe: Axe, degres: f32) -> bool {
        let Some(o) = self.objet_mut(id) else { return false };
        if !degres.is_finite() {
            return false;
        }
        let i = axe as usize;
        o.rotation[i] = (o.rotation[i] + degres).rem_euclid(360.0);
        o.recalculer();
        true
    }

    pub fn reinitialiser_rotation(&mut self, id: u64) -> bool {
        let Some(o) = self.objet_mut(id) else { return false };
        o.rotation = [0.0; 3];
        o.recalculer();
        true
    }

    /// Échelle uniforme en pourcentage (1 à 1000 %).
    pub fn definir_echelle(&mut self, id: u64, pourcentage: f32) -> bool {
        let Some(o) = self.objet_mut(id) else { return false };
        if !pourcentage.is_finite() {
            return false;
        }
        o.echelle = pourcentage.clamp(1.0, 1000.0) / 100.0;
        o.recalculer();
        true
    }

    /// Dispose les objets en rangées, du plus grand au plus petit, puis centre l'ensemble.
    /// Les objets trop grands pour le plateau restent au centre (signalés par `verifier`).
    pub fn disposer(&mut self) {
        let mut ordre: Vec<usize> = (0..self.objets.len()).collect();
        let prof = |o: &Objet| o.etendue.max_y - o.etendue.min_y;
        ordre.sort_by(|&a, &b| prof(&self.objets[b]).total_cmp(&prof(&self.objets[a])));
        let largeur = 2.0 * DEMI_PLATEAU;
        let (mut cx, mut cy, mut rangee) = (0.0f32, 0.0f32, 0.0f32);
        let mut places: Vec<(usize, f32, f32)> = Vec::new();
        for i in ordre {
            let e = self.objets[i].etendue;
            let (l, p) = (e.max_x - e.min_x, e.max_y - e.min_y);
            if cx > 0.0 && cx + l > largeur {
                cx = 0.0;
                cy += rangee + ECART;
                rangee = 0.0;
            }
            // Coin bas-gauche de l'emplacement → position de l'objet.
            places.push((i, cx - e.min_x, cy - e.min_y));
            cx += l + ECART;
            rangee = rangee.max(p);
        }
        // Centrage de l'ensemble sur le plateau.
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY);
        for &(i, x, y) in &places {
            let e = self.objets[i].etendue;
            min_x = min_x.min(x + e.min_x);
            max_x = max_x.max(x + e.max_x);
            min_y = min_y.min(y + e.min_y);
            max_y = max_y.max(y + e.max_y);
        }
        let (dx, dy) = (-(min_x + max_x) / 2.0, -(min_y + max_y) / 2.0);
        for (i, x, y) in places {
            self.objets[i].x = x + dx;
            self.objets[i].y = y + dy;
        }
    }

    /// Problèmes bloquants : plateau vide, objets hors du volume ou qui se chevauchent.
    pub fn verifier(&self) -> Vec<Probleme> {
        let mut p = Vec::new();
        if self.objets.is_empty() {
            p.push(Probleme { id: None, message: "Le plateau est vide : ajoutez un modèle.".into() });
        }
        for o in &self.objets {
            if o.etendue.hauteur > HAUTEUR_MAX + TOLERANCE {
                p.push(Probleme { id: Some(o.id), message: format!("« {} » est trop haut ({:.0} mm pour 220 mm au plus) : réduisez l'échelle ou couchez-le.", o.nom, o.etendue.hauteur) });
            } else if o.hors_plateau() {
                p.push(Probleme { id: Some(o.id), message: format!("« {} » dépasse du plateau : déplacez-le, réduisez l'échelle ou cliquez sur « Disposer ».", o.nom) });
            }
        }
        for (i, a) in self.objets.iter().enumerate() {
            for b in &self.objets[i + 1..] {
                let (ea, eb) = (a.etendue, b.etendue);
                let recouvre = a.x + ea.min_x < b.x + eb.max_x - TOLERANCE
                    && b.x + eb.min_x < a.x + ea.max_x - TOLERANCE
                    && a.y + ea.min_y < b.y + eb.max_y - TOLERANCE
                    && b.y + eb.min_y < a.y + ea.max_y - TOLERANCE;
                if recouvre {
                    p.push(Probleme { id: Some(b.id), message: format!("« {} » et « {} » se chevauchent : écartez-les ou cliquez sur « Disposer ».", a.nom, b.nom) });
                }
            }
        }
        p
    }

    /// Écrit un STL par objet (repère de l'imprimante) ; renvoie les chemins.
    pub fn ecrire_stl(&self, dossier: &Path) -> std::io::Result<Vec<std::path::PathBuf>> {
        let mut chemins = Vec::new();
        for (i, o) in self.objets.iter().enumerate() {
            let c = dossier.join(format!("objet-{}.stl", i + 1));
            ecrire_stl(&c, o.sommets_places())?;
            chemins.push(c);
        }
        Ok(chemins)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boite(l: f32, p: f32, h: f32) -> ObjetImporte {
        // Deux triangles suffisent pour l'encombrement.
        let sommets = vec![[0., 0., 0.], [l, 0., 0.], [l, p, h], [0., 0., 0.], [0., p, 0.], [l, p, h]];
        ObjetImporte { nom: format!("{l}x{p}x{h}"), maillage: Maillage { sommets } }
    }

    #[test]
    fn rotation_echelle_et_pose_sur_le_plateau() {
        let mut pl = Plateau::default();
        let id = pl.ajouter(vec![boite(40., 20., 10.)])[0];
        let e = pl.objet(id).unwrap().etendue();
        assert_eq!((e.max_x - e.min_x, e.max_y - e.min_y, e.hauteur), (40., 20., 10.));
        assert!(pl.tourner(id, Axe::X, 90.0));
        let e = pl.objet(id).unwrap().etendue();
        assert!((e.hauteur - 20.0).abs() < 1e-3 && (e.max_y - e.min_y - 10.0).abs() < 1e-3);
        assert!(pl.definir_echelle(id, 50.0));
        let o = pl.objet(id).unwrap();
        assert!((o.etendue().hauteur - 10.0).abs() < 1e-3);
        // Objet posé : z minimal à 0.
        let zmin = o.sommets_places().map(|p| p[2]).fold(f32::INFINITY, f32::min);
        assert!(zmin.abs() < 1e-4);
        assert!(pl.tourner(id, Axe::Z, -90.0));
        assert_eq!(pl.objet(id).unwrap().rotation, [90., 0., 270.]);
    }

    #[test]
    fn quaternion_de_la_scene() {
        let mut pl = Plateau::default();
        let id = pl.ajouter(vec![boite(1., 1., 1.)])[0];
        // Rotation de 90° autour de z (imprimante) = autour de y dans la scène.
        pl.tourner(id, Axe::Z, 90.0);
        let q = pl.objet(id).unwrap().quaternion_scene();
        let s = std::f32::consts::FRAC_1_SQRT_2;
        assert!((q[0] - s).abs() < 1e-5 && q[1].abs() < 1e-5 && (q[2] - s).abs() < 1e-5 && q[3].abs() < 1e-5);
        // Autour de y (imprimante) = autour de −z dans la scène.
        pl.reinitialiser_rotation(id);
        pl.tourner(id, Axe::Y, 90.0);
        let q = pl.objet(id).unwrap().quaternion_scene();
        assert!((q[0] - s).abs() < 1e-5 && (q[3] + s).abs() < 1e-5);
    }

    #[test]
    fn disposition_sans_chevauchement_et_verifications() {
        let mut pl = Plateau::default();
        pl.ajouter(vec![boite(80., 60., 10.), boite(80., 40., 10.), boite(80., 30., 5.)]);
        assert!(pl.verifier().is_empty(), "{:?}", pl.verifier());
        assert!(pl.objets().iter().all(|o| !o.hors_plateau()));
        let id = pl.objets()[0].id;
        pl.deplacer(id, 105.0, 0.0);
        assert!(pl.verifier().iter().any(|p| p.message.contains("dépasse")));
        pl.disposer();
        let copie = pl.dupliquer(id).unwrap();
        assert_ne!(copie, id);
        assert!(pl.verifier().is_empty());
        pl.deplacer(copie, pl.objet(id).unwrap().x, pl.objet(id).unwrap().y);
        assert!(pl.verifier().iter().any(|p| p.message.contains("chevauchent")));
        pl.tourner(id, Axe::X, 90.0);
        pl.definir_echelle(id, 400.0);
        assert!(pl.verifier().iter().any(|p| p.message.contains("trop haut")));
        pl.vider();
        assert!(pl.verifier()[0].message.contains("vide"));
    }

    #[test]
    fn octets_d_affichage_dans_le_repere_de_la_scene() {
        let m = Maillage { sommets: vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]] };
        let o = octets_affichage(&m);
        assert_eq!(o.len(), 3 * 24);
        let f = |i: usize| f32::from_le_bytes(o[i * 4..i * 4 + 4].try_into().unwrap());
        // Troisième sommet (0, 1, 0) → scène (0, 0, −1) ; normale (0, 0, 1) → (0, 1, 0).
        assert_eq!((f(12), f(13), f(14)), (0., 0., -1.));
        assert_eq!((f(3), f(4), f(5)), (0., 1., -0.));
    }
}
