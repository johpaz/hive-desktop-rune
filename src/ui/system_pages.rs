//! Las páginas del sistema, con el diseño de la web: Dashboard (el centro de control), Ética, Perfil,
//! Pantalla y audio, y Actualizaciones. Los datos vienen de `system` y de `audio_prefs`.

use crate::ui::Tap;
use crate::ui::text;
use hive_media::{AudioDevice, Capture, Direction};
use rune::tok::{TextStyle, radius, type_};
use rune::{Color, El, LineCap, Shape, TextEdit, col, row};

use super::{icons, theme as th};
use crate::State;
use crate::office::model::{DeskState, derive};
use crate::settings::view::{cardx, chip, field, grid, header, icon_box, mono, pill, short};
use crate::system::{describe_reason, hour_label};

// ─── estado de las páginas ───────────────────────────────────────────────────

/// El formulario del perfil: se rellena con el usuario del servidor y se edita con «Editar».
#[derive(Default)]
pub struct ProfileForm {
    pub name: TextEdit,
    pub occupation: TextEdit,
    pub email: TextEdit,
    pub language: TextEdit,
    pub timezone: TextEdit,
    pub notes: TextEdit,
    pub editing: bool,
    /// El usuario con el que se rellenó (para no pisar lo escrito en cada lectura).
    pub filled_for: Option<crate::system::User>,
}

impl ProfileForm {
    pub fn fill(&mut self, u: &crate::system::User) {
        self.name = TextEdit::new(u.name.clone());
        self.occupation = TextEdit::new(u.occupation.clone());
        self.email = TextEdit::new(u.email.clone());
        self.language = TextEdit::new(u.language.clone());
        self.timezone = TextEdit::new(u.timezone.clone());
        self.notes = TextEdit::new(u.notes.clone());
        self.filled_for = Some(u.clone());
    }

    /// Rellena el formulario cuando llega un usuario distinto o cambiado, salvo que se esté editando.
    pub fn follow(&mut self, user: Option<&crate::system::User>) {
        if let Some(u) = user
            && !self.editing
            && self.filled_for.as_ref() != Some(u)
        {
            self.fill(u);
        }
    }
}

/// Una prueba de micrófono en curso: abre la captura unos segundos y mide el nivel.
pub struct MicTest {
    _capture: Capture,
    started: std::time::Instant,
}

#[derive(Default)]
pub struct AudioUi {
    pub inputs: Vec<AudioDevice>,
    pub outputs: Vec<AudioDevice>,
    pub prefs: crate::audio_prefs::Prefs,
    /// Cámaras del sistema que de verdad entregan imagen.
    pub cameras: Vec<hive_media::CameraDevice>,
    /// Lista desplegada: 0 = ninguna, 1 = micrófono, 2 = salida, 3 = cámara.
    pub open: u8,
    /// Qué aparato cambió la persona y aún no se ha aplicado a la llamada en curso (1, 2 o 3).
    pub changed: Option<u8>,
    pub mic_test: Option<MicTest>,
    /// Pico del micrófono durante la prueba, de 0 a 1 (`None` = sin probar).
    pub mic_peak: Option<f32>,
    pub message: Option<String>,
}

const MIC_TEST_SECS: u64 = 3;

/// La entrada `default_*` que PipeWire publica repite la opción «Predeterminado del sistema»: se quita.
pub fn without_system_default(list: Vec<AudioDevice>) -> Vec<AudioDevice> {
    list.into_iter()
        .filter(|d| !d.id.ends_with("_default"))
        .collect()
}

impl AudioUi {
    /// Lee los aparatos del sistema y la elección guardada.
    pub fn load(&mut self) {
        self.inputs =
            without_system_default(crate::voice::devices(Direction::Input).unwrap_or_default());
        self.outputs =
            without_system_default(crate::voice::devices(Direction::Output).unwrap_or_default());
        self.cameras = hive_media::list_cameras().unwrap_or_default();
        self.prefs = crate::audio_prefs::load();
        self.open = 0;
        self.changed = None;
    }

    pub fn choose(&mut self, input: bool, id: Option<String>) {
        if input {
            self.prefs.input = id;
        } else {
            self.prefs.output = id;
        }
        crate::audio_prefs::save(&self.prefs);
        self.open = 0;
        self.changed = Some(if input { 1 } else { 2 });
    }

    pub fn choose_camera(&mut self, id: Option<String>) {
        self.prefs.camera = id;
        crate::audio_prefs::save(&self.prefs);
        self.open = 0;
        self.changed = Some(3);
    }

    pub fn start_mic_test(&mut self) {
        self.mic_peak = Some(0.0);
        self.message = None;
        match Capture::start(self.prefs.input.as_deref(), None, |_| {}) {
            Ok(c) => {
                self.mic_test = Some(MicTest {
                    _capture: c,
                    started: std::time::Instant::now(),
                })
            }
            Err(e) => {
                self.mic_peak = None;
                self.message = Some(e.message);
            }
        }
    }

    /// Avanza la prueba del micrófono; devuelve si la vista debe repintarse.
    pub fn tick(&mut self) -> bool {
        let Some(t) = &self.mic_test else {
            return false;
        };
        let level = t._capture.level();
        self.mic_peak = Some(self.mic_peak.unwrap_or(0.0).max(level));
        if t.started.elapsed().as_secs() >= MIC_TEST_SECS {
            self.mic_test = None; // se suelta el micrófono al terminar
        }
        true
    }

    /// Suena el tono de prueba por la salida elegida, en un hilo.
    pub fn play_test(&self) {
        let out = self.prefs.output.clone();
        std::thread::spawn(move || {
            if let Ok(p) = hive_media::Player::start(out.as_deref(), None) {
                p.enqueue(&crate::voice::test_tone());
                std::thread::sleep(std::time::Duration::from_millis(600));
            }
        });
    }
}

// ─── piezas ──────────────────────────────────────────────────────────────────

fn label(t: &str) -> El {
    text(t.to_uppercase())
        .font(mono(9.5, 1.6))
        .color(th::muted_foreground())
}

fn page(content: El) -> El {
    col().w_full().grow(1.0).min_h(0.0).child(
        col()
            .w_full()
            .padding(28.0)
            .gap(20.0)
            .child(content)
            .scroll(rune::ScrollSpec {
                stick_bottom: false,
            })
            .grow(1.0)
            .min_h(0.0),
    )
}

fn meter(frac: f32, tone: Color) -> El {
    let f = frac.clamp(0.0, 1.0);
    row()
        .w_full()
        .h(6.0)
        .radius(3.0)
        .fill(th::muted())
        .children((f > 0.0).then(|| col().grow(f.max(0.02)).h(6.0).radius(3.0).fill(tone)))
        .children((f < 1.0).then(|| col().grow((1.0 - f).max(0.0001)).h(6.0)))
}

fn banner(s: &State) -> El {
    let d = &s.sys.shown;
    let mut b = col().w_full().gap(6.0);
    if let Some(e) = &d.error {
        b = b.child(text(e.clone()).font(type_::LABEL).color(th::red()).wrap());
    }
    if let Some(n) = &d.notice {
        b = b.child(text(n.clone()).font(type_::LABEL).color(th::green()).wrap());
    }
    b
}

// ─── Dashboard ───────────────────────────────────────────────────────────────

/// Cuántos especialistas hay en cada estado, a partir de los agentes y del grafo en vivo (como el Dashboard de la web).
pub fn swarm_counts(s: &State) -> (usize, usize, usize, usize) {
    let (_, desks) = derive(dashboard_agents(s), &s.office.graph.nodes);
    let n = |f: &dyn Fn(DeskState) -> bool| desks.iter().filter(|d| f(d.state)).count();
    (
        n(&|x| x == DeskState::Idle),
        n(&|x| matches!(x, DeskState::Thinking | DeskState::ToolCall)),
        n(&|x| x == DeskState::Stuck),
        n(&|x| matches!(x, DeskState::Disabled | DeskState::Archived)),
    )
}

fn dashboard_agents(s: &State) -> &[crate::settings::api::Agent] {
    if crate::chat_only(s) {
        &s.office.agents
    } else {
        &s.settings.shown.agents
    }
}

fn stat_card(name: &str, value: String, icon: &'static rune::Icon, tone: Color, trend: &str) -> El {
    cardx()
        .w(236.0)
        .min_w(220.0)
        .grow(1.0)
        .padding(22.0)
        .gap(14.0)
        .border(1.0, th::blue().alpha(0.2))
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    text(name.to_uppercase())
                        .font(mono(11.0, 2.0))
                        .color(th::blue()),
                )
                .child(
                    row()
                        .size(32.0, 32.0)
                        .radius(8.0)
                        .center()
                        .fill(th::glass_strong())
                        .border(1.0, th::border_subtle())
                        .child(rune::icon(icon, 15.0).color(tone)),
                ),
        )
        .child(
            text(value)
                .font(TextStyle::new(32.0, 900.0))
                .color(th::foreground()),
        )
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(
                    text("↗")
                        .font(TextStyle::new(10.0, 700.0))
                        .color(th::green()),
                )
                .child(
                    text(trend.to_uppercase())
                        .font(mono(9.5, 1.4))
                        .color(th::text_muted()),
                ),
        )
}

fn metric(
    icon: &'static rune::Icon,
    name: &str,
    value: String,
    tone: Color,
    frac: f32,
    note: String,
) -> El {
    col()
        .w(190.0)
        .min_w(170.0)
        .grow(1.0)
        .padding(14.0)
        .gap(10.0)
        .radius(10.0)
        .fill(th::glass())
        .border(1.0, th::border_base())
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(rune::icon(icon, 14.0).color(tone))
                .child(
                    text(name)
                        .font(TextStyle::new(11.5, 400.0))
                        .color(th::muted_foreground()),
                ),
        )
        .child(
            text(value)
                .font(TextStyle::new(17.0, 700.0).mono())
                .color(tone),
        )
        .child(meter(frac, tone))
        .child(
            text(note)
                .font(TextStyle::new(11.5, 400.0))
                .color(th::muted_foreground())
                .wrap(),
        )
}

fn fmt_tokens(n: u64) -> String {
    crate::office::hud::format_token_count(n as f64)
}

fn money(v: f64) -> String {
    if v <= 0.0 {
        "$0.00".into()
    } else if v < 0.01 {
        format!("${v:.4}")
    } else {
        format!("${v:.2}")
    }
}

/// El gráfico de actividad: un área azul bajo una línea, estirada al ancho de la tarjeta.
fn activity_chart(data: &[(String, u64)]) -> El {
    if data.is_empty() {
        return col().w_full().h(200.0).center().child(
            text(crate::i18n::t("dashboard.loading_activity"))
                .font(type_::BODY)
                .color(th::text_muted()),
        );
    }
    let max = data.iter().map(|d| d.1).max().unwrap_or(1).max(1) as f32;
    let n = data.len();
    let (w, h) = (1000.0f32, 200.0f32);
    let pt = |i: usize, c: u64| {
        [
            if n > 1 {
                i as f32 / (n - 1) as f32 * w
            } else {
                w / 2.0
            },
            h - 8.0 - (c as f32 / max) * (h - 24.0),
        ]
    };
    let line: Vec<[f32; 2]> = data.iter().enumerate().map(|(i, d)| pt(i, d.1)).collect();
    let mut area = line.clone();
    area.push([line.last().map_or(w, |p| p[0]), h]);
    area.push([line[0][0], h]);
    let grid_color = if th::is_light() {
        Color::BLACK.alpha(0.06)
    } else {
        Color::WHITE.alpha(0.05)
    };
    let mut shape = Shape::new().view_box(w, h);
    for k in 0..4 {
        let y = 8.0 + k as f32 * (h - 16.0) / 3.0;
        shape = shape.line([0.0, y], [w, y], 1.0, LineCap::Butt, grid_color);
    }
    shape = shape
        .fill(area, th::blue().alpha(0.14))
        .stroke(line, 3.0, th::blue());
    let labels = row()
        .w_full()
        .justify_between()
        .child(
            text(hour_label(&data[0].0))
                .font(mono(9.5, 0.6))
                .color(th::text_muted()),
        )
        .child(
            text(hour_label(&data[n / 2].0))
                .font(mono(9.5, 0.6))
                .color(th::text_muted()),
        )
        .child(
            text(hour_label(&data[n - 1].0))
                .font(mono(9.5, 0.6))
                .color(th::text_muted()),
        );
    col()
        .w_full()
        .gap(6.0)
        .child(rune::canvas(shape).w_full().h(h))
        .child(labels)
}

fn health_bar(name: &str, n: usize, total: usize, tone: Color) -> El {
    let f = if total == 0 {
        0.0
    } else {
        n as f32 / total as f32
    };
    row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(
            text(name.to_uppercase())
                .font(mono(10.0, 0.8))
                .color(th::muted_foreground())
                .w(96.0),
        )
        .child(col().grow(1.0).child(meter(f, tone)))
        .child(
            text(n.to_string())
                .font(TextStyle::new(12.0, 700.0).mono())
                .color(th::foreground())
                .w(24.0),
        )
}

pub fn dashboard(s: &State) -> El {
    let d = &s.sys.shown;
    let stats = d.stats.clone().unwrap_or_default();
    let rust = stats.runtime == "rust" || crate::chat_only(s);
    let measured = !rust || stats.process_metrics_available;
    let online = s.chat_ready;
    let (idle, working, stuck, disabled) = swarm_counts(s);
    let agents = dashboard_agents(s).len();
    let last_hour = d.activity.last().map_or(0, |a| a.1);
    let total_msgs: u64 = d.activity.iter().map(|a| a.1).sum();

    // Cabecera: logo, título y el estado y la versión a la derecha.
    let compact = s.content_width() < 420.0;
    let version = match &d.version {
        Some(v) => (if compact { col() } else { row() })
            .gap(10.0)
            .center_y()
            .child(if v.status == "local" {
                chip(crate::i18n::t("dashboard.local_version"), th::blue())
            } else if v.up_to_date() {
                chip(crate::i18n::t("dashboard.updated"), th::green())
            } else {
                chip(
                    &crate::i18n::tf("dashboard.available_version", &[("version", &v.latest)]),
                    th::amber(),
                )
            })
            .child(
                text(format!(
                    "v{} · {}",
                    v.current,
                    if v.installation == "binary" {
                        crate::i18n::t("dashboard.binary")
                    } else {
                        v.installation.as_str()
                    }
                ))
                .font(TextStyle::new(11.5, 400.0).mono())
                .color(th::muted_foreground()),
            ),
        None => row().child(text("—").font(type_::BODY).color(th::text_muted())),
    };
    let head =
        row()
            .w_full()
            .justify_between()
            .items_center()
            .gap(20.0)
            .flex_wrap()
            .child(
                row()
                    .shrink()
                    .gap(16.0)
                    .center_y()
                    .children((!compact).then(|| {
                        row()
                            .size(96.0, 96.0)
                            .radius(16.0)
                            .center()
                            .fill(th::glass())
                            .border(1.0, th::border_base())
                            .child(
                                rune::el()
                                    .size(80.0, 80.0)
                                    .pixels_fit(&s.logo, rune::SurfaceFit::Fit),
                            )
                    }))
                    .child(
                        col()
                            .shrink()
                            .gap(6.0)
                            .child(
                                row()
                                    .gap(8.0)
                                    .center_y()
                                    .child(rune::el().size(6.0, 6.0).radius(3.0).fill(th::blue()))
                                    .child(
                                        text(crate::i18n::t("dashboard.eyebrow"))
                                            .font(mono(10.0, 2.0))
                                            .color(th::blue()),
                                    ),
                            )
                            .child(
                                row()
                                    .w_full()
                                    .gap(10.0)
                                    .flex_wrap()
                                    .child(
                                        text(crate::i18n::t("dashboard.title_pre"))
                                            .font(TextStyle::new(32.0, 800.0))
                                            .color(th::foreground()),
                                    )
                                    .child(
                                        text(crate::i18n::t("dashboard.title_accent"))
                                            .font(TextStyle::new(32.0, 800.0).italic())
                                            .color(th::blue()),
                                    ),
                            )
                            .child(
                                text(crate::i18n::t("dashboard.sub"))
                                    .font(type_::BODY.lh(20.0))
                                    .color(th::muted_foreground()),
                            ),
                    ),
            )
            .child(
                (if compact { col() } else { row() })
                    .gap(if compact { 10.0 } else { 22.0 })
                    .center_y()
                    .child(
                        col()
                            .gap(5.0)
                            .items_end()
                            .child(label(crate::i18n::t("dashboard.hive_status")))
                            .child(
                                row()
                                    .gap(7.0)
                                    .center_y()
                                    .child(rune::el().size(7.0, 7.0).radius(3.5).fill(if online {
                                        th::blue()
                                    } else {
                                        th::red()
                                    }))
                                    .child(
                                        text(if online {
                                            crate::i18n::t("common.online_caps")
                                        } else {
                                            crate::i18n::t("common.disconnected_caps")
                                        })
                                        .font(mono(10.0, 1.0))
                                        .color(if online { th::blue() } else { th::red() }),
                                    ),
                            ),
                    )
                    .children((!compact).then(|| col().w(1.0).h(40.0).fill(th::border_subtle())))
                    .child(
                        col()
                            .gap(5.0)
                            .items_end()
                            .child(label(crate::i18n::t("common.version")))
                            .child(version),
                    ),
            );

    let cards = grid()
        .child(stat_card(
            crate::i18n::t("dashboard.active_agents"),
            agents.to_string(),
            &icons::BOT,
            th::blue(),
            &crate::i18n::tf("dashboard.n_working", &[("count", &working.to_string())]),
        ))
        .child(stat_card(
            crate::i18n::t("dashboard.canvas_sessions"),
            stats.connections.to_string(),
            &icons::LAYERS,
            th::amber(),
            "Live",
        ))
        .child(stat_card(
            crate::i18n::t("dashboard.messages_1h"),
            last_hour.to_string(),
            &icons::ACTIVITY,
            th::green(),
            crate::i18n::t("dashboard.last_hour"),
        ));

    // Monitor del proceso.
    let monitor = cardx()
        .key("dash/monitor")
        .w_full()
        .padding(20.0)
        .gap(16.0)
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(rune::icon(&icons::ACTIVITY, 16.0).color(th::amber()))
                .child(
                    text(crate::i18n::t("dashboard.process_monitor"))
                        .font(TextStyle::new(15.0, 600.0))
                        .color(th::foreground()),
                ),
        )
        .child(
            grid()
                .child(metric(
                    &icons::ZAP,
                    crate::i18n::t("dashboard.process_cpu"),
                    if measured {
                        format!("{:.2}%", stats.cpu)
                    } else {
                        "—".into()
                    },
                    th::green(),
                    (stats.cpu / 100.0) as f32,
                    crate::i18n::tf("dashboard.cores", &[("count", &stats.cores.to_string())]),
                ))
                .child(metric(
                    &icons::CHAT,
                    crate::i18n::t("dashboard.recent_activity"),
                    stats.recent_messages.to_string(),
                    th::green(),
                    stats.recent_messages as f32 / 20.0,
                    crate::i18n::t("dashboard.messages_5min").into(),
                ))
                .child(metric(
                    &icons::HEXAGON,
                    crate::i18n::t("dashboard.memory_rss"),
                    if measured {
                        format!("{} MB", stats.rss.round())
                    } else {
                        "—".into()
                    },
                    th::green(),
                    (stats.rss / 1024.0) as f32,
                    if rust {
                        crate::i18n::t("dashboard.rust_gateway_process").into()
                    } else {
                        crate::i18n::tf(
                            "dashboard.heap_used",
                            &[("mb", &stats.heap_used.round().to_string())],
                        )
                    },
                ))
                .child(if rust {
                    metric(
                        &icons::CPU,
                        crate::i18n::t("dashboard.running_turns"),
                        stats.active_runs.to_string(),
                        th::blue(),
                        0.0,
                        crate::i18n::t("dashboard.active_chat_requests").into(),
                    )
                    .key("dash/native-runs")
                } else {
                    metric(
                        &icons::CPU,
                        crate::i18n::t("system.heap_js"),
                        format!("{} MB", stats.heap_used.round()),
                        th::blue(),
                        (stats.heap_used / (stats.heap_used + stats.external).max(1.0)) as f32,
                        crate::i18n::tf(
                            "system.external_mb",
                            &[("mb", &stats.external.round().to_string())],
                        ),
                    )
                })
                .child(metric(
                    &icons::NETWORK,
                    crate::i18n::t("dashboard.active_ws"),
                    stats.connections.to_string(),
                    th::purple(),
                    stats.connections as f32 / 10.0,
                    crate::i18n::t("dashboard.ws_connections").into(),
                )),
        );

    // Uso y costos de API (últimas 24 h).
    let usage = d.usage.clone().unwrap_or_default();
    let mut providers = col().w_full().gap(8.0);
    for (name, tokens, cost) in usage.providers.iter().take(6) {
        providers = providers.child(
            row()
                .w_full()
                .gap(if compact { 6.0 } else { 10.0 })
                .center_y()
                .child(
                    text(name.to_uppercase())
                        .font(mono(10.0, 0.8))
                        .color(th::muted_foreground())
                        .w(if compact { 84.0 } else { 110.0 }),
                )
                .children((!compact).then(|| {
                    col().grow(1.0).child(meter(
                        *tokens as f32 / usage.tokens.max(1) as f32,
                        th::blue(),
                    ))
                }))
                .child(
                    text(fmt_tokens(*tokens))
                        .font(TextStyle::new(11.5, 600.0).mono())
                        .color(th::foreground())
                        .w(if compact { 48.0 } else { 56.0 }),
                )
                .child(
                    text(money(*cost))
                        .font(TextStyle::new(11.5, 600.0).mono())
                        .color(th::amber())
                        .w(if compact { 60.0 } else { 68.0 }),
                ),
        );
    }
    let tile = |name: &str, value: String, tone: Color| {
        col()
            .grow(1.0)
            .w(138.0)
            .min_w(128.0)
            .px(12.0)
            .py(10.0)
            .gap(4.0)
            .child(label(name))
            .child(
                text(value)
                    .font(TextStyle::new(17.0, 700.0).mono())
                    .color(tone),
            )
    };
    let usage_card = cardx()
        .key("dash/usage")
        .w_full()
        .padding(20.0)
        .gap(14.0)
        .child(
            row()
                .shrink()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(
                    text("$")
                        .font(TextStyle::new(16.0, 800.0))
                        .color(th::amber()),
                )
                .child(
                    col()
                        .shrink()
                        .gap(1.0)
                        .child(
                            text(crate::i18n::t("dashboard.usage_title"))
                                .font(TextStyle::new(15.0, 600.0))
                                .color(th::foreground()),
                        )
                        .child(
                            text(crate::i18n::t("dashboard.usage_sub"))
                                .font(TextStyle::new(11.0, 400.0))
                                .color(th::text_muted()),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(0.0)
                .flex_wrap()
                .child(tile(
                    crate::i18n::t("dashboard.total_tokens"),
                    fmt_tokens(usage.tokens),
                    th::foreground(),
                ))
                .child(tile(
                    crate::i18n::t("dashboard.input"),
                    fmt_tokens(usage.input),
                    th::foreground(),
                ))
                .child(tile(
                    crate::i18n::t("dashboard.output"),
                    fmt_tokens(usage.output),
                    th::foreground(),
                ))
                .child(tile(
                    crate::i18n::t("dashboard.estimated_cost"),
                    money(usage.cost),
                    th::amber(),
                ))
                .child(tile(
                    crate::i18n::t("dashboard.toon_savings"),
                    fmt_tokens(usage.toon_saved_tokens),
                    th::green(),
                )),
        )
        .child(providers)
        .children(rust.then(|| {
            text(crate::i18n::t("dashboard.usage_confirmed"))
                .font(type_::LABEL)
                .color(th::text_muted())
                .wrap()
        }))
        .children(usage.cost_incomplete.then(|| {
            text(crate::i18n::t("dashboard.cost_incomplete"))
                .font(type_::LABEL)
                .color(th::amber())
                .wrap()
        }))
        .children(d.usage.as_ref().is_some_and(|u| u.tokens == 0).then(|| {
            text(crate::i18n::t("dashboard.no_usage"))
                .font(type_::LABEL)
                .color(th::muted_foreground())
        }));

    // Gráficos: actividad del enjambre y su salud.
    let total = idle + working + stuck + disabled;
    let activity = cardx()
        .key("dash/activity")
        .w(520.0_f32.min(s.content_width() - 56.0))
        .min_w(420.0_f32.min(s.content_width() - 56.0))
        .grow(2.0)
        .padding(20.0)
        .gap(14.0)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    col()
                        .gap(3.0)
                        .child(
                            text(crate::i18n::t("dashboard.swarm_activity_caps"))
                                .font(mono(11.5, 2.0))
                                .color(th::blue()),
                        )
                        .child(
                            text(
                                crate::i18n::tf(
                                    "dashboard.last_12h",
                                    &[("count", &total_msgs.to_string())],
                                )
                                .to_uppercase(),
                            )
                            .font(mono(9.5, 1.2))
                            .color(th::text_muted()),
                        ),
                )
                .child(rune::icon(&icons::ACTIVITY, 18.0).color(th::blue())),
        )
        .child(activity_chart(&d.activity));
    let attention = d.proposals.len();
    let mut health = cardx()
        .key("dash/health")
        .w(300.0)
        .min_w(240.0)
        .grow(1.0)
        .padding(20.0)
        .gap(12.0)
        .child(
            text(crate::i18n::t("dashboard.swarm_health_caps"))
                .font(mono(11.5, 2.0))
                .color(th::blue()),
        )
        .child(health_bar(
            crate::i18n::t("system.idle"),
            idle,
            total,
            th::muted_foreground(),
        ))
        .child(health_bar(
            crate::i18n::t("dashboard.working"),
            working,
            total,
            th::blue(),
        ))
        .children(
            (stuck > 0)
                .then(|| health_bar(crate::i18n::t("dashboard.stuck"), stuck, total, th::red())),
        )
        .children((disabled > 0).then(|| {
            health_bar(
                crate::i18n::t("dashboard.disabled"),
                disabled,
                total,
                th::muted_foreground(),
            )
        }))
        .child(col().w_full().h(1.0).fill(th::border_subtle()))
        .child(
            row()
                .w_full()
                .gap(16.0)
                .child(
                    col()
                        .grow(1.0)
                        .gap(4.0)
                        .child(label(crate::i18n::t("dashboard.need_attention")))
                        .child(
                            text(attention.to_string())
                                .font(TextStyle::new(20.0, 700.0).mono())
                                .color(if attention > 0 { th::red() } else { th::blue() }),
                        ),
                )
                .child(
                    col()
                        .grow(1.0)
                        .gap(4.0)
                        .child(label(crate::i18n::t("system.uptime")))
                        .child(
                            text(if stats.uptime.is_empty() {
                                "—".to_string()
                            } else {
                                stats.uptime.clone()
                            })
                            .font(TextStyle::new(20.0, 700.0).mono())
                            .color(th::blue()),
                        ),
                ),
        );
    for p in d.proposals.iter().take(4) {
        health = health.child(
            row()
                .gap(6.0)
                .child(text("●").font(TextStyle::new(10.0, 700.0)).color(th::red()))
                .child(
                    text(format!("{} — {}", p.agent, describe_reason(&p.reason)))
                        .font(TextStyle::new(10.5, 400.0))
                        .color(th::muted_foreground())
                        .wrap()
                        .grow(1.0),
                ),
        );
    }
    let charts = row()
        .w_full()
        .gap(16.0)
        .flex_wrap()
        .child(activity)
        .child(health);

    page(
        col()
            .w_full()
            .gap(22.0)
            .child(head)
            .children((d.error.is_some() || d.notice.is_some()).then(|| banner(s)))
            .child(cards)
            .child(monitor)
            .child(usage_card)
            .child(charts),
    )
}

// ─── Ética ───────────────────────────────────────────────────────────────────

pub fn ethics(s: &State) -> El {
    let list = &s.sys.shown.ethics;
    let mut g = grid();
    for e in list {
        let open = s.ethic_open.as_deref() == Some(e.id.as_str());
        let id = e.id.clone();
        let mut c = cardx()
            .key(format!("ethic/{}", e.id))
            .w(360.0_f32.min(s.content_width() - 56.0))
            .min_w(220.0)
            .padding(20.0)
            .gap(12.0)
            .border(
                1.0,
                if e.active {
                    th::blue().alpha(0.3)
                } else {
                    th::border_subtle()
                },
            )
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .items_start()
                    .child(icon_box(&icons::SHIELD, th::blue(), 46.0))
                    .child(
                        row()
                            .gap(6.0)
                            .center_y()
                            .child(
                                text(if e.active {
                                    crate::i18n::t("common.active_caps")
                                } else {
                                    crate::i18n::t("common.inactive_caps")
                                })
                                .font(mono(9.0, 1.0))
                                .color(if e.active {
                                    th::blue()
                                } else {
                                    th::text_muted()
                                }),
                            )
                            .child(rune::el().size(6.0, 6.0).radius(3.0).fill(if e.active {
                                th::blue()
                            } else {
                                th::muted()
                            })),
                    ),
            )
            .child(
                text(e.name.to_uppercase())
                    .font(TextStyle::new(17.0, 800.0))
                    .color(th::foreground())
                    .wrap(),
            )
            .child(
                text(short(&e.description, 80))
                    .font(TextStyle::new(12.0, 400.0))
                    .color(th::muted_foreground())
                    .wrap(),
            )
            .child(col().w_full().h(1.0).fill(th::border_subtle()))
            .child(
                row()
                    .gap(22.0)
                    .child(
                        row()
                            .gap(6.0)
                            .items_end()
                            .child(text("ID").font(mono(8.5, 1.2)).color(th::text_muted()))
                            .child(
                                text(e.id.clone())
                                    .font(TextStyle::new(12.0, 600.0).mono())
                                    .color(th::foreground()),
                            ),
                    )
                    .child(
                        row()
                            .gap(6.0)
                            .items_end()
                            .child(
                                text(crate::i18n::t("ethics.precedence_caps"))
                                    .font(mono(8.5, 1.2))
                                    .color(th::text_muted()),
                            )
                            .child(
                                text(if e.active {
                                    crate::i18n::t("ethics.high_caps")
                                } else {
                                    "—"
                                })
                                .font(TextStyle::new(12.0, 600.0))
                                .color(th::foreground()),
                            ),
                    ),
            )
            .tap(move |s: &mut State| {
                s.ethic_open = if s.ethic_open.as_deref() == Some(id.as_str()) {
                    None
                } else {
                    Some(id.clone())
                }
            });
        if open {
            c = c.child(
                col()
                    .w_full()
                    .padding(12.0)
                    .radius(8.0)
                    .fill(th::glass())
                    .border(1.0, th::border_subtle())
                    .child(
                        text(short(&e.content, 1800))
                            .font(TextStyle::new(11.0, 400.0).mono().lh(17.0))
                            .color(th::foreground())
                            .wrap(),
                    ),
            );
        }
        g = g.child(c);
    }
    page(
        col()
            .w_full()
            .gap(20.0)
            .child(header(
                crate::i18n::t("ethics.eyebrow"),
                crate::i18n::t("ethics.title_pre"),
                crate::i18n::t("ethics.title_accent"),
                crate::i18n::t("ethics.sub"),
                Some(crate::settings::view::refresh_button(
                    s,
                    crate::i18n::t("common.refresh"),
                )),
            ))
            .child(banner(s))
            .child(
                row().w_full().justify_between().center_y().child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(10.0)
                        .center_y()
                        .child(
                            text(crate::i18n::t("ethics.title_caps"))
                                .font(TextStyle::new(15.0, 800.0).tracking(2.4))
                                .color(th::blue()),
                        )
                        .child(chip(
                            &crate::i18n::tf(
                                "system.records",
                                &[("count", &list.len().to_string())],
                            ),
                            th::blue(),
                        )),
                ),
            )
            .child(
                text(crate::i18n::t("ethics.panel_sub"))
                    .font(type_::LABEL)
                    .color(th::muted_foreground()),
            )
            .children((list.is_empty() && s.sys.shown.ethics_loaded).then(|| {
                text(crate::i18n::t("ethics.none"))
                    .font(type_::LABEL)
                    .color(th::muted_foreground())
            }))
            .child(g),
    )
}

// ─── Perfil ──────────────────────────────────────────────────────────────────

fn hex_avatar(initials: &str) -> El {
    let (w, h) = (84.0f32, 74.0f32);
    let pts = vec![
        [w * 0.25, 1.0],
        [w * 0.75, 1.0],
        [w - 1.0, h / 2.0],
        [w * 0.75, h - 1.0],
        [w * 0.25, h - 1.0],
        [1.0, h / 2.0],
    ];
    col()
        .size(w, h)
        .center()
        .shape(Shape::new().fill(pts, th::amber()))
        .child(
            text(initials.to_string())
                .font(TextStyle::new(24.0, 800.0))
                .color(th::on_amber()),
        )
}

fn section_title(t: &str) -> El {
    row()
        .gap(8.0)
        .center_y()
        .child(
            text("⬢")
                .font(TextStyle::new(10.0, 700.0))
                .color(th::amber()),
        )
        .child(
            text(t.to_uppercase())
                .font(mono(11.0, 2.0))
                .color(th::amber()),
        )
}

fn profile_field(
    editing: bool,
    name: &str,
    icon: &'static rune::Icon,
    edit: &TextEdit,
    key: &str,
    pick: impl for<'a> Fn(&'a mut State) -> &'a mut TextEdit + 'static,
) -> El {
    let shown = if editing {
        field(edit, key.to_string(), "", pick)
    } else {
        row()
            .w_full()
            .px(12.0)
            .py(10.0)
            .radius(radius::SM)
            .fill(th::glass_strong())
            .border(1.0, th::border_subtle())
            .child(
                text(if edit.text.is_empty() {
                    "—".to_string()
                } else {
                    edit.text.clone()
                })
                .font(type_::BODY)
                .color(th::muted_foreground()),
            )
    };
    col()
        .grow(1.0)
        .min_w(150.0)
        .w(0.0)
        .gap(5.0)
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(rune::icon(icon, 11.0).color(th::text_muted()))
                .child(label(name)),
        )
        .child(shown)
}

/// Los servicios que la cuenta puede dar (Gmail, Calendar, Drive): se marcan los que se van a conectar y cada uno
/// muestra si su agente está activo (`agents[servicio].enabled` del estado).
fn google_services(s: &State) -> El {
    let status = s.google.shown.status.as_ref();
    let available: Vec<String> = status
        .and_then(|v| v["availableServices"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_owned))
        .collect();
    let granted: Vec<&str> = status
        .and_then(|v| v["services"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str())
        .collect();
    let busy = s.google.shown.working.is_some();
    let mut list = col().w_full().gap(4.0);
    for svc in available {
        let agent = status.map(|v| &v["agents"][svc.as_str()]);
        let on = granted.contains(&svc.as_str())
            && agent.is_some_and(|a| a["enabled"] == true);
        let name = agent
            .and_then(|a| a["name"].as_str())
            .unwrap_or(crate::i18n::t("google.agent_default"))
            .to_string();
        let label = match svc.as_str() {
            "gmail" => "Gmail",
            "calendar" => "Calendar",
            "drive" => "Drive",
            other => other,
        }
        .to_string();
        let hint_key = format!("google.hint.{svc}");
        let hint = if crate::i18n::has(&hint_key) {
            format!(" — {}", crate::i18n::t(&hint_key))
        } else {
            String::new()
        };
        let checked = s.google.selected.contains(&svc);
        let chip = crate::i18n::tf(
            if on { "google.agent_active" } else { "google.agent_inactive" },
            &[("agent", &name)],
        );
        let id = svc.clone();
        let mut r = row()
            .key(format!("google/svc/{svc}"))
            .w_full()
            .gap(8.0)
            .px(8.0)
            .py(6.0)
            .radius(8.0)
            .center_y()
            .child(
                text(if checked { "☑" } else { "☐" })
                    .font(TextStyle::new(13.0, 400.0))
                    .color(th::foreground()),
            )
            .child(
                text(format!("{label}{hint}"))
                    .font(TextStyle::new(11.0, 400.0))
                    .color(th::foreground())
                    .grow(1.0)
                    .wrap(),
            )
            .child(
                text(chip)
                    .font(TextStyle::new(10.0, 700.0))
                    .color(if on { th::green() } else { th::muted_foreground() }),
            );
        if !busy {
            r = r.tap(move |s: &mut State| s.google.toggle_service(&id));
        }
        list = list.child(r);
    }
    list
}

/// El redirect URI que el gateway espera, por si Google responde `redirect_uri_mismatch`; se copia con un toque.
fn google_redirect(s: &State) -> El {
    let Some(uri) = s
        .google
        .shown
        .status
        .as_ref()
        .and_then(|v| v["redirectUri"].as_str())
        .filter(|u| !u.is_empty())
        .map(str::to_owned)
    else {
        return col();
    };
    let copied = s.google.copied;
    col()
        .w_full()
        .gap(4.0)
        .child(
            text(crate::i18n::t("google.redirect_help"))
                .font(TextStyle::new(10.0, 400.0))
                .color(th::muted_foreground())
                .wrap(),
        )
        .child(
            row()
                .key("google/copy-uri")
                .gap(8.0)
                .px(8.0)
                .py(5.0)
                .radius(6.0)
                .fill(th::glass_strong())
                .center_y()
                .child(
                    text(uri.clone())
                        .font(TextStyle::new(10.0, 400.0))
                        .color(th::foreground())
                        .wrap(),
                )
                .child(
                    text(if copied {
                        crate::i18n::t("google.copied")
                    } else {
                        crate::i18n::t("google.copy_uri")
                    })
                    .font(TextStyle::new(10.0, 700.0))
                    .color(th::amber()),
                )
                .on_press_tx(move |s: &mut State, tx: &mut rune::Tx| {
                    tx.copy(uri.clone());
                    s.google.copied = true;
                }),
        )
}

/// La cuenta de Google: estado, conectar y desconectar. Conectarla da al agente principal sus herramientas de
/// Gmail, Calendar y Drive (enviar, borrar o invitar siempre pide confirmación antes).
fn google_card(s: &State) -> El {
    let g = &s.google.shown;
    let line = |text_: String, color| {
        text(text_)
            .font(TextStyle::new(11.0, 400.0))
            .color(color)
            .wrap()
    };
    let button = |key: &'static str, label: &str, primary: bool| {
        row()
            .key(key)
            .px(14.0)
            .py(8.0)
            .radius(10.0)
            .center()
            .fill(if primary {
                th::amber()
            } else {
                th::glass_strong()
            })
            .border(1.0, th::border_base())
            .child(
                text(label.to_string())
                    .font(TextStyle::new(12.0, 700.0))
                    .color(if primary {
                        th::on_amber()
                    } else {
                        th::foreground()
                    }),
            )
    };
    let mut body = col().gap(6.0).grow(1.0).min_w(0.0);
    let mut actions = row().gap(8.0).flex_wrap();
    let status = g.status.as_ref();
    // Sin lista de servicios (gateway antiguo) se conecta con los de siempre; con lista, hace falta marcar alguno.
    let can_connect = !s.google.selected.is_empty()
        || status.is_none_or(|v| v["availableServices"].as_array().is_none_or(|a| a.is_empty()));
    let configured = status.is_some_and(|v| v["configured"] == true);
    let connected = status.is_some_and(|v| v["connected"] == true);
    body = body.child(
        text(crate::i18n::t("google.title"))
            .font(TextStyle::new(13.0, 700.0))
            .color(th::foreground()),
    );
    if status.is_none() {
        body = body.child(line(
            if g.loaded {
                crate::i18n::t("google.status_error").to_string()
            } else {
                crate::i18n::t("google.checking").to_string()
            },
            th::muted_foreground(),
        ));
    } else if !configured {
        body = body.child(line(
            crate::i18n::t("google.not_configured").into(),
            th::muted_foreground(),
        ));
    } else if connected {
        let services: Vec<&str> = status
            .and_then(|v| v["services"].as_array())
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str())
            .map(|x| match x {
                "gmail" => "Gmail",
                "calendar" => "Calendar",
                "drive" => "Drive",
                other => other,
            })
            .collect();
        body = body
            .child(line(
                crate::i18n::tf(
                    "google.connected_as",
                    &[
                        (
                            "account",
                            status
                                .and_then(|v| v["email"].as_str())
                                .unwrap_or(crate::i18n::t("google.your_account")),
                        ),
                        (
                            "services",
                            &if services.is_empty() {
                                crate::i18n::t("google.no_services").to_string()
                            } else {
                                services.join(", ")
                            },
                        ),
                    ],
                ),
                th::green(),
            ))
            .child(line(
                crate::i18n::t("google.connected_help").into(),
                th::muted_foreground(),
            ));
        if g.working.is_none() && !s.google.selected.is_empty() {
            actions = actions.child(
                button("google/connect", crate::i18n::t("google.change_perms"), true).tap(
                    |s: &mut State| {
                        if let Some(conn) = s.settings.conn.clone() {
                            s.google.connect(&conn);
                        }
                    },
                ),
            );
        }
        actions = actions.child(
            button(
                "google/disconnect",
                crate::i18n::t("common.disconnect"),
                false,
            )
            .tap(|s: &mut State| {
                if let Some(conn) = s.settings.conn.clone() {
                    s.google.disconnect(&conn);
                }
            }),
        );
    } else {
        body = body.child(line(
            crate::i18n::t("google.not_connected_help").into(),
            th::muted_foreground(),
        ));
        if g.working.is_none() && can_connect {
            actions = actions.child(
                button("google/connect", crate::i18n::t("google.connect"), true).tap(
                    |s: &mut State| {
                        if let Some(conn) = s.settings.conn.clone() {
                            s.google.connect(&conn);
                        }
                    },
                ),
            );
        }
    }
    if configured {
        body = body.child(google_services(s));
    }
    if let Some(working) = &g.working {
        body = body.child(line(working.clone(), th::amber()));
    }
    if let Some(error) = &g.error {
        body = body.child(line(error.clone(), th::red()));
    }
    if let Some(notice) = &g.notice {
        body = body.child(line(notice.clone(), th::green()));
    }
    row()
        .w_full()
        .px(14.0)
        .py(12.0)
        .gap(12.0)
        .radius(12.0)
        .fill(th::glass())
        .border(1.0, th::border_base())
        .child(icon_box(&icons::GLOBE, th::amber(), 36.0))
        .child(body.child(actions).child(google_redirect(s)))
}

pub fn profile(s: &State) -> El {
    let f = &s.profile;
    let u = s.sys.shown.user.clone().unwrap_or_default();
    let ed = f.editing;
    let left = col()
        .w(264.0)
        .min_w(240.0)
        .padding(22.0)
        .gap(10.0)
        .items_center()
        .border(1.0, th::border_subtle())
        .child(
            row()
                .w_full()
                .justify_between()
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(rune::el().size(5.0, 5.0).radius(2.5).fill(th::amber()))
                        .child(text("HIVE OS").font(mono(9.0, 1.6)).color(th::amber())),
                )
                .child(text("V1.0").font(mono(9.0, 1.0)).color(th::text_muted())),
        )
        .child(col().h(18.0))
        .child(hex_avatar(&u.initials()))
        .child(
            text(if u.name.is_empty() {
                crate::i18n::t("profile.no_name").to_string()
            } else {
                u.name.clone()
            })
            .font(TextStyle::new(17.0, 700.0))
            .color(th::foreground()),
        )
        .child(
            text(if u.occupation.is_empty() {
                "—".to_string()
            } else {
                u.occupation.clone()
            })
            .font(type_::BODY)
            .color(th::muted_foreground())
            .wrap(),
        )
        .child(
            row()
                .gap(6.0)
                .flex_wrap()
                .child(chip(
                    if u.language.is_empty() {
                        "—"
                    } else {
                        &u.language
                    },
                    th::blue(),
                ))
                .child(chip(
                    if u.timezone.is_empty() {
                        "—"
                    } else {
                        &u.timezone
                    },
                    th::blue(),
                )),
        );
    let access = row()
        .w_full()
        .px(14.0)
        .py(12.0)
        .gap(12.0)
        .center_y()
        .radius(12.0)
        .fill(th::glass())
        .border(1.0, th::border_base())
        .child(icon_box(&icons::SHIELD, th::amber(), 36.0))
        .child(
            col()
                .gap(2.0)
                .grow(1.0)
                .child(
                    text(crate::i18n::t("profile.password_access"))
                        .font(TextStyle::new(13.0, 700.0))
                        .color(th::foreground()),
                )
                .child(
                    text(if s.sys.shown.has_credentials {
                        crate::i18n::tf("profile.protected", &[("email", &u.email)])
                    } else {
                        crate::i18n::tf("profile.unprotected", &[("email", &u.email)])
                    })
                    .font(TextStyle::new(11.0, 400.0))
                    .color(th::muted_foreground())
                    .wrap(),
                ),
        );
    let edit_btn = row()
        .key("profile/edit")
        .gap(7.0)
        .center_y()
        .px(14.0)
        .py(7.0)
        .radius(9.0)
        .fill(th::glass_strong())
        .border(1.0, th::border_base())
        .child(rune::icon(&icons::PENCIL, 12.0).color(th::muted_foreground()))
        .child(
            text(if ed {
                crate::i18n::t("profile.editing")
            } else {
                crate::i18n::t("common.edit")
            })
            .font(TextStyle::new(12.0, 600.0))
            .color(th::foreground()),
        )
        .tap(|s: &mut State| {
            s.profile.editing = !s.profile.editing;
            if !s.profile.editing {
                let u = s.sys.shown.user.clone();
                s.profile.filled_for = None;
                s.profile.follow(u.as_ref());
            }
        });
    let right = col()
        .grow(1.0)
        .min_w(0.0)
        .child(
            row()
                .w_full()
                .px(20.0)
                .py(14.0)
                .gap(12.0)
                .flex_wrap()
                .justify_between()
                .center_y()
                .border(1.0, th::border_subtle())
                .child(
                    row()
                        .min_w(190.0)
                        .shrink()
                        .grow(1.0)
                        .gap(12.0)
                        .center_y()
                        .child(icon_box(&icons::BOT, th::amber(), 34.0))
                        .child(
                            col()
                                .shrink()
                                .gap(2.0)
                                .child(
                                    text(crate::i18n::t("profile.title_caps"))
                                        .font(mono(12.0, 2.0))
                                        .color(th::amber()),
                                )
                                .child(
                                    text(crate::i18n::t("profile.panel_sub"))
                                        .font(TextStyle::new(10.5, 400.0))
                                        .color(th::text_muted()),
                                ),
                        ),
                )
                .child(edit_btn),
        )
        .child(
            col()
                .w_full()
                .padding(20.0)
                .gap(16.0)
                .child(section_title(crate::i18n::t("profile.identity")))
                .child(
                    row()
                        .flex_wrap()
                        .w_full()
                        .gap(12.0)
                        .child(profile_field(
                            ed,
                            crate::i18n::t("profile.full_name"),
                            &icons::BOT,
                            &f.name,
                            "profile/name",
                            |s: &mut State| &mut s.profile.name,
                        ))
                        .child(profile_field(
                            ed,
                            crate::i18n::t("profile.occupation"),
                            &icons::FILE,
                            &f.occupation,
                            "profile/occupation",
                            |s: &mut State| &mut s.profile.occupation,
                        )),
                )
                .child(row().w_full().child(profile_field(
                    ed,
                    crate::i18n::t("profile.own_email"),
                    &icons::SEND,
                    &f.email,
                    "profile/email",
                    |s: &mut State| &mut s.profile.email,
                )))
                .child(
                    text(crate::i18n::t("profile.own_email_help"))
                        .font(TextStyle::new(10.5, 400.0))
                        .color(th::text_muted()),
                )
                .child(section_title(crate::i18n::t("profile.access_security")))
                .child(access)
                .child(section_title(crate::i18n::t("profile.localization")))
                .child(
                    row()
                        .flex_wrap()
                        .w_full()
                        .gap(12.0)
                        .child(profile_field(
                            ed,
                            crate::i18n::t("display.language"),
                            &icons::GLOBE,
                            &f.language,
                            "profile/language",
                            |s: &mut State| &mut s.profile.language,
                        ))
                        .child(profile_field(
                            ed,
                            crate::i18n::t("profile.timezone"),
                            &icons::CLOCK,
                            &f.timezone,
                            "profile/timezone",
                            |s: &mut State| &mut s.profile.timezone,
                        )),
                )
                .child(section_title(crate::i18n::t("profile.agent_notes")))
                .child(row().w_full().child(profile_field(
                    ed,
                    crate::i18n::t("profile.preferences"),
                    &icons::FILE_TEXT,
                    &f.notes,
                    "profile/notes",
                    |s: &mut State| &mut s.profile.notes,
                )))
                .children(ed.then(|| {
                    row()
                        .gap(10.0)
                        .child(
                            row()
                                .key("profile/save")
                                .px(18.0)
                                .py(10.0)
                                .radius(10.0)
                                .fill(th::amber())
                                .center()
                                .child(
                                    text(crate::i18n::t("common.save"))
                                        .font(TextStyle::new(13.0, 700.0))
                                        .color(th::on_amber()),
                                )
                                .tap(|s: &mut State| save_profile(s)),
                        )
                        .child(
                            row()
                                .key("profile/cancel")
                                .px(18.0)
                                .py(10.0)
                                .radius(10.0)
                                .fill(th::glass_strong())
                                .border(1.0, th::border_base())
                                .center()
                                .child(
                                    text(crate::i18n::t("common.cancel"))
                                        .font(TextStyle::new(13.0, 500.0))
                                        .color(th::foreground()),
                                )
                                .tap(|s: &mut State| {
                                    s.profile.editing = false;
                                    let u = s.sys.shown.user.clone();
                                    s.profile.filled_for = None;
                                    s.profile.follow(u.as_ref());
                                }),
                        )
                }))
                // Al final: el formulario de identidad y su «Guardar» quedan donde siempre estuvieron.
                .child(section_title(crate::i18n::t("google.title")))
                .child(google_card(s)),
        );
    let card = cardx()
        .key("profile/card")
        .w_full()
        .clip_rounded(16.0)
        .child(if s.content_width() < 850.0 {
            col()
                .w_full()
                .child(left.w_full().min_w(0.0))
                .child(right.w_full())
        } else {
            row().w_full().child(left).child(right)
        });
    page(
        col()
            .w_full()
            .gap(20.0)
            .child(header(
                crate::i18n::t("profile.eyebrow"),
                crate::i18n::t("profile.title_pre"),
                crate::i18n::t("profile.title_accent"),
                crate::i18n::t("profile.sub"),
                None,
            ))
            .child(banner(s))
            .child(card),
    )
}

/// Valida el formulario y manda el cambio al servidor.
pub fn save_profile(s: &mut State) {
    let f = &s.profile;
    match crate::system::profile_patch(
        &f.name.text,
        &f.occupation.text,
        &f.email.text,
        &f.language.text,
        &f.timezone.text,
        &f.notes.text,
    ) {
        Err(e) => s.sys.data.lock().unwrap().error = Some(e.to_string()),
        Ok(patch) => {
            let (Some(conn), Some(user)) = (s.settings.conn.clone(), s.sys.shown.user.clone())
            else {
                s.sys.data.lock().unwrap().error = Some(crate::i18n::t("profile.not_read").into());
                return;
            };
            {
                let mut d = s.sys.data.lock().unwrap();
                d.error = None;
                d.notice = None;
            }
            s.sys.save_profile(&conn, &user.id, patch);
            s.profile.editing = false;
            s.profile.filled_for = None; // al llegar el usuario guardado se vuelve a rellenar
        }
    }
}

// ─── Pantalla y audio ────────────────────────────────────────────────────────

/// Un selector desplegable de aparatos: la opción «predeterminado» y una por aparato.
fn picker(
    a: &AudioUi,
    key: &'static str,
    which: u8,
    shown: String,
    options: Vec<(Option<String>, String)>,
    choose: fn(&mut State, Option<String>),
) -> El {
    let mut c = col().w_full().gap(6.0).child(
        row()
            .key(key)
            .w_full()
            .px(12.0)
            .py(10.0)
            .radius(radius::SM)
            .fill(th::glass_strong())
            .border(1.0, th::border_base())
            .center_y()
            .child(
                text(shown)
                    .font(type_::BODY)
                    .color(th::foreground())
                    .grow(1.0),
            )
            .child(rune::icon(&icons::CHEVRON_DOWN, 14.0).color(th::muted_foreground()))
            .tap(move |s: &mut State| s.audio.open = if s.audio.open == which { 0 } else { which }),
    );
    if a.open == which {
        let mut l = col()
            .w_full()
            .radius(radius::SM)
            .fill(th::card())
            .border(1.0, th::border_base())
            .py(4.0);
        for (i, (id, name)) in options.into_iter().enumerate() {
            l = l.child(
                row()
                    .key(format!("{key}/{i}"))
                    .w_full()
                    .px(12.0)
                    .py(8.0)
                    .child(text(name).font(type_::BODY).color(th::foreground()))
                    .tap(move |s: &mut State| choose(s, id.clone())),
            );
        }
        c = c.child(l);
    }
    c
}

fn device_picker(a: &AudioUi, input: bool) -> El {
    let (list, current, which, key): (&Vec<AudioDevice>, &Option<String>, u8, &'static str) =
        if input {
            (&a.inputs, &a.prefs.input, 1, "audio/in")
        } else {
            (&a.outputs, &a.prefs.output, 2, "audio/out")
        };
    let shown = match current {
        Some(id) => list
            .iter()
            .find(|d| &d.id == id)
            .map(|d| d.name.clone())
            .unwrap_or_else(|| crate::i18n::t("display.device_missing").into()),
        None => crate::i18n::t("display.system_default").into(),
    };
    if list.is_empty() {
        return text(if input {
            crate::i18n::t("display.no_mic")
        } else {
            crate::i18n::t("display.no_output")
        })
        .font(type_::BODY)
        .color(th::muted_foreground());
    }
    let mut options: Vec<(Option<String>, String)> =
        vec![(None, crate::i18n::t("display.system_default").into())];
    options.extend(list.iter().map(|d| {
        (
            Some(d.id.clone()),
            if d.is_default {
                crate::i18n::tf("display.default_device", &[("name", &d.name)])
            } else {
                d.name.clone()
            },
        )
    }));
    let choose: fn(&mut State, Option<String>) = if input {
        |s, id| s.audio.choose(true, id)
    } else {
        |s, id| s.audio.choose(false, id)
    };
    picker(a, key, which, shown, options, choose)
}

fn camera_picker(a: &AudioUi) -> El {
    if a.cameras.is_empty() {
        return text(crate::i18n::t("display.no_camera"))
            .font(type_::BODY)
            .color(th::muted_foreground());
    }
    let shown = match &a.prefs.camera {
        Some(id) => a
            .cameras
            .iter()
            .find(|c| &c.id == id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| crate::i18n::t("display.camera_missing").into()),
        None => crate::i18n::t("display.first_camera").into(),
    };
    let mut options: Vec<(Option<String>, String)> =
        vec![(None, crate::i18n::t("display.first_camera").into())];
    options.extend(
        a.cameras
            .iter()
            .map(|c| (Some(c.id.clone()), c.name.clone())),
    );
    picker(a, "audio/cam", 3, shown, options, |s, id| {
        s.audio.choose_camera(id)
    })
}

/// Cambia el idioma de la interfaz, lo recuerda y se lo cuenta al perfil para que los agentes respondan en él.
pub fn set_language(s: &mut State, lang: crate::i18n::Lang) {
    crate::i18n::choose(lang);
    if let (Some(conn), Some(user)) = (s.settings.conn.clone(), s.sys.shown.user.clone()) {
        s.sys.save_profile(
            &conn,
            &user.id,
            serde_json::json!({"language": lang.code()}),
        );
    }
}

pub fn display(s: &State) -> El {
    let a = &s.audio;
    let testing = a.mic_test.is_some();
    let mic = cardx()
        .key("audio/mic")
        .w_full()
        .padding(22.0)
        .gap(14.0)
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(rune::icon(&icons::MIC, 16.0).color(th::muted_foreground()))
                .child(
                    text(crate::i18n::t("display.mic"))
                        .font(TextStyle::new(16.0, 600.0))
                        .color(th::foreground()),
                ),
        )
        .child(
            text(crate::i18n::t("display.mic_help"))
                .font(type_::BODY.lh(20.0))
                .color(th::muted_foreground())
                .wrap(),
        )
        .child(device_picker(a, true))
        .child(meter(
            a.mic_peak.unwrap_or(0.0),
            if a.mic_peak.unwrap_or(0.0) > 0.05 {
                th::green()
            } else {
                th::muted_foreground()
            },
        ))
        .child(
            row()
                .gap(12.0)
                .center_y()
                .child(
                    row()
                        .key("audio/mic-test")
                        .gap(8.0)
                        .center_y()
                        .px(16.0)
                        .py(9.0)
                        .radius(9.0)
                        .border(1.0, th::border_base())
                        .fill(th::glass())
                        .child(rune::icon(&icons::MIC, 13.0).color(th::foreground()))
                        .child(
                            text(if testing {
                                crate::i18n::t("display.listening")
                            } else {
                                crate::i18n::t("display.test_mic")
                            })
                            .font(TextStyle::new(13.0, 500.0))
                            .color(th::foreground()),
                        )
                        .tap(|s: &mut State| {
                            if s.audio.mic_test.is_none() {
                                s.audio.start_mic_test()
                            }
                        }),
                )
                .children(a.mic_peak.filter(|p| !testing && *p <= 0.02).map(|_| {
                    text(crate::i18n::t("display.mic_no_signal"))
                        .font(TextStyle::new(11.5, 400.0))
                        .color(th::red())
                        .wrap()
                        .grow(1.0)
                }))
                .children(a.mic_peak.filter(|p| !testing && *p > 0.02).map(|_| {
                    text(crate::i18n::t("display.sounds_good"))
                        .font(TextStyle::new(11.5, 500.0))
                        .color(th::green())
                })),
        )
        .children(
            a.message
                .clone()
                .map(|m| text(m).font(type_::LABEL).color(th::red()).wrap()),
        );
    let out = cardx()
        .key("audio/out")
        .w_full()
        .padding(22.0)
        .gap(14.0)
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(rune::icon(&icons::VOLUME_X, 16.0).color(th::muted_foreground()))
                .child(
                    text(crate::i18n::t("display.output"))
                        .font(TextStyle::new(16.0, 600.0))
                        .color(th::foreground()),
                ),
        )
        .child(
            text(crate::i18n::t("display.output_help"))
                .font(type_::BODY.lh(20.0))
                .color(th::muted_foreground())
                .wrap(),
        )
        .child(device_picker(a, false))
        .child(
            row()
                .key("audio/test")
                .gap(8.0)
                .center_y()
                .px(16.0)
                .py(9.0)
                .radius(9.0)
                .border(1.0, th::border_base())
                .fill(th::glass())
                .child(
                    text("▷")
                        .font(TextStyle::new(13.0, 700.0))
                        .color(th::foreground()),
                )
                .child(
                    text(crate::i18n::t("display.test_sound"))
                        .font(TextStyle::new(13.0, 500.0))
                        .color(th::foreground()),
                )
                .tap(|s: &mut State| s.audio.play_test()),
        );
    let cam = cardx()
        .key("audio/camera")
        .w_full()
        .padding(22.0)
        .gap(14.0)
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(rune::icon(&icons::VIDEO, 16.0).color(th::muted_foreground()))
                .child(
                    text(crate::i18n::t("display.camera"))
                        .font(TextStyle::new(16.0, 600.0))
                        .color(th::foreground()),
                ),
        )
        .child(
            text(crate::i18n::t("display.camera_help"))
                .font(type_::BODY.lh(20.0))
                .color(th::muted_foreground())
                .wrap(),
        )
        .child(camera_picker(a));
    let dark = !th::is_light();
    let theme = cardx()
        .key("audio/theme")
        .w_full()
        .padding(22.0)
        .gap(14.0)
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(
                    rune::icon(if dark { &icons::MOON } else { &icons::SUN }, 16.0)
                        .color(th::muted_foreground()),
                )
                .child(
                    text(crate::i18n::t("display.theme"))
                        .font(TextStyle::new(16.0, 600.0))
                        .color(th::foreground()),
                ),
        )
        .child(
            text(crate::i18n::t("display.theme_help"))
                .font(type_::BODY.lh(20.0))
                .color(th::muted_foreground())
                .wrap(),
        )
        .child(
            row()
                .gap(8.0)
                .child(pill(
                    crate::i18n::t("display.dark").into(),
                    "theme/dark".into(),
                    dark,
                    |_: &mut State| {
                        th::set_light(false);
                        th::save();
                    },
                ))
                .child(pill(
                    crate::i18n::t("display.cream").into(),
                    "theme/light".into(),
                    !dark,
                    |_: &mut State| {
                        th::set_light(true);
                        th::save();
                    },
                )),
        );
    let lang = crate::i18n::current();
    let language = cardx()
        .key("audio/language")
        .w_full()
        .padding(22.0)
        .gap(14.0)
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(rune::icon(&icons::GLOBE, 16.0).color(th::muted_foreground()))
                .child(
                    text(crate::i18n::t("display.language"))
                        .font(TextStyle::new(16.0, 600.0))
                        .color(th::foreground()),
                ),
        )
        .child(
            text(crate::i18n::t("display.language_hint"))
                .font(type_::BODY.lh(20.0))
                .color(th::muted_foreground())
                .wrap(),
        )
        .child(
            row()
                .gap(8.0)
                .child(pill(
                    "Español".into(),
                    "lang/es".into(),
                    lang == crate::i18n::Lang::Es,
                    |s: &mut State| set_language(s, crate::i18n::Lang::Es),
                ))
                .child(pill(
                    "English".into(),
                    "lang/en".into(),
                    lang == crate::i18n::Lang::En,
                    |s: &mut State| set_language(s, crate::i18n::Lang::En),
                )),
        );
    page(
        col()
            .w_full()
            .gap(20.0)
            .child(header(
                crate::i18n::t("display.eyebrow"),
                crate::i18n::t("display.title_pre"),
                crate::i18n::t("display.title_accent"),
                crate::i18n::t("display.sub"),
                None,
            ))
            .child(language)
            .child(theme)
            .child(mic)
            .child(out)
            .child(cam),
    )
}

// ─── Actualizaciones ─────────────────────────────────────────────────────────

pub fn updates(s: &State) -> El {
    let v = s.sys.shown.version.clone();
    let mono_line = |t: String| {
        text(t)
            .font(TextStyle::new(13.0, 400.0).mono())
            .color(th::muted_foreground())
    };
    let status = match &v {
        Some(v) if v.up_to_date() => text(crate::i18n::t("updates.up_to_date"))
            .font(TextStyle::new(13.0, 600.0))
            .color(th::green()),
        Some(v) if v.status == "update-available" && !v.latest.is_empty() => text(crate::i18n::tf(
            "updates.new_version",
            &[("version", &v.latest)],
        ))
        .font(TextStyle::new(13.0, 600.0))
        .color(th::amber()),
        Some(_) => text(crate::i18n::t("updates.unchecked"))
            .font(type_::BODY)
            .color(th::muted_foreground()),
        None => text(crate::i18n::t("updates.checking"))
            .font(type_::BODY)
            .color(th::muted_foreground()),
    };
    let server = cardx()
        .key("update/server")
        .w_full()
        .padding(22.0)
        .gap(10.0)
        .child(
            text(crate::i18n::t("updates.server"))
                .font(TextStyle::new(16.0, 600.0))
                .color(th::foreground()),
        )
        .child(mono_line(match &v {
            Some(v) => format!("Hive {} · {}", v.current, v.installation),
            None => "—".into(),
        }))
        .child(status)
        .child(
            text(crate::i18n::t("updates.server_help"))
                .font(type_::BODY.lh(20.0))
                .color(th::muted_foreground())
                .wrap(),
        );
    let app = cardx()
        .key("update/app")
        .w_full()
        .padding(22.0)
        .gap(10.0)
        .child(
            text(crate::i18n::t("updates.app"))
                .font(TextStyle::new(16.0, 600.0))
                .color(th::foreground()),
        )
        .child(mono_line(format!(
            "Hive Agents (Rune) {}",
            env!("CARGO_PKG_VERSION")
        )))
        .child(
            text(crate::i18n::t("updates.app_help"))
                .font(type_::BODY.lh(20.0))
                .color(th::muted_foreground())
                .wrap(),
        );
    page(
        col()
            .w_full()
            .gap(20.0)
            .child(header(
                crate::i18n::t("updates.eyebrow"),
                crate::i18n::t("updates.title"),
                "",
                crate::i18n::t("updates.sub"),
                Some(crate::settings::view::refresh_button(
                    s,
                    crate::i18n::t("updates.refresh"),
                )),
            ))
            .child(banner(s))
            .child(server)
            .child(app),
    )
}
