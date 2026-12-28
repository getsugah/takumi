//! Analyse du G-code pour le jumeau 3D (et, plus tard, l'aperçu des couches du slicer).
//!
//! - [`lire`] : octets d'un fichier `.gcode` ou `.gcode.3mf` (archive ZIP contenant le G-code,
//!   format d'OrcaSlicer et de Flashforge) → [`Trajets`] ;
//! - [`analyser`] : texte G-code → trajets d'extrusion rangés par couche (les déplacements à vide
//!   ne sont pas conservés) ;
//! - [`maillage`] : trajets → triangles prêts pour Qt Quick 3D, regroupés par couche.
//!
//! Lecture seule : rien ici n'envoie quoi que ce soit à une imprimante.

use std::io::{Cursor, Read};
use std::ops::Range;

/// Taille maximale du G-code décompressé (protection contre les archives piégées).
pub const TAILLE_MAX: u64 = 1024 * 1024 * 1024;
/// Au-delà, le remplissage intérieur n'est pas dessiné (mémoire graphique).
pub const SEGMENTS_MAX: usize = 600_000;
/// Largeur d'extrusion supposée quand le fichier ne l'indique pas (buse de 0,4 mm).
const LARGEUR_DEFAUT: f32 = 0.45;
/// Écart de hauteur à partir duquel une extrusion ouvre une nouvelle couche.
const ECART_COUCHE: f64 = 0.01;

#[derive(Debug, thiserror::Error)]
pub enum ErreurGcode {
    #[error("archive 3MF illisible : {0}")]
    Archive(String),
    #[error("l'archive 3MF ne contient pas de G-code (fichier non découpé ?)")]
    SansGcode,
    #[error("fichier trop volumineux (plus de {} Mio une fois décompressé)", TAILLE_MAX / 1024 / 1024)]
    TropGros,
    #[error("ce fichier ne contient aucune extrusion : ce n'est probablement pas un G-code d'impression")]
    AucuneExtrusion,
}

/// Nature d'un trajet, d'après les commentaires `;TYPE:` d'OrcaSlicer et dérivés.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    ParoiExterne,
    ParoiInterne,
    Remplissage,
    RemplissagePlein,
    Surface,
    Pont,
    Support,
    Jupe,
    /// G-code de démarrage ou de fin (`;TYPE:Custom`) : ligne de purge, etc. Ne crée pas de couche.
    Amorce,
    Autre,
}

impl Role {
    fn depuis_commentaire(t: &str) -> Role {
        let t = t.trim().to_ascii_lowercase();
        match t.as_str() {
            "outer wall" | "external perimeter" => Role::ParoiExterne,
            "inner wall" | "perimeter" | "overhang wall" | "overhang perimeter" => Role::ParoiInterne,
            "sparse infill" | "internal infill" => Role::Remplissage,
            "internal solid infill" | "solid infill" => Role::RemplissagePlein,
            "top surface" | "bottom surface" | "top solid infill" | "ironing" => Role::Surface,
            "bridge" | "bridge infill" | "internal bridge" | "overhang" => Role::Pont,
            _ if t.contains("support") => Role::Support,
            "skirt" | "brim" | "skirt/brim" | "prime tower" | "wipe tower" => Role::Jupe,
            "custom" => Role::Amorce,
            _ => Role::Autre,
        }
    }

    fn remplissage_interieur(self) -> bool {
        matches!(self, Role::Remplissage | Role::RemplissagePlein)
    }
}

/// Segment d'extrusion, coordonnées de l'imprimante en millimètres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    pub a: [f32; 3],
    pub b: [f32; 3],
    pub largeur: f32,
    pub role: Role,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Couche {
    /// Hauteur du dessus de la couche.
    pub z: f32,
    /// Épaisseur (écart avec la couche précédente).
    pub epaisseur: f32,
    pub segments: Range<usize>,
}

/// Informations annoncées dans l'en-tête du fichier (non vérifiées).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entete {
    pub couches: Option<u32>,
    pub duree_s: Option<f64>,
    pub generateur: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Trajets {
    pub segments: Vec<Segment>,
    pub couches: Vec<Couche>,
    pub entete: Entete,
    /// Encombrement de l'objet (hors ligne de purge).
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Trajets {
    /// Indice (à partir de 0) de la couche dont le dessus est le plus proche de `z`, sans la dépasser
    /// de plus d'un demi-écart.
    pub fn couche_a_hauteur(&self, z: f64) -> Option<usize> {
        let z = z as f32;
        let i = self.couches.partition_point(|c| c.z <= z + c.epaisseur.max(0.05) * 0.5);
        i.checked_sub(1)
    }
}

/// Lit un fichier `.gcode` ou `.gcode.3mf` (reconnu à son contenu, pas à son nom).
pub fn lire(octets: &[u8]) -> Result<Trajets, ErreurGcode> {
    if octets.starts_with(b"PK\x03\x04") {
        let texte = gcode_de_l_archive(octets)?;
        analyser(&texte)
    } else {
        if octets.len() as u64 > TAILLE_MAX {
            return Err(ErreurGcode::TropGros);
        }
        analyser(&String::from_utf8_lossy(octets))
    }
}

fn gcode_de_l_archive(octets: &[u8]) -> Result<String, ErreurGcode> {
    let mut archive = zip::ZipArchive::new(Cursor::new(octets)).map_err(|e| ErreurGcode::Archive(e.to_string()))?;
    let mut noms: Vec<String> = archive.file_names().filter(|n| n.to_ascii_lowercase().ends_with(".gcode")).map(String::from).collect();
    noms.sort(); // Metadata/plate_1.gcode en premier
    let nom = noms.first().ok_or(ErreurGcode::SansGcode)?;
    let entree = archive.by_name(nom).map_err(|e| ErreurGcode::Archive(e.to_string()))?;
    let mut donnees = Vec::new();
    entree.take(TAILLE_MAX + 1).read_to_end(&mut donnees).map_err(|e| ErreurGcode::Archive(e.to_string()))?;
    if donnees.len() as u64 > TAILLE_MAX {
        return Err(ErreurGcode::TropGros);
    }
    Ok(String::from_utf8_lossy(&donnees).into_owned())
}

/// Valeurs numériques d'une commande (`G1 X10 Y-2.5 E.3` ; espaces facultatifs).
fn mots(code: &str) -> impl Iterator<Item = (char, f64)> + '_ {
    let mut reste = code;
    std::iter::from_fn(move || {
        loop {
            let debut = reste.find(|c: char| c.is_ascii_alphabetic())?;
            let lettre = reste[debut..].chars().next()?.to_ascii_uppercase();
            let apres = &reste[debut + 1..];
            let fin = apres.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+')).unwrap_or(apres.len());
            reste = &apres[fin..];
            if let Ok(v) = apres[..fin].parse::<f64>() {
                return Some((lettre, v));
            }
        }
    })
}

fn duree_entete(t: &str) -> Option<f64> {
    // « 1h 2m 30s », « 7m 13s », « 1d 2h 3m 4s »
    let mut total = 0.0;
    let mut trouve = false;
    for morceau in t.split_whitespace() {
        let (n, u) = morceau.split_at(morceau.find(|c: char| c.is_ascii_alphabetic())?);
        let n: f64 = n.parse().ok()?;
        total += n * match u {
            "d" => 86400.0,
            "h" => 3600.0,
            "m" => 60.0,
            "s" => 1.0,
            _ => return None,
        };
        trouve = true;
    }
    trouve.then_some(total)
}

struct Etat {
    pos: [f64; 3],
    e: f64,
    xyz_absolu: bool,
    e_absolu: bool,
    role: Role,
    largeur: f32,
}

struct Constructeur {
    t: Trajets,
    /// Purge avant la première couche, rattachée à celle-ci.
    amorce: Vec<Segment>,
}

impl Constructeur {
    fn ajouter(&mut self, a: [f64; 3], b: [f64; 3], largeur: f32, role: Role) {
        let z = b[2];
        if role == Role::Amorce {
            let s = Segment { a: [a[0] as f32, a[1] as f32, z as f32], b: [b[0] as f32, b[1] as f32, z as f32], largeur, role };
            match self.t.couches.last_mut() {
                None => self.amorce.push(s),
                Some(c) => {
                    self.t.segments.push(s);
                    c.segments.end = self.t.segments.len();
                }
            }
            return;
        }
        let nouvelle = match self.t.couches.last() {
            None => true,
            Some(c) => (z - c.z as f64).abs() > ECART_COUCHE,
        };
        if nouvelle {
            let precedente = self.t.couches.last().map(|c| c.z).unwrap_or(0.0);
            let epaisseur = if z as f32 > precedente { z as f32 - precedente } else { 0.2 };
            let n = self.t.segments.len();
            self.t.segments.append(&mut self.amorce);
            self.t.couches.push(Couche { z: z as f32, epaisseur, segments: n..self.t.segments.len() });
        }
        let a32 = [a[0] as f32, a[1] as f32, z as f32];
        let b32 = [b[0] as f32, b[1] as f32, z as f32];
        // Fusion des segments alignés consécutifs (courbes très découpées).
        if !nouvelle
            && let Some(der) = self.t.segments.last_mut()
            && der.role == role
            && (der.largeur - largeur).abs() < 1e-3
            && (der.b[0] - a32[0]).abs() < 1e-4
            && (der.b[1] - a32[1]).abs() < 1e-4
        {
            let (ux, uy) = (der.b[0] - der.a[0], der.b[1] - der.a[1]);
            let (vx, vy) = (b32[0] - a32[0], b32[1] - a32[1]);
            let croix = ux * vy - uy * vx;
            let scal = ux * vx + uy * vy;
            let norme = (ux.hypot(uy)) * (vx.hypot(vy));
            if scal > 0.0 && croix.abs() < norme * 0.0087 {
                der.b = b32; // < 0,5°
                return;
            }
        }
        self.t.segments.push(Segment { a: a32, b: b32, largeur, role });
        let n = self.t.segments.len();
        if let Some(c) = self.t.couches.last_mut() {
            c.segments.end = n;
        }
    }
}

/// Analyse un texte G-code (Marlin / Klipper / Flashforge).
pub fn analyser(texte: &str) -> Result<Trajets, ErreurGcode> {
    let mut s = Etat { pos: [0.0; 3], e: 0.0, xyz_absolu: true, e_absolu: true, role: Role::Autre, largeur: LARGEUR_DEFAUT };
    let mut c = Constructeur { t: Trajets::default(), amorce: Vec::new() };
    for ligne in texte.lines() {
        let (code, commentaire) = match ligne.find(';') {
            Some(i) => (&ligne[..i], Some(ligne[i + 1..].trim())),
            None => (ligne, None),
        };
        if let Some(com) = commentaire {
            if let Some(t) = com.strip_prefix("TYPE:") {
                s.role = Role::depuis_commentaire(t);
            } else if let Some(w) = com.strip_prefix("WIDTH:") {
                if let Ok(w) = w.trim().parse::<f32>()
                    && w > 0.05
                    && w < 3.0
                {
                    s.largeur = w;
                }
            } else if let Some(n) = com.strip_prefix("total layer number:").or_else(|| com.strip_prefix("total layers count =")) {
                c.t.entete.couches = n.trim().parse().ok();
            } else if let Some(d) = com.strip_prefix("estimated printing time (normal mode) =") {
                c.t.entete.duree_s = duree_entete(d.trim());
            } else if let Some(g) = com.strip_prefix("generated by ") {
                c.t.entete.generateur.get_or_insert_with(|| g.trim().to_string());
            }
        }
        let code = code.trim();
        if code.is_empty() {
            continue;
        }
        let mut m = mots(code);
        let Some((lettre, numero)) = m.next() else { continue };
        let numero = numero as i64;
        match (lettre, numero) {
            ('G', 90) => (s.xyz_absolu, s.e_absolu) = (true, true),
            ('G', 91) => (s.xyz_absolu, s.e_absolu) = (false, false),
            ('M', 82) => s.e_absolu = true,
            ('M', 83) => s.e_absolu = false,
            ('G', 92) => {
                for (l, v) in m {
                    match l {
                        'X' => s.pos[0] = v,
                        'Y' => s.pos[1] = v,
                        'Z' => s.pos[2] = v,
                        'E' => s.e = v,
                        _ => {}
                    }
                }
            }
            ('G', 0..=3) => {
                let mut cible = s.pos;
                let (mut de, mut ij) = (0.0, [0.0f64; 2]);
                for (l, v) in m {
                    match l {
                        'X' => cible[0] = if s.xyz_absolu { v } else { s.pos[0] + v },
                        'Y' => cible[1] = if s.xyz_absolu { v } else { s.pos[1] + v },
                        'Z' => cible[2] = if s.xyz_absolu { v } else { s.pos[2] + v },
                        'E' => {
                            de = if s.e_absolu { v - s.e } else { v };
                            s.e = if s.e_absolu { v } else { s.e + v };
                        }
                        'I' => ij[0] = v,
                        'J' => ij[1] = v,
                        _ => {}
                    }
                }
                let extrusion = de > 1e-5 && (cible[0] - s.pos[0]).hypot(cible[1] - s.pos[1]) > 1e-4;
                if extrusion {
                    if numero >= 2 && (ij[0] != 0.0 || ij[1] != 0.0) {
                        for (a, b) in arc(s.pos, cible, ij, numero == 2) {
                            c.ajouter(a, b, s.largeur, s.role);
                        }
                    } else {
                        c.ajouter(s.pos, cible, s.largeur, s.role);
                    }
                }
                s.pos = cible;
            }
            _ => {}
        }
    }
    let mut t = c.t;
    if t.couches.is_empty() {
        return Err(ErreurGcode::AucuneExtrusion);
    }
    let mut min = [f32::MAX; 3];
    let mut max = [f32::MIN; 3];
    // Encombrement de l'objet seul : la ligne de purge, au bord du plateau, est exclue.
    let objet: Vec<&Segment> = t.segments.iter().filter(|s| s.role != Role::Amorce).collect();
    let retenus: Vec<&Segment> = if objet.is_empty() { t.segments.iter().collect() } else { objet };
    for sg in retenus {
        for p in [sg.a, sg.b] {
            for k in 0..3 {
                min[k] = min[k].min(p[k]);
                max[k] = max[k].max(p[k]);
            }
        }
    }
    t.min = min;
    t.max = max;
    Ok(t)
}

/// Découpe un arc G2 (horaire) / G3 en segments d'au plus 1 mm ou 10°.
fn arc(a: [f64; 3], b: [f64; 3], ij: [f64; 2], horaire: bool) -> Vec<([f64; 3], [f64; 3])> {
    let centre = [a[0] + ij[0], a[1] + ij[1]];
    let r = ij[0].hypot(ij[1]);
    let t0 = (a[1] - centre[1]).atan2(a[0] - centre[0]);
    let t1 = (b[1] - centre[1]).atan2(b[0] - centre[0]);
    let tau = std::f64::consts::TAU;
    let mut balayage = t1 - t0;
    if horaire {
        if balayage >= -1e-9 {
            balayage -= tau;
        }
    } else if balayage <= 1e-9 {
        balayage += tau;
    }
    let n = ((balayage.abs() * r).max(balayage.abs() / 0.1745) as usize).clamp(1, 360);
    let mut sortie = Vec::with_capacity(n);
    let mut prec = a;
    for k in 1..=n {
        let f = k as f64 / n as f64;
        let p = if k == n {
            b
        } else {
            let t = t0 + balayage * f;
            [centre[0] + r * t.cos(), centre[1] + r * t.sin(), a[2] + (b[2] - a[2]) * f]
        };
        sortie.push((prec, p));
        prec = p;
    }
    sortie
}

/// Triangles pour Qt Quick 3D. Repère de la scène : Y vers le haut, en millimètres ;
/// point (x, y, z) de l'imprimante → (x, z, −y).
#[derive(Debug, Clone, Default)]
pub struct Maillage {
    /// Sommets : position (3 × f32) puis normale (3 × f32), triangles non indexés.
    pub sommets: Vec<f32>,
    /// `debuts[k]` : indice du premier sommet de la couche k ; `debuts[n]` = nombre de sommets.
    pub debuts: Vec<u32>,
    /// Remplissage intérieur omis faute de place.
    pub simplifie: bool,
}

pub const FLOTTANTS_PAR_SOMMET: usize = 6;

impl Maillage {
    pub fn nombre_sommets(&self) -> u32 {
        self.debuts.last().copied().unwrap_or(0)
    }

    pub fn octets(&self) -> Vec<u8> {
        self.sommets.iter().flat_map(|f| f.to_le_bytes()).collect()
    }
}

/// Construit les rubans d'extrusion (dessus et deux flancs) couche par couche.
pub fn maillage(t: &Trajets) -> Maillage {
    let simplifie = t.segments.len() > SEGMENTS_MAX;
    let mut m = Maillage { sommets: Vec::new(), debuts: Vec::with_capacity(t.couches.len() + 1), simplifie };
    let retenus = if simplifie { t.segments.iter().filter(|s| !s.role.remplissage_interieur()).count() } else { t.segments.len() };
    m.sommets.reserve(retenus * 18 * FLOTTANTS_PAR_SOMMET);
    for c in &t.couches {
        m.debuts.push((m.sommets.len() / FLOTTANTS_PAR_SOMMET) as u32);
        let h = c.epaisseur.clamp(0.05, 0.8);
        for s in &t.segments[c.segments.clone()] {
            if simplifie && s.role.remplissage_interieur() {
                continue;
            }
            ruban(&mut m.sommets, s, h);
        }
    }
    m.debuts.push((m.sommets.len() / FLOTTANTS_PAR_SOMMET) as u32);
    m
}

fn ruban(v: &mut Vec<f32>, s: &Segment, h: f32) {
    let (dx, dy) = (s.b[0] - s.a[0], s.b[1] - s.a[1]);
    let l = dx.hypot(dy);
    if l < 1e-6 {
        return;
    }
    let (ux, uy) = (dx / l, dy / l);
    let hw = s.largeur * 0.5;
    // Prolongement d'une demi-largeur aux extrémités : angles des parois bouchés.
    let a = [s.a[0] - ux * hw, s.a[1] - uy * hw];
    let b = [s.b[0] + ux * hw, s.b[1] + uy * hw];
    let (nx, ny) = (-uy * hw, ux * hw);
    let haut = s.a[2];
    let bas = haut - h;
    // Coins : g = côté gauche (normale (−uy, ux)), d = côté droit.
    let ag = [a[0] + nx, a[1] + ny];
    let ad = [a[0] - nx, a[1] - ny];
    let bg = [b[0] + nx, b[1] + ny];
    let bd = [b[0] - nx, b[1] - ny];
    let mut quad = |p: [[f32; 3]; 4], n: [f32; 3]| {
        for i in [0, 1, 2, 0, 2, 3] {
            let q = p[i];
            v.extend_from_slice(&[q[0], q[2], -q[1], n[0], n[2], -n[1]]);
        }
    };
    quad([[ad[0], ad[1], haut], [bd[0], bd[1], haut], [bg[0], bg[1], haut], [ag[0], ag[1], haut]], [0.0, 0.0, 1.0]);
    quad([[ag[0], ag[1], haut], [bg[0], bg[1], haut], [bg[0], bg[1], bas], [ag[0], ag[1], bas]], [-uy, ux, 0.0]);
    quad([[bd[0], bd[1], haut], [ad[0], ad[1], haut], [ad[0], ad[1], bas], [bd[0], bd[1], bas]], [uy, -ux, 0.0]);
}

#[cfg(test)]
mod tests {
    use super::*;

    const CUBE: &str = "\
; HEADER_BLOCK_START
; generated by OrcaSlicer 2.5.4
; total layer number: 2
; HEADER_BLOCK_END
; estimated printing time (normal mode) = 1h 2m 3s
G90
M83
;TYPE:Custom
G1 X55 Y-110 Z.25 F4800
G1 X-55 E8 ; ligne de purge
G1 Z5 F6000
G1 X-10 Y-10 F9000 ; déplacement à vide
G1 Z.2
;TYPE:Outer wall
;WIDTH:0.42
G1 X10 Y-10 E1.2
G1 X10 Y10 E1.2
G1 X-10 Y10 E1.2
G1 X-10 Y-10 E1.2
G1 E-.8 ; rétraction
G1 Z.6 ; saut de buse
G1 X0 Y0
G1 Z.4
G1 E.8
;TYPE:Sparse infill
G1 X5 Y0 E.3
G1 X10 Y0 E.3 ; aligné : fusionné
G1 X10 Y5 E.3
";

    #[test]
    fn couches_roles_entete_et_fusion() {
        let t = analyser(CUBE).unwrap();
        assert_eq!(t.entete.couches, Some(2));
        assert_eq!(t.entete.duree_s, Some(3723.0));
        assert_eq!(t.entete.generateur.as_deref(), Some("OrcaSlicer 2.5.4"));
        assert_eq!(t.couches.len(), 2, "ni la purge ni le saut de buse ne créent de couche");
        assert_eq!(t.couches[0].segments.len(), 5, "purge rattachée à la première couche");
        assert_eq!(t.segments[0].role, Role::Amorce);
        assert!((t.couches[1].z - 0.4).abs() < 1e-6 && (t.couches[1].epaisseur - 0.2).abs() < 1e-6);
        let c1 = &t.segments[t.couches[1].segments.clone()];
        assert_eq!(c1.len(), 2, "segments alignés fusionnés");
        assert_eq!(c1[0].b, [10.0, 0.0, 0.4]);
        assert_eq!(c1[0].role, Role::Remplissage);
        assert_eq!(t.segments[1].role, Role::ParoiExterne);
        assert!((t.segments[1].largeur - 0.42).abs() < 1e-6);
        assert_eq!((t.min[0], t.max[0], t.max[2]), (-10.0, 10.0, 0.4), "purge exclue de l'encombrement");
        assert_eq!(t.couche_a_hauteur(0.2), Some(0));
        assert_eq!(t.couche_a_hauteur(0.41), Some(1));
        assert_eq!(t.couche_a_hauteur(0.0), None);
    }

    #[test]
    fn extrusion_absolue_relatif_et_g92() {
        let g = "G90\nM82\nG92 E0\nG1 Z0.3\nG1 X0 Y0\nG1 X10 E1\nG1 X20 E1\nG91\nG1 X5 E0.5\n";
        let t = analyser(g).unwrap();
        // X10 E1 extrude, X20 E1 n'extrude pas (E absolu inchangé), puis +5 en relatif.
        assert_eq!(t.segments.len(), 2);
        assert_eq!(t.segments[1].a, [20.0, 0.0, 0.3]);
        assert_eq!(t.segments[1].b, [25.0, 0.0, 0.3]);
    }

    #[test]
    fn arc_g3_decoupe() {
        // Demi-cercle de rayon 10 dans le sens trigonométrique.
        let t = analyser("G90\nM83\nG1 Z0.2\nG1 X10 Y0\nG3 X-10 Y0 I-10 J0 E5\n").unwrap();
        assert!(t.segments.len() > 10);
        let haut = t.segments.iter().map(|s| s.b[1]).fold(f32::MIN, f32::max);
        assert!((haut - 10.0).abs() < 0.1, "l'arc passe par y = 10 : {haut}");
    }

    #[test]
    fn sans_extrusion_refuse() {
        assert!(matches!(analyser("G28\nG1 X10 Y10\n"), Err(ErreurGcode::AucuneExtrusion)));
        assert!(matches!(lire(b"PK\x03\x04pas une archive"), Err(ErreurGcode::Archive(_))));
    }

    #[test]
    fn archive_3mf() {
        use std::io::Write;
        let mut tampon = Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut tampon);
            let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            z.start_file("3D/3dmodel.model", o).unwrap();
            z.write_all(b"<model/>").unwrap();
            z.start_file("Metadata/plate_1.gcode", o).unwrap();
            z.write_all(CUBE.as_bytes()).unwrap();
            z.finish().unwrap();
        }
        let t = lire(tampon.get_ref()).unwrap();
        assert_eq!(t.couches.len(), 2);
    }

    #[test]
    fn maillage_par_couche() {
        let t = analyser(CUBE).unwrap();
        let m = maillage(&t);
        assert_eq!(m.debuts, vec![0, 5 * 18, 7 * 18]);
        assert_eq!(m.sommets.len(), 7 * 18 * FLOTTANTS_PAR_SOMMET);
        assert_eq!(m.octets().len(), m.sommets.len() * 4);
        // Repère Y vers le haut : la hauteur de la couche 0 est en position Y.
        let ys: Vec<f32> = m.sommets.chunks(6).skip(18).take(72).map(|s| s[1]).collect();
        assert!(ys.iter().all(|y| (*y - 0.2).abs() < 1e-6 || y.abs() < 1e-6));
        assert!(!m.simplifie);
    }

    #[test]
    fn fichier_reel_orca_flashforge() {
        // Fichier d'essai de FlashForgeUI-Electron (MIT), présent seulement dans ref/ (non versionné).
        let chemin = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ref/FlashForgeUI-Electron/tests/fixtures/print-files/adventurer5m-single-color.gcode");
        let Ok(o) = std::fs::read(chemin) else { return };
        let t = lire(&o).unwrap();
        assert_eq!(t.entete.couches, Some(10));
        assert_eq!(t.couches.len(), 10);
        assert!((t.max[2] - 2.0).abs() < 1e-4);
        assert_eq!(t.entete.duree_s, Some(433.0));
    }
}
