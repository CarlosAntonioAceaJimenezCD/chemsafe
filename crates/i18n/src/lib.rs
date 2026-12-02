//! Capa de traducción compartida por **todas** las plataformas.
//!
//! La web es solo la vista previa; el producto real es nativo (Windows, macOS,
//! Linux, Android e iOS). Por eso esta capa vive en su propio crate y no en
//! `crates/web`: el mismo código se compila para WASM y para nativo.
//!
//! Proveedores, en orden de preferencia:
//! 1. `DeeplTranslator`: opcional, solo si el usuario configura su propia key.
//! 2. `GoogleTranslator`: por defecto, sin key, detecta el idioma con `sl=auto`.
//! 3. `LocalDictionary`: respaldo offline del diccionario químico del core.

use async_trait::async_trait;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Duration;
use chemsafe_core as core;

/// Catálogo offline de textos fijos de la interfaz (5 idiomas).
const UI_TEXTS_JSON: &str = include_str!("../../../data/ui_texts.json");

#[derive(Debug, Deserialize)]
struct EntradaTexto {
    es: String,
    en: String,
    fr: String,
    de: String,
    it: String,
}

#[derive(Debug, Deserialize)]
#[serde(transparent)]
struct CatalogoTextos(HashMap<String, EntradaTexto>);

fn catalogo_textos() -> &'static CatalogoTextos {
    static CAT: OnceLock<CatalogoTextos> = OnceLock::new();
    CAT.get_or_init(|| serde_json::from_str(UI_TEXTS_JSON).expect("data/ui_texts.json no es válido"))
}

fn normalizar_lang(lang: &str) -> &'static str {
    let minusculas = lang.trim().to_ascii_lowercase();
    let base = minusculas.split(['-', '_']).next().unwrap_or(&minusculas);
    match base {
        "en" => "en",
        "fr" => "fr",
        "de" => "de",
        "it" => "it",
        _ => "es",
    }
}

/// Resuelve `auto` al idioma del país; códigos regionales y mayúsculas también.
pub fn idioma_efectivo(sel: &str, country_lang: &str) -> &'static str {
    if !sel.trim().eq_ignore_ascii_case("auto") {
        return normalizar_lang(sel);
    }
    normalizar_lang(country_lang)
}

/// Texto fijo sin red. Devuelve `""` si la clave no existe.
pub fn texto_fijo(clave: &str, lang: &str) -> &'static str {
    let Some(entrada) = catalogo_textos().0.get(clave) else {
        return "";
    };
    match normalizar_lang(lang) {
        "en" => entrada.en.as_str(),
        "fr" => entrada.fr.as_str(),
        "de" => entrada.de.as_str(),
        "it" => entrada.it.as_str(),
        _ => entrada.es.as_str(),
    }
}

/// Variante con el marcador `{count}` sustituido por un número.
pub fn texto_fijo_count(clave: &str, lang: &str, count: usize) -> String {
    texto_fijo(clave, lang).replace("{count}", &count.to_string())
}

/// Plantilla con marcadores nominales, p. ej. `{pais}` o `{puente}`.
pub fn texto_fijo_fmt(clave: &str, lang: &str, vars: &[(&str, &str)]) -> String {
    let mut salida = texto_fijo(clave, lang).to_string();
    for (nombre, valor) in vars {
        if valor.contains(['{', '}']) {
            continue;
        }
        salida = salida.replace(&format!("{{{nombre}}}"), valor);
    }
    salida
}

/// Resultado de una traducción, con el idioma de origen cuando se detecta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Traduccion {
    pub texto: String,
    pub idioma_detectado: Option<String>,
}

/// Contrato común a todos los proveedores de traducción.
///
/// En WASM los tipos de `gloo-net` no son `Send`, así que el futuro no puede
/// exigirlo; en nativo sí se exige para poder usar el traductor desde hilos.
#[cfg(target_arch = "wasm32")]
#[async_trait(?Send)]
pub trait Translator: Sync {
    async fn translate(&self, texto: &str, destino: &str) -> Option<Traduccion>;

    /// Nombre legible del proveedor, para la interfaz de opciones.
    fn nombre(&self) -> &'static str {
        "desconocido"
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[async_trait]
pub trait Translator: Send + Sync {
    async fn translate(&self, texto: &str, destino: &str) -> Option<Traduccion>;

    /// Nombre legible del proveedor, para la interfaz de opciones.
    fn nombre(&self) -> &'static str {
        "desconocido"
    }
}

/// Cliente nativo con timeout para que una traducción no se cuelgue.
#[cfg(not(target_arch = "wasm32"))]
fn cliente_nativo() -> &'static reqwest::Client {
    static CLIENTE: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENTE.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

/// Cliente HTTP único para ambas plataformas.
///
/// Centraliza la diferencia `gloo-net` / `reqwest` que antes estaba duplicada
/// en la aplicación. Los proveedores solo conocen este tipo.
#[derive(Clone, Default)]
pub struct HttpClient;

impl HttpClient {
    pub async fn get_json(&self, url: &str) -> Result<serde_json::Value, String> {
        #[cfg(target_arch = "wasm32")]
        {
            gloo_net::http::Request::get(url)
                .header("Accept", "application/json")
                .send()
                .await
                .map_err(|e| e.to_string())?
                .json::<serde_json::Value>()
                .await
                .map_err(|e| e.to_string())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            cliente_nativo().get(url)
                .send()
                .await
                .map_err(|e| e.to_string())?
                .json::<serde_json::Value>()
                .await
                .map_err(|e| e.to_string())
        }
    }

    /// GET JSON con una cabecera adicional (para APIs con clave).
    pub async fn get_json_with_header(
        &self,
        url: &str,
        nombre: &str,
        valor: &str,
    ) -> Result<serde_json::Value, String> {
        #[cfg(target_arch = "wasm32")]
        {
            gloo_net::http::Request::get(url)
                .header(nombre, valor)
                .send()
                .await
                .map_err(|e| e.to_string())?
                .json::<serde_json::Value>()
                .await
                .map_err(|e| e.to_string())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            cliente_nativo()
                .get(url)
                .header(nombre, valor)
                .send()
                .await
                .map_err(|e| e.to_string())?
                .json::<serde_json::Value>()
                .await
                .map_err(|e| e.to_string())
        }
    }

    pub async fn post_form(
        &self,
        url: &str,
        headers: &[(&str, String)],
        body: &str,
    ) -> Result<serde_json::Value, String> {
        #[cfg(target_arch = "wasm32")]
        {
            let mut peticion = gloo_net::http::Request::post(url);
            for (clave, valor) in headers {
                peticion = peticion.header(clave, valor.as_str());
            }
            peticion
                .body(body)
                .map_err(|e| e.to_string())?
                .send()
                .await
                .map_err(|e| e.to_string())?
                .json::<serde_json::Value>()
                .await
                .map_err(|e| e.to_string())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut peticion = cliente_nativo().post(url);
            for (clave, valor) in headers {
                peticion = peticion.header(*clave, valor.as_str());
            }
            peticion
                .body(body.to_string())
                .send()
                .await
                .map_err(|e| e.to_string())?
                .json::<serde_json::Value>()
                .await
                .map_err(|e| e.to_string())
        }
    }
}

/// Proveedor por defecto: Google Translate, sin clave y con detección automática.
pub struct GoogleTranslator {
    http: HttpClient,
}

impl Default for GoogleTranslator {
    fn default() -> Self {
        Self {
            http: HttpClient::default(),
        }
    }
}

#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
impl Translator for GoogleTranslator {
    fn nombre(&self) -> &'static str {
        "Google Translate"
    }

    async fn translate(&self, texto: &str, destino: &str) -> Option<Traduccion> {
        let url = format!(
            "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={}&dt=t&q={}",
            urlencoding::encode(destino),
            urlencoding::encode(texto.trim())
        );
        let datos = self.http.get_json(&url).await.ok()?;
        let unido = datos
            .get(0)
            .and_then(|v| v.as_array())
            .map(|frases| {
                frases
                    .iter()
                    .filter_map(|f| f.get(0).and_then(|t| t.as_str()))
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default();
        let texto_traducido = unido.trim();
        if texto_traducido.is_empty() {
            return None;
        }
        let idioma = datos
            .get(2)
            .and_then(|v| v.as_str())
            .map(str::to_string);
        Some(Traduccion {
            texto: texto_traducido.to_string(),
            idioma_detectado: idioma,
        })
    }
}

/// Respaldo sin red: diccionario químico del core (209 términos) y alias.
pub struct LocalDictionary;

#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
impl Translator for LocalDictionary {
    fn nombre(&self) -> &'static str {
        "Diccionario local"
    }

    async fn translate(&self, texto: &str, destino: &str) -> Option<Traduccion> {
        // El diccionario del core solo traduce al inglés.
        if normalizar_lang(destino) != "en" {
            return None;
        }
        let traducido = core::english(texto);
        if traducido.is_empty() || traducido.eq_ignore_ascii_case(texto.trim()) {
            None
        } else {
            Some(Traduccion {
                texto: traducido,
                idioma_detectado: None,
            })
        }
    }
}

/// Endpoint de la API de DeepL elegido por el usuario.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeeplApi {
    Free,
    Pro,
}

impl DeeplApi {
    pub fn endpoint(self) -> &'static str {
        match self {
            DeeplApi::Free => "https://api-free.deepl.com/v2/translate",
            DeeplApi::Pro => "https://api.deepl.com/v2/translate",
        }
    }
}

/// Proveedor opcional: solo se activa si el usuario aporta su propia key.
pub struct DeeplTranslator {
    key: String,
    api: DeeplApi,
    http: HttpClient,
}

impl DeeplTranslator {
    pub fn new(key: String, api: DeeplApi) -> Self {
        Self {
            key,
            api,
            http: HttpClient::default(),
        }
    }

    pub fn configurada(&self) -> bool {
        !self.key.trim().is_empty()
    }
}

#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
impl Translator for DeeplTranslator {
    fn nombre(&self) -> &'static str {
        "DeepL (key del usuario)"
    }

    async fn translate(&self, texto: &str, destino: &str) -> Option<Traduccion> {
        if !self.configurada() {
            return None;
        }
        // DeepL no acepta `auto` como idioma de destino.
        let objetivo = if destino == "auto" {
            "EN"
        } else {
            destino
        };
        let cuerpo = format!(
            "text={}&target_lang={}",
            urlencoding::encode(texto.trim()),
            urlencoding::encode(&objetivo.to_uppercase())
        );
        let cabeceras = vec![
            (
                "Authorization",
                format!("DeepL-Auth-Key {}", self.key.trim()),
            ),
            ("Content-Type", "application/x-www-form-urlencoded".to_string()),
        ];
        let datos = self
            .http
            .post_form(self.api.endpoint(), &cabeceras, &cuerpo)
            .await
            .ok()?;
        let traduccion = datos.get("translations")?.get(0)?;
        let texto_traducido = traduccion.get("text")?.as_str()?.trim();
        if texto_traducido.is_empty() {
            return None;
        }
        let idioma = traduccion
            .get("detected_source_language")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        Some(Traduccion {
            texto: texto_traducido.to_string(),
            idioma_detectado: idioma,
        })
    }
}

/// Cadena de proveedores: devuelve el primero que responde.
pub struct Cadena {
    proveedores: Vec<Box<dyn Translator>>,
}

impl Cadena {
    /// Configuración por defecto: Google Translate + diccionario local.
    pub fn por_defecto() -> Self {
        Self {
            proveedores: vec![
                Box::new(GoogleTranslator::default()),
                Box::new(LocalDictionary),
            ],
        }
    }

    /// Si el usuario aporta una key de DeepL, se intenta primero.
    pub fn con_configuracion(key: Option<String>, api: DeeplApi) -> Self {
        let mut proveedores: Vec<Box<dyn Translator>> = Vec::new();
        if let Some(clave) = key.filter(|k| !k.trim().is_empty()) {
            proveedores.push(Box::new(DeeplTranslator::new(clave, api)));
        }
        proveedores.push(Box::new(GoogleTranslator::default()));
        proveedores.push(Box::new(LocalDictionary));
        Self { proveedores }
    }

    pub fn nombres(&self) -> Vec<&'static str> {
        self.proveedores.iter().map(|p| p.nombre()).collect()
    }
}

#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
impl Translator for Cadena {
    fn nombre(&self) -> &'static str {
        "Cadena de proveedores"
    }

    async fn translate(&self, texto: &str, destino: &str) -> Option<Traduccion> {
        for proveedor in &self.proveedores {
            if let Some(resultado) = proveedor.translate(texto, destino).await {
                return Some(resultado);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Falla;

    #[async_trait]
    impl Translator for Falla {
        async fn translate(&self, _texto: &str, _destino: &str) -> Option<Traduccion> {
            None
        }
    }

    #[tokio::test]
    async fn diccionario_local_traduce_al_ingles() {
        let t = LocalDictionary.translate("Ácido sulfúrico", "en").await.unwrap();
        assert_eq!(t.texto, "sulfuric acid");
        assert!(LocalDictionary.translate("acetone", "en").await.is_none());
        assert!(LocalDictionary.translate("ácido sulfúrico", "fr").await.is_none());
    }

    #[tokio::test]
    async fn cadena_cae_al_respaldo() {
        let cadena = Cadena {
            proveedores: vec![Box::new(Falla), Box::new(LocalDictionary)],
        };
        let t = cadena.translate("átomo de cloro", "en").await;
        assert!(t.is_some());
        assert_eq!(cadena.nombres(), vec!["desconocido", "Diccionario local"]);
    }

    #[tokio::test]
    async fn deepl_sin_key_no_se_activa() {
        let d = DeeplTranslator::new(String::new(), DeeplApi::Free);
        assert!(!d.configurada());
        assert!(d.translate("ácido sulfúrico", "en").await.is_none());
        assert_eq!(DeeplApi::Free.endpoint(), "https://api-free.deepl.com/v2/translate");
        assert_eq!(DeeplApi::Pro.endpoint(), "https://api.deepl.com/v2/translate");
    }

    #[test]
    fn texto_fijo_cubre_los_cinco_idiomas() {
        assert_eq!(texto_fijo("select_country", "es"), "Selecciona tu país");
        assert_eq!(texto_fijo("select_country", "en"), "Select your country");
        for lang in ["fr", "de", "it"] {
            let t = texto_fijo("select_country", lang);
            assert!(!t.is_empty(), "falta traducción {lang}");
            assert_ne!(t, texto_fijo("select_country", "es"), "{lang} quedó en español");
        }
        for clave in [
            "select_country", "select_sub", "change_country", "change_sub",
            "legal_title", "legal_sub", "sub_title", "sub_sub",
            "pick_substance", "pick_substance_sub", "substances_warning",
            "interactions_warning", "multi_substance_warning",
        ] {
            for lang in ["es", "en", "fr", "de", "it"] {
                assert!(!texto_fijo(clave, lang).is_empty(), "{clave}/{lang}");
            }
        }
    }

    #[test]
    fn texto_fijo_fallback_de_idioma_y_clave() {
        assert_eq!(texto_fijo("select_country", "xx"), "Selecciona tu país");
        assert_eq!(texto_fijo("select_country", "auto"), "Selecciona tu país");
        assert_eq!(texto_fijo("clave_inexistente", "en"), "");
        assert_eq!(texto_fijo_count("clave_inexistente", "fr", 3), "");
        assert_eq!(idioma_efectivo("auto", "en"), "en");
        assert_eq!(idioma_efectivo("fr", "en"), "fr");
        assert_eq!(idioma_efectivo("auto", "fr"), "fr");
        assert_eq!(texto_fijo("select_country", "EN"), "Select your country");
        assert_eq!(texto_fijo("select_country", "en-US"), "Select your country");
    }

    #[test]
    fn texto_fijo_fmt_sustituye_variables() {
        let es = texto_fijo_fmt("bridge_pattern", "es", &[("puente", "Ácido sulfúrico")]);
        assert!(es.contains("Ácido sulfúrico"));
        assert!(!es.contains("{puente}"));

        let en = texto_fijo_fmt(
            "compare_counts",
            "en",
            &[("n", "3"), ("m", "1"), ("t", "2")],
        );
        assert!(en.contains('3'));
        assert!(!en.contains('{'));
        assert_eq!(texto_fijo_fmt("clave_inexistente", "fr", &[]), "");
    }

    #[test]
    fn catalogo_cubre_las_nuevas_herramientas() {
        for clave in [
            "copy_cas", "copy_onu", "export_comparison", "compare_legal",
            "accessibility_title", "glossary_button", "sources_info_title",
            "history_title", "favorites_title", "scenario_label",
            "scenario_note_ambiente", "scenario_note_incendio",
            "scenario_note_proceso",
        ] {
            for lang in ["es", "en", "fr", "de", "it"] {
                assert!(!texto_fijo(clave, lang).is_empty(), "{clave}/{lang}");
            }
        }
    }

    #[test]
    fn texto_fijo_count_y_paridad_con_core() {
        let es = texto_fijo_count("multi_substance_warning", "es", 3);
        assert!(es.contains("3 sustancias"));
        assert_eq!(es, core::multi_substance_warning(3, "es"));
        assert_eq!(
            texto_fijo_count("multi_substance_warning", "en", 10),
            core::multi_substance_warning(10, "en")
        );
        assert_eq!(texto_fijo("interactions_warning", "es"), core::interactions_warning());
        assert_eq!(texto_fijo("substances_warning", "es").trim(), core::substances_warning().trim());
        for lang in ["es", "en", "fr", "de", "it"] {
            let t = texto_fijo_count("multi_substance_warning", lang, 4);
            assert!(!t.contains("{count}"), "quedó placeholder en {lang}");
            assert!(t.contains('4'));
        }
    }
}

// ---------------------------------------------------------------------------
// Localización de fichas PubChem (sin dependencias nuevas en core)
// ---------------------------------------------------------------------------

/// Un código H/P, CAS, InChIKey o SMILES no debe pasar por traducción automática.
fn es_traducible(texto: &str) -> bool {
    let t = texto.trim();
    if t.is_empty() || t.len() > 500 {
        return false;
    }
    if t.starts_with("http") || t.contains("InChI") || t.contains("SMILES") || t.contains("CID:") {
        return false;
    }
    let palabras: Vec<&str> = t.split_whitespace().collect();
    if palabras.is_empty() {
        return false;
    }
    let codigos = palabras
        .iter()
        .filter(|p| {
            let limpio = p.trim_matches(|c: char| !c.is_ascii_alphanumeric());
            limpio.len() >= 3
                && matches!(limpio.chars().next(), Some('H' | 'P' | 'R' | 'E'))
                && limpio[1..].chars().all(|c| c.is_ascii_digit())
        })
        .count();
    if codigos * 2 >= palabras.len() {
        return false;
    }
    !palabras.iter().all(|p| p.chars().all(|c| !c.is_alphabetic()))
}

fn recolectar_cadenas(valor: &serde_json::Value, salida: &mut Vec<String>) {
    match valor {
        serde_json::Value::String(s) => salida.push(s.clone()),
        serde_json::Value::Array(a) => {
            for v in a {
                recolectar_cadenas(v, salida);
            }
        }
        serde_json::Value::Object(o) => {
            for v in o.values() {
                recolectar_cadenas(v, salida);
            }
        }
        _ => {}
    }
}

fn reescribir_cadenas(
    valor: &mut serde_json::Value,
    traducciones: &mut std::vec::IntoIter<String>,
) {
    match valor {
        serde_json::Value::String(s) => {
            if let Some(nuevo) = traducciones.next() {
                *s = nuevo;
            }
        }
        serde_json::Value::Array(a) => {
            for v in a.iter_mut() {
                reescribir_cadenas(v, traducciones);
            }
        }
        serde_json::Value::Object(o) => {
            for v in o.values_mut() {
                reescribir_cadenas(v, traducciones);
            }
        }
        _ => {}
    }
}

/// Traduce un lote de textos con una sola petición a Google (sl=auto).
/// Si el proveedor falla o el número de grupos no coincide, conserva los originales.
async fn traducir_lote(textos: &[String], destino: &str) -> (Vec<String>, bool) {
    let mut fallo = false;
    let indices: Vec<usize> = textos
        .iter()
        .enumerate()
        .filter(|(_, t)| es_traducible(t))
        .map(|(i, _)| i)
        .collect();
    let mut salida = textos.to_vec();
    for grupo in indices.chunks(15) {
        let mut url = format!(
            "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={}&dt=t",
            urlencoding::encode(destino)
        );
        for &i in grupo {
            url.push_str(&format!("&q={}", urlencoding::encode(textos[i].trim())));
        }
        let datos = match HttpClient::default().get_json(&url).await {
            Ok(d) => d,
            Err(_) => { fallo = true; continue; },
        };
        let Some(grupos) = datos.get(0).and_then(|v| v.as_array()) else {
            fallo = true;
            continue;
        };
        if grupos.len() != grupo.len() {
            fallo = true;
            continue;
        }
        for (&i, g) in grupo.iter().zip(grupos) {
            let unido = g
                .as_array()
                .map(|frases| {
                    frases
                        .iter()
                        .filter_map(|f| f.get(0).and_then(|v| v.as_str()))
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .unwrap_or_default();
            if !unido.trim().is_empty() {
                salida[i] = unido.trim().to_string();
            }
        }
    }
    (salida, fallo)
}

/// Localiza los 16 apartados de una ficha al idioma dado. Los códigos y
/// identificadores químicos se conservan literalmente.
pub async fn localizar_ficha(mut ficha: core::Substance, lang: &str) -> (core::Substance, bool) {
    let lang = idioma_efectivo(lang, "es");
    let Ok(mut secciones) = serde_json::to_value(&ficha.secciones) else {
        return (ficha, true);
    };
    let mut originales = Vec::new();
    recolectar_cadenas(&secciones, &mut originales);
    if originales.is_empty() {
        return (ficha, false);
    }
    let (traducciones, fallo) = traducir_lote(&originales, lang).await;
    reescribir_cadenas(&mut secciones, &mut traducciones.into_iter());
    if let Ok(nuevas) = serde_json::from_value(secciones) {
        ficha.secciones = nuevas;
    }
    (ficha, fallo)
}
