//! El Estudio de video: reels hechos con Gemini (clips, tarjetas de gráficos e imágenes con movimiento), con tu voz,
//! música y subtítulos. Aquí viven los datos y las llamadas al gateway; el diseño está en `ui::video_page`.
//!
//! Todo trabajo pesado (guion, clips, voz, unión) ocurre en el gateway: la app lee los proyectos cada pocos
//! segundos mientras uno se produce y manda las acciones (crear, editar, aprobar el costo, producir).

use crate::settings::api::{Conn, request};
use serde_json::{Value, json};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

/// Cada cuánto se relee mientras un reel se produce.
const WHILE_PRODUCING: Duration = Duration::from_secs(3);

/// Cada cuánto se pregunta cómo va una investigación (en las pruebas, casi de inmediato).
#[cfg(not(test))]
const RESEARCH_POLL: Duration = Duration::from_secs(2);
#[cfg(test)]
const RESEARCH_POLL: Duration = Duration::from_millis(5);

#[derive(Clone, Default, PartialEq)]
pub struct Data {
    pub loaded: bool,
    pub enabled: bool,
    pub voice_enabled: bool,
    pub projects: Vec<Value>,
    pub voices: Vec<Value>,
    pub avatars: Vec<Value>,
    pub status: Value,
    pub error: Option<String>,
    pub notice: Option<String>,
    /// Mientras la IA escribe (mejorar, guion, investigar): el texto del loader de la abeja que cubre la app.
    pub writing: Option<String>,
    /// Por qué no llegó la lista de voces de ElevenLabs (clave sin permiso, sin red…), para decirlo en vez de callar.
    pub voices_error: Option<String>,
}

#[derive(Default)]
pub struct Video {
    data: Arc<Mutex<Data>>,
    pub shown: Data,
    busy: Arc<AtomicBool>,
    last: Option<Instant>,
}

#[cfg(test)]
fn text(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or_default().to_string()
}

/// El mensaje de un fallo del gateway: el que escribió él, si lo hay.
fn failure(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Video {
    /// Copia lo que dejaron los hilos; devuelve si cambió algo visible.
    pub fn sync(&mut self) -> bool {
        let now = self.data.lock().unwrap().clone();
        if now == self.shown {
            return false;
        }
        self.shown = now;
        true
    }

    /// Pone datos de ejemplo (escenas de demostración y pruebas): en los dos lados, para que `sync` no los borre.
    pub fn seed(&mut self, d: Data) {
        *self.data.lock().unwrap() = d.clone();
        self.shown = d;
    }

    /// Vacía la lista de voces para que la próxima lectura la traiga de nuevo (tras clonar una).
    pub fn forget_voices(&mut self) {
        self.data.lock().unwrap().voices.clear();
        self.shown.voices.clear();
    }

    /// Muestra un fallo de la propia app (por ejemplo, una foto que no se pudo leer).
    pub fn fail(&mut self, message: String) {
        let mut d = self.data.lock().unwrap();
        d.error = Some(message);
        // Un error nuevo reemplaza al aviso verde de antes: no se muestran los dos a la vez.
        d.notice = None;
    }

    /// Cierra el aviso y el error que están a la vista.
    pub fn dismiss(&mut self) {
        let mut d = self.data.lock().unwrap();
        d.error = None;
        d.notice = None;
        self.shown.error = None;
        self.shown.notice = None;
    }

    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::SeqCst)
    }

    /// ¿Hay algún reel produciéndose?
    pub fn producing(&self) -> bool {
        self.shown
            .projects
            .iter()
            .any(|p| p["producing"] == true || p["status"] == "producing")
    }

    pub fn project(&self, id: &str) -> Option<&Value> {
        self.shown.projects.iter().find(|p| p["id"] == id)
    }

    /// Lee el estado del estudio y los proyectos (y las voces la primera vez que hay clave de ElevenLabs).
    pub fn refresh(&mut self, conn: &Conn) {
        if self.busy.swap(true, Ordering::SeqCst) {
            return;
        }
        self.last = Some(Instant::now());
        let (conn, data, busy) = (conn.clone(), self.data.clone(), self.busy.clone());
        std::thread::spawn(move || {
            load(&conn, &data);
            busy.store(false, Ordering::SeqCst);
        });
    }

    /// Mientras algo se produce, relee cada pocos segundos; devuelve si lanzó una lectura.
    pub fn tick(&mut self, conn: Option<&Conn>) -> bool {
        let Some(conn) = conn else { return false };
        if self.producing()
            && !self.is_busy()
            && self.last.is_none_or(|t| t.elapsed() >= WHILE_PRODUCING)
        {
            self.refresh(conn);
            return true;
        }
        false
    }

    /// Hace una petición al gateway (crear, editar, aprobar, producir…), avisa del resultado y vuelve a leer.
    pub fn act(
        &mut self,
        conn: &Conn,
        method: &'static str,
        path: String,
        body: Option<Value>,
        done: &'static str,
    ) {
        let (conn, data) = (conn.clone(), self.data.clone());
        self.busy.store(true, Ordering::SeqCst);
        let busy = self.busy.clone();
        std::thread::spawn(move || {
            let result = request(&conn, method, &path, body);
            {
                let mut d = data.lock().unwrap();
                match &result {
                    Ok(_) => {
                        d.notice = Some(done.to_string());
                        d.error = None;
                    }
                    Err(e) => {
                        d.error = Some(failure(e));
                        d.notice = None;
                    }
                }
            }
            load(&conn, &data);
            busy.store(false, Ordering::SeqCst);
        });
    }

    /// Prueba una voz con los ajustes elegidos: el gateway la sintetiza, se guarda en un archivo temporal y se abre con el
    /// reproductor del sistema. Gasta caracteres del plan de ElevenLabs.
    pub fn preview_voice(&mut self, conn: &Conn, body: Value) {
        let (conn, data) = (conn.clone(), self.data.clone());
        {
            let mut d = data.lock().unwrap();
            d.notice = Some("Preparando la prueba de voz…".into());
            d.error = None;
        }
        std::thread::spawn(move || {
            let outcome = request(&conn, "POST", "/api/video/voices/preview", Some(body))
                .map_err(failure)
                .and_then(|v| {
                    use base64::Engine;
                    let bytes = base64::engine::general_purpose::STANDARD
                        .decode(v["audio"].as_str().unwrap_or_default())
                        .map_err(|_| "El gateway devolvió un audio ilegible.".to_string())?;
                    let path = std::env::temp_dir()
                        .join(format!("hive-prueba-de-voz-{}.mp3", std::process::id()));
                    std::fs::write(&path, bytes)
                        .map_err(|e| format!("No pude guardar la prueba: {e}"))?;
                    #[cfg(not(test))]
                    let _ = std::process::Command::new("xdg-open")
                        .arg(&path)
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .spawn();
                    Ok(())
                });
            let mut d = data.lock().unwrap();
            match outcome {
                Ok(()) => {
                    d.notice = Some("Prueba de voz lista: se abre en tu reproductor.".into());
                    d.error = None;
                }
                Err(e) => {
                    d.error = Some(e);
                    d.notice = None;
                }
            }
        });
    }

    /// Pide al gateway que escriba con IA (mejorar la idea o proponer escenas): la respuesta queda en `slot` para que la
    /// página la ponga en sus campos. No guarda nada: quien decide es la persona al pulsar «Guardar cambios».
    pub fn ask(
        &mut self,
        conn: &Conn,
        path: &'static str,
        body: Value,
        kind: &'static str,
        slot: Arc<Mutex<Option<(String, Value)>>>,
    ) {
        let (conn, data) = (conn.clone(), self.data.clone());
        self.busy.store(true, Ordering::SeqCst);
        {
            let mut d = data.lock().unwrap();
            d.notice = Some("La IA está escribiendo… puede tardar varios minutos.".into());
            d.writing = Some("La IA está escribiendo…".into());
            d.error = None;
        }
        let busy = self.busy.clone();
        std::thread::spawn(move || {
            let result = request(&conn, "POST", path, Some(body));
            {
                let mut d = data.lock().unwrap();
                d.writing = None;
                match result {
                    Ok(v) => {
                        *slot.lock().unwrap() = Some((kind.to_string(), v));
                        d.notice = Some(if kind == "script" {
                            "Escenas propuestas: revísalas y pulsa «Guardar cambios».".into()
                        } else {
                            "Título e idea propuestos: revísalos y pulsa «Guardar cambios».".into()
                        });
                    }
                    Err(e) => {
                        d.error = Some(failure(e));
                        d.notice = None;
                    }
                }
            }
            busy.store(false, Ordering::SeqCst);
        });
    }

    /// «Investigar y escribir»: el gateway busca en la web y reescribe el título y la idea; tarda uno o dos minutos, así que
    /// se consulta el trabajo cada pocos segundos. El resultado queda en `slot` como una propuesta de «improve».
    pub fn research(
        &mut self,
        conn: &Conn,
        body: Value,
        slot: Arc<Mutex<Option<(String, Value)>>>,
    ) {
        let (conn, data) = (conn.clone(), self.data.clone());
        self.busy.store(true, Ordering::SeqCst);
        let busy = self.busy.clone();
        let say = {
            let data = data.clone();
            move |notice: Option<String>, error: Option<String>| {
                let mut d = data.lock().unwrap();
                // El loader sigue la fase mientras haya aviso de trabajo; con el resultado o un error se apaga.
                d.writing = notice
                    .as_ref()
                    .filter(|n| n.ends_with('…') || n.contains("puede tardar"))
                    .cloned();
                d.notice = notice;
                d.error = error;
            }
        };
        say(
            Some("Investigando en la web… puede tardar uno o dos minutos.".into()),
            None,
        );
        std::thread::spawn(move || {
            let outcome = (|| -> Result<(Value, usize), String> {
                let started =
                    request(&conn, "POST", "/api/video/research", Some(body)).map_err(failure)?;
                let id = started["job"]["id"]
                    .as_str()
                    .ok_or("El gateway no devolvió la investigación.")?
                    .to_string();
                // El gateway ya corta si la IA se queda callada: aquí solo se evita esperar para siempre (30 min).
                for _ in 0..900 {
                    std::thread::sleep(RESEARCH_POLL);
                    let job = request(&conn, "GET", &format!("/api/video/research/{id}"), None)
                        .map_err(failure)?["job"]
                        .clone();
                    match job["status"].as_str() {
                        Some("done") => {
                            return Ok((
                                json!({"title": job["title"], "brief": job["brief"]}),
                                job["sources"].as_array().map_or(0, Vec::len),
                            ));
                        }
                        Some("failed") => {
                            return Err(job["error"]
                                .as_str()
                                .unwrap_or("La investigación falló.")
                                .to_string());
                        }
                        _ => say(
                            Some(if job["phase"] == "escribiendo" {
                                "Escribiendo con lo investigado…".into()
                            } else {
                                "Investigando en la web…".into()
                            }),
                            None,
                        ),
                    }
                }
                Err("La investigación tardó demasiado.".into())
            })();
            match outcome {
                Ok((proposal, sources)) => {
                    *slot.lock().unwrap() = Some(("improve".into(), proposal));
                    say(
                        Some(format!(
                            "Título e idea propuestos con {sources} fuentes: revísalos y pulsa «Guardar cambios»."
                        )),
                        None,
                    );
                }
                Err(e) => say(None, Some(e)),
            }
            busy.store(false, Ordering::SeqCst);
        });
    }

    /// El id del proyecto recién creado: se lee de la respuesta, así que `create` lo deja en `created`.
    pub fn create(&mut self, conn: &Conn, body: Value, created: Arc<Mutex<Option<String>>>) {
        let (conn, data) = (conn.clone(), self.data.clone());
        self.busy.store(true, Ordering::SeqCst);
        let busy = self.busy.clone();
        std::thread::spawn(move || {
            match request(&conn, "POST", "/api/video/projects", Some(body)) {
                Ok(v) => {
                    *created.lock().unwrap() = v["project"]["id"].as_str().map(str::to_string);
                    let mut d = data.lock().unwrap();
                    d.notice = Some("Reel creado. Escribe las escenas y aprueba el costo.".into());
                    d.error = None;
                }
                Err(e) => {
                    let mut d = data.lock().unwrap();
                    d.error = Some(failure(e));
                    d.notice = None;
                }
            }
            load(&conn, &data);
            busy.store(false, Ordering::SeqCst);
        });
    }
}

fn load(conn: &Conn, data: &Arc<Mutex<Data>>) {
    let status = request(conn, "GET", "/api/video/status", None);
    let projects = request(conn, "GET", "/api/video/projects", None);
    let want_voices = status.as_ref().is_ok_and(|s| s["voice_enabled"] == true)
        && data.lock().unwrap().voices.is_empty();
    let voices = if want_voices {
        Some(request(conn, "GET", "/api/video/voices", None))
    } else {
        None
    };
    let avatars = request(conn, "GET", "/api/video/avatars", None);
    let mut d = data.lock().unwrap();
    d.loaded = true;
    if let Ok(a) = avatars {
        d.avatars = a["avatars"].as_array().cloned().unwrap_or_default();
    }
    match status {
        Ok(s) => {
            d.enabled = s["enabled"] == true;
            d.voice_enabled = s["voice_enabled"] == true;
            d.status = s;
        }
        Err(e) => d.error = Some(failure(e)),
    }
    match projects {
        Ok(p) => d.projects = p["projects"].as_array().cloned().unwrap_or_default(),
        Err(e) => d.error = Some(failure(e)),
    }
    match voices {
        Some(Ok(v)) => {
            d.voices = v["voices"].as_array().cloned().unwrap_or_default();
            d.voices_error = None;
        }
        Some(Err(e)) => d.voices_error = Some(failure(e)),
        None => {}
    }
}

/// «Escena 2 · …» de la bitácora, las más recientes al final.
#[cfg(test)]
pub fn activity(p: &Value, max: usize) -> Vec<(String, String)> {
    let all: Vec<&Value> = p["activity"].as_array().into_iter().flatten().collect();
    all.iter()
        .skip(all.len().saturating_sub(max))
        .map(|a| (text(a, "kind"), text(a, "text")))
        .collect()
}

/// Dólares con dos decimales: «0.21 USD».
pub fn usd(v: &Value) -> String {
    // `max(0.0)` y `+ 0.0` evitan que un cero negativo salga escrito como «-0.00».
    format!("{:.2} USD", v.as_f64().unwrap_or(0.0).max(0.0) + 0.0)
}

#[cfg(test)]
mod usd_tests {
    #[test]
    fn a_negative_zero_is_written_as_zero() {
        assert_eq!(super::usd(&serde_json::json!(-0.0)), "0.00 USD");
        assert_eq!(super::usd(&serde_json::json!(-0.001)), "0.00 USD");
        assert_eq!(super::usd(&serde_json::json!(0.21)), "0.21 USD");
    }
}

/// La etiqueta de un estado de proyecto.
pub fn status_label(status: &str) -> &'static str {
    match status {
        "draft" => "BORRADOR",
        "ready" => "LISTO PARA PRODUCIR",
        "producing" => "PRODUCIENDO",
        "done" => "TERMINADO",
        "failed" => "FALLÓ",
        _ => "—",
    }
}

/// El cuerpo para crear un reel.
pub fn create_body(
    title: &str,
    brief: &str,
    resolution: &str,
    aspect: &str,
    preset: &str,
    narrator: Option<&str>,
) -> Value {
    let mut body = json!({"title": title.trim(), "brief": brief.trim(), "resolution": resolution, "aspect_ratio": aspect, "identity": {"preset": preset}});
    if let Some(voice) = narrator {
        body["narrator"] = json!({"voice_id": voice});
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_body_to_create_a_reel_carries_the_choices() {
        let b = create_body("  Mi reel ", "idea", "720p", "9:16", "velvet", Some("voz1"));
        assert_eq!(b["title"], "Mi reel");
        assert_eq!(b["identity"]["preset"], "velvet");
        assert_eq!(b["narrator"]["voice_id"], "voz1");
        assert!(
            create_body("x", "", "360p", "16:9", "swiss", None)
                .get("narrator")
                .is_none()
        );
    }

    #[test]
    fn activity_keeps_the_latest_lines_in_order() {
        let p = json!({"activity": [{"kind":"step","text":"a"},{"kind":"done","text":"b"},{"kind":"warn","text":"c"}]});
        assert_eq!(
            activity(&p, 2),
            vec![
                ("done".to_string(), "b".to_string()),
                ("warn".to_string(), "c".to_string())
            ]
        );
        assert!(activity(&json!({}), 5).is_empty());
    }

    #[test]
    fn money_and_states_read_in_plain_words() {
        assert_eq!(usd(&json!(0.2125)), "0.21 USD");
        assert_eq!(usd(&Value::Null), "0.00 USD");
        assert_eq!(status_label("producing"), "PRODUCIENDO");
        assert_eq!(status_label("???"), "—");
    }

    #[test]
    fn a_project_is_producing_by_flag_or_by_status() {
        let mut v = Video::default();
        assert!(!v.producing());
        v.shown.projects = vec![
            json!({"id":"a","status":"done"}),
            json!({"id":"b","status":"producing"}),
        ];
        assert!(v.producing());
        assert!(v.project("b").is_some() && v.project("zz").is_none());
    }
}
