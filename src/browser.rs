//! El navegador de la persona (Brave, Chrome, Chromium o Edge) en una ventana visible que maneja el coordinador.
//!
//! - **Pestaña de Ajustes «Navegador»** (`/api/browser`): activarlo, elegir el navegador entre los instalados,
//!   los dominios permitidos, los límites, «Abrir el navegador», «Iniciar sesión en tus cuentas» (la ventana sin
//!   control del agente, porque Google rechaza el inicio de sesión en un navegador depurado) y PARAR.
//! - **Vista en vivo** (`/api/browser/live`): mientras el agente navega, una franja en todas las pantallas con
//!   una miniatura de la página, su dirección y lo que acaba de hacer; y en la pestaña, la vista grande.
use crate::State;
use crate::remote::Remote;
use crate::settings::api::{Conn, request};
use crate::settings::view::{cardx, chip, field, header, icon_box, mono, pill, switch};
use crate::ui::{Tap, icons, text, theme as th};
use rune::tok::{TextStyle, type_};
use rune::{El, Pixels, TextEdit, col, row};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Mientras el agente navega se mira cada segundo; si no, con menos prisa.
const POLL_ACTIVE: Duration = Duration::from_millis(1000);
const POLL_IDLE: Duration = Duration::from_secs(4);

/// Lo último que hizo el agente en el navegador.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    pub active: bool,
    pub stopped: bool,
    pub url: String,
    pub title: String,
    pub action: String,
    pub seq: u64,
}

#[derive(Default)]
struct Shared {
    live: Live,
    /// La miniatura nueva, ya decodificada (ancho, alto, RGBA), a la espera de pasarla a `Pixels`.
    frame: Option<(u32, u32, Vec<u8>)>,
}

#[derive(Default)]
pub struct Browser {
    pub remote: Remote,
    pub enabled: bool,
    pub kind: String,
    pub hosts: TextEdit,
    pub max_actions: u64,
    pub minutes: u64,
    shared: Arc<Mutex<Shared>>,
    busy: Arc<AtomicBool>,
    last: Option<Instant>,
    pub live: Live,
    pub pixels: Pixels,
    pub has_frame: bool,
    /// Los servidores falsos de las pruebas cuentan sus peticiones: solo las pruebas de la vista en vivo sondean.
    #[cfg(test)]
    pub poll_in_tests: bool,
}

fn hosts_text(v: &Value) -> String {
    v.as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "))
        .unwrap_or_default()
}

fn hosts_list(text: &str) -> Vec<String> {
    text.split([',', ' ', '\n'])
        .map(str::trim)
        .filter(|h| !h.is_empty())
        .map(str::to_string)
        .collect()
}

impl Browser {
    pub fn sync(&mut self) -> bool {
        let (mut changed, fresh) = self.remote.sync();
        if fresh && self.remote.shown.error.is_none() {
            let s = self.remote.shown.value["settings"].clone();
            self.enabled = s["enabled"].as_bool().unwrap_or(false);
            self.kind = s["browser"].as_str().unwrap_or("auto").to_string();
            self.hosts = TextEdit::new(hosts_text(&s["allowed_hosts"]));
            self.max_actions = s["max_actions"].as_u64().unwrap_or(200);
            self.minutes = s["session_minutes"].as_u64().unwrap_or(10);
        }
        let mut shared = self.shared.lock().unwrap();
        if shared.live != self.live {
            self.live = shared.live.clone();
            changed = true;
        }
        if let Some((w, h, rgba)) = shared.frame.take() {
            self.pixels.set(w, h, rgba);
            self.has_frame = true;
            changed = true;
        }
        changed
    }
    pub fn load(&self, conn: &Conn) {
        self.remote.call(conn, "GET", "/api/browser", None, None);
    }
    pub fn body(&self) -> Value {
        json!({"enabled":self.enabled,"browser":self.kind,"allowed_hosts":hosts_list(&self.hosts.text),
            "max_actions":self.max_actions,"session_minutes":self.minutes})
    }
    pub fn dirty(&self) -> bool {
        let s = &self.remote.shown.value["settings"];
        self.remote.shown.loaded
            && (self.enabled != s["enabled"].as_bool().unwrap_or(false)
                || self.kind != s["browser"].as_str().unwrap_or("auto")
                || hosts_list(&self.hosts.text) != hosts_list(&hosts_text(&s["allowed_hosts"]))
                || self.max_actions != s["max_actions"].as_u64().unwrap_or(200)
                || self.minutes != s["session_minutes"].as_u64().unwrap_or(10))
    }

    /// Pide la vista en vivo si toca: solo con el navegador activado (o sin saberlo aún).
    pub fn tick(&mut self, conn: Option<&Conn>) {
        let Some(conn) = conn else { return };
        #[cfg(test)]
        if !self.poll_in_tests {
            return;
        }
        let loaded = self.remote.shown.loaded;
        if loaded && !self.remote.shown.value["settings"]["enabled"].as_bool().unwrap_or(false) {
            return;
        }
        let every = if self.live.active { POLL_ACTIVE } else { POLL_IDLE };
        if self.last.is_some_and(|t| t.elapsed() < every) || self.busy.swap(true, Ordering::SeqCst) {
            return;
        }
        self.last = Some(Instant::now());
        let (conn, shared, busy) = (conn.clone(), self.shared.clone(), self.busy.clone());
        std::thread::spawn(move || {
            if let Ok(v) = request(&conn, "GET", "/api/browser/live", None) {
                let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
                let live = Live {
                    active: v["active"].as_bool().unwrap_or(false),
                    stopped: v["stopped"].as_bool().unwrap_or(false),
                    url: s("url"),
                    title: s("title"),
                    action: s("action"),
                    seq: v["seq"].as_u64().unwrap_or(0),
                };
                let seen = shared.lock().unwrap().live.seq;
                // La imagen solo se decodifica cuando cambió.
                let frame = (live.seq != seen)
                    .then(|| v["image"]["data"].as_str())
                    .flatten()
                    .and_then(|data| {
                        use base64::Engine;
                        base64::engine::general_purpose::STANDARD.decode(data).ok()
                    })
                    .and_then(|bytes| crate::a2ui::images::decode(&bytes).ok());
                let mut g = shared.lock().unwrap();
                g.live = live;
                if frame.is_some() {
                    g.frame = frame;
                }
            }
            busy.store(false, Ordering::SeqCst);
        });
    }
}

fn post(s: &mut State, path: &'static str, notice: &'static str) {
    if let Some(conn) = s.settings.conn.clone() {
        s.browser.remote.call(&conn, "POST", path, None, Some(notice));
        s.browser.last = None;
    }
}

fn small_button(key: &'static str, label: &str, fill: rune::Color, fg: rune::Color, press: impl Fn(&mut State) + 'static) -> El {
    row()
        .key(key)
        .px(14.0)
        .py(7.0)
        .radius(8.0)
        .fill(fill)
        .center()
        .child(text(label.to_string()).font(TextStyle::new(12.5, 700.0)).color(fg))
        .tap(press)
}

fn preview(b: &Browser, key: &'static str, width: f32) -> El {
    if b.has_frame {
        rune::el()
            .key(key)
            .w(width)
            .radius(8.0)
            .border(1.0, th::border_base())
            .pixels_fit(&b.pixels, rune::SurfaceFit::Fit)
    } else {
        col()
            .key(key)
            .w(width)
            .h(width * 0.56)
            .radius(8.0)
            .fill(th::glass_strong())
            .center()
            .child(text("Sin vista todavía").font(type_::LABEL).color(th::text_muted()))
    }
}

/// La franja de arriba mientras el agente navega: miniatura, página y última acción.
pub fn banner(s: &State) -> Option<El> {
    let b = &s.browser;
    if !b.live.active || b.live.stopped {
        return None;
    }
    let title = if b.live.title.is_empty() { b.live.url.clone() } else { b.live.title.clone() };
    Some(
        row()
            .key("browser/banner")
            .w_full()
            .gap(12.0)
            .center_y()
            .flex_wrap()
            .px(16.0)
            .py(8.0)
            .fill(th::blue().alpha(0.14))
            .border(1.0, th::blue().alpha(0.5))
            .child(preview(b, "browser/banner/preview", 150.0))
            .child(
                col()
                    .gap(2.0)
                    .grow(1.0)
                    .shrink()
                    .child(row().gap(8.0).center_y().child(chip("NAVEGANDO", th::blue())).child(text(b.live.action.clone()).font(TextStyle::new(13.0, 700.0)).color(th::foreground()).wrap()))
                    .child(text(title).font(type_::LABEL).color(th::foreground()).wrap())
                    .child(text(b.live.url.clone()).font(mono(10.5, 0.2)).color(th::muted_foreground()).wrap()),
            )
            .child(small_button("browser/banner/show", "Ver la ventana", th::glass_strong(), th::foreground(), |s: &mut State| post(s, "/api/browser/open", "Ventana al frente")))
            .child(small_button("browser/banner/stop", "Parar", th::red(), rune::Color::WHITE, |s: &mut State| post(s, "/api/browser/stop", "Detenido: el agente no hará nada más en el navegador"))),
    )
}

fn section_title(t: &str) -> El {
    row()
        .gap(8.0)
        .center_y()
        .child(text("⬢").font(TextStyle::new(10.0, 700.0)).color(th::amber()))
        .child(text(t.to_uppercase()).font(mono(11.0, 2.0)).color(th::amber()))
}
fn hint(t: &str) -> El {
    text(t.to_string()).font(TextStyle::new(11.0, 400.0)).color(th::text_muted()).wrap()
}
fn card(key: &'static str, title: &str, body: El) -> El {
    cardx().key(key).w_full().padding(20.0).gap(12.0).child(section_title(title)).child(body)
}
fn choices(prefix: &'static str, current: u64, values: &[u64], unit: &'static str, set: fn(&mut State, u64)) -> El {
    let mut r = row().gap(8.0).flex_wrap();
    for v in values.iter().copied() {
        r = r.child(pill(format!("{v}{unit}"), format!("{prefix}/{v}"), current == v, move |s: &mut State| set(s, v)));
    }
    r
}

/// Los navegadores instalados, para elegir; «Automático» toma el primero (Brave, Chrome, Chromium, Edge).
fn kinds(b: &Browser) -> El {
    let available = b.remote.shown.value["available"].as_array().cloned().unwrap_or_default();
    let mut r = row().gap(8.0).flex_wrap().child(pill(
        "AUTOMÁTICO".to_string(),
        "browser/kind/auto".to_string(),
        b.kind == "auto",
        |s: &mut State| s.browser.kind = "auto".into(),
    ));
    for found in &available {
        let kind = found["kind"].as_str().unwrap_or_default().to_string();
        let label = format!(
            "{}{}",
            found["name"].as_str().unwrap_or(&kind),
            if found["how"] == "flatpak" { " · Flatpak" } else { "" }
        );
        let chosen = b.kind == kind;
        let key = format!("browser/kind/{kind}");
        r = r.child(pill(label, key, chosen, move |s: &mut State| s.browser.kind = kind.clone()));
    }
    let mut body = col().w_full().gap(8.0).child(r);
    if available.is_empty() && b.remote.shown.loaded {
        body = body.child(text("No encontré Brave, Chrome, Chromium ni Edge en este equipo. Instala uno para usar esta función.").font(type_::LABEL).color(th::amber()).wrap());
    } else if b.kind != "auto" && b.remote.shown.loaded && !available.iter().any(|a| a["kind"] == b.kind.as_str()) {
        body = body.child(text("Ese navegador no está instalado en este equipo.").font(type_::LABEL).color(th::amber()).wrap());
    }
    body.child(hint("Hive abre su propia ventana con un perfil aparte: tus pestañas, contraseñas y sesiones de siempre no se tocan. Inicia sesión en esa ventana solo en lo que quieras que el agente use."))
}

pub fn page(s: &State) -> El {
    let b = &s.browser;
    let shown = &b.remote.shown;
    let stopped = b.live.stopped || shown.value["live"]["stopped"] == json!(true);
    let (tone, label) = if !shown.loaded {
        (th::muted_foreground(), "CARGANDO")
    } else if stopped {
        (th::red(), "DETENIDO")
    } else if b.enabled {
        (th::green(), if b.live.active { "NAVEGANDO" } else { "LISTO" })
    } else {
        (th::text_muted(), "APAGADO")
    };
    let mut banner = col().w_full().gap(6.0);
    if let Some(e) = &shown.error {
        banner = banner.child(text(e.clone()).font(type_::LABEL).color(th::red()).wrap());
    }
    if let Some(n) = &shown.notice {
        banner = banner.child(text(n.clone()).font(type_::LABEL).color(th::green()).wrap());
    }
    let status = row().w_full().gap(12.0).center_y().flex_wrap()
        .child(icon_box(&icons::GLOBE, tone, 40.0))
        .child(col().gap(3.0).grow(1.0).shrink()
            .child(row().w_full().flex_wrap().gap(8.0).center_y().child(text("Navegador").font(TextStyle::new(15.0, 700.0)).color(th::foreground())).child(chip(label, tone)))
            .child(text(if b.live.action.is_empty() { "Todavía no ha hecho nada en esta sesión.".to_string() } else { format!("Último paso: {}", b.live.action) }).font(type_::LABEL).color(th::muted_foreground()).wrap()));
    let controls = row().w_full().gap(10.0).flex_wrap().center_y()
        .child(small_button("browser/stop", "PARAR YA", th::red(), rune::Color::WHITE, |s: &mut State| post(s, "/api/browser/stop", "Detenido: el agente no hará nada más en el navegador")))
        .children(stopped.then(|| small_button("browser/resume", "Reanudar", th::glass_strong(), th::foreground(), |s: &mut State| post(s, "/api/browser/resume", "Reanudado"))))
        .child(small_button("browser/open", "Abrir el navegador", th::glass_strong(), th::foreground(), |s: &mut State| post(s, "/api/browser/open", "Ventana al frente")))
        .child(small_button("browser/login", "Iniciar sesión en tus cuentas", th::glass_strong(), th::foreground(), |s: &mut State| post(s, "/api/browser/login", "Ventana abierta sin control del agente: inicia sesión en Google y en lo que necesites, y ciérrala al terminar")));
    let login_hint = hint("Google no deja iniciar sesión mientras el agente controla la ventana. «Iniciar sesión en tus cuentas» la cierra y la abre normal, con el mismo perfil de Hive: entra en tus cuentas y ciérrala. La próxima vez que el agente navegue seguirás dentro. Mientras esa ventana esté abierta, el agente no puede usar el navegador.");
    let live = col().w_full().gap(8.0)
        .child(preview(b, "browser/preview", 560.0))
        .children((!b.live.url.is_empty()).then(|| text(b.live.url.clone()).font(mono(10.5, 0.2)).color(th::muted_foreground()).wrap()));
    let content = col().w_full().gap(16.0)
        .child(header("Navegador", "Tu", "navegador", "El coordinador navega en una ventana de Brave o Chrome que ves en tu pantalla. Apagado por defecto; las acciones que cambian una página piden tu aprobación una vez por conversación.", Some(row().key("browser/refresh").gap(8.0).center_y().px(14.0).py(9.0).radius(10.0).fill(th::glass_strong()).border(1.0, th::border_base()).child(rune::icon(&icons::REFRESH, 13.0).color(th::muted_foreground())).child(text("ACTUALIZAR").font(mono(10.5, 1.2)).color(th::foreground())).tap(|s: &mut State| if let Some(conn) = s.settings.conn.clone() { s.browser.load(&conn) }))))
        .child(banner)
        .child(cardx().key("browser/status").w_full().padding(20.0).gap(14.0).child(status).child(controls).child(login_hint))
        .child(card("browser/card-live", "En vivo", live))
        .child(card("browser/card-enable", "Permiso", row().w_full().gap(12.0).center_y().justify_between()
            .child(col().gap(3.0).shrink().grow(1.0).child(text("Permitir que el agente use el navegador").font(TextStyle::new(13.0, 600.0)).color(th::foreground())).child(hint("Leer páginas no pide permiso; abrir, hacer clic y escribir sí, una vez por conversación.")))
            .child(switch("browser/enabled".into(), b.enabled, |s: &mut State| s.browser.enabled = !s.browser.enabled))))
        .child(card("browser/card-kind", "Qué navegador", kinds(b)))
        .child(card("browser/card-hosts", "Dominios permitidos", col().w_full().gap(8.0)
            .child(field(&b.hosts, "browser/hosts".into(), "vacío: cualquiera · ejemplo.com, wikipedia.org", |s: &mut State| &mut s.browser.hosts))
            .child(hint("Si pones alguno, el agente solo abre esos sitios (y sus subdominios); si una página lo lleva a otro, la cierra."))))
        .child(card("browser/card-limits", "Límites", col().w_full().gap(10.0)
            .child(text("Acciones por conversación").font(type_::LABEL).color(th::muted_foreground()))
            .child(choices("browser/actions", b.max_actions, &[50, 200, 1000], "", |s, v| s.browser.max_actions = v))
            .child(text("La aprobación vale").font(type_::LABEL).color(th::muted_foreground()))
            .child(choices("browser/minutes", b.minutes, &[5, 10, 30], " min", |s, v| s.browser.minutes = v))))
        .child(row().gap(10.0).center_y()
            .child(small_button("browser/save", if b.remote.working() { "Guardando…" } else { "Guardar" }, if b.dirty() { th::amber() } else { th::glass_strong() }, if b.dirty() { th::on_amber() } else { th::muted_foreground() }, |s: &mut State| if let Some(conn) = s.settings.conn.clone() { let body = s.browser.body(); s.browser.remote.call(&conn, "PUT", "/api/browser", Some(body), Some("Guardado")) }))
            .children(b.dirty().then(|| text("Cambios sin guardar").font(type_::LABEL).color(th::amber()))));
    col().w_full().grow(1.0).min_h(0.0).child(
        col().w_full().padding(28.0).gap(20.0).child(content).scroll(rune::ScrollSpec { stick_bottom: false }).grow(1.0).min_h(0.0),
    )
}
