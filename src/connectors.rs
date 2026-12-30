//! Conectores: servidores MCP remotos con OAuth (Notion, Linear, Stripe…) y los de Google, que son nativos.
//! Contrato de `packages/core/src/gateway/routes/connectors.ts`: `GET /api/connectors`,
//! `POST /api/connectors/:id/connect`, `GET /api/connectors/ticket?id=`, `POST /api/connectors/:id/disconnect`
//! y `PUT /api/connectors/:id/confirm`. El flujo de conexión corre en un hilo: el gateway abre el navegador (o la app,
//! si solo le llega una URL `https://`) y aquí se consulta el ticket hasta que el callback lo resuelve.

use std::collections::BTreeSet;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::settings::api::{ApiError, Conn, request};

#[cfg(not(test))]
const POLL: Duration = Duration::from_millis(1500);
#[cfg(test)]
const POLL: Duration = Duration::from_millis(5);
const LIMIT: Duration = Duration::from_secs(5 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confirm {
    Writes,
    Always,
    Never,
}

pub const CONFIRM_MODES: [Confirm; 3] = [Confirm::Writes, Confirm::Always, Confirm::Never];

impl Confirm {
    pub fn code(self) -> &'static str {
        match self {
            Confirm::Writes => "writes",
            Confirm::Always => "always",
            Confirm::Never => "never",
        }
    }
    fn parse(s: &str) -> Confirm {
        match s {
            "always" => Confirm::Always,
            "never" => Confirm::Never,
            _ => Confirm::Writes,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub name: String,
    pub read_only: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Connector {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub native: bool,
    /// `disconnected`, `connected`, `needs_auth` o `error`.
    pub status: String,
    pub error: Option<String>,
    pub tools_count: u64,
    pub tools: Vec<Tool>,
    pub confirm: Confirm,
    pub homepage: Option<String>,
    /// Solo los nativos: `false` si Google no está configurado en este equipo.
    pub available: bool,
}

impl Connector {
    pub fn connected(&self) -> bool {
        self.status == "connected"
    }
}

/// Filtro por estado: `Off` reúne todo lo que aún no se puede usar (sin conectar, sin autorización o con error).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StatusFilter {
    #[default]
    All,
    On,
    Off,
}

/// Minúsculas y sin tildes, para que «diseno» encuentre «Diseño».
fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'è' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

fn text(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_string()
}

pub fn parse(v: &Value) -> Vec<Connector> {
    v["connectors"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|c| c["id"].is_string())
                .map(|c| {
                    let tools: Vec<Tool> = c["tools"]
                        .as_array()
                        .map(|t| {
                            t.iter()
                                .map(|t| Tool {
                                    name: text(t, "name"),
                                    read_only: t["readOnly"].as_bool().unwrap_or(false),
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    Connector {
                        id: text(c, "id"),
                        name: text(c, "name"),
                        description: text(c, "description"),
                        category: text(c, "category"),
                        native: c["kind"] == "nativo",
                        status: c["status"].as_str().unwrap_or("disconnected").to_string(),
                        error: c["error"]
                            .as_str()
                            .filter(|e| !e.is_empty())
                            .map(str::to_string),
                        tools_count: c["toolsCount"].as_u64().unwrap_or(tools.len() as u64),
                        tools,
                        confirm: Confirm::parse(c["confirmMode"].as_str().unwrap_or("")),
                        homepage: c["homepage"].as_str().map(str::to_string),
                        available: c["available"].as_bool().unwrap_or(true),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

/// El motivo de un fallo del flujo, como clave de i18n.
pub fn flow_error_key(code: &str) -> &'static str {
    match code {
        "denied" => "connectors.errors.denied",
        "invalid_state" | "expired" => "connectors.errors.expired",
        "exchange_failed" => "connectors.errors.exchange_failed",
        _ => "connectors.errors.failed",
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    pub connectors: Vec<Connector>,
    pub loaded: bool,
    pub error: Option<String>,
    /// El conector con una operación en curso (conectar o desconectar).
    pub busy_id: Option<String>,
    /// `true` mientras se espera a que la persona autorice en el navegador.
    pub waiting: bool,
    /// Clave de i18n del último resultado de un flujo (error o aviso).
    pub flow_error: Option<String>,
    pub notice: Option<String>,
    pub unauthorized: bool,
}

#[derive(Default)]
pub struct Connectors {
    data: Arc<Mutex<Data>>,
    pub shown: Data,
    busy: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
    /// Conectores con la lista de tools desplegada (solo de la vista).
    pub expanded: BTreeSet<String>,
    /// El conector que está pidiendo confirmación para desconectarse.
    pub confirm_disconnect: Option<String>,
    /// Buscador y filtros de la página (solo de la vista).
    pub query: rune::TextEdit,
    pub status_filter: StatusFilter,
    pub category_filter: Option<String>,
}

fn fail(data: &Arc<Mutex<Data>>, e: ApiError) {
    let mut d = data.lock().unwrap();
    d.unauthorized |= e == ApiError::Unauthorized;
    d.error = Some(e.to_string());
}

fn load(conn: &Conn, data: &Arc<Mutex<Data>>) {
    match request(conn, "GET", "/api/connectors", None) {
        Ok(v) => {
            let mut d = data.lock().unwrap();
            d.connectors = parse(&v);
            d.loaded = true;
            d.error = None;
        }
        Err(e) => {
            data.lock().unwrap().loaded = true;
            fail(data, e)
        }
    }
}

/// Solo se abren direcciones `https://` (las del proveedor OAuth); lo demás no sale de la app.
pub fn safe_url(url: &str) -> bool {
    url.starts_with("https://") && !url.contains(char::is_whitespace)
}

/// Consulta el ticket hasta que termina: `Ok(())` o el código del fallo.
fn wait_ticket(conn: &Conn, ticket: &str, cancel: &AtomicBool) -> Result<(), String> {
    let start = Instant::now();
    let path = format!("/api/connectors/ticket?id={}", crate::chat::urlenc(ticket));
    while start.elapsed() < LIMIT {
        if cancel.load(Ordering::SeqCst) {
            return Err("cancelled".into());
        }
        match request(conn, "GET", &path, None) {
            Ok(a) => match a["status"].as_str() {
                Some("done") => return Ok(()),
                Some("error") => return Err(a["error"].as_str().unwrap_or("failed").to_string()),
                _ => {}
            },
            Err(ApiError::Unauthorized) => return Err("unauthorized".into()),
            Err(e) => return Err(e.to_string()),
        }
        std::thread::sleep(POLL);
    }
    Err("expired".into())
}

/// Sin ticket (el gateway devolvió una URL): se espera a que el catálogo diga «connected».
fn wait_connected(conn: &Conn, id: &str, cancel: &AtomicBool) -> Result<(), String> {
    let start = Instant::now();
    while start.elapsed() < LIMIT {
        if cancel.load(Ordering::SeqCst) {
            return Err("cancelled".into());
        }
        std::thread::sleep(POLL);
        if let Ok(v) = request(conn, "GET", "/api/connectors", None)
            && parse(&v).iter().any(|c| c.id == id && c.connected())
        {
            return Ok(());
        }
    }
    Err("expired".into())
}

impl Connectors {
    /// Los conectores que pasan el buscador (todas las palabras, en el nombre o la descripción) y los filtros.
    pub fn visible(&self) -> Vec<&Connector> {
        let query = fold(&self.query.text);
        self.shown
            .connectors
            .iter()
            .filter(|c| match self.status_filter {
                StatusFilter::All => true,
                StatusFilter::On => c.connected(),
                StatusFilter::Off => !c.connected(),
            })
            .filter(|c| {
                self.category_filter
                    .as_ref()
                    .is_none_or(|k| *k == c.category)
            })
            .filter(|c| {
                let hay = fold(&format!("{} {}", c.name, c.description));
                query.split_whitespace().all(|w| hay.contains(w))
            })
            .collect()
    }

    pub fn sync(&mut self) -> bool {
        let now = self.data.lock().unwrap().clone();
        if now == self.shown {
            return false;
        }
        self.shown = now;
        true
    }

    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::SeqCst)
    }

    pub fn seed(&mut self, d: Data) {
        *self.data.lock().unwrap() = d.clone();
        self.shown = d;
    }

    pub fn refresh(&mut self, conn: &Conn) {
        if self.busy.swap(true, Ordering::SeqCst) {
            return;
        }
        let (conn, data, busy) = (conn.clone(), self.data.clone(), self.busy.clone());
        std::thread::spawn(move || {
            load(&conn, &data);
            busy.store(false, Ordering::SeqCst);
        });
    }

    /// Conecta: pide el flujo, abre el navegador si hace falta y espera a que el callback lo cierre.
    pub fn connect(&mut self, conn: &Conn, id: &str) {
        if self.busy.swap(true, Ordering::SeqCst) {
            return;
        }
        self.cancel.store(false, Ordering::SeqCst);
        let (conn, data, busy, cancel, id) = (
            conn.clone(),
            self.data.clone(),
            self.busy.clone(),
            self.cancel.clone(),
            id.to_string(),
        );
        {
            let mut d = data.lock().unwrap();
            d.busy_id = Some(id.clone());
            d.flow_error = None;
            d.notice = None;
            d.error = None;
        }
        std::thread::spawn(move || {
            let path = format!("/api/connectors/{}/connect", crate::chat::urlenc(&id));
            let outcome: Result<(), String> =
                match request(&conn, "POST", &path, Some(json!({"external": true}))) {
                    Err(e) => Err(e.to_string()),
                    Ok(v) if v["connected"].as_bool() == Some(true) => Ok(()),
                    Ok(v) => {
                        data.lock().unwrap().waiting = true;
                        if let Some(ticket) = v["ticket"].as_str() {
                            wait_ticket(&conn, ticket, &cancel)
                        } else if let Some(url) = v["url"].as_str() {
                            if !safe_url(url) {
                                Err("failed".into())
                            } else if let Err(e) = crate::a2ui::images::open_in_browser(url) {
                                Err(e)
                            } else {
                                wait_connected(&conn, &id, &cancel)
                            }
                        } else {
                            Err("failed".into())
                        }
                    }
                };
            {
                let mut d = data.lock().unwrap();
                d.waiting = false;
                match outcome {
                    Ok(()) => d.notice = Some("connectors.connected.title".into()),
                    Err(c) if c == "cancelled" => {}
                    Err(c) if c == "unauthorized" => d.unauthorized = true,
                    Err(c) if c.contains(' ') => d.error = Some(c),
                    Err(c) => d.flow_error = Some(flow_error_key(&c).into()),
                }
            }
            load(&conn, &data);
            data.lock().unwrap().busy_id = None;
            busy.store(false, Ordering::SeqCst);
        });
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    pub fn disconnect(&mut self, conn: &Conn, id: &str) {
        if self.busy.swap(true, Ordering::SeqCst) {
            return;
        }
        let (conn, data, busy, id) = (
            conn.clone(),
            self.data.clone(),
            self.busy.clone(),
            id.to_string(),
        );
        {
            let mut d = data.lock().unwrap();
            d.busy_id = Some(id.clone());
            d.flow_error = None;
            d.notice = None;
        }
        std::thread::spawn(move || {
            let path = format!("/api/connectors/{}/disconnect", crate::chat::urlenc(&id));
            if let Err(e) = request(&conn, "POST", &path, Some(json!({}))) {
                fail(&data, e);
            }
            load(&conn, &data);
            data.lock().unwrap().busy_id = None;
            busy.store(false, Ordering::SeqCst);
        });
    }

    /// Cambia cuándo se pide confirmación. Optimista: el selector responde al instante y se revierte si el gateway lo rechaza.
    pub fn set_confirm(&mut self, conn: &Conn, id: &str, mode: Confirm) {
        let previous: Vec<Connector> = {
            let mut d = self.data.lock().unwrap();
            let prev = d.connectors.clone();
            for c in d.connectors.iter_mut().filter(|c| c.id == id) {
                c.confirm = mode;
            }
            prev
        };
        let (conn, data, id) = (conn.clone(), self.data.clone(), id.to_string());
        std::thread::spawn(move || {
            let path = format!("/api/connectors/{}/confirm", crate::chat::urlenc(&id));
            if request(&conn, "PUT", &path, Some(json!({"mode": mode.code()}))).is_err() {
                data.lock().unwrap().connectors = previous;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::fake_http;

    fn catalog() -> Value {
        json!({"connectors": [
            {"id": "notion", "name": "Notion", "description": "Notas", "category": "productividad", "kind": "mcp-oauth", "status": "connected", "toolsCount": 2,
             "tools": [{"name": "search", "description": "", "readOnly": true}, {"name": "create_page", "description": "", "readOnly": false}], "confirmMode": "always", "homepage": "https://notion.so"},
            {"id": "linear", "name": "Linear", "description": "Issues", "category": "dev", "kind": "mcp-oauth", "status": "disconnected", "toolsCount": 0, "tools": [], "confirmMode": "writes"},
            {"id": "google-gmail", "name": "Gmail", "description": "Correo", "category": "google", "kind": "nativo", "status": "disconnected", "toolsCount": 0, "tools": [], "confirmMode": "writes", "available": false}
        ]})
    }

    #[test]
    fn search_and_filters_combine() {
        let mut c = Connectors::default();
        c.seed(Data {
            connectors: parse(&catalog()),
            loaded: true,
            ..Default::default()
        });
        let ids = |c: &Connectors| c.visible().iter().map(|x| x.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&c).len(), 3);
        c.query = rune::TextEdit::new("  LÍNEAR ");
        assert_eq!(ids(&c), ["linear"]);
        c.query = rune::TextEdit::new("correo");
        assert_eq!(ids(&c), ["google-gmail"], "también busca en la descripción");
        c.status_filter = StatusFilter::On;
        assert!(ids(&c).is_empty());
        c.query = Default::default();
        assert_eq!(ids(&c), ["notion"]);
        c.status_filter = StatusFilter::Off;
        assert_eq!(ids(&c), ["linear", "google-gmail"]);
        c.category_filter = Some("google".into());
        assert_eq!(ids(&c), ["google-gmail"]);
    }

    fn conn(port: u16) -> Conn {
        Conn {
            base: format!("http://127.0.0.1:{port}"),
            token: None,
        }
    }

    fn settle(c: &mut Connectors) {
        let t = Instant::now();
        while c.busy.load(Ordering::SeqCst) || t.elapsed() < Duration::from_millis(30) {
            assert!(t.elapsed() < Duration::from_secs(5), "se colgó");
            std::thread::sleep(Duration::from_millis(5));
        }
        c.sync();
    }

    #[test]
    fn the_catalog_is_parsed() {
        let c = parse(&catalog());
        assert_eq!(c.len(), 3);
        assert!(c[0].connected() && c[0].confirm == Confirm::Always && c[0].tools[0].read_only);
        assert!(!c[1].connected() && c[1].tools.is_empty());
        assert!(c[2].native && !c[2].available);
    }

    #[test]
    fn only_https_urls_are_opened() {
        assert!(safe_url("https://auth.notion.com/authorize?x=1"));
        assert!(!safe_url("http://evil.test"));
        assert!(!safe_url("file:///etc/passwd"));
        assert!(!safe_url("https://a b"));
    }

    #[test]
    fn connect_waits_for_the_ticket_then_reloads_the_catalog() {
        let polls = std::sync::atomic::AtomicUsize::new(0);
        let (port, server) = fake_http(
            move |m, p, _, b| match (m, p) {
                ("POST", "/api/connectors/linear/connect") => {
                    assert!(b.contains("\"external\":true"), "{b}");
                    (200, json!({"ticket": "t1"}))
                }
                ("GET", "/api/connectors/ticket?id=t1") => {
                    if polls.fetch_add(1, Ordering::SeqCst) == 0 {
                        (200, json!({"status": "pending"}))
                    } else {
                        (200, json!({"status": "done", "purpose": "connect"}))
                    }
                }
                ("GET", "/api/connectors") => (200, catalog()),
                _ => (404, json!({})),
            },
            4,
        );
        let mut c = Connectors::default();
        c.connect(&conn(port), "linear");
        settle(&mut c);
        assert_eq!(
            c.shown.notice.as_deref(),
            Some("connectors.connected.title")
        );
        assert!(c.shown.loaded && c.shown.busy_id.is_none() && !c.shown.waiting);
        assert_eq!(server.join().unwrap().len(), 4);
    }

    #[test]
    fn a_denied_authorization_is_reported_by_key() {
        let (port, _s) = fake_http(
            |m, p, _, _| match (m, p) {
                ("POST", "/api/connectors/linear/connect") => (200, json!({"ticket": "t2"})),
                ("GET", "/api/connectors/ticket?id=t2") => {
                    (200, json!({"status": "error", "error": "denied"}))
                }
                ("GET", "/api/connectors") => (200, catalog()),
                _ => (404, json!({})),
            },
            3,
        );
        let mut c = Connectors::default();
        c.connect(&conn(port), "linear");
        settle(&mut c);
        assert_eq!(
            c.shown.flow_error.as_deref(),
            Some("connectors.errors.denied")
        );
    }

    #[test]
    fn disconnect_and_confirm_call_the_endpoints() {
        let (port, server) = fake_http(
            |m, p, _, b| match (m, p) {
                ("POST", "/api/connectors/notion/disconnect") => (200, json!({"ok": true})),
                ("PUT", "/api/connectors/notion/confirm") => {
                    assert_eq!(b, r#"{"mode":"never"}"#);
                    (200, json!({"ok": true}))
                }
                ("GET", "/api/connectors") => (200, catalog()),
                _ => (404, json!({})),
            },
            3,
        );
        let mut c = Connectors::default();
        c.seed(Data {
            connectors: parse(&catalog()),
            loaded: true,
            ..Default::default()
        });
        c.set_confirm(&conn(port), "notion", Confirm::Never);
        assert_eq!(
            c.data.lock().unwrap().connectors[0].confirm,
            Confirm::Never,
            "optimista"
        );
        std::thread::sleep(Duration::from_millis(100));
        c.disconnect(&conn(port), "notion");
        settle(&mut c);
        let seen = server.join().unwrap();
        assert_eq!(seen.iter().filter(|r| r.0 == "PUT").count(), 1);
    }

    #[test]
    fn a_rejected_confirm_mode_is_reverted() {
        let (port, server) = fake_http(|_, _, _, _| (404, json!({"error": "no"})), 1);
        let mut c = Connectors::default();
        c.seed(Data {
            connectors: parse(&catalog()),
            loaded: true,
            ..Default::default()
        });
        c.set_confirm(&conn(port), "notion", Confirm::Never);
        server.join().unwrap();
        std::thread::sleep(Duration::from_millis(100));
        c.sync();
        assert_eq!(c.shown.connectors[0].confirm, Confirm::Always);
    }
}
