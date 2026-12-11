//! Idioma de la interfaz (es / en). Los textos viven en `i18n/es.json` y `i18n/en.json`, con claves planas
//! `espacio.clave` que espejan los namespaces de hive-ui. La clave que falta cae al español y, si tampoco está,
//! se muestra la propia clave (se nota a simple vista y un test lo impide).
//!
//! * `t("nav.dashboard")` texto simple.
//! * `tf("runs.tools", &[("count", "3")])` con parámetros `{count}`.
//! * `tn("connectors.tools.count", 3)` elige `..._one` / `..._other` y rellena `{count}`.
//!
//! El idioma activo es global: así las vistas no lo pasan de mano en mano. Las pruebas lo dejan en español (es el
//! valor inicial; solo `init` y `set` lo cambian).

use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    Es,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Es => "es",
            Lang::En => "en",
        }
    }

    /// «es», «es_CO.UTF-8», «en-US»… → el idioma, o `None` si no es uno de los dos.
    pub fn parse(s: &str) -> Option<Lang> {
        let head = s
            .trim()
            .to_ascii_lowercase()
            .split(['_', '-', '.', '@', ':'])
            .next()
            .unwrap_or("")
            .to_string();
        match head.as_str() {
            "es" => Some(Lang::Es),
            "en" => Some(Lang::En),
            _ => None,
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn current() -> Lang {
    if CURRENT.load(Ordering::Relaxed) == 1 {
        Lang::En
    } else {
        Lang::Es
    }
}

pub fn set(lang: Lang) {
    CURRENT.store((lang == Lang::En) as u8, Ordering::Relaxed);
}

/// Preferencia guardada → idioma del perfil → `LC_ALL`/`LC_MESSAGES`/`LANG` → español.
pub fn detect(saved: Option<&str>, profile: Option<&str>, env: &[Option<String>]) -> Lang {
    saved
        .and_then(Lang::parse)
        .or_else(|| profile.and_then(Lang::parse))
        .or_else(|| env.iter().flatten().find_map(|v| Lang::parse(v)))
        .unwrap_or(Lang::Es)
}

fn saved_path() -> Option<std::path::PathBuf> {
    Some(crate::ui::theme::config_dir()?.join("language"))
}

pub fn load_saved() -> Option<String> {
    let s = std::fs::read_to_string(saved_path()?).ok()?;
    Lang::parse(&s).map(|l| l.code().to_string())
}

pub fn save(lang: Lang) {
    if let Some(p) = saved_path() {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(p, lang.code());
    }
}

/// Arranque: fija el idioma según la preferencia guardada y el entorno (el perfil llega después, ver `adopt_profile`).
pub fn init() {
    let env: Vec<Option<String>> = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .map(|k| {
            std::env::var(k)
                .ok()
                .filter(|v| !v.is_empty() && v != "C" && v != "POSIX")
        })
        .collect();
    set(detect(load_saved().as_deref(), None, &env));
}

/// El perfil del servidor trae su `language`: solo manda si la persona no eligió idioma en esta app.
/// Devuelve si el idioma cambió.
pub fn adopt_profile(profile_language: &str) -> bool {
    if load_saved().is_some() {
        return false;
    }
    match Lang::parse(profile_language) {
        Some(l) if l != current() => {
            set(l);
            true
        }
        _ => false,
    }
}

/// La persona elige el idioma en Ajustes: se aplica y se recuerda.
pub fn choose(lang: Lang) {
    set(lang);
    save(lang);
}

type Table = HashMap<String, String>;

fn parse_table(src: &str) -> Table {
    match serde_json::from_str::<Value>(src) {
        Ok(Value::Object(m)) => m
            .into_iter()
            .filter_map(|(k, v)| v.as_str().map(|s| (k, s.to_string())))
            .collect(),
        _ => Table::new(),
    }
}

const ES_SRC: &str = include_str!("i18n/es.json");
const EN_SRC: &str = include_str!("i18n/en.json");

fn table(lang: Lang) -> &'static Table {
    static ES: OnceLock<Table> = OnceLock::new();
    static EN: OnceLock<Table> = OnceLock::new();
    match lang {
        Lang::Es => ES.get_or_init(|| parse_table(ES_SRC)),
        Lang::En => EN.get_or_init(|| parse_table(EN_SRC)),
    }
}

/// Una clave que falta se muestra tal cual; se guarda una sola vez para poder devolverla como `&'static str`.
fn leak(key: &str) -> &'static str {
    static SEEN: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap();
    if let Some(s) = seen.iter().find(|s| **s == key) {
        return s;
    }
    let s: &'static str = Box::leak(key.to_string().into_boxed_str());
    seen.push(s);
    s
}

/// Texto de `key` en `lang` (sin tocar el idioma global).
pub fn t_in(lang: Lang, key: &str) -> &'static str {
    table(lang)
        .get(key)
        .or_else(|| table(Lang::Es).get(key))
        .map(String::as_str)
        .unwrap_or_else(|| leak(key))
}

/// ¿Existe la clave en el idioma activo (o en español)?
pub fn has(key: &str) -> bool {
    table(current()).contains_key(key) || table(Lang::Es).contains_key(key)
}

pub fn t(key: &str) -> &'static str {
    t_in(current(), key)
}

fn fill(s: &str, args: &[(&str, &str)]) -> String {
    let mut s = s.to_string();
    for (k, v) in args {
        s = s.replace(&format!("{{{k}}}"), v);
    }
    s
}

/// Con parámetros: `{nombre}` se sustituye por su valor.
pub fn tf(key: &str, args: &[(&str, &str)]) -> String {
    fill(t(key), args)
}

/// Plural: usa `key_one` si `n == 1` y `key_other` en el resto; `{count}` lleva el número.
pub fn tn_in(lang: Lang, key: &str, n: u64) -> String {
    let k = format!("{key}_{}", if n == 1 { "one" } else { "other" });
    fill(t_in(lang, &k), &[("count", &n.to_string())])
}

/// Plural con parámetros extra además de `{count}`.
pub fn tn_with(key: &str, n: u64, args: &[(&str, &str)]) -> String {
    fill(&tn(key, n), args)
}

pub fn tn(key: &str, n: u64) -> String {
    tn_in(current(), key, n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn keys(lang: Lang) -> BTreeSet<String> {
        table(lang).keys().cloned().collect()
    }

    fn placeholders(s: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let mut rest = s;
        while let Some(i) = rest.find('{') {
            let Some(j) = rest[i..].find('}') else { break };
            out.insert(rest[i + 1..i + j].to_string());
            rest = &rest[i + j + 1..];
        }
        out
    }

    #[test]
    fn es_and_en_have_exactly_the_same_keys_and_placeholders() {
        for src in [ES_SRC, EN_SRC] {
            let v: Value = serde_json::from_str(src).expect("el catálogo es JSON válido");
            let n = v.as_object().expect("es un objeto").len();
            assert_eq!(
                n,
                parse_table(src).len(),
                "claves repetidas o valores que no son texto"
            );
        }
        let (es, en) = (keys(Lang::Es), keys(Lang::En));
        let only_es: Vec<_> = es.difference(&en).collect();
        let only_en: Vec<_> = en.difference(&es).collect();
        assert!(only_es.is_empty(), "faltan en inglés: {only_es:?}");
        assert!(only_en.is_empty(), "faltan en español: {only_en:?}");
        for k in &es {
            assert_eq!(
                placeholders(&table(Lang::Es)[k]),
                placeholders(&table(Lang::En)[k]),
                "los parámetros de «{k}» no coinciden"
            );
            assert!(
                !table(Lang::En)[k].trim().is_empty(),
                "«{k}» vacío en inglés"
            );
        }
    }

    #[test]
    fn plurals_come_in_pairs() {
        for lang in [Lang::Es, Lang::En] {
            for k in keys(lang) {
                if let Some(base) = k.strip_suffix("_one") {
                    assert!(
                        table(lang).contains_key(&format!("{base}_other")),
                        "{k} sin _other"
                    );
                }
                if let Some(base) = k.strip_suffix("_other") {
                    assert!(
                        table(lang).contains_key(&format!("{base}_one")),
                        "{k} sin _one"
                    );
                }
            }
        }
    }

    #[test]
    fn detection_order_is_saved_then_profile_then_env_then_spanish() {
        let env = |v: &str| vec![None, Some(v.to_string())];
        assert_eq!(
            detect(Some("en"), Some("es"), &env("es_CO.UTF-8")),
            Lang::En
        );
        assert_eq!(detect(None, Some("en"), &env("es_CO.UTF-8")), Lang::En);
        assert_eq!(detect(None, Some("fr"), &env("en_US.UTF-8")), Lang::En);
        assert_eq!(detect(None, None, &env("C.UTF-8")), Lang::Es);
        assert_eq!(detect(None, None, &[]), Lang::Es);
        assert_eq!(Lang::parse("es-CO"), Some(Lang::Es));
    }

    #[test]
    fn lookup_params_and_plurals() {
        assert_eq!(t_in(Lang::Es, "nav.settings"), "Ajustes");
        assert_eq!(t_in(Lang::En, "nav.settings"), "Settings");
        assert_eq!(t_in(Lang::En, "no.such.key"), "no.such.key");
        assert_eq!(tn_in(Lang::En, "connectors.tools.count", 1), "1 tool");
        assert_eq!(tn_in(Lang::En, "connectors.tools.count", 3), "3 tools");
        assert_eq!(
            tn_in(Lang::Es, "connectors.tools.count", 1),
            "1 herramienta"
        );
        assert_eq!(current(), Lang::Es, "las pruebas corren en español");
    }

    fn rust_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                rust_files(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }

    #[test]
    fn every_key_used_in_the_code_exists_in_both_catalogs() {
        let re = regex::Regex::new(r#"(?:\bt|\btf|\btn|t_in\(Lang::\w+,)\(?\s*"([a-z_0-9]+\.[a-zA-Z_0-9.]+)"|(?:label|hint): "([a-z_]+\.[a-zA-Z_0-9.]+)"|\(\s*"[a-z_0-9]+",\s*"(video\.[a-z]+\.[a-z_0-9.]+)""#).unwrap();
        let mut files = Vec::new();
        rust_files(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut files,
        );
        let (es, en) = (keys(Lang::Es), keys(Lang::En));
        let mut missing = Vec::new();
        let mut seen = 0;
        for f in files.iter().filter(|f| !f.ends_with("i18n.rs")) {
            let src = std::fs::read_to_string(f).unwrap();
            let src = src.split("#[cfg(test)]").next().unwrap();
            for c in re.captures_iter(src) {
                seen += 1;
                let k = c.get(1).or(c.get(2)).or(c.get(3)).unwrap().as_str();
                let ok = |set: &BTreeSet<String>| {
                    set.contains(k) || set.contains(&format!("{k}_one")) || set.contains(&format!("{k}_other"))
                        // claves que se completan en tiempo de ejecución (`runs.status.` + estado…)
                        || k.ends_with('.')
                };
                if !ok(&es) || !ok(&en) {
                    missing.push(format!("{}: {k}", f.display()));
                }
            }
        }
        assert!(seen > 300, "el patrón no encuentra las claves ({seen})");
        assert!(missing.is_empty(), "claves sin catálogo: {missing:#?}");
    }
}
