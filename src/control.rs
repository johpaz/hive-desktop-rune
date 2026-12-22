//! «Hive tiene el control de tu PC»: quién maneja el ratón y el teclado, visto desde cualquier pantalla.
//!
//! Lee `GET /api/computer/control` cada segundo (cada pocos si nadie tiene el control). Cuando el agente
//! actúa, una franja fija arriba lo dice con «Tomar el control» y «Parar»; cuando la persona lo tomó (con
//! el botón o porque usó el ratón o el teclado, y entonces el gateway pausa solo al agente), dice «Tienes
//! el control» con «Devolver el control». En Linux lo mismo va en una notificación del sistema que no se
//! va sola y tiene esos botones, para verlo aunque Hive esté detrás de otras ventanas.
use crate::State;
use crate::settings::api::{Conn, request};
use crate::settings::view::chip;
use crate::ui::{Tap, text, theme as th};
use rune::tok::{TextStyle, type_};
use rune::{El, row};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Con alguien al mando se mira cada segundo; si no, con menos prisa.
const POLL_ACTIVE: Duration = Duration::from_secs(1);
const POLL_IDLE: Duration = Duration::from_secs(3);

/// Quién tiene el control, tal como lo dice el gateway.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    /// `agent`, `person` o vacío (nadie).
    pub holder: String,
    /// Con `person`: `manual` (pulsó el botón) o `auto` (usó el ratón o el teclado).
    pub reason: String,
    pub last_action: String,
    pub error: Option<String>,
}

impl Shown {
    fn parse(v: &Value) -> Self {
        let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
        let holder = s("holder");
        Self {
            holder: if holder == "none" { String::new() } else { holder },
            reason: s("reason"),
            last_action: s("last_action"),
            error: None,
        }
    }
}

#[derive(Default)]
pub struct Control {
    data: Arc<Mutex<Shown>>,
    pub shown: Shown,
    busy: Arc<AtomicBool>,
    last: Option<Instant>,
    #[cfg(all(target_os = "linux", not(test)))]
    notifier: Option<notify::Notifier>,
    /// Los servidores falsos de las pruebas cuentan sus peticiones: solo las pruebas de esta franja sondean.
    #[cfg(test)]
    pub poll_in_tests: bool,
}

impl Control {
    /// Pide el estado si toca. Sin sesión no hace nada.
    pub fn tick(&mut self, conn: Option<&Conn>) {
        let Some(conn) = conn else { return };
        #[cfg(test)]
        if !self.poll_in_tests {
            return;
        }
        let every = if self.shown.holder.is_empty() {
            POLL_IDLE
        } else {
            POLL_ACTIVE
        };
        if self.last.is_some_and(|t| t.elapsed() < every) {
            return;
        }
        self.last = Some(Instant::now());
        self.send(conn, "GET", "/api/computer/control");
        #[cfg(all(target_os = "linux", not(test)))]
        for action in self.notifier.as_ref().map(|n| n.take_actions()).unwrap_or_default() {
            match action.as_str() {
                "take" => self.send(conn, "POST", "/api/computer/take"),
                "give" => self.send(conn, "POST", "/api/computer/give"),
                "stop" => self.send(conn, "POST", "/api/computer/stop"),
                _ => {}
            }
        }
    }

    /// Una petición a la vez; la respuesta (el estado de control) reemplaza lo mostrado.
    pub fn send(&self, conn: &Conn, method: &'static str, path: &'static str) {
        if self.busy.swap(true, Ordering::SeqCst) {
            return;
        }
        let (conn, data, busy) = (conn.clone(), self.data.clone(), self.busy.clone());
        std::thread::spawn(move || {
            let r = request(&conn, method, path, None);
            {
                let mut d = data.lock().unwrap();
                match r {
                    // «Parar» responde con el estado general, no con el de control: se relee después.
                    Ok(v) if v.get("holder").is_some() => *d = Shown::parse(&v),
                    Ok(_) => {}
                    Err(e) => d.error = Some(e.to_string()),
                }
            }
            busy.store(false, Ordering::SeqCst);
        });
    }

    /// Copia lo que dejó el hilo y pone al día la notificación. Devuelve si algo cambió.
    pub fn sync(&mut self) -> bool {
        let now = self.data.lock().unwrap().clone();
        if now == self.shown {
            return false;
        }
        self.shown = now;
        #[cfg(all(target_os = "linux", not(test)))]
        {
            if self.notifier.is_none() && !self.shown.holder.is_empty() {
                self.notifier = notify::Notifier::start();
            }
            if let Some(n) = &self.notifier {
                n.show(&self.shown);
            }
        }
        true
    }
}

fn action_button(key: &'static str, label: &str, fill: rune::Color, fg: rune::Color, path: &'static str) -> El {
    row()
        .key(key)
        .px(14.0)
        .py(7.0)
        .radius(8.0)
        .fill(fill)
        .center()
        .child(text(label.to_string()).font(TextStyle::new(12.5, 700.0)).color(fg))
        .tap(move |s: &mut State| {
            if let Some(conn) = s.settings.conn.clone() {
                s.control.send(&conn, "POST", path);
                // Que el cambio se vea ya, sin esperar al siguiente sondeo.
                s.control.last = None;
            }
        })
}

/// La franja de arriba, en todas las pantallas, mientras alguien tenga el control.
pub fn banner(s: &State) -> Option<El> {
    let c = &s.control.shown;
    let (tone, title, detail) = match c.holder.as_str() {
        "agent" => (
            th::red(),
            "Hive tiene el control de tu PC",
            "Está usando el ratón y el teclado. Si los tocas, se pausa solo.".to_string(),
        ),
        "person" => (
            th::green(),
            "Tienes el control",
            if c.reason == "auto" {
                "Hive se pausó porque usaste el ratón o el teclado. Espera hasta que se lo devuelvas.".to_string()
            } else {
                "Hive está en pausa y espera hasta que se lo devuelvas.".to_string()
            },
        ),
        _ => return None,
    };
    let mut bar = row()
        .key("control/banner")
        .w_full()
        .gap(12.0)
        .center_y()
        .flex_wrap()
        .px(16.0)
        .py(8.0)
        .fill(tone.alpha(0.18))
        .border(1.0, tone.alpha(0.6))
        .child(chip(if c.holder == "agent" { "HIVE" } else { "TÚ" }, tone))
        .child(
            rune::col()
                .gap(2.0)
                .grow(1.0)
                .shrink()
                .child(text(title).font(TextStyle::new(13.5, 700.0)).color(th::foreground()))
                .child(text(detail).font(type_::LABEL).color(th::muted_foreground()).wrap()),
        );
    bar = if c.holder == "agent" {
        bar.child(action_button("control/take", "Tomar el control", th::foreground(), th::background(), "/api/computer/take"))
    } else {
        bar.child(action_button("control/give", "Devolver el control", th::green(), rune::Color::WHITE, "/api/computer/give"))
    };
    Some(bar.child(action_button("control/stop", "Parar", th::red(), rune::Color::WHITE, "/api/computer/stop")))
}

/// La notificación del sistema (freedesktop), con botones, en un hilo propio que escucha los clics.
#[cfg(all(target_os = "linux", not(test)))]
mod notify {
    use super::Shown;
    use dbus::arg::{PropMap, Variant};
    use dbus::blocking::Connection;
    use dbus::message::MatchRule;
    use std::sync::mpsc::{Sender, channel};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    const DEST: &str = "org.freedesktop.Notifications";
    const PATH: &str = "/org/freedesktop/Notifications";

    pub struct Notifier {
        to_thread: Sender<Shown>,
        /// Botones pulsados (`take`, `give`, `stop`), que la app convierte en peticiones al gateway.
        actions: Arc<Mutex<Vec<String>>>,
    }

    impl Notifier {
        /// `None` si no hay bus de sesión o servidor de notificaciones: queda la franja de la app.
        pub fn start() -> Option<Self> {
            let conn = Connection::new_session().ok()?;
            let (to_thread, from_app) = channel::<Shown>();
            let actions: Arc<Mutex<Vec<String>>> = Arc::default();
            let ours: Arc<Mutex<u32>> = Arc::default();
            let (pressed, ours_in_signal) = (actions.clone(), ours.clone());
            conn.add_match(
                MatchRule::new_signal(DEST, "ActionInvoked"),
                move |(id, key): (u32, String), _, _| {
                    if id != 0 && id == *ours_in_signal.lock().unwrap() {
                        pressed.lock().unwrap().push(key);
                    }
                    true
                },
            )
            .ok()?;
            std::thread::spawn(move || {
                loop {
                    let _ = conn.process(Duration::from_millis(200));
                    match from_app.try_recv() {
                        Ok(shown) => {
                            let mut id = ours.lock().unwrap();
                            *id = update(&conn, *id, &shown);
                        }
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
                        Err(std::sync::mpsc::TryRecvError::Empty) => {}
                    }
                }
            });
            Some(Self { to_thread, actions })
        }

        pub fn show(&self, shown: &Shown) {
            let _ = self.to_thread.send(shown.clone());
        }

        pub fn take_actions(&self) -> Vec<String> {
            std::mem::take(&mut *self.actions.lock().unwrap())
        }
    }

    /// Muestra, reemplaza o cierra la notificación; devuelve su id (0: ninguna).
    fn update(conn: &Connection, id: u32, shown: &Shown) -> u32 {
        let proxy = conn.with_proxy(DEST, PATH, Duration::from_secs(2));
        let (summary, body, actions): (&str, &str, Vec<&str>) = match shown.holder.as_str() {
            "agent" => (
                "Hive tiene el control de tu PC",
                "Está usando el ratón y el teclado. Si los tocas, se pausa solo.",
                vec!["take", "Tomar el control", "stop", "Parar"],
            ),
            "person" => (
                "Tienes el control",
                "Hive está en pausa y espera hasta que se lo devuelvas.",
                vec!["give", "Devolver el control", "stop", "Parar"],
            ),
            _ => {
                if id != 0 {
                    let _: Result<(), _> =
                        proxy.method_call(DEST, "CloseNotification", (id,));
                }
                return 0;
            }
        };
        let mut hints = PropMap::new();
        // Crítica: no se va sola. Residente: sigue tras pulsar un botón, hasta que cambie el estado.
        hints.insert("urgency".into(), Variant(Box::new(2u8)));
        hints.insert("resident".into(), Variant(Box::new(true)));
        let reply: Result<(u32,), _> = proxy.method_call(
            DEST,
            "Notify",
            ("Hive", id, "input-mouse", summary, body, actions, hints, 0i32),
        );
        reply.map(|(new,)| new).unwrap_or(id)
    }
}
