//! Capa de normalización de consultas antes de llamar a PubChem.
//!
//! Todo nombre se traduce al inglés (idioma en el que PubChem indexa mejor),
//! y se reconocen los códigos CAS, las fórmulas químicas y los códigos de
//! producto industrial para usar el endpoint adecuado en cada caso.

use crate::{alias_for, normalize};
use std::sync::OnceLock;

/// Tipo de consulta detectado; determina el endpoint de PubChem a utilizar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryKind {
    /// Número CAS con formato `NN-NNNN-N` (p. ej. `7664-93-9`).
    Cas(String),
    /// Fórmula molecular (p. ej. `H2SO4`, `NaCl`, `CH3COOH`).
    Formula(String),
    /// Código de producto o término industrial (p. ej. `AEO7`, `TX-100`).
    Product(String),
    /// Nombre químico en cualquier idioma; se traduce al inglés.
    Name,
}

const ACID_WORDS: &[&str] = &["acido", "acide", "acid", "saure", "saur", "acidos", "acides"];

/// Vocabulario químico multilingüe → inglés. Se conserva el inglés como
/// destino de las palabras que ya lo están para que la tabla sea total.
const WORDS: &[(&str, &str)] = &[
    // Ácidos
    ("citrico", "citric"), ("citrique", "citric"), ("zitronensaure", "citric"),
    ("clorhidrico", "hydrochloric"), ("chlorhydrique", "hydrochloric"), ("chlorwasserstoffsaure", "hydrochloric"),
    ("sulfurico", "sulfuric"), ("sulfurique", "sulfuric"), ("schwefelsaure", "sulfuric"), ("solfurico", "sulfuric"),
    ("nitrico", "nitric"), ("nitrique", "nitric"), ("salpetersaure", "nitric"),
    ("acetico", "acetic"), ("acetique", "acetic"), ("essigsaure", "acetic"),
    ("ascorbico", "ascorbic"), ("ascorbique", "ascorbic"), ("askorbinsaure", "ascorbic"),
    ("lactico", "lactic"), ("lactique", "lactic"), ("milchsaure", "lactic"), ("latico", "lactic"),
    ("benzoico", "benzoic"), ("benzoique", "benzoic"), ("benzoesaure", "benzoic"),
    ("fosforico", "phosphoric"), ("phosphorique", "phosphoric"), ("phosphorsaure", "phosphoric"),
    ("carbonico", "carbonic"), ("carbonique", "carbonic"), ("kohlensaure", "carbonic"),
    ("acetilsalicilico", "acetylsalicylic"), ("acetylsalicylique", "acetylsalicylic"), ("aspirina", "aspirin"),
    ("tartarico", "tartaric"), ("tartarique", "tartaric"), ("weinsaure", "tartaric"),
    ("maleico", "maleic"), ("maleique", "maleic"), ("maleinsaure", "maleic"),
    ("oxalico", "oxalic"), ("oxalique", "oxalic"), ("oxalsaure", "oxalic"),
    ("salicilico", "salicylic"), ("salicylique", "salicylic"), ("salizylsaure", "salicylic"),
    ("nicotinico", "nicotinic"), ("nicotinique", "nicotinic"), ("nikotinsaure", "nicotinic"),
    ("pantotenico", "pantothenic"), ("pantothenique", "pantothenic"), ("pantothensaure", "pantothenic"),
    ("folico", "folic"), ("folique", "folic"), ("folgsaure", "folic"),
    ("hialuronico", "hyaluronic"), ("hyaluronique", "hyaluronic"), ("hyaluronsaure", "hyaluronic"),
    ("glicolico", "glycolic"), ("glycolique", "glycolic"), ("glykolsaure", "glycolic"),
    ("formico", "formic"), ("formique", "formic"), ("ameisensaure", "formic"),
    ("propionico", "propionic"), ("propionique", "propionic"), ("propionsaure", "propionic"),
    ("butirico", "butyric"), ("butyrique", "butyric"), ("buttersaure", "butyric"),
    ("sorbico", "sorbic"), ("sorbique", "sorbic"), ("sorbinsaure", "sorbic"),
    ("glutamico", "glutamic"), ("glutamique", "glutamic"), ("glutaminsaure", "glutamic"),
    ("aspartico", "aspartic"), ("aspartique", "aspartic"), ("asparaginsaure", "aspartic"),
    // Bases, sales y aniones
    ("amoniaco", "ammonia"), ("ammoniaque", "ammonia"), ("ammoniak", "ammonia"),
    ("hidroxido", "hydroxide"), ("hydroxyde", "hydroxide"), ("hydroxid", "hydroxide"),
    ("sodio", "sodium"), ("natrium", "sodium"), ("sodium", "sodium"),
    ("potasio", "potassium"), ("kalium", "potassium"), ("potassium", "potassium"),
    ("calcio", "calcium"), ("calcium", "calcium"), ("magnesio", "magnesium"), ("magnesium", "magnesium"),
    ("amonio", "ammonium"), ("ammonium", "ammonium"),
    ("bicarbonato", "bicarbonate"), ("carbonato", "carbonate"), ("carbonate", "carbonate"),
    ("sulfato", "sulfate"), ("sulfate", "sulfate"), ("cloruro", "chloride"), ("chlorure", "chloride"),
    ("nitrato", "nitrate"), ("nitrate", "nitrate"), ("fosfato", "phosphate"), ("phosphate", "phosphate"),
    ("acetato", "acetate"), ("cianuro", "cyanide"), ("fluoruro", "fluoride"),
    ("bromuro", "bromide"), ("yoduro", "iodide"), ("peroxido", "peroxide"), ("peroxyde", "peroxide"),
    ("clorhidrato", "hydrochloride"),
    // Disolventes y compuestos comunes
    ("etanol", "ethanol"), ("ethanol", "ethanol"),
    ("metanol", "methanol"), ("methanol", "methanol"), ("acetona", "acetone"), ("acetone", "acetone"),
    ("cafeina", "caffeine"), ("cafeine", "caffeine"), ("koffein", "caffeine"), ("caffeina", "caffeine"),
    ("ibuprofeno", "ibuprofen"), ("ibuprofene", "ibuprofen"), ("ibuprofen", "ibuprofen"),
    ("paracetamol", "paracetamol"), ("acetaminofen", "acetaminophen"), ("acetaminophene", "acetaminophen"),
    ("estearico", "stearic"), ("stearique", "stearic"), ("stearinsaure", "stearic"),
    ("palmitico", "palmitic"), ("palmitique", "palmitic"), ("palmitinsaure", "palmitic"),
    ("oleico", "oleic"), ("oleique", "oleic"), ("olsaure", "oleic"),
    ("linoleico", "linoleic"), ("linoleique", "linoleic"),
    ("dipirona", "metamizole"), ("novalgina", "metamizole"),
    ("agua", "water"), ("eau", "water"), ("wasser", "water"), ("acqua", "water"),
    ("cloro", "chlorine"), ("chlore", "chlorine"), ("chlor", "chlorine"),
    ("hidrogeno", "hydrogen"), ("hydrogene", "hydrogen"), ("wasserstoff", "hydrogen"),
    ("oxigeno", "oxygen"), ("oxygene", "oxygen"), ("sauerstoff", "oxygen"),
    ("nitrogeno", "nitrogen"), ("azote", "nitrogen"), ("stickstoff", "nitrogen"),
    ("glucosa", "glucose"), ("sacarosa", "sucrose"), ("saccharose", "sucrose"),
    ("almidon", "starch"), ("amidon", "starch"), ("staerke", "starch"),
    ("aceite", "oil"), ("huile", "oil"), ("oel", "oil"),
    // Tensioactivos, etoxilatos y términos industriales
    ("etoxilado", "ethoxylated"), ("etoxilados", "ethoxylated"), ("ethoxylated", "ethoxylated"),
    ("etoxilato", "ethoxylate"), ("etoxilatos", "ethoxylates"), ("ethoxylate", "ethoxylate"),
    ("eter", "ether"), ("etere", "ether"), ("aether", "ether"),
    ("dietil", "diethyl"), ("dietileter", "diethyl ether"), ("etilico", "ethyl"),
    ("alcohol", "alcohol"), ("alcoholes", "alcohols"), ("graso", "fatty"), ("grasos", "fatty"),
    ("lauril", "lauryl"), ("laureth", "laureth"),
    ("tensioactivo", "surfactant"), ("tensioactivos", "surfactants"), ("detergente", "detergent"),
    ("disolvente", "solvent"), ("solvente", "solvent"), ("sal", "salt"),
    ("corrosivo", "corrosive"), ("inflamable", "flammable"), ("toxico", "toxic"),
    ("benceno", "benzene"), ("tolueno", "toluene"), ("xileno", "xylene"),
    ("hexano", "hexane"), ("heptano", "heptane"), ("pentano", "pentane"),
];

/// Frases completas que deben traducirse como una unidad.
const PHRASES: &[(&str, &str)] = &[
    ("alcohol etilico", "ethanol"),
    ("alcohol metilico", "methanol"),
    ("alcohol etoxilado", "ethoxylated alcohol"),
    ("alcoholes etoxilados", "ethoxylated alcohols"),
    ("eter de petroleo", "petroleum ether"),
    ("agua oxigenada", "hydrogen peroxide"),
    ("sal comun", "sodium chloride"),
    ("acido muriatico", "hydrochloric acid"),
];

/// Clasifica la consulta para elegir el endpoint de PubChem adecuado.
///
/// El orden importa: los códigos de producto se comprueban antes que las
/// fórmulas, porque muchos códigos (AEO7, BHT, EDTA) parecen fórmulas.
pub fn classify(query: &str) -> QueryKind {
    let q = query.trim();
    if let Some(cas) = detect_cas(q) {
        return QueryKind::Cas(cas);
    }
    if let Some(codigo) = alias_for(q) {
        return QueryKind::Product(codigo.id.clone());
    }
    if let Some(formula) = detect_formula(q) {
        return QueryKind::Formula(formula);
    }
    QueryKind::Name
}

/// Detecta un número CAS: `NN-NNNN-N` (entre 2 y 7 dígitos en el primer bloque).
pub fn detect_cas(query: &str) -> Option<String> {
    let q = query.trim();
    let partes: Vec<&str> = q.split('-').collect();
    if partes.len() != 3 {
        return None;
    }
    let (a, b, c) = (partes[0], partes[1], partes[2]);
    let valido = (2..=7).contains(&a.len())
        && a.bytes().all(|x| x.is_ascii_digit())
        && b.len() == 2
        && b.bytes().all(|x| x.is_ascii_digit())
        && c.len() == 1
        && c.bytes().all(|x| x.is_ascii_digit());
    if valido { Some(q.to_string()) } else { None }
}

/// Convierte subíndices Unicode (H₂SO₄) a dígitos ASCII (H2SO4).
pub fn normalizar_formula(query: &str) -> String {
    query
        .chars()
        .map(|c| match c {
            '₀'..='₉' => char::from_u32('0' as u32 + (c as u32 - '₀' as u32)).unwrap_or(c),
            _ => c,
        })
        .collect()
}

/// Detecta una fórmula molecular escrita sin espacios (H2SO4, NaCl, CH3COOH).
pub fn detect_formula(query: &str) -> Option<String> {
    let q = normalizar_formula(query.trim());
    if q.is_empty() || q.len() > 40 || q.chars().any(char::is_whitespace) {
        return None;
    }
    let b = q.as_bytes();
    let mut i = 0;
    let mut simbolos = 0;
    let mut profundidad: i32 = 0;
    let mut simbolos_grupo: Vec<usize> = Vec::new();
    while i < b.len() {
        match b[i] {
            c if c.is_ascii_uppercase() => {
                simbolos += 1;
                if let Some(n) = simbolos_grupo.last_mut() { *n += 1; }
                i += 1;
                if i < b.len() && b[i].is_ascii_lowercase() {
                    i += 1;
                }
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
            }
            b'(' => {
                profundidad += 1;
                simbolos_grupo.push(0);
                i += 1;
            }
            b')' => {
                if profundidad == 0 || simbolos_grupo.last() == Some(&0) {
                    return None;
                }
                profundidad -= 1;
                simbolos_grupo.pop();
                i += 1;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
            }
            _ => return None,
        }
    }
    if profundidad != 0 {
        return None;
    }
    if simbolos > 0 { Some(q) } else { None }
}


/// Comprueba que la consulta tenga contenido buscable.
///
/// Descarta entradas formadas solo por emoji, puntuación o dígitos sueltos:
/// PubChem devuelve compuestos aleatorios para ese ruido. CAS, fórmulas y
/// códigos de producto se aceptan aunque no contengan letras.
pub fn es_consulta_valida(query: &str) -> bool {
    let q = query.trim();
    if q.is_empty() {
        return false;
    }
    match classify(q) {
        QueryKind::Cas(_) | QueryKind::Formula(_) | QueryKind::Product(_) => true,
        QueryKind::Name => q.chars().any(char::is_alphabetic),
    }
}

/// Corrige la acentuación del nombre **mostrado** en español.
///
/// La búsqueda se procesa sin tildes, pero el resultado debe conservar la
/// ortografía correcta. Solo se sustituyen palabras conocidas; se respeta la
/// puntuación y todo lo que ya está bien escrito.
pub fn corregir_tildes(nombre: &str) -> String {
    const CORRECCIONES: &[(&str, &str)] = &[
        ("acido", "ácido"), ("sulfurico", "sulfúrico"), ("nitrico", "nítrico"),
        ("acetico", "acético"), ("clorhidrico", "clorhídrico"), ("fosforico", "fósforico"),
        ("carbonico", "carbónico"), ("citrico", "cítrico"), ("lactico", "láctico"),
        ("estearico", "esteárico"), ("palmitico", "palmitítico"), ("oxigeno", "oxígeno"),
        ("hidrogeno", "hidrógeno"), ("nitrogeno", "nitrógeno"), ("hidroxido", "hidróxido"),
        ("peroxido", "peróxido"), ("eter", "éter"), ("dietileter", "dietiléter"),
        ("etilico", "etílico"), ("metilico", "metílico"), ("triton", "Tritón"),
        ("dodecilico", "dodecílico"), ("acetaldehido", "acetaldehído"),
        ("ester", "éster"), ("grafito", "grafito"), ("anhidrido", "anhídrido"),
    ];
    nombre.split_whitespace().map(|palabra| {
        let clave = normalize(palabra.trim_matches(|c: char| !c.is_alphanumeric()));
        if let Some((_, corregida)) = CORRECCIONES.iter().find(|(c, _)| *c == clave) {
            let prefijo: String = palabra.chars()
                .take_while(|c| !c.is_alphanumeric())
                .collect();
            let sufijo: String = palabra.chars().rev()
                .take_while(|c| !c.is_alphanumeric())
                .collect::<Vec<_>>().into_iter().rev().collect();
            let corregida = if palabra.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
                let mut it = corregida.chars();
                match it.next() {
                    Some(c) => format!("{}{}", c.to_uppercase(), it.as_str()),
                    None => corregida.to_string(),
                }
            } else {
                corregida.to_string()
            };
            format!("{}{}{}", prefijo, corregida, sufijo)
        } else {
            palabra.to_string()
        }
    }).collect::<Vec<_>>().join(" ")
}

/// Traduce la consulta al inglés, idioma en el que PubChem indexa los nombres.
pub fn english(query: &str) -> String {
    let base = normalize(query.trim());
    if let Some((_, destino)) = PHRASES.iter().find(|(origen, _)| normalize(origen) == base) {
        return destino.to_string();
    }

    let mut es_acid = false;
    let mut palabras: Vec<String> = Vec::new();
    for token in base.split_whitespace() {
        if ACID_WORDS.contains(&token) {
            es_acid = true;
            continue;
        }
        let convertido = WORDS
            .iter()
            .find(|(origen, _)| *origen == token)
            .map(|(_, destino)| destino.to_string())
            .unwrap_or_else(|| token.to_string());
        palabras.push(convertido);
    }
    let mut frase = palabras.join(" ");
    if es_acid && !frase.split_whitespace().any(|p| p == "acid") {
        frase = format!("{} acid", frase).trim().to_string();
    }
    frase
}

/// Variantes de búsqueda: primero la traducción al inglés, luego el original.
pub fn name_variants(query: &str) -> Vec<String> {
    let mut variantes = vec![english(query), normalize(query.trim())];
    variantes.dedup();
    variantes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subindices_se_normalizan_como_formula() {
        assert_eq!(normalizar_formula("H₂SO₄"), "H2SO4");
        assert_eq!(detect_formula("H₂SO₄"), Some("H2SO4".to_string()));
        assert_eq!(classify("H₂SO₄"), QueryKind::Formula("H2SO4".to_string()));
    }

    #[test]
    fn formulas_con_parentesis_desbalanceados_se_rechazan() {
        assert_eq!(detect_formula("Ca(OH)2"), Some("Ca(OH)2".to_string()));
        assert!(detect_formula("H(SO4").is_none());
        assert!(detect_formula("H)SO4(").is_none());
    }

    #[test]
    fn distancia_edicion_basica() {
        assert_eq!(distancia_edicion("acetona", "acetona"), 0);
        assert_eq!(distancia_edicion("acetona", "aceton"), 1);
        assert_eq!(distancia_edicion("7664-93-9", "7664-93-8"), 1);
    }

    #[test]
    fn sugerencias_cas_y_nombres() {
        let cas = sugerir_cas("7664-93-8", 5);
        assert!(cas.iter().any(|(c, _)| c == "7664-93-9"));
        let nombres = sugerir_nombres("aceton", 5);
        assert!(!nombres.is_empty());
        assert!(sugerir_cas("", 5).is_empty());
    }
}

/// Distancia de edición de Levenshtein entre dos cadenas (mayúsculas dadas).
pub fn distancia_edicion(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut anterior: Vec<usize> = (0..=b.len()).collect();
    let mut actual = vec![0usize; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        actual[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let coste = usize::from(ca != cb);
            actual[j + 1] = (anterior[j + 1] + 1)
                .min(actual[j] + 1)
                .min(anterior[j] + coste);
        }
        std::mem::swap(&mut anterior, &mut actual);
    }
    anterior[b.len()]
}

struct IndiceSugerencias {
    cas: Vec<(String, String)>,
    nombres: Vec<(String, String, String)>,
}

fn indice_sugerencias() -> &'static IndiceSugerencias {
    static INDICE: OnceLock<IndiceSugerencias> = OnceLock::new();
    INDICE.get_or_init(|| {
        let sustancias = crate::cameo_substances();
        IndiceSugerencias {
            cas: sustancias
                .iter()
                .map(|s| (s.cas.clone(), normalize(s.cas.trim())))
                .collect(),
            nombres: sustancias
                .iter()
                .map(|s| (s.cas.clone(), s.nombre.clone(), normalize(&s.nombre)))
                .collect(),
        }
    })
}

/// Levenshtein acotada: devuelve `None` en cuanto supera `max`.
fn distancia_hasta(a: &str, b: &str, max: usize) -> Option<usize> {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) > max {
        return None;
    }
    let mut anterior: Vec<usize> = (0..=b.len()).collect();
    let mut actual = vec![0usize; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        actual[0] = i + 1;
        let mut minima_fila = actual[0];
        for (j, cb) in b.iter().enumerate() {
            let coste = usize::from(ca != cb);
            actual[j + 1] = (anterior[j + 1] + 1)
                .min(actual[j] + 1)
                .min(anterior[j] + coste);
            minima_fila = minima_fila.min(actual[j + 1]);
        }
        if minima_fila > max {
            return None;
        }
        std::mem::swap(&mut anterior, &mut actual);
    }
    let distancia = anterior[b.len()];
    if distancia > max { None } else { Some(distancia) }
}

/// Sugiere números CAS cercanos al texto escrito (a distancia <= 2).
pub fn sugerir_cas(query: &str, limite: usize) -> Vec<(String, String)> {
    let buscado = normalize(query.trim());
    if buscado.len() < 4 {
        return Vec::new();
    }
    let mut candidatos: Vec<(usize, String, String)> = indice_sugerencias()
        .cas
        .iter()
        .filter_map(|(cas, normalizado)| {
            let distancia = distancia_hasta(&buscado, normalizado, 2)?;
            if distancia < buscado.len() {
                let nombre = crate::cameo_substance_for_cas(cas)
                    .map(|s| s.nombre.clone())
                    .unwrap_or_default();
                Some((distancia, cas.clone(), nombre))
            } else {
                None
            }
        })
        .collect();
    candidatos.sort_by_key(|(d, _, _)| *d);
    candidatos
        .into_iter()
        .take(limite)
        .map(|(_, cas, nombre)| (cas, nombre))
        .collect()
}

/// Sugiere nombres de sustancias cercanos al texto escrito (distancia <= 3).
pub fn sugerir_nombres(query: &str, limite: usize) -> Vec<(String, String)> {
    let buscado = normalize(query.trim());
    if buscado.len() < 5 {
        return Vec::new();
    }
    let mut candidatos: Vec<(usize, String, String)> = indice_sugerencias()
        .nombres
        .iter()
        .filter_map(|(cas, nombre, normalizado)| {
            let distancia = distancia_hasta(&buscado, normalizado, 3)?;
            if distancia < normalizado.len().min(buscado.len()) {
                Some((distancia, cas.clone(), nombre.clone()))
            } else {
                None
            }
        })
        .collect();
    candidatos.sort_by_key(|(d, _, _)| *d);
    candidatos
        .into_iter()
        .take(limite)
        .map(|(_, cas, nombre)| (cas, nombre))
        .collect()
}
