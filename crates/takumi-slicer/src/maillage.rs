//! Lecture des modèles 3D (STL binaire ou texte, OBJ, 3MF) en triangles, et écriture STL.

use std::io::Read;
use std::path::Path;

use thiserror::Error;

/// Taille maximale d'un fichier de modèle.
pub const TAILLE_MAX: u64 = 1 << 30;
/// Nombre maximal de triangles par fichier (au-delà, l'affichage et le découpage deviennent
/// déraisonnables sur une machine de bureau).
pub const TRIANGLES_MAX: usize = 8_000_000;

#[derive(Debug, Error)]
pub enum ErreurImport {
    #[error("lecture impossible : {0}")]
    Lecture(#[from] std::io::Error),
    #[error("format non pris en charge : « {0} » (STL, 3MF ou OBJ attendu)")]
    Format(String),
    #[error("fichier trop volumineux (plus de 1 Gio)")]
    TropVolumineux,
    #[error("modèle trop détaillé (plus de {TRIANGLES_MAX} triangles)")]
    TropDeTriangles,
    #[error("fichier STL invalide : {0}")]
    Stl(String),
    #[error("fichier OBJ invalide : {0}")]
    Obj(String),
    #[error("fichier 3MF invalide : {0}")]
    TroisMf(String),
    #[error("le fichier ne contient aucun triangle")]
    Vide,
}

/// Triangles indépendants : trois sommets consécutifs par triangle, en millimètres.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Maillage {
    pub sommets: Vec<[f32; 3]>,
}

impl Maillage {
    pub fn nombre_triangles(&self) -> usize {
        self.sommets.len() / 3
    }

    /// Boîte englobante (min, max).
    pub fn bornes(&self) -> ([f32; 3], [f32; 3]) {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for s in &self.sommets {
            for i in 0..3 {
                min[i] = min[i].min(s[i]);
                max[i] = max[i].max(s[i]);
            }
        }
        (min, max)
    }

    /// Déplace le maillage pour que le centre de sa boîte englobante soit à l'origine.
    pub fn centrer(&mut self) {
        let (min, max) = self.bornes();
        let c = [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0, (min[2] + max[2]) / 2.0];
        for s in &mut self.sommets {
            for i in 0..3 {
                s[i] -= c[i];
            }
        }
    }
}

/// Un objet lu dans un fichier (un fichier 3MF peut en contenir plusieurs).
#[derive(Debug, Clone)]
pub struct ObjetImporte {
    pub nom: String,
    pub maillage: Maillage,
}

/// Lit un fichier de modèle selon son extension.
pub fn importer(chemin: &Path) -> Result<Vec<ObjetImporte>, ErreurImport> {
    let taille = std::fs::metadata(chemin)?.len();
    if taille > TAILLE_MAX {
        return Err(ErreurImport::TropVolumineux);
    }
    let octets = std::fs::read(chemin)?;
    let nom = chemin.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    importer_octets(&nom, &octets)
}

/// Lit un modèle en mémoire ; `nom` (nom de fichier) donne le format et le nom des objets.
pub fn importer_octets(nom: &str, octets: &[u8]) -> Result<Vec<ObjetImporte>, ErreurImport> {
    let minuscule = nom.to_lowercase();
    let base = nom_sans_extension(nom);
    let objets = if minuscule.ends_with(".stl") {
        vec![ObjetImporte { nom: base, maillage: lire_stl(octets)? }]
    } else if minuscule.ends_with(".obj") {
        vec![ObjetImporte { nom: base, maillage: lire_obj(octets)? }]
    } else if minuscule.ends_with(".3mf") {
        lire_3mf(&base, octets)?
    } else {
        return Err(ErreurImport::Format(nom.to_string()));
    };
    if objets.iter().all(|o| o.maillage.sommets.is_empty()) {
        return Err(ErreurImport::Vide);
    }
    if objets.iter().map(|o| o.maillage.nombre_triangles()).sum::<usize>() > TRIANGLES_MAX {
        return Err(ErreurImport::TropDeTriangles);
    }
    Ok(objets.into_iter().filter(|o| !o.maillage.sommets.is_empty()).collect())
}

fn nom_sans_extension(nom: &str) -> String {
    let n = nom.rsplit('/').next().unwrap_or(nom);
    match n.rfind('.') {
        Some(i) if i > 0 => n[..i].to_string(),
        _ => n.to_string(),
    }
}

// ----- STL -----

fn lire_stl(o: &[u8]) -> Result<Maillage, ErreurImport> {
    // Le binaire se reconnaît à sa taille exacte (certains STL binaires commencent par « solid »).
    if o.len() >= 84 {
        let n = u32::from_le_bytes([o[80], o[81], o[82], o[83]]) as usize;
        if n.checked_mul(50).and_then(|t| t.checked_add(84)) == Some(o.len()) {
            if n > TRIANGLES_MAX {
                return Err(ErreurImport::TropDeTriangles);
            }
            let mut sommets = Vec::with_capacity(n * 3);
            for t in 0..n {
                let d = 84 + t * 50 + 12;
                for s in 0..3 {
                    let mut p = [0f32; 3];
                    for (i, c) in p.iter_mut().enumerate() {
                        let k = d + s * 12 + i * 4;
                        *c = f32::from_le_bytes([o[k], o[k + 1], o[k + 2], o[k + 3]]);
                    }
                    sommets.push(p);
                }
            }
            return verifier_fini(Maillage { sommets }, "STL");
        }
    }
    let texte = std::str::from_utf8(o).map_err(|_| ErreurImport::Stl("ni binaire valide, ni texte".into()))?;
    if !texte.trim_start().starts_with("solid") {
        return Err(ErreurImport::Stl("ni binaire valide, ni texte".into()));
    }
    let mut sommets = Vec::new();
    for ligne in texte.lines() {
        let mut m = ligne.split_whitespace();
        if m.next() == Some("vertex") {
            let p = lire_trois(&mut m).ok_or_else(|| ErreurImport::Stl(format!("sommet illisible : « {} »", ligne.trim())))?;
            sommets.push(p);
            if sommets.len() > TRIANGLES_MAX * 3 {
                return Err(ErreurImport::TropDeTriangles);
            }
        }
    }
    if sommets.len() % 3 != 0 {
        return Err(ErreurImport::Stl("nombre de sommets incohérent".into()));
    }
    verifier_fini(Maillage { sommets }, "STL")
}

fn lire_trois<'a>(m: &mut impl Iterator<Item = &'a str>) -> Option<[f32; 3]> {
    let x = m.next()?.parse().ok()?;
    let y = m.next()?.parse().ok()?;
    let z = m.next()?.parse().ok()?;
    Some([x, y, z])
}

fn verifier_fini(m: Maillage, format: &str) -> Result<Maillage, ErreurImport> {
    if m.sommets.iter().any(|s| s.iter().any(|c| !c.is_finite())) {
        let e = "coordonnée invalide (infinie ou NaN)".to_string();
        return Err(match format {
            "OBJ" => ErreurImport::Obj(e),
            "3MF" => ErreurImport::TroisMf(e),
            _ => ErreurImport::Stl(e),
        });
    }
    Ok(m)
}

/// Écrit des triangles en STL binaire.
pub fn ecrire_stl(chemin: &Path, sommets: impl ExactSizeIterator<Item = [f32; 3]>) -> std::io::Result<()> {
    let n = sommets.len() / 3;
    let mut o = Vec::with_capacity(84 + n * 50);
    let mut entete = [0u8; 80];
    entete[..6].copy_from_slice(b"Takumi");
    o.extend_from_slice(&entete);
    o.extend_from_slice(&(n as u32).to_le_bytes());
    let mut t = 0;
    for p in sommets {
        if t == 0 {
            o.extend_from_slice(&[0u8; 12]); // normale recalculée par le moteur
        }
        for c in p {
            o.extend_from_slice(&c.to_le_bytes());
        }
        t += 1;
        if t == 3 {
            o.extend_from_slice(&[0, 0]);
            t = 0;
        }
    }
    std::fs::write(chemin, o)
}

// ----- OBJ -----

fn lire_obj(o: &[u8]) -> Result<Maillage, ErreurImport> {
    let texte = String::from_utf8_lossy(o);
    let mut points: Vec<[f32; 3]> = Vec::new();
    let mut sommets = Vec::new();
    for (n, ligne) in texte.lines().enumerate() {
        let mut m = ligne.split_whitespace();
        match m.next() {
            Some("v") => points.push(lire_trois(&mut m).ok_or_else(|| ErreurImport::Obj(format!("ligne {} : sommet illisible", n + 1)))?),
            Some("f") => {
                let mut indices = Vec::new();
                for t in m {
                    let i: i64 = t.split('/').next().unwrap_or("").parse().map_err(|_| ErreurImport::Obj(format!("ligne {} : face illisible", n + 1)))?;
                    let i = if i < 0 { points.len() as i64 + i } else { i - 1 };
                    let p = usize::try_from(i).ok().and_then(|i| points.get(i)).ok_or_else(|| ErreurImport::Obj(format!("ligne {} : sommet {i} inexistant", n + 1)))?;
                    indices.push(*p);
                }
                // Polygone convexe découpé en éventail.
                for k in 1..indices.len().saturating_sub(1) {
                    sommets.extend_from_slice(&[indices[0], indices[k], indices[k + 1]]);
                }
                if sommets.len() > TRIANGLES_MAX * 3 {
                    return Err(ErreurImport::TropDeTriangles);
                }
            }
            _ => {}
        }
    }
    verifier_fini(Maillage { sommets }, "OBJ")
}

// ----- 3MF -----

const NS_PROD: &str = "http://schemas.microsoft.com/3dmanufacturing/production/2015/06";

type Matrice = [f32; 12]; // m00 m01 m02 m10 m11 m12 m20 m21 m22 m30 m31 m32 (vecteurs lignes)
const IDENTITE: Matrice = [1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 0.];

fn appliquer(m: &Matrice, p: [f32; 3]) -> [f32; 3] {
    [
        p[0] * m[0] + p[1] * m[3] + p[2] * m[6] + m[9],
        p[0] * m[1] + p[1] * m[4] + p[2] * m[7] + m[10],
        p[0] * m[2] + p[1] * m[5] + p[2] * m[8] + m[11],
    ]
}

/// `a` puis `b`.
fn composer(a: &Matrice, b: &Matrice) -> Matrice {
    let mut r = [0f32; 12];
    for i in 0..4 {
        for j in 0..3 {
            let mut v = if i == 3 { b[9 + j] } else { 0.0 };
            for k in 0..3 {
                v += a[i * 3 + k] * b[k * 3 + j];
            }
            r[i * 3 + j] = v;
        }
    }
    r
}

fn lire_matrice(t: Option<&str>) -> Result<Matrice, ErreurImport> {
    let Some(t) = t else { return Ok(IDENTITE) };
    let v: Vec<f32> = t.split_whitespace().map(|x| x.parse()).collect::<Result<_, _>>().map_err(|_| ErreurImport::TroisMf("transformation illisible".into()))?;
    v.try_into().map_err(|_| ErreurImport::TroisMf("transformation incomplète".into()))
}

struct Archive3mf {
    parties: std::collections::HashMap<String, String>,
}

impl Archive3mf {
    fn partie(&self, chemin: &str) -> Option<&str> {
        self.parties.get(chemin.trim_start_matches('/')).map(|s| s.as_str())
    }
}

enum Contenu {
    Maillage(Vec<[f32; 3]>, Vec<[usize; 3]>),
    Composants(Vec<(String, String, Matrice)>), // (partie, id, transformation)
}

struct Objet3mf {
    nom: Option<String>,
    contenu: Contenu,
}

fn lire_3mf(base: &str, octets: &[u8]) -> Result<Vec<ObjetImporte>, ErreurImport> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(octets)).map_err(|e| ErreurImport::TroisMf(e.to_string()))?;
    let mut parties = std::collections::HashMap::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| ErreurImport::TroisMf(e.to_string()))?;
        let nom = f.name().to_string();
        if nom.to_lowercase().ends_with(".model") || nom.ends_with(".rels") {
            if f.size() > TAILLE_MAX * 4 {
                return Err(ErreurImport::TropVolumineux);
            }
            let mut s = String::new();
            f.by_ref().take(TAILLE_MAX * 4).read_to_string(&mut s).map_err(|e| ErreurImport::TroisMf(format!("{nom} : {e}")))?;
            parties.insert(nom, s);
        }
    }
    let archive = Archive3mf { parties };
    // Partie principale : désignée par _rels/.rels, sinon 3D/3dmodel.model.
    let principale = archive
        .partie("_rels/.rels")
        .and_then(|r| {
            let doc = roxmltree::Document::parse(r).ok()?;
            doc.descendants().find(|n| n.has_tag_name("Relationship") && n.attribute("Type").is_some_and(|t| t.ends_with("/3dmodel"))).and_then(|n| n.attribute("Target")).map(|t| t.trim_start_matches('/').to_string())
        })
        .unwrap_or_else(|| "3D/3dmodel.model".to_string());
    let texte = archive.partie(&principale).ok_or_else(|| ErreurImport::TroisMf("modèle principal absent".into()))?;
    let mut cache: std::collections::HashMap<String, (f32, std::collections::HashMap<String, Objet3mf>)> = std::collections::HashMap::new();
    charger_partie(&archive, &principale, texte, &mut cache)?;
    let doc = roxmltree::Document::parse(texte).map_err(|e| ErreurImport::TroisMf(e.to_string()))?;
    let unite = cache[&principale].0;
    let mut objets = Vec::new();
    for item in doc.descendants().filter(|n| n.has_tag_name("item")) {
        let id = item.attribute("objectid").ok_or_else(|| ErreurImport::TroisMf("élément de construction sans objet".into()))?;
        let partie = item.attribute((NS_PROD, "path")).map(|p| p.trim_start_matches('/').to_string()).unwrap_or_else(|| principale.clone());
        let m = lire_matrice(item.attribute("transform"))?;
        let mut sommets = Vec::new();
        aplatir(&archive, &mut cache, &partie, id, &m, &mut sommets, 0)?;
        // L'unité du modèle principal vaut pour tout le fichier.
        let echelle = unite;
        if echelle != 1.0 {
            for s in &mut sommets {
                for c in s.iter_mut() {
                    *c *= echelle;
                }
            }
        }
        let nom = cache.get(&partie).and_then(|c| c.1.get(id)).and_then(|o| o.nom.clone()).filter(|n| !n.trim().is_empty());
        let nom = nom.unwrap_or_else(|| if objets.is_empty() { base.to_string() } else { format!("{base} {}", objets.len() + 1) });
        objets.push(ObjetImporte { nom, maillage: verifier_fini(Maillage { sommets }, "3MF")? });
    }
    Ok(objets)
}

fn charger_partie(archive: &Archive3mf, chemin: &str, texte: &str, cache: &mut std::collections::HashMap<String, (f32, std::collections::HashMap<String, Objet3mf>)>) -> Result<(), ErreurImport> {
    if cache.contains_key(chemin) {
        return Ok(());
    }
    let _ = archive;
    let doc = roxmltree::Document::parse(texte).map_err(|e| ErreurImport::TroisMf(format!("{chemin} : {e}")))?;
    let racine = doc.root_element();
    let unite = match racine.attribute("unit").unwrap_or("millimeter") {
        "micron" => 0.001,
        "centimeter" => 10.0,
        "inch" => 25.4,
        "foot" => 304.8,
        "meter" => 1000.0,
        _ => 1.0,
    };
    let mut objets = std::collections::HashMap::new();
    for o in racine.descendants().filter(|n| n.has_tag_name("object")) {
        let Some(id) = o.attribute("id") else { continue };
        let contenu = if let Some(m) = o.children().find(|n| n.has_tag_name("mesh")) {
            let mut points = Vec::new();
            let mut faces = Vec::new();
            for n in m.descendants() {
                if n.has_tag_name("vertex") {
                    let f = |a| n.attribute(a).and_then(|v: &str| v.parse::<f32>().ok()).ok_or_else(|| ErreurImport::TroisMf("sommet illisible".into()));
                    points.push([f("x")?, f("y")?, f("z")?]);
                } else if n.has_tag_name("triangle") {
                    let f = |a| n.attribute(a).and_then(|v: &str| v.parse::<usize>().ok()).ok_or_else(|| ErreurImport::TroisMf("triangle illisible".into()));
                    faces.push([f("v1")?, f("v2")?, f("v3")?]);
                    if faces.len() > TRIANGLES_MAX {
                        return Err(ErreurImport::TropDeTriangles);
                    }
                }
            }
            Contenu::Maillage(points, faces)
        } else if let Some(c) = o.children().find(|n| n.has_tag_name("components")) {
            let mut liste = Vec::new();
            for k in c.children().filter(|n| n.has_tag_name("component")) {
                let cid = k.attribute("objectid").ok_or_else(|| ErreurImport::TroisMf("composant sans objet".into()))?;
                let partie = k.attribute((NS_PROD, "path")).map(|p| p.trim_start_matches('/').to_string()).unwrap_or_else(|| chemin.to_string());
                liste.push((partie, cid.to_string(), lire_matrice(k.attribute("transform"))?));
            }
            Contenu::Composants(liste)
        } else {
            continue;
        };
        objets.insert(id.to_string(), Objet3mf { nom: o.attribute("name").map(String::from), contenu });
    }
    cache.insert(chemin.to_string(), (unite, objets));
    Ok(())
}

fn aplatir(
    archive: &Archive3mf,
    cache: &mut std::collections::HashMap<String, (f32, std::collections::HashMap<String, Objet3mf>)>,
    partie: &str,
    id: &str,
    m: &Matrice,
    sortie: &mut Vec<[f32; 3]>,
    profondeur: u32,
) -> Result<(), ErreurImport> {
    if profondeur > 16 {
        return Err(ErreurImport::TroisMf("composants imbriqués trop profondément".into()));
    }
    if !cache.contains_key(partie) {
        let texte = archive.partie(partie).ok_or_else(|| ErreurImport::TroisMf(format!("partie « {partie} » absente")))?;
        charger_partie(archive, partie, texte, cache)?;
    }
    let composants = match cache[partie].1.get(id).map(|o| &o.contenu) {
        None => return Err(ErreurImport::TroisMf(format!("objet {id} absent"))),
        Some(Contenu::Maillage(points, faces)) => {
            for f in faces {
                for &i in f {
                    let p = points.get(i).ok_or_else(|| ErreurImport::TroisMf(format!("sommet {i} inexistant")))?;
                    sortie.push(appliquer(m, *p));
                }
            }
            if sortie.len() > TRIANGLES_MAX * 3 {
                return Err(ErreurImport::TropDeTriangles);
            }
            return Ok(());
        }
        Some(Contenu::Composants(c)) => c.clone(),
    };
    for (p, cid, t) in composants {
        aplatir(archive, cache, &p, &cid, &composer(&t, m), sortie, profondeur + 1)?;
    }
    Ok(())
}

impl Clone for Contenu {
    fn clone(&self) -> Self {
        match self {
            Contenu::Maillage(p, f) => Contenu::Maillage(p.clone(), f.clone()),
            Contenu::Composants(c) => Contenu::Composants(c.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube_stl_binaire() -> Vec<u8> {
        let dir = std::env::temp_dir().join(format!("takumi-stl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let c = dir.join("c.stl");
        let v = [[0., 0., 0.], [10., 0., 0.], [0., 10., 0.], [0., 0., 0.], [0., 10., 0.], [0., 0., 5.]];
        ecrire_stl(&c, v.into_iter()).unwrap();
        let o = std::fs::read(&c).unwrap();
        std::fs::remove_dir_all(&dir).ok();
        o
    }

    #[test]
    fn stl_binaire_et_texte() {
        let o = cube_stl_binaire();
        assert_eq!(o.len(), 84 + 2 * 50);
        let m = &importer_octets("Pièce.STL", &o).unwrap()[0];
        assert_eq!(m.nom, "Pièce");
        assert_eq!(m.maillage.nombre_triangles(), 2);
        assert_eq!(m.maillage.bornes(), ([0., 0., 0.], [10., 10., 5.]));
        let texte = "solid t\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid t\n";
        let m = &importer_octets("t.stl", texte.as_bytes()).unwrap()[0];
        assert_eq!(m.maillage.sommets, vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]]);
        assert!(matches!(importer_octets("x.stl", b"n'importe quoi"), Err(ErreurImport::Stl(_))));
        assert!(matches!(importer_octets("x.step", b""), Err(ErreurImport::Format(_))));
    }

    #[test]
    fn obj_avec_quadrilatere_et_indices_negatifs() {
        let texte = "# carré\nv 0 0 0\nv 2 0 0\nv 2 2 0\nv 0 2 0\nvt 0 0\nf 1/1 2/1 3/1 4/1\nf -4 -3 -2\n";
        let m = &importer_octets("carre.obj", texte.as_bytes()).unwrap()[0];
        assert_eq!(m.maillage.nombre_triangles(), 3);
        assert!(matches!(importer_octets("x.obj", b"v 0 0 0\nf 1 2 3\n"), Err(ErreurImport::Obj(_))));
    }

    fn zip3mf(parties: &[(&str, &str)]) -> Vec<u8> {
        let mut o = std::io::Cursor::new(Vec::new());
        let mut z = zip::ZipWriter::new(&mut o);
        for (n, t) in parties {
            z.start_file(*n, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).unwrap();
            std::io::Write::write_all(&mut z, t.as_bytes()).unwrap();
        }
        z.finish().unwrap();
        o.into_inner()
    }

    #[test]
    fn troismf_composants_transformations_et_unite() {
        let principal = r#"<?xml version="1.0"?>
<model unit="centimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06">
 <resources>
  <object id="1" type="model"><mesh><vertices><vertex x="0" y="0" z="0"/><vertex x="1" y="0" z="0"/><vertex x="0" y="1" z="0"/></vertices>
   <triangles><triangle v1="0" v2="1" v3="2"/></triangles></mesh></object>
  <object id="2" name="Groupe" type="model"><components><component objectid="1" transform="1 0 0 0 1 0 0 0 1 5 0 0"/><component objectid="1"/></components></object>
  <object id="3" name="Externe"><components><component p:path="/3D/Objects/o.model" objectid="7"/></components></object>
 </resources>
 <build><item objectid="2" transform="1 0 0 0 1 0 0 0 1 0 0 2"/><item objectid="3"/></build>
</model>"#;
        let externe = r#"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources>
  <object id="7"><mesh><vertices><vertex x="0" y="0" z="0"/><vertex x="3" y="0" z="0"/><vertex x="0" y="3" z="1"/></vertices><triangles><triangle v1="0" v2="1" v3="2"/></triangles></mesh></object>
 </resources><build/></model>"#;
        let o = zip3mf(&[("3D/3dmodel.model", principal), ("3D/Objects/o.model", externe)]);
        let objets = importer_octets("plateau.3mf", &o).unwrap();
        assert_eq!(objets.len(), 2);
        assert_eq!(objets[0].nom, "Groupe");
        assert_eq!(objets[0].maillage.nombre_triangles(), 2);
        // Centimètres convertis en millimètres ; décalage x de 5 cm et z de 2 cm.
        assert_eq!(objets[0].maillage.bornes(), ([0., 0., 20.], [60., 10., 20.]));
        assert_eq!(objets[1].nom, "Externe");
        assert_eq!(objets[1].maillage.bornes(), ([0., 0., 0.], [30., 30., 10.]));
    }
}
