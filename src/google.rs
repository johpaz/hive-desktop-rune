//! La cuenta de Google desde la app: «Continuar con Google» y la conexión de Gmail, Calendar y Drive.
//!
//! Google rechaza OAuth dentro de una ventana embebida, así que la app **no** abre el flujo en sí: pide al gateway la
//! URL de autorización (`POST /api/google/connect` o `/api/auth/google/start-external`), la abre en el navegador del
//! sistema y consulta un *ticket* hasta que el gateway cierra el flujo (`GET /api/google/ticket`). El navegador vuelve
//! al gateway por loopback; la app nunca ve el código de Google ni sus tokens.
//!
//! Solo se abren URLs de `https://accounts.google.com/`: lo que no sea eso no sale de la app.
use crate::settings::api::{ApiError, Conn, request};
use serde_json::{Value, json};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

const GOOGLE_AUTH_ORIGIN: &str = "https://accounts.google.com/";
const TICKET_POLL: Duration = Duration::from_millis(1500);
const TICKET_LIMIT: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    /// `GET /api/google/status` tal cual (`configured`, `connected`, `email`, `services`…).
    pub status: Option<Value>,
    pub loaded: bool,
    /// Lo que se está esperando («Esperando a Google en tu navegador…»); `None` si nada.
    pub working: Option<String>,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub unauthorized: bool,
}

#[derive(Default)]
pub struct Google {
    pub data: Arc<Mutex<Data>>,
    pub shown: Data,
    busy: Arc<AtomicBool>,
}

/// El motivo de un fallo del flujo, en palabras de la persona.
pub fn flow_error_text(code: &str) -> String {
    match code {
        "denied" => "Cancelaste la autorización en Google.",
        "invalid_state" | "expired" => "La solicitud caducó. Vuelve a intentarlo.",
        "exchange_failed" => "Google rechazó la autorización. Vuelve a intentarlo.",
        "unverified_email" => "La cuenta de Google no tiene el correo verificado.",
        "other_account" => "Ya hay otra cuenta de Google vinculada a este Hive.",
        "not_linked" => "Esa cuenta de Google no está vinculada a este Hive.",
        "no_user" => "Primero completa tu perfil en Hive.",
        "not_configured" => "Google no está configurado en este equipo.",
        other => return format!("No se pudo completar con Google ({other})."),
    }
    .to_owned()
}

/// Abre `url` en el navegador del sistema, solo si es de Google.
fn open_google(url: &str) -> Result<(), String> {
    if !url.starts_with(GOOGLE_AUTH_ORIGIN) {
        return Err("El gateway devolvió una dirección que no es de Google; no se abrió.".into());
    }
    crate::a2ui::images::open_in_browser(url)
}

/// Consulta el ticket hasta que el flujo termina: `Ok(respuesta final)` o el motivo del fallo.
fn wait_for_ticket(
    conn: &Conn,
    ticket: &str,
    pause: Duration,
    limit: Duration,
) -> Result<Value, String> {
    let start = Instant::now();
    let path = format!("/api/google/ticket?id={}", crate::chat::urlenc(ticket));
    while start.elapsed() < limit {
        match request(conn, "GET", &path, None) {
            Ok(answer) => match answer["status"].as_str() {
                Some("done") => return Ok(answer),
                Some("error") => {
                    return Err(flow_error_text(
                        answer["error"].as_str().unwrap_or("expired"),
                    ));
                }
                _ => {}
            },
            Err(ApiError::Unauthorized) => {
                return Err("Tu sesión caducó. Vuelve a iniciar sesión.".into());
            }
            Err(error) => return Err(error.to_string()),
        }
        std::thread::sleep(pause);
    }
    Err("Se acabó el tiempo esperando a Google. Vuelve a intentarlo.".into())
}

/// «Continuar con Google» desde la pantalla de acceso (sin sesión): devuelve el token del gateway.
pub fn sign_in(base: &str) -> Result<String, String> {
    sign_in_with(base, TICKET_POLL, TICKET_LIMIT, open_google)
}

fn sign_in_with(
    base: &str,
    pause: Duration,
    limit: Duration,
    open: impl Fn(&str) -> Result<(), String>,
) -> Result<String, String> {
    let conn = Conn {
        base: base.to_owned(),
        token: None,
    };
    let started = request(
        &conn,
        "POST",
        "/api/auth/google/start-external",
        Some(json!({})),
    )
    .map_err(|e| e.to_string())?;
    let (url, ticket) = (
        started["url"]
            .as_str()
            .ok_or("El gateway no devolvió la dirección de Google")?,
        started["ticket"]
            .as_str()
            .ok_or("El gateway no devolvió un ticket")?,
    );
    open(url)?;
    let done = wait_for_ticket(&conn, ticket, pause, limit)?;
    done["authToken"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "El gateway no devolvió un token".into())
}

impl Google {
    /// Copia lo que dejaron los hilos; devuelve si cambió algo visible.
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

    /// Lee el estado en un hilo (si no hay otra operación en curso).
    pub fn refresh(&self, conn: &Conn) {
        self.spawn(conn, |conn, data| {
            match request(conn, "GET", "/api/google/status", None) {
                Ok(status) => {
                    let mut d = data.lock().unwrap();
                    d.status = Some(status);
                    d.loaded = true;
                    d.error = None;
                }
                Err(error) => fail(data, error),
            }
        });
    }

    /// Conecta la cuenta: abre Google en el navegador y espera a que el gateway cierre el flujo.
    pub fn connect(&self, conn: &Conn) {
        self.spawn(conn, |conn, data| {
            let started = match request(
                conn,
                "POST",
                "/api/google/connect",
                Some(json!({"external": true})),
            ) {
                Ok(v) => v,
                Err(error) => return fail(data, error),
            };
            let (Some(url), Some(ticket)) = (started["url"].as_str(), started["ticket"].as_str())
            else {
                return fail(
                    data,
                    ApiError::Net("El gateway no devolvió el flujo de Google".into()),
                );
            };
            if let Err(error) = open_google(url) {
                return set_error(data, error);
            }
            data.lock().unwrap().working = Some("Esperando a Google en tu navegador…".into());
            match wait_for_ticket(conn, ticket, TICKET_POLL, TICKET_LIMIT) {
                Ok(_) => {
                    let status = request(conn, "GET", "/api/google/status", None).ok();
                    let mut d = data.lock().unwrap();
                    if status.is_some() {
                        d.status = status;
                    }
                    d.working = None;
                    d.error = None;
                    d.notice = Some("Cuenta de Google conectada".into());
                }
                Err(error) => set_error(data, error),
            }
        });
    }

    /// Revoca la conexión (el vínculo para iniciar sesión se conserva).
    pub fn disconnect(&self, conn: &Conn) {
        self.spawn(conn, |conn, data| {
            match request(conn, "POST", "/api/google/disconnect", Some(json!({}))) {
                Ok(_) => {
                    let status = request(conn, "GET", "/api/google/status", None).ok();
                    let mut d = data.lock().unwrap();
                    if status.is_some() {
                        d.status = status;
                    }
                    d.error = None;
                    d.notice = Some("Cuenta de Google desconectada".into());
                }
                Err(error) => fail(data, error),
            }
        });
    }

    fn spawn(&self, conn: &Conn, job: impl FnOnce(&Conn, &Arc<Mutex<Data>>) + Send + 'static) {
        if self.busy.swap(true, Ordering::SeqCst) {
            return;
        }
        let (conn, data, busy) = (conn.clone(), self.data.clone(), self.busy.clone());
        {
            let mut d = data.lock().unwrap();
            d.notice = None;
            d.error = None;
        }
        std::thread::spawn(move || {
            job(&conn, &data);
            data.lock().unwrap().working = None;
            busy.store(false, Ordering::SeqCst);
        });
    }
}

fn set_error(data: &Arc<Mutex<Data>>, message: String) {
    let mut d = data.lock().unwrap();
    d.error = Some(message);
    d.working = None;
}

fn fail(data: &Arc<Mutex<Data>>, error: ApiError) {
    let mut d = data.lock().unwrap();
    d.unauthorized |= error == ApiError::Unauthorized;
    d.error = Some(error.to_string());
    d.working = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::fake_http;

    fn wait(google: &Google) {
        let end = Instant::now() + Duration::from_secs(5);
        while google.is_busy() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!google.is_busy(), "la operación no terminó");
    }

    fn conn(port: u16) -> Conn {
        Conn {
            base: format!("http://127.0.0.1:{port}"),
            token: Some("tok".into()),
        }
    }

    #[test]
    fn only_google_urls_are_ever_opened() {
        assert!(
            open_google("https://evil.example.com/?next=https://accounts.google.com/").is_err()
        );
        assert!(open_google("http://accounts.google.com/o/oauth2").is_err());
        assert!(open_google("file:///etc/passwd").is_err());
        assert!(open_google("javascript:alert(1)").is_err());
    }

    #[test]
    fn the_failures_of_the_flow_are_told_in_plain_words() {
        assert!(flow_error_text("not_linked").contains("no está vinculada"));
        assert!(flow_error_text("denied").contains("Cancelaste"));
        assert!(flow_error_text("expired").contains("caducó"));
        assert!(flow_error_text("raro").contains("raro"));
    }

    #[test]
    fn the_status_is_read_and_a_disconnect_asks_the_gateway_then_reads_again() {
        let (port, server) = fake_http(
            |m, p, _, _| match (m, p) {
                ("GET", "/api/google/status") => (
                    200,
                    json!({"configured":true,"connected":true,"email":"ana@example.com","services":["gmail"]}),
                ),
                ("POST", "/api/google/disconnect") => (200, json!({"ok":true})),
                _ => (404, json!({})),
            },
            3,
        );
        let mut google = Google::default();
        google.refresh(&conn(port));
        wait(&google);
        assert!(google.sync());
        assert_eq!(
            google.shown.status.as_ref().unwrap()["email"],
            "ana@example.com"
        );
        assert!(google.shown.loaded && google.shown.error.is_none());
        google.disconnect(&conn(port));
        wait(&google);
        google.sync();
        assert_eq!(
            google.shown.notice.as_deref(),
            Some("Cuenta de Google desconectada")
        );
        let seen = server.join().unwrap();
        let paths: Vec<_> = seen
            .iter()
            .map(|(m, p, a, _)| (m.as_str(), p.as_str(), a.as_deref()))
            .collect();
        assert_eq!(
            paths,
            vec![
                ("GET", "/api/google/status", Some("Bearer tok")),
                ("POST", "/api/google/disconnect", Some("Bearer tok")),
                ("GET", "/api/google/status", Some("Bearer tok")),
            ]
        );
    }

    #[test]
    fn signing_in_opens_google_polls_the_ticket_and_returns_the_gateways_token() {
        let polls = Arc::new(Mutex::new(0));
        let counter = polls.clone();
        let (port, server) = fake_http(
            move |m, p, a, _| match (m, p) {
                // No session yet: neither call carries a token.
                ("POST", "/api/auth/google/start-external") => {
                    assert!(a.is_none());
                    (
                        200,
                        json!({"url":"https://accounts.google.com/o/oauth2/v2/auth?x=1","ticket":"tk"}),
                    )
                }
                ("GET", "/api/google/ticket?id=tk") => {
                    let mut n = counter.lock().unwrap();
                    *n += 1;
                    if *n < 3 {
                        (200, json!({"status":"pending"}))
                    } else {
                        (
                            200,
                            json!({"status":"done","purpose":"login","authToken":"gateway-token"}),
                        )
                    }
                }
                _ => (404, json!({})),
            },
            4,
        );
        let opened = Arc::new(Mutex::new(vec![]));
        let record = opened.clone();
        let token = sign_in_with(
            &format!("http://127.0.0.1:{port}"),
            Duration::from_millis(5),
            Duration::from_secs(5),
            move |url| {
                record.lock().unwrap().push(url.to_owned());
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(token, "gateway-token");
        assert_eq!(
            *opened.lock().unwrap(),
            vec!["https://accounts.google.com/o/oauth2/v2/auth?x=1".to_owned()]
        );
        assert_eq!(server.join().unwrap().len(), 4);
    }

    #[test]
    fn a_refused_account_or_a_non_google_address_never_yields_a_token() {
        let (port, _server) = fake_http(
            |m, p, _, _| match (m, p) {
                ("POST", "/api/auth/google/start-external") => (
                    200,
                    json!({"url":"https://accounts.google.com/x","ticket":"tk"}),
                ),
                ("GET", "/api/google/ticket?id=tk") => {
                    (200, json!({"status":"error","error":"not_linked"}))
                }
                _ => (404, json!({})),
            },
            2,
        );
        let base = format!("http://127.0.0.1:{port}");
        let error = sign_in_with(
            &base,
            Duration::from_millis(5),
            Duration::from_secs(5),
            |_| Ok(()),
        )
        .unwrap_err();
        assert!(error.contains("no está vinculada"));

        let (port, _server) = fake_http(
            |_, _, _, _| {
                (
                    200,
                    json!({"url":"https://evil.example.com/phish","ticket":"tk"}),
                )
            },
            1,
        );
        // The real opener refuses it before anything leaves the app.
        let error = sign_in_with(
            &format!("http://127.0.0.1:{port}"),
            Duration::from_millis(5),
            Duration::from_secs(1),
            open_google,
        )
        .unwrap_err();
        assert!(error.contains("no es de Google"));
    }
}
