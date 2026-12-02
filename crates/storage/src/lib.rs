//! Almacenamiento local para las versiones nativas (escritorio/móvil).
//!
//! Los documentos descargados se guardan primero en el directorio de datos de
//! la aplicación (para poder consultarlos sin internet) y, según las opciones,
//! se copian al directorio de descargas del sistema.
//!
//! Este crate **no se compila para WebAssembly**: la versión web no dispone de
//! sistema de archivos y descarga directamente al navegador.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::io;
use std::path::{Path, PathBuf};

const APP_DIR: &str = "chemsafe";
/// Carpeta propia que se crea dentro del directorio de descargas.
pub const EXPORT_DIR: &str = "ChemSafe";
const DOCS_DIR: &str = "documents";
const INDEX_FILE: &str = "index.json";
const OPTIONS_FILE: &str = "options.json";
const REPORTS_FILE: &str = "reports.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DocumentKind {
    Legislation,
    Substance,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedDocument {
    pub id: String,
    pub titulo: String,
    pub kind: DocumentKind,
    pub filename: String,
    pub saved_at: String,
    pub size: u64,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Options {
    /// Guardar los documentos en la app para consultarlos sin conexión.
    #[serde(default = "default_true")]
    pub offline_cache: bool,
    /// Copiar además el archivo al directorio de descargas del sistema.
    #[serde(default = "default_true")]
    pub copy_to_downloads: bool,
    /// Directorio de descargas personalizado (None = el del sistema).
    #[serde(default)]
    pub downloads_dir: Option<PathBuf>,
    /// Abrir automáticamente un issue de GitHub al detectar un error.
    #[serde(default)]
    pub auto_report: bool,
    /// Activar DeepL con la key del usuario (por defecto se usa Google).
    #[serde(default)]
    pub deepl_enabled: bool,
    /// Key propia de DeepL.
    #[serde(default)]
    pub deepl_key: String,
    /// Usar el endpoint de pago de DeepL en vez del gratuito.
    #[serde(default)]
    pub deepl_pro: bool,
    /// Clave gratuita de la API de CAS Common Chemistry.
    #[serde(default)]
    pub cas_api_key: String,
    /// Escala de tamaño de texto: normal, large o xlarge.
    #[serde(default)]
    pub font_scale: String,
    /// Aumentar el contraste de textos y bordes.
    #[serde(default)]
    pub high_contrast: bool,
    /// Reducir animaciones y transiciones.
    #[serde(default)]
    pub reduce_motion: bool,
    /// Últimas búsquedas (máximo 8).
    #[serde(default)]
    pub recent_searches: Vec<String>,
    /// Nombres de sustancias marcadas como favoritas.
    #[serde(default)]
    pub favorites: Vec<String>,
    /// El usuario cerró el aviso de la estrella de GitHub.
    #[serde(default)]
    pub estrella_cerrada: bool,
    /// Correo público al que enviar el feedback (sin autenticación).
    #[serde(default)]
    pub feedback_email: String,
    /// Envío silencioso de reportes por HTTPS. Opt-in explícito (no reutiliza `auto_report`).
    #[serde(default)]
    pub auto_report_http: bool,
    /// Endpoint HTTPS configurado por el usuario; vacío = desactivado.
    #[serde(default)]
    pub feedback_endpoint: String,
    /// Versión del aviso de privacidad aceptado (evidencia de consentimiento).
    #[serde(default)]
    pub consent_version: u32,
    #[serde(default)]
    pub consent_ts: u64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            offline_cache: true,
            copy_to_downloads: true,
            downloads_dir: None,
            auto_report: false,
            deepl_enabled: false,
            deepl_key: String::new(),
            deepl_pro: false,
            cas_api_key: String::new(),
            font_scale: "normal".to_string(),
            high_contrast: false,
            reduce_motion: false,
            recent_searches: Vec::new(),
            favorites: Vec::new(),
            estrella_cerrada: false,
            feedback_email: String::new(),
            auto_report_http: false,
            feedback_endpoint: String::new(),
            consent_version: 0,
            consent_ts: 0,
        }
    }
}

/// Directorio de datos de la aplicación dentro del directorio de datos del usuario.
pub fn app_data_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_DIR)
}

pub fn documents_dir() -> PathBuf {
    app_data_dir().join(DOCS_DIR)
}

fn index_path() -> PathBuf {
    app_data_dir().join(INDEX_FILE)
}

fn options_path() -> PathBuf {
    app_data_dir().join(OPTIONS_FILE)
}

fn ensure_dirs() -> io::Result<()> {
    fs::create_dir_all(documents_dir())
}

/// Rechaza destinos que sean enlaces simbólicos (evita TOCTOU al escribir).
fn rechazar_symlink(ruta: &Path) -> io::Result<()> {
    if let Ok(metadatos) = fs::symlink_metadata(ruta) {
        if metadatos.file_type().is_symlink() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "la ruta de destino es un enlace simbólico",
            ));
        }
    }
    Ok(())
}

/// Carga las opciones, con los valores por defecto si no existen o son inválidas.
pub fn load_options() -> Options {
    fs::read_to_string(options_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Guarda las opciones en el directorio de datos de la aplicación.
pub fn save_options(options: &Options) -> io::Result<()> {
    ensure_dirs()?;
    let mut copia = options.clone();
    // Windows no dispone de permisos POSIX: no persistimos claves en claro.
    #[cfg(windows)]
    {
        copia.deepl_key.clear();
        copia.cas_api_key.clear();
    }
    let datos = serde_json::to_string_pretty(&copia).unwrap_or_else(|_| "{}".to_string());
    let destino = options_path();
    rechazar_symlink(&destino)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mut archivo = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&destino)?;
        fs::set_permissions(&destino, fs::Permissions::from_mode(0o600))?;
        archivo.write_all(datos.as_bytes())
    }
    #[cfg(not(unix))]
    {
        fs::write(destino, datos)
    }
}

fn reports_path() -> PathBuf {
    app_data_dir().join(REPORTS_FILE)
}

pub fn load_reports() -> Vec<chemsafe_core::ReporteError> {
    fs::read_to_string(reports_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn write_reports(reportes: &[chemsafe_core::ReporteError]) -> io::Result<()> {
    ensure_dirs()?;
    rechazar_symlink(&reports_path())?;
    let datos = serde_json::to_string_pretty(reportes).unwrap_or_else(|_| "[]".to_string());
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mut archivo = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(reports_path())?;
        fs::set_permissions(reports_path(), fs::Permissions::from_mode(0o600))?;
        archivo.write_all(datos.as_bytes())
    }
    #[cfg(not(unix))]
    {
        fs::write(reports_path(), datos)
    }
}

/// Encola un reporte; ignora errores de escritura para no generar nuevos reportes.
pub fn push_report(reporte: chemsafe_core::ReporteError, ahora: u64) -> usize {
    let mut reportes = load_reports();
    chemsafe_core::insertar_reporte(&mut reportes, reporte, ahora);
    let total = reportes.len();
    let _ = write_reports(&reportes);
    total
}

pub fn replace_reports(reportes: &[chemsafe_core::ReporteError]) -> io::Result<()> {
    write_reports(reportes)
}

pub fn clear_reports() {
    let _ = fs::remove_file(reports_path());
}

/// Lista los documentos guardados para uso sin conexión.
pub fn list_documents() -> Vec<SavedDocument> {
    fs::read_to_string(index_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn write_index(docs: &[SavedDocument]) -> io::Result<()> {
    ensure_dirs()?;
    rechazar_symlink(&index_path())?;
    fs::write(
        index_path(),
        serde_json::to_string_pretty(docs).unwrap_or_else(|_| "[]".to_string()),
    )
}

/// Normaliza un nombre de archivo para evitar caracteres inválidos.
fn safe_filename(name: &str) -> String {
    let normalizado = name.replace('\\', "/");
    let base = Path::new(&normalizado)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("documento.pdf");
    let limpio: String = base
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            other => other,
        })
        .collect();
    let reservado = ["con", "prn", "aux", "nul", "com1", "com2", "com3", "com4",
        "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4",
        "lpt5", "lpt6", "lpt7", "lpt8", "lpt9"];
    let stem = limpio
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches(['.', ' '])
        .to_ascii_lowercase();
    if reservado.contains(&stem.as_str()) {
        format!("_{limpio}")
    } else if limpio.is_empty() {
        "documento.pdf".to_string()
    } else {
        limpio
    }
}

/// Guarda un documento en el directorio de datos de la aplicación.
pub fn save_document(doc: &SavedDocument, bytes: &[u8]) -> io::Result<PathBuf> {
    ensure_dirs()?;
    let nombre = safe_filename(&doc.filename);
    let destino = documents_dir().join(&nombre);
    rechazar_symlink(&destino)?;
    fs::write(&destino, bytes)?;

    let mut docs = list_documents();
    docs.retain(|d| d.id != doc.id);
    docs.push(doc.clone());
    write_index(&docs)?;
    Ok(destino)
}

/// Devuelve un documento guardado y sus bytes.
pub fn read_document(id: &str) -> Option<(SavedDocument, Vec<u8>)> {
    let doc = list_documents().into_iter().find(|d| d.id == id)?;
    let ruta = documents_dir().join(safe_filename(&doc.filename));
    rechazar_symlink(&ruta).ok()?;
    let bytes = fs::read(ruta).ok()?;
    Some((doc, bytes))
}

/// Elimina un documento guardado del índice y del disco.
pub fn delete_document(id: &str) -> io::Result<()> {
    let docs = list_documents();
    if let Some(doc) = docs.iter().find(|d| d.id == id) {
        let ruta = documents_dir().join(safe_filename(&doc.filename));
        if rechazar_symlink(&ruta).is_ok() {
            let _ = fs::remove_file(ruta);
        }
    }
    let restantes: Vec<SavedDocument> = docs.into_iter().filter(|d| d.id != id).collect();
    write_index(&restantes)
}

/// Directorio base de descargas según las opciones (sin la carpeta propia).
pub fn downloads_base(options: &Options) -> PathBuf {
    options
        .downloads_dir
        .clone()
        .filter(|p| !p.as_os_str().is_empty())
        .or_else(dirs::download_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Directorio de exportación: `<Descargas>/Sustancias Peligrosas`.
pub fn downloads_target(options: &Options) -> PathBuf {
    downloads_base(options).join(EXPORT_DIR)
}

/// Copia un documento guardado a la carpeta propia dentro de Descargas.
pub fn copy_to_downloads(id: &str, options: &Options) -> io::Result<PathBuf> {
    let (doc, bytes) = read_document(id).ok_or_else(|| {
        io::Error::new(io::ErrorKind::NotFound, "el documento no está en la caché local")
    })?;
    let directorio = downloads_target(options);
    fs::create_dir_all(&directorio)?;
    let destino = directorio.join(safe_filename(&doc.filename));
    rechazar_symlink(&destino)?;
    fs::write(&destino, bytes)?;
    Ok(destino)
}

/// Flujo completo en nativo: guardar en la app y copiar a Descargas si está activado.
pub fn store_and_export(
    doc: &SavedDocument,
    bytes: &[u8],
    options: &Options,
) -> io::Result<PathBuf> {
    ensure_dirs()?;
    if options.offline_cache {
        save_document(doc, bytes)?;
    }
    if options.copy_to_downloads {
        let directorio = downloads_target(options);
        fs::create_dir_all(&directorio)?;
        fs::write(directorio.join(safe_filename(&doc.filename)), bytes)?;
    }
    Ok(documents_dir().join(safe_filename(&doc.filename)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opciones_por_defecto_habilitan_cache_y_copia() {
        let o = Options::default();
        assert!(o.offline_cache);
        assert!(o.copy_to_downloads);
        assert!(o.downloads_dir.is_none());
    }

    #[test]
    fn nombre_de_archivo_se_sanitiza() {
        assert_eq!(safe_filename("a/b:c.pdf"), "b_c.pdf");
    }

    #[test]
    fn rutas_y_nombres_hostiles() {
        assert_eq!(safe_filename("../../etc/passwd"), "passwd");
        assert_eq!(safe_filename("..\\..\\windows\\system32.ini"), "system32.ini");
        assert!(!safe_filename("<script>alert(1)</script>.pdf").contains('<'));
        let opciones = Options {
            downloads_dir: Some(PathBuf::from("/tmp/..\\/descargas")),
            cas_api_key: "x'.repeat(50)".to_string(),
            ..Options::default()
        };
        let destino = downloads_target(&opciones);
        assert!(destino.to_string_lossy().contains(EXPORT_DIR));
    }

    #[test]
    fn descargas_usa_carpeta_propia() {
        let opciones = Options {
            downloads_dir: Some(PathBuf::from("/tmp/descargas")),
            ..Options::default()
        };
        assert_eq!(
            downloads_target(&opciones),
            PathBuf::from("/tmp/descargas").join(EXPORT_DIR)
        );
    }

    #[test]
    fn opciones_antiguas_conservan_la_configuracion() {
        let o: Options = serde_json::from_str(r#"{"deepl_key":"MI_CLAVE","font_scale":"xlarge"}"#)
            .expect("un options.json antiguo debe seguir siendo válido");
        assert!(o.offline_cache);
        assert!(o.copy_to_downloads);
        assert_eq!(o.deepl_key, "MI_CLAVE");
        assert_eq!(o.font_scale, "xlarge");
        assert!(!o.estrella_cerrada);
    }

    #[test]
    fn preferencias_de_accesibilidad_tienen_valores_por_defecto() {
        let o = Options::default();
        assert_eq!(o.font_scale, "normal");
        assert!(!o.high_contrast);
        assert!(!o.reduce_motion);
        assert!(o.recent_searches.is_empty());
        assert!(o.favorites.is_empty());
    }
}
