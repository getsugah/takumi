//! Client de l'API HTTP (port 8898) de la série Adventurer 5M — lecture seule.
//!
//! Requêtes `POST` JSON portant `serialNumber` et `checkCode`. Le serveur ferme la connexion
//! après chaque réponse et annonce `Content-Type: appliation/json` (sic) : on ne s'y fie pas.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::erreur::{Erreur, Resultat};
use crate::modele::{Action, OptionsEnvoi};

/// Port HTTP de l'API.
pub const PORT_HTTP: u16 = 8898;

/// Identifiants d'accès à l'API. `Debug` masque le code.
#[derive(Clone, PartialEq, Eq)]
pub struct Identifiants {
    pub numero_serie: String,
    pub code_acces: String,
}

impl std::fmt::Debug for Identifiants {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Identifiants")
            .field("numero_serie", &self.numero_serie)
            .field("code_acces", &"••••••••")
            .finish()
    }
}

/// Désérialisation tolérante : une valeur d'un type inattendu devient `None` au lieu de faire
/// échouer toute la réponse. Les nombres transmis sous forme de texte sont acceptés.
mod souple {
    use serde::{Deserialize, Deserializer};
    use serde_json::Value;

    fn valeur<'de, D: Deserializer<'de>>(d: D) -> Result<Value, D::Error> {
        Value::deserialize(d)
    }

    pub fn nombre<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
        Ok(match valeur(d)? {
            Value::Number(n) => n.as_f64(),
            Value::String(s) => s.trim().parse().ok(),
            _ => None,
        })
    }

    pub fn entier<'de, D: Deserializer<'de>, T: TryFrom<u64>>(d: D) -> Result<Option<T>, D::Error> {
        Ok(nombre(d)?
            .filter(|v| v.is_finite() && *v >= 0.0 && v.fract() == 0.0)
            .and_then(|v| T::try_from(v as u64).ok()))
    }

    pub fn entier_signe<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
        Ok(nombre(d)?.filter(|v| v.is_finite() && v.fract() == 0.0).map(|v| v as i64))
    }

    pub fn texte<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
        Ok(match valeur(d)? {
            Value::String(s) => Some(s),
            Value::Number(n) => Some(n.to_string()),
            Value::Bool(b) => Some(b.to_string()),
            _ => None,
        })
    }

    pub fn booleen<'de, D: Deserializer<'de>>(d: D) -> Result<Option<bool>, D::Error> {
        Ok(match valeur(d)? {
            Value::Bool(b) => Some(b),
            Value::Number(n) => n.as_i64().map(|v| v != 0),
            _ => None,
        })
    }
}

#[derive(Deserialize)]
struct Enveloppe<T> {
    code: i64,
    #[serde(default)]
    message: String,
    #[serde(flatten)]
    contenu: T,
}

#[derive(Deserialize)]
struct Vide {}

#[derive(Deserialize)]
struct AvecDetail {
    detail: Detail,
}

#[derive(Deserialize)]
struct AvecProduit {
    product: Produit,
}

/// Réponse de `/detail`. Tous les champs sont facultatifs : un champ absent est « inconnu ».
/// Commentaires : (V) validé sur l'imprimante de référence, (D) documenté par ff-api.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Detail {
    /// (V) `ready` au repos ; (D) `heating`, `printing`, `pause`, `completed`, `error`…
    #[serde(deserialize_with = "souple::texte")]
    pub status: Option<String>,
    #[serde(deserialize_with = "souple::texte")]
    pub name: Option<String>,
    #[serde(deserialize_with = "souple::texte")]
    pub firmware_version: Option<String>,
    #[serde(deserialize_with = "souple::texte")]
    pub ip_addr: Option<String>,
    #[serde(deserialize_with = "souple::texte")]
    pub mac_addr: Option<String>,
    /// (V) « 220X220X220 ».
    #[serde(deserialize_with = "souple::texte")]
    pub measure: Option<String>,
    /// (V) « 0.4mm ».
    #[serde(deserialize_with = "souple::texte")]
    pub nozzle_model: Option<String>,
    #[serde(deserialize_with = "souple::entier")]
    pub nozzle_cnt: Option<u32>,
    #[serde(deserialize_with = "souple::entier")]
    pub pid: Option<u32>,
    /// (V) température de la buse de l'Adventurer 5M (extrudeuse unique, côté « droit »).
    #[serde(deserialize_with = "souple::nombre")]
    pub right_temp: Option<f64>,
    #[serde(deserialize_with = "souple::nombre")]
    pub right_target_temp: Option<f64>,
    #[serde(deserialize_with = "souple::nombre")]
    pub left_temp: Option<f64>,
    #[serde(deserialize_with = "souple::nombre")]
    pub left_target_temp: Option<f64>,
    #[serde(deserialize_with = "souple::nombre")]
    pub plat_temp: Option<f64>,
    #[serde(deserialize_with = "souple::nombre")]
    pub plat_target_temp: Option<f64>,
    #[serde(deserialize_with = "souple::nombre")]
    pub chamber_temp: Option<f64>,
    #[serde(deserialize_with = "souple::nombre")]
    pub chamber_target_temp: Option<f64>,
    /// (D) fraction de 0 à 1.
    #[serde(deserialize_with = "souple::nombre")]
    pub print_progress: Option<f64>,
    #[serde(deserialize_with = "souple::entier")]
    pub print_layer: Option<u64>,
    #[serde(deserialize_with = "souple::entier")]
    pub target_print_layer: Option<u64>,
    #[serde(deserialize_with = "souple::texte")]
    pub print_file_name: Option<String>,
    #[serde(deserialize_with = "souple::texte")]
    pub print_file_thumb_url: Option<String>,
    /// (D) secondes écoulées.
    #[serde(deserialize_with = "souple::nombre")]
    pub print_duration: Option<f64>,
    /// (D) secondes restantes.
    #[serde(deserialize_with = "souple::nombre")]
    pub estimated_time: Option<f64>,
    #[serde(deserialize_with = "souple::nombre")]
    pub print_speed_adjust: Option<f64>,
    #[serde(deserialize_with = "souple::nombre")]
    pub current_print_speed: Option<f64>,
    #[serde(deserialize_with = "souple::nombre")]
    pub fill_amount: Option<f64>,
    #[serde(deserialize_with = "souple::nombre")]
    pub estimated_right_len: Option<f64>,
    #[serde(deserialize_with = "souple::nombre")]
    pub estimated_right_weight: Option<f64>,
    #[serde(deserialize_with = "souple::texte")]
    pub right_filament_type: Option<String>,
    /// (V) vide au repos ; signification des valeurs non documentée.
    #[serde(deserialize_with = "souple::texte")]
    pub error_code: Option<String>,
    /// (V) « open » / « close ».
    #[serde(deserialize_with = "souple::texte")]
    pub light_status: Option<String>,
    #[serde(deserialize_with = "souple::texte")]
    pub door_status: Option<String>,
    #[serde(deserialize_with = "souple::texte")]
    pub internal_fan_status: Option<String>,
    #[serde(deserialize_with = "souple::texte")]
    pub external_fan_status: Option<String>,
    #[serde(deserialize_with = "souple::nombre")]
    pub cooling_fan_speed: Option<f64>,
    #[serde(deserialize_with = "souple::nombre")]
    pub chamber_fan_speed: Option<f64>,
    #[serde(deserialize_with = "souple::booleen")]
    pub camera: Option<bool>,
    #[serde(deserialize_with = "souple::texte")]
    pub camera_stream_url: Option<String>,
    /// Unité supposée : Go.
    #[serde(deserialize_with = "souple::nombre")]
    pub remaining_disk_space: Option<f64>,
    /// Unité supposée : mètres.
    #[serde(deserialize_with = "souple::nombre")]
    pub cumulative_filament: Option<f64>,
    /// Unité supposée : minutes.
    #[serde(deserialize_with = "souple::nombre")]
    pub cumulative_print_time: Option<f64>,
    #[serde(deserialize_with = "souple::nombre")]
    pub z_axis_compensation: Option<f64>,
    #[serde(deserialize_with = "souple::texte")]
    pub auto_shutdown: Option<String>,
    #[serde(deserialize_with = "souple::nombre")]
    pub auto_shutdown_time: Option<f64>,
    #[serde(deserialize_with = "souple::nombre")]
    pub tvoc: Option<f64>,
    #[serde(deserialize_with = "souple::texte")]
    pub location: Option<String>,
}

/// Réponse de `/product` : 1 si la commande correspondante est disponible.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Produit {
    #[serde(deserialize_with = "souple::entier_signe")]
    pub light_ctrl_state: Option<i64>,
    #[serde(deserialize_with = "souple::entier_signe")]
    pub nozzle_temp_ctrl_state: Option<i64>,
    #[serde(deserialize_with = "souple::entier_signe")]
    pub platform_temp_ctrl_state: Option<i64>,
    #[serde(deserialize_with = "souple::entier_signe")]
    pub chamber_temp_ctrl_state: Option<i64>,
    #[serde(deserialize_with = "souple::entier_signe")]
    pub internal_fan_ctrl_state: Option<i64>,
    #[serde(deserialize_with = "souple::entier_signe")]
    pub external_fan_ctrl_state: Option<i64>,
}

/// Analyse une enveloppe `{code, message, …}` ; `code` 1 signifie « code d'accès refusé ».
fn analyser<T: for<'de> Deserialize<'de>>(texte: &str) -> Resultat<T> {
    let e: Enveloppe<serde_json::Value> =
        serde_json::from_str(texte).map_err(|e| Erreur::Json(e.to_string()))?;
    match e.code {
        0 => {}
        1 => return Err(Erreur::CodeAccesRefuse),
        code => return Err(Erreur::Refus { code, message: e.message }),
    }
    let e: Enveloppe<T> = serde_json::from_str(texte).map_err(|e| Erreur::Json(e.to_string()))?;
    Ok(e.contenu)
}

pub fn analyser_detail(texte: &str) -> Resultat<Detail> {
    analyser::<AvecDetail>(texte).map(|a| a.detail)
}

pub fn analyser_produit(texte: &str) -> Resultat<Produit> {
    analyser::<AvecProduit>(texte).map(|a| a.product)
}

/// Client HTTP d'une imprimante.
#[derive(Clone)]
pub struct ClientHttp {
    base: String,
    identifiants: Identifiants,
    client: reqwest::Client,
}

impl ClientHttp {
    pub fn nouveau(hote: &str, port: u16, identifiants: Identifiants, delai: Duration) -> Resultat<Self> {
        let client = reqwest::Client::builder()
            .timeout(delai)
            .connect_timeout(delai)
            .pool_max_idle_per_host(0)
            .build()?;
        Ok(Self { base: format!("http://{hote}:{port}"), identifiants, client })
    }

    async fn post(&self, chemin: &str) -> Resultat<String> {
        self.post_avec(chemin, json!({})).await
    }

    /// POST JSON : identifiants + champs supplémentaires de `extra` (objet).
    async fn post_avec(&self, chemin: &str, extra: serde_json::Value) -> Resultat<String> {
        let mut corps = json!({
            "serialNumber": self.identifiants.numero_serie,
            "checkCode": self.identifiants.code_acces,
        });
        if let (Some(c), serde_json::Value::Object(e)) = (corps.as_object_mut(), extra) {
            c.extend(e);
        }
        let reponse = self
            .client
            .post(format!("{}{chemin}", self.base))
            .json(&corps)
            .send()
            .await?
            .error_for_status()?;
        Ok(reponse.text().await?)
    }

    /// Vérifie le couple numéro de série / code d'accès.
    pub async fn verifier_code(&self) -> Resultat<()> {
        analyser::<Vide>(&self.post("/checkCode").await?).map(|_| ())
    }

    pub async fn produit(&self) -> Resultat<Produit> {
        analyser_produit(&self.post("/product").await?)
    }

    pub async fn detail(&self) -> Resultat<Detail> {
        analyser_detail(&self.post("/detail").await?)
    }

    /// Fichiers récents enregistrés sur l'imprimante (`/gcodeList`). Lecture seule.
    pub async fn fichiers(&self) -> Resultat<Vec<String>> {
        analyser::<ListeFichiers>(&self.post("/gcodeList").await?).map(|l| l.noms())
    }

    /// Miniature PNG d'un fichier de l'imprimante (`/gcodeThumb`), si elle existe. Lecture seule.
    pub async fn miniature(&self, fichier: &str) -> Resultat<Option<Vec<u8>>> {
        use base64::Engine;
        let texte = self.post_avec("/gcodeThumb", json!({ "fileName": fichier })).await?;
        let m = match analyser::<Miniature>(&texte) {
            Ok(m) => m,
            Err(Erreur::Refus { .. }) => return Ok(None),
            Err(e) => return Err(e),
        };
        match m.image_data.filter(|d| !d.is_empty()) {
            Some(d) => base64::engine::general_purpose::STANDARD
                .decode(d.trim())
                .map(Some)
                .map_err(|e| Erreur::Json(format!("miniature : {e}"))),
            None => Ok(None),
        }
    }

    /// Envoie une action à l'imprimante. La réponse dit seulement que la commande est reçue :
    /// l'effet doit être vérifié en observant l'état (`takumi-core`).
    pub async fn executer(&self, action: &Action) -> Resultat<()> {
        let (chemin, extra) = corps_action(action);
        analyser::<Vide>(&self.post_avec(chemin, extra).await?).map(|_| ())
    }

    /// Transfère un fichier sur l'imprimante (`/uploadGcode`), et l'imprime si demandé.
    /// Pas de délai global : le transfert peut être long ; `delai_transfert` le borne.
    pub async fn envoyer(
        &self,
        nom: &str,
        contenu: Vec<u8>,
        options: OptionsEnvoi,
        delai_transfert: Duration,
    ) -> Resultat<()> {
        let taille = contenu.len();
        let partie = reqwest::multipart::Part::bytes(contenu)
            .file_name(nom.to_string())
            .mime_str("application/octet-stream")?;
        let formulaire = reqwest::multipart::Form::new().part("gcodeFile", partie);
        let mut requete = self.client.post(format!("{}/uploadGcode", self.base)).timeout(delai_transfert);
        for (k, v) in entetes_envoi(&self.identifiants, taille, options) {
            requete = requete.header(k, v);
        }
        let reponse = requete.multipart(formulaire).send().await?.error_for_status()?;
        analyser::<Vide>(&reponse.text().await?).map(|_| ())
    }
}

/// Chemin et corps JSON d'une action (format du firmware ≥ 3.1.3 de l'Adventurer 5M, comme
/// OrcaSlicer 2.5.4 et ff-5mp-api-ts).
pub fn corps_action(action: &Action) -> (&'static str, serde_json::Value) {
    let controle = |cmd: &str, args: serde_json::Value| ("/control", json!({ "payload": { "cmd": cmd, "args": args } }));
    match action {
        Action::Eclairage(allume) => controle("lightControl_cmd", json!({ "status": if *allume { "open" } else { "close" } })),
        Action::Pause => controle("jobCtl_cmd", json!({ "jobID": "", "action": "pause" })),
        Action::Reprise => controle("jobCtl_cmd", json!({ "jobID": "", "action": "continue" })),
        Action::Annulation => controle("jobCtl_cmd", json!({ "jobID": "", "action": "cancel" })),
        // Selon ff-5mp-api-ts (`clearPlatform`) : équivalent du bouton de l'écran en fin d'impression.
        Action::ValiderFin => controle("stateCtrl_cmd", json!({ "action": "setClearPlatform" })),
        Action::Imprimer { fichier, nivellement } => (
            "/printGcode",
            json!({
                "fileName": fichier,
                "levelingBeforePrint": nivellement,
                "flowCalibration": false,
                "useMatlStation": false,
                "gcodeToolCnt": 0,
                "materialMappings": [],
            }),
        ),
    }
}

/// En-têtes de `/uploadGcode` (mêmes valeurs qu'OrcaSlicer 2.5.4, envoi validé sur
/// l'Adventurer 5M firmware 5.2.1 le 25/12/2026).
pub fn entetes_envoi(identifiants: &Identifiants, taille: usize, o: OptionsEnvoi) -> Vec<(&'static str, String)> {
    let b = |v: bool| if v { "true" } else { "false" }.to_string();
    vec![
        ("serialNumber", identifiants.numero_serie.clone()),
        ("checkCode", identifiants.code_acces.clone()),
        ("fileSize", taille.to_string()),
        ("printNow", b(o.imprimer)),
        ("levelingBeforePrint", b(o.nivellement)),
        ("flowCalibration", b(false)),
        ("firstLayerInspection", b(false)),
        ("timeLapseVideo", b(false)),
        ("useMatlStation", b(false)),
        ("gcodeToolCnt", "0".into()),
        ("materialMappings", "W10=".into()), // base64 de « [] »
    ]
}

/// Réponse de `/gcodeList` : noms simples, ou objets (`gcodeListDetail`, autres modèles).
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct ListeFichiers {
    gcode_list: Vec<serde_json::Value>,
    gcode_list_detail: Vec<serde_json::Value>,
}

impl ListeFichiers {
    fn noms(self) -> Vec<String> {
        let source = if self.gcode_list_detail.is_empty() { self.gcode_list } else { self.gcode_list_detail };
        source
            .into_iter()
            .filter_map(|v| match v {
                serde_json::Value::String(s) => Some(s),
                serde_json::Value::Object(o) => o.get("gcodeFileName").and_then(|n| n.as_str()).map(String::from),
                _ => None,
            })
            .filter(|s| !s.is_empty())
            .collect()
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Miniature {
    image_data: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const DETAIL: &str = include_str!("../../tests/donnees/http-detail-repos.json");
    const PRODUIT: &str = include_str!("../../tests/donnees/http-product.json");

    #[test]
    fn analyse_detail_reel() {
        let d = analyser_detail(DETAIL).unwrap();
        assert_eq!(d.status.as_deref(), Some("ready"));
        assert_eq!(d.firmware_version.as_deref(), Some("5.2.1"));
        assert_eq!(d.nozzle_model.as_deref(), Some("0.4mm"));
        assert_eq!(d.measure.as_deref(), Some("220X220X220"));
        assert_eq!(d.right_target_temp, Some(0.0));
        assert!(d.plat_temp.unwrap() > 15.0);
        assert_eq!(d.print_progress, Some(0.0));
        assert_eq!(d.error_code.as_deref(), Some(""));
        assert_eq!(d.light_status.as_deref(), Some("open"));
        assert_eq!(d.camera, Some(false));
    }

    #[test]
    fn analyse_produit_reel() {
        let p = analyser_produit(PRODUIT).unwrap();
        assert_eq!(p.light_ctrl_state, Some(1));
        assert_eq!(p.chamber_temp_ctrl_state, Some(0));
    }

    #[test]
    fn refus_et_erreurs() {
        assert!(matches!(
            analyser_detail(r#"{"code":1,"message":"Access code is different"}"#),
            Err(Erreur::CodeAccesRefuse)
        ));
        assert!(matches!(
            analyser_detail(r#"{"code":-1,"message":"Parameters is error"}"#),
            Err(Erreur::Refus { code: -1, .. })
        ));
        assert!(matches!(analyser_detail("<html>"), Err(Erreur::Json(_))));
        // Champs inconnus et types inattendus absents : tolérés.
        let d = analyser_detail(r#"{"code":0,"message":"Success","detail":{"status":"printing","nouveauChamp":1}}"#).unwrap();
        assert_eq!(d.status.as_deref(), Some("printing"));
        assert_eq!(d.print_progress, None);
        // Types inattendus : la valeur devient inconnue, le reste est conservé.
        let d = analyser_detail(r#"{"code":0,"detail":{"status":"printing","printLayer":12.0,"targetPrintLayer":"100","printProgress":"x","errorCode":0,"camera":1}}"#).unwrap();
        assert_eq!(d.print_layer, Some(12));
        assert_eq!(d.target_print_layer, Some(100));
        assert_eq!(d.print_progress, None);
        assert_eq!(d.error_code.as_deref(), Some("0"));
        assert_eq!(d.camera, Some(true));
    }

    #[test]
    fn debug_masque_le_code() {
        let i = Identifiants { numero_serie: "SN".into(), code_acces: "secret12".into() };
        assert!(!format!("{i:?}").contains("secret12"));
    }

    #[test]
    fn corps_des_actions() {
        use crate::modele::Action;
        let (c, v) = corps_action(&Action::ValiderFin);
        assert_eq!((c, v["payload"]["cmd"].as_str(), v["payload"]["args"]["action"].as_str()), ("/control", Some("stateCtrl_cmd"), Some("setClearPlatform")));
        let (c, v) = corps_action(&Action::Eclairage(false));
        assert_eq!((c, v["payload"]["cmd"].as_str(), v["payload"]["args"]["status"].as_str()), ("/control", Some("lightControl_cmd"), Some("close")));
        let (_, v) = corps_action(&Action::Reprise);
        assert_eq!(v["payload"]["args"]["action"], "continue");
        let (c, v) = corps_action(&Action::Imprimer { fichier: "a.gcode.3mf".into(), nivellement: true });
        assert_eq!(c, "/printGcode");
        assert_eq!(v["fileName"], "a.gcode.3mf");
        assert_eq!(v["levelingBeforePrint"], true);
        assert_eq!(v["materialMappings"], serde_json::json!([]));
    }

    #[test]
    fn entetes_d_envoi_et_code_masque() {
        let id = Identifiants { numero_serie: "SN".into(), code_acces: "secret12".into() };
        let e = entetes_envoi(&id, 1234, OptionsEnvoi { imprimer: true, nivellement: false });
        let get = |k: &str| e.iter().find(|(n, _)| *n == k).map(|(_, v)| v.as_str());
        assert_eq!((get("fileSize"), get("printNow"), get("levelingBeforePrint")), (Some("1234"), Some("true"), Some("false")));
        assert_eq!(get("materialMappings"), Some("W10="));
        assert!(!format!("{id:?}").contains("secret12"));
    }

    #[test]
    fn liste_de_fichiers_simple_ou_detaillee() {
        let l: ListeFichiers = serde_json::from_str(r#"{"gcodeList":["a.3mf","",3]}"#).unwrap();
        assert_eq!(l.noms(), ["a.3mf"]);
        let l: ListeFichiers = serde_json::from_str(r#"{"gcodeList":[],"gcodeListDetail":[{"gcodeFileName":"b.3mf","printingTime":10}]}"#).unwrap();
        assert_eq!(l.noms(), ["b.3mf"]);
    }

}
