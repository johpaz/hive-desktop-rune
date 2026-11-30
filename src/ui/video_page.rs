//! La página del Estudio de video: crear un reel, escribir sus escenas (clip de Gemini, tarjeta de gráficos o
//! imagen con movimiento), ver el costo, aprobarlo, producir y seguir la bitácora en vivo. Los datos y las
//! llamadas viven en `video`; aquí solo el estado de la vista y el diseño.

use crate::ui::Tap;
use crate::ui::text;
use std::sync::{Arc, Mutex};

use rune::tok::{TextStyle, type_};
use rune::{Color, El, TextEdit, col, row};
use serde_json::{Value, json};

use super::{icons, theme as th};
use crate::State;
use crate::settings::view::{button, cardx, chip, field, header, icon_box, mono, pill};
use crate::video::{activity, create_body, status_label, usd};

pub const RESOLUTIONS: [&str; 3] = ["360p", "720p", "1080p"];
pub const ASPECTS: [&str; 2] = ["9:16", "16:9"];
/// `(id, etiqueta)` de los estilos visuales.
pub const PRESETS: [(&str, &str); 6] = [
    ("swiss", "Pulso suizo"),
    ("velvet", "Terciopelo"),
    ("soft", "Señal suave"),
    ("maximal", "Tipografía fuerte"),
    ("drift", "Deriva de datos"),
    ("shadow", "Corte oscuro"),
];
pub const SOURCES: [(&str, &str); 3] = [
    ("clip", "Clip de Gemini"),
    ("card", "Tarjeta de gráficos"),
    ("image", "Imagen con movimiento"),
];
pub const CARD_KINDS: [(&str, &str); 6] = [
    ("title", "Título"),
    ("stat", "Cifra"),
    ("list", "Lista"),
    ("quote", "Cita"),
    ("compare", "Comparación"),
    ("cta", "Llamada a la acción"),
];
pub const FX: [(&str, &str); 9] = [
    ("none", "Sin efecto"),
    ("studio", "Estudio"),
    ("podcast", "Podcast"),
    ("intimate", "Íntima"),
    ("radio", "Radio"),
    ("telephone", "Teléfono"),
    ("megaphone", "Megáfono"),
    ("cinematic", "Cinematográfica"),
    ("hall", "Sala amplia"),
];
pub const TRANSITIONS: [(&str, &str); 6] = [
    ("none", "Corte"),
    ("fade", "Fundido"),
    ("dissolve", "Disolver"),
    ("wipeleft", "Cortinilla"),
    ("slideleft", "Deslizar"),
    ("zoomin", "Zoom"),
];

/// Lo que se edita de una escena.
pub struct SceneEdit {
    pub id: Option<String>,
    pub source: &'static str,
    pub seconds: TextEdit,
    pub prompt: TextEdit,
    pub dialogue: TextEdit,
    pub card_kind: &'static str,
    pub c_title: TextEdit,
    pub c_sub: TextEdit,
    pub c_value: TextEdit,
    /// Una por línea: los elementos de la lista, o «Etiqueta: texto» en cada columna de la comparación.
    pub c_items: TextEdit,
    /// Quién sale en la escena (ids de los personajes ya guardados).
    pub characters: Vec<String>,
}

impl SceneEdit {
    pub fn blank(source: &'static str) -> Self {
        Self {
            id: None,
            source,
            seconds: TextEdit::new("5"),
            prompt: TextEdit::new(""),
            dialogue: TextEdit::new(""),
            card_kind: "title",
            c_title: TextEdit::new(""),
            c_sub: TextEdit::new(""),
            c_value: TextEdit::new(""),
            c_items: TextEdit::new(""),
            characters: vec![],
        }
    }

    pub fn from_json(s: &Value) -> Self {
        let get = |k: &str| s[k].as_str().unwrap_or_default().to_string();
        let source = SOURCES
            .iter()
            .map(|x| x.0)
            .find(|x| *x == s["source"].as_str().unwrap_or("clip"))
            .unwrap_or("clip");
        let card = &s["card"];
        let kind = CARD_KINDS
            .iter()
            .map(|x| x.0)
            .find(|x| *x == card["kind"].as_str().unwrap_or("title"))
            .unwrap_or("title");
        let items: Vec<String> = if kind == "compare" {
            card["columns"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| {
                    format!(
                        "{}: {}",
                        c["label"].as_str().unwrap_or_default(),
                        c["text"].as_str().unwrap_or_default()
                    )
                })
                .collect()
        } else {
            card["items"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|i| i.as_str().map(str::to_string))
                .collect()
        };
        Self {
            id: s["id"].as_str().map(str::to_string),
            source,
            seconds: TextEdit::new(
                &s["seconds"]
                    .as_f64()
                    .map_or("5".to_string(), |n| format!("{n:.0}")),
            ),
            // Una tarjeta se describe sola: su descripción no se enseña.
            prompt: TextEdit::new(&if source == "card" {
                String::new()
            } else {
                get("prompt")
            }),
            dialogue: TextEdit::new(&get("dialogue")),
            card_kind: kind,
            c_title: TextEdit::new(card["title"].as_str().unwrap_or_default()),
            c_sub: TextEdit::new(card["sub"].as_str().unwrap_or_default()),
            c_value: TextEdit::new(card["value"].as_str().unwrap_or_default()),
            c_items: TextEdit::new(&items.join("\n")),
            characters: s["character_ids"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|i| i.as_str().map(str::to_string))
                .collect(),
        }
    }

    /// El trozo del PATCH que describe esta escena.
    pub fn to_json(&self) -> Value {
        let seconds: f64 = self.seconds.text.trim().parse().unwrap_or(5.0);
        let mut v = json!({"seconds": seconds, "source": self.source, "dialogue": self.dialogue.text.trim()});
        if let Some(id) = &self.id {
            v["id"] = json!(id);
        }
        if self.source == "card" {
            let lines: Vec<&str> = self
                .c_items
                .text
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect();
            let columns: Vec<Value> = lines
                .iter()
                .take(2)
                .map(|l| {
                    let (label, body) = l.split_once(':').unwrap_or(("", l));
                    json!({"label": label.trim(), "text": body.trim()})
                })
                .collect();
            v["card"] = json!({"kind": self.card_kind, "title": self.c_title.text.trim(), "sub": self.c_sub.text.trim(), "value": self.c_value.text.trim(), "items": lines, "columns": columns});
        } else {
            v["prompt"] = json!(self.prompt.text.trim());
            v["character_ids"] = json!(self.characters);
        }
        v
    }
}

/// Lo que se edita de un personaje (su rostro, su imagen y su voz los maneja el gateway).
pub struct CharEdit {
    pub id: Option<String>,
    pub name: TextEdit,
    pub description: TextEdit,
}

impl CharEdit {
    pub fn blank(name: &str) -> Self {
        Self {
            id: None,
            name: TextEdit::new(name),
            description: TextEdit::new(""),
        }
    }

    pub fn from_json(c: &Value) -> Self {
        Self {
            id: c["id"].as_str().map(str::to_string),
            name: TextEdit::new(c["name"].as_str().unwrap_or_default()),
            description: TextEdit::new(c["description"].as_str().unwrap_or_default()),
        }
    }

    pub fn to_json(&self) -> Value {
        let mut v =
            json!({"name": self.name.text.trim(), "description": self.description.text.trim()});
        if let Some(id) = &self.id {
            v["id"] = json!(id);
        }
        v
    }
}

pub struct VideoUi {
    pub selected: Option<String>,
    pub new_title: TextEdit,
    pub new_brief: TextEdit,
    pub new_res: &'static str,
    pub new_aspect: &'static str,
    pub new_preset: &'static str,
    pub new_narrator: Option<String>,
    pub title: TextEdit,
    pub brief: TextEdit,
    pub mood: TextEdit,
    pub scenes: Vec<SceneEdit>,
    pub chars: Vec<CharEdit>,
    pub spare_char: CharEdit,
    /// Ruta de la foto de rostro que se sube y la confirmación de que es suya o tiene permiso.
    pub face_path: TextEdit,
    pub face_consent: bool,
    /// Clonar una voz: nombre, ruta de la muestra de audio y confirmación de que la voz es suya o tiene permiso.
    pub clone_name: TextEdit,
    pub clone_path: TextEdit,
    pub clone_consent: bool,
    /// Escena de reserva para los campos de una escena que ya no existe.
    pub spare: SceneEdit,
    /// De qué proyecto y estado salieron los campos: al cambiar, se vuelven a cargar del servidor.
    loaded_for: Option<(String, String)>,
    pub created: Arc<Mutex<Option<String>>>,
    /// Lo que la IA propuso ("improve" o "script") y todavía no se pasó a los campos.
    pub ai: Arc<Mutex<Option<(String, Value)>>>,
    /// Archivo elegido en el diálogo del sistema: a qué campo va (`face` o `clone`) y su ruta.
    pub picked: Arc<Mutex<Option<(String, String)>>>,
    /// El guion que acompaña a las escenas (lo escribe la IA; se guarda con el reel).
    pub script: String,
}

impl Default for VideoUi {
    fn default() -> Self {
        Self {
            selected: None,
            new_title: TextEdit::new(""),
            new_brief: TextEdit::new(""),
            new_res: "720p",
            new_aspect: "9:16",
            new_preset: "swiss",
            new_narrator: None,
            title: TextEdit::new(""),
            brief: TextEdit::new(""),
            mood: TextEdit::new(""),
            scenes: vec![],
            chars: vec![],
            spare_char: CharEdit::blank(""),
            face_path: TextEdit::new(""),
            face_consent: false,
            clone_name: TextEdit::new(""),
            clone_path: TextEdit::new(""),
            clone_consent: false,
            spare: SceneEdit::blank("clip"),
            loaded_for: None,
            created: Default::default(),
            ai: Default::default(),
            picked: Default::default(),
            script: String::new(),
        }
    }
}

/// Abre el selector de archivos del sistema en otro hilo; la ruta elegida llega por `picked` y se vuelca en el campo `target`.
fn pick_into(s: &mut State, target: &'static str) {
    let slot = s.video_ui.picked.clone();
    std::thread::spawn(move || {
        if let Ok(Some(path)) = crate::files::pick() {
            *slot.lock().unwrap() = Some((target.to_string(), path.to_string_lossy().into_owned()));
        }
    });
}

impl VideoUi {
    /// Carga los campos del proyecto elegido cuando cambia de proyecto o termina de producirse.
    pub fn sync_with(&mut self, project: Option<&Value>) {
        if let Some(id) = self.created.lock().unwrap().take() {
            self.selected = Some(id);
        }
        if let Some((target, path)) = self.picked.lock().unwrap().take() {
            if target == "face" {
                self.face_path = TextEdit::new(&path);
            } else {
                self.clone_path = TextEdit::new(&path);
            }
        }
        let Some(p) = project else { return };
        if let Some((kind, v)) = self.ai.lock().unwrap().take() {
            if kind == "improve" {
                self.title = TextEdit::new(v["title"].as_str().unwrap_or_default());
                self.brief = TextEdit::new(v["brief"].as_str().unwrap_or_default());
            } else {
                self.script = v["script"].as_str().unwrap_or_default().to_string();
                self.scenes = v["scenes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(SceneEdit::from_json)
                    .collect();
            }
        }
        let (id, status) = (
            p["id"].as_str().unwrap_or_default().to_string(),
            p["status"].as_str().unwrap_or_default().to_string(),
        );
        // Se recarga al cambiar de proyecto o cuando termina de producirse (las escenas ya tienen sus clips); no mientras se escribe.
        let reload = match &self.loaded_for {
            None => true,
            Some((last_id, last_status)) => {
                *last_id != id || (last_status == "producing" && status != "producing")
            }
        };
        self.loaded_for = Some((id, status));
        if !reload {
            return;
        }
        self.title = TextEdit::new(p["title"].as_str().unwrap_or_default());
        self.brief = TextEdit::new(p["brief"].as_str().unwrap_or_default());
        self.mood = TextEdit::new(p["style"]["music"]["mood"].as_str().unwrap_or_default());
        self.scenes = p["scenes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(SceneEdit::from_json)
            .collect();
        self.script = p["script"].as_str().unwrap_or_default().to_string();
        self.chars = p["characters"]
            .as_array()
            .into_iter()
            .flatten()
            .map(CharEdit::from_json)
            .collect();
    }

    /// Lo que se guarda al pulsar «Guardar cambios».
    pub fn save_body(&self) -> Value {
        json!({
            "title": self.title.text.trim(), "brief": self.brief.text.trim(),
            "script": self.script,
            "style": {"music": {"mood": self.mood.text.trim()}},
            "characters": self.chars.iter().map(CharEdit::to_json).collect::<Vec<_>>(),
            "scenes": self.scenes.iter().map(SceneEdit::to_json).collect::<Vec<_>>(),
        })
    }
}

// ─── piezas ──────────────────────────────────────────────────────────────────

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

fn label(t: &str) -> El {
    text(t.to_string())
        .font(mono(10.0, 1.2))
        .color(th::text_muted())
}

fn note(t: &str, tone: Color) -> El {
    text(t.to_string()).font(type_::LABEL).color(tone).wrap()
}

fn act(s: &mut State, method: &'static str, path: String, body: Option<Value>, done: &'static str) {
    if let Some(c) = s.settings.conn.clone() {
        s.video.act(&c, method, path, body, done);
    }
}

/// Pide a la IA que mejore el título y la idea, o que proponga el guion y las escenas con lo que hay escrito.
fn ask_ai(s: &mut State, project: &Value, script: bool) {
    let Some(conn) = s.settings.conn.clone() else {
        return;
    };
    let u = &s.video_ui;
    let characters: Vec<Value> = project["characters"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| json!({"id": c["id"], "name": c["name"], "description": c["description"], "voice_expressive": false}))
        .collect();
    let mode = if characters.is_empty() {
        "voiceover"
    } else {
        "avatar"
    };
    let body = json!({
        "title": u.title.text.trim(), "brief": u.brief.text.trim(), "aspect_ratio": project["aspect_ratio"],
        "target_seconds": project["target_seconds"], "characters": characters, "mode": mode,
    });
    let slot = s.video_ui.ai.clone();
    let (path, kind) = if script {
        ("/api/video/script", "script")
    } else {
        ("/api/video/improve", "improve")
    };
    s.video.ask(&conn, path, body, kind, slot);
}

/// «Investigar y escribir»: busca en la web y propone un título y una idea nuevos.
fn research_ai(s: &mut State, project: &Value) {
    let Some(conn) = s.settings.conn.clone() else {
        return;
    };
    let u = &s.video_ui;
    let names: Vec<Value> = project["characters"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| c["name"].clone())
        .collect();
    let body = json!({"title": u.title.text.trim(), "brief": u.brief.text.trim(), "aspect_ratio": project["aspect_ratio"], "target_seconds": project["target_seconds"], "characters": names});
    let slot = s.video_ui.ai.clone();
    s.video.research(&conn, body, slot);
}

fn pick_scene<'a>(s: &'a mut State, i: usize) -> &'a mut SceneEdit {
    if i < s.video_ui.scenes.len() {
        &mut s.video_ui.scenes[i]
    } else {
        &mut s.video_ui.spare
    }
}

fn pick_char<'a>(s: &'a mut State, i: usize) -> &'a mut CharEdit {
    if i < s.video_ui.chars.len() {
        &mut s.video_ui.chars[i]
    } else {
        &mut s.video_ui.spare_char
    }
}

fn banner(s: &State) -> El {
    let d = &s.video.shown;
    let mut b = col().w_full().gap(6.0);
    if let Some(e) = &d.error {
        b = b.child(note(e, th::red()));
    }
    if let Some(n) = &d.notice {
        b = b.child(note(n, th::green()));
    }
    b
}

fn section(title: &str, sub: &str, body: El) -> El {
    cardx()
        .w_full()
        .padding(20.0)
        .gap(14.0)
        .child(
            col()
                .gap(2.0)
                .child(
                    text(title.to_string())
                        .font(TextStyle::new(15.0, 700.0))
                        .color(th::foreground()),
                )
                .child(
                    text(sub.to_string())
                        .font(TextStyle::new(12.0, 400.0))
                        .color(th::muted_foreground())
                        .wrap(),
                ),
        )
        .child(body)
}

// ─── vista ───────────────────────────────────────────────────────────────────

pub fn view(s: &State) -> El {
    let d = &s.video.shown;
    let mut content = col().w_full().gap(20.0).child(header(
        "Producción",
        "Estudio",
        "de video",
        "Reels verticales con clips de Gemini, tarjetas de gráficos y tu voz.",
        Some(refresh_button(s)),
    ));
    content = content.child(banner(s));
    if d.loaded && !d.enabled {
        content = content.child(note(
            "Conecta una API key de Gemini en Ajustes → Proveedores para producir reels.",
            th::amber(),
        ));
    }
    content = content.child(new_reel(s)).child(projects(s));
    if let Some(p) = s
        .video_ui
        .selected
        .as_deref()
        .and_then(|id| s.video.project(id))
    {
        content = content.child(editor(s, p));
    }
    page(content)
}

fn refresh_button(s: &State) -> El {
    row()
        .key("video/refresh")
        .gap(8.0)
        .center_y()
        .px(14.0)
        .py(9.0)
        .radius(10.0)
        .fill(th::glass_strong())
        .border(1.0, th::border_base())
        .child(rune::icon(&icons::REFRESH, 13.0).color(th::muted_foreground()))
        .child(
            text(if s.video.is_busy() {
                "ACTUALIZANDO…"
            } else {
                "ACTUALIZAR"
            })
            .font(mono(10.5, 1.2))
            .color(th::foreground()),
        )
        .tap(|s: &mut State| {
            if let Some(c) = s.settings.conn.clone() {
                s.video.refresh(&c);
            }
        })
}

fn pills(
    key: &str,
    items: &[(&'static str, &'static str)],
    current: &str,
    on: impl Fn(&mut State, &'static str) + Clone + 'static,
) -> El {
    let mut r = row().gap(8.0).flex_wrap();
    for (id, name) in items {
        let (id, on) = (*id, on.clone());
        r = r.child(pill(
            name.to_string(),
            format!("{key}/{id}"),
            current == id,
            move |s: &mut State| on(s, id),
        ));
    }
    r
}

fn new_reel(s: &State) -> El {
    let u = &s.video_ui;
    let d = &s.video.shown;
    let mut body = col().w_full().gap(12.0);
    body = body
        .child(label("TÍTULO"))
        .child(field(
            &u.new_title,
            "video/new/title".into(),
            "Ej.: Cómo usar IA para estudiar",
            |s| &mut s.video_ui.new_title,
        ))
        .child(label("IDEA (opcional)"))
        .child(field(
            &u.new_brief,
            "video/new/brief".into(),
            "De qué trata, para quién y con qué tono",
            |s| &mut s.video_ui.new_brief,
        ))
        .child(label("RESOLUCIÓN"))
        .child(pills(
            "video/new/res",
            &RESOLUTIONS.map(|r| (r, r)),
            u.new_res,
            |s, v| {
                s.video_ui.new_res = RESOLUTIONS
                    .iter()
                    .find(|r| **r == v)
                    .copied()
                    .unwrap_or("720p")
            },
        ))
        .child(label("FORMATO"))
        .child(pills(
            "video/new/aspect",
            &ASPECTS.map(|r| (r, r)),
            u.new_aspect,
            |s, v| {
                s.video_ui.new_aspect = ASPECTS.iter().find(|r| **r == v).copied().unwrap_or("9:16")
            },
        ))
        .child(label("ESTILO VISUAL"))
        .child(pills("video/new/preset", &PRESETS, u.new_preset, |s, v| {
            s.video_ui.new_preset = PRESETS
                .iter()
                .map(|p| p.0)
                .find(|p| *p == v)
                .unwrap_or("swiss")
        }));
    if d.voice_enabled && !d.voices.is_empty() {
        body = body.child(label("VOZ EN OFF (opcional; sin ella, narra Gemini)"));
        let mut r = row().gap(8.0).flex_wrap();
        r = r.child(pill(
            "Voz de Gemini".into(),
            "video/new/voice/none".into(),
            u.new_narrator.is_none(),
            |s: &mut State| s.video_ui.new_narrator = None,
        ));
        for v in d.voices.iter().take(10) {
            let (id, name) = (
                v["voice_id"].as_str().unwrap_or_default().to_string(),
                v["name"].as_str().unwrap_or_default().to_string(),
            );
            let active = u.new_narrator.as_deref() == Some(id.as_str());
            r = r.child(pill(
                name,
                format!("video/new/voice/{id}"),
                active,
                move |s: &mut State| s.video_ui.new_narrator = Some(id.clone()),
            ));
        }
        body = body.child(r);
    }
    body = body.child(row().child(button(
        "Crear reel",
        "video/new/create".into(),
        th::blue(),
        |s: &mut State| {
            let u = &s.video_ui;
            let title = u.new_title.text.trim().to_string();
            if title.is_empty() {
                s.video.shown.error = Some("Ponle un título al reel.".into());
                return;
            }
            let body = create_body(
                &title,
                &u.new_brief.text,
                u.new_res,
                u.new_aspect,
                u.new_preset,
                u.new_narrator.as_deref(),
            );
            let created = s.video_ui.created.clone();
            if let Some(c) = s.settings.conn.clone() {
                s.video.create(&c, body, created);
            }
            s.video_ui.new_title = TextEdit::new("");
            s.video_ui.new_brief = TextEdit::new("");
        },
    )));
    section(
        "Nuevo reel",
        "Elige cómo se ve y cómo suena; las escenas las escribes después.",
        body,
    )
}

fn projects(s: &State) -> El {
    let d = &s.video.shown;
    let mut list = col().w_full().gap(10.0);
    if d.projects.is_empty() {
        list = list.child(
            col().w_full().padding(28.0).center().child(
                text(
                    if d.loaded {
                        "Todavía no hay reels. Crea el primero arriba."
                    } else {
                        "Cargando…"
                    }
                    .to_string(),
                )
                .font(type_::BODY)
                .color(th::text_muted()),
            ),
        );
    }
    for p in &d.projects {
        let id = p["id"].as_str().unwrap_or_default().to_string();
        let open = s.video_ui.selected.as_deref() == Some(id.as_str());
        let status = p["status"].as_str().unwrap_or_default();
        let tone = match status {
            "done" => th::green(),
            "failed" => th::red(),
            "producing" => th::amber(),
            _ => th::muted_foreground(),
        };
        let scenes = p["scenes"].as_array().map_or(0, Vec::len);
        list = list.child(
            cardx()
                .key(format!("video/project/{id}"))
                .w_full()
                .padding(16.0)
                .gap(8.0)
                .fill(if open {
                    th::nav_active_fill()
                } else {
                    th::card()
                })
                .child(
                    text(p["title"].as_str().unwrap_or_default().to_string())
                        .font(TextStyle::new(14.5, 700.0))
                        .color(th::foreground()),
                )
                .child(
                    row()
                        .gap(8.0)
                        .flex_wrap()
                        .center_y()
                        .child(chip(status_label(status), tone))
                        .child(chip(&format!("{scenes} ESCENAS"), th::muted_foreground()))
                        .child(chip(
                            &format!(
                                "{} · {}",
                                p["aspect_ratio"].as_str().unwrap_or("9:16"),
                                p["resolution"].as_str().unwrap_or("720p")
                            ),
                            th::muted_foreground(),
                        ))
                        .child(chip(&usd(&p["cost"]["total_usd"]), th::amber())),
                )
                .tap(move |s: &mut State| {
                    s.video_ui.selected = if s.video_ui.selected.as_deref() == Some(id.as_str()) {
                        None
                    } else {
                        Some(id.clone())
                    };
                    s.video_ui.loaded_for_reset();
                }),
        );
    }
    section(
        "Tus reels",
        "Toca uno para escribir sus escenas y producirlo.",
        list,
    )
}

impl VideoUi {
    /// Fuerza a recargar los campos del proyecto elegido la próxima vez.
    pub fn loaded_for_reset(&mut self) {
        self.loaded_for = None;
    }
}

fn editor(s: &State, p: &Value) -> El {
    let id = p["id"].as_str().unwrap_or_default().to_string();
    let u = &s.video_ui;
    let producing = p["producing"] == true || p["status"] == "producing";
    let mut body = col().w_full().gap(16.0);
    body = body
        .child(label("TÍTULO"))
        .child(field(
            &u.title,
            format!("video/{id}/title"),
            "Título",
            |s| &mut s.video_ui.title,
        ))
        .child(label("IDEA"))
        .child(field(&u.brief, format!("video/{id}/brief"), "Idea", |s| {
            &mut s.video_ui.brief
        }));

    body = body.child(characters_panel(s, &id, p, producing));

    // Escenas
    let mut scenes = col().w_full().gap(12.0);
    if u.scenes.is_empty() {
        scenes = scenes.child(note("Agrega la primera escena: un clip de Gemini, una tarjeta de gráficos o una imagen con movimiento.", th::muted_foreground()));
    }
    for (i, sc) in u.scenes.iter().enumerate() {
        scenes = scenes.child(scene_card(
            &id,
            i,
            sc,
            p["scenes"][i]["status"].as_str().unwrap_or("pending"),
            &u.chars,
        ));
    }
    let id_add = id.clone();
    let add = row()
        .gap(8.0)
        .flex_wrap()
        .child(button(
            "+ Clip",
            format!("video/{id_add}/add/clip"),
            th::glass_strong(),
            |s: &mut State| s.video_ui.scenes.push(SceneEdit::blank("clip")),
        ))
        .child(button(
            "+ Tarjeta",
            format!("video/{id_add}/add/card"),
            th::glass_strong(),
            |s: &mut State| s.video_ui.scenes.push(SceneEdit::blank("card")),
        ))
        .child(button(
            "+ Imagen",
            format!("video/{id_add}/add/image"),
            th::glass_strong(),
            |s: &mut State| s.video_ui.scenes.push(SceneEdit::blank("image")),
        ));
    let (pj_a, pj_b, pj_c) = (p.clone(), p.clone(), p.clone());
    let writer = row()
        .gap(8.0)
        .flex_wrap()
        .child(button(
            "Investigar y escribir (busca en la web)",
            format!("video/{id}/ai/research"),
            th::glass_strong(),
            move |s: &mut State| research_ai(s, &pj_c),
        ))
        .child(button(
            "Mejorar título e idea con IA",
            format!("video/{id}/ai/improve"),
            th::glass_strong(),
            move |s: &mut State| ask_ai(s, &pj_a, false),
        ))
        .child(button(
            "Escribir escenas con IA (reemplaza las de abajo)",
            format!("video/{id}/ai/script"),
            th::glass_strong(),
            move |s: &mut State| ask_ai(s, &pj_b, true),
        ));
    body = body.child(label("ESCRITURA CON IA")).child(writer);
    body = body.child(label("ESCENAS")).child(scenes).child(add);

    // Guardar
    let (sid, save_producing) = (id.clone(), producing);
    body = body.child(row().gap(10.0).child(button(
        "Guardar cambios",
        format!("video/{id}/save"),
        th::blue(),
        move |s: &mut State| {
            if save_producing {
                return;
            }
            let body = s.video_ui.save_body();
            s.video_ui.loaded_for_reset();
            act(
                s,
                "PATCH",
                format!("/api/video/projects/{sid}"),
                Some(body),
                "Cambios guardados.",
            );
        },
    )));

    // Costo y producción
    body = body.child(cost_panel(&id, p, producing));

    // Acabado y voz
    body = body.child(finish_panel(s, &id, p));
    body = body.child(voice_panel(s, &id, p));

    // Bitácora y resultado
    body = body.child(activity_panel(p));
    if let Some(path) = p["final_path"].as_str().filter(|x| !x.is_empty()) {
        body = body.child(
            col()
                .w_full()
                .gap(6.0)
                .child(label("REEL TERMINADO"))
                .child(button(
                    "Ver el reel",
                    format!("video/{id}/watch"),
                    th::green().alpha(0.35),
                    {
                        let path = path.to_string();
                        move |_: &mut State| {
                            let _ = std::process::Command::new("xdg-open")
                                .arg(&path)
                                .stdin(std::process::Stdio::null())
                                .stdout(std::process::Stdio::null())
                                .stderr(std::process::Stdio::null())
                                .spawn();
                        }
                    },
                ))
                .child(
                    text(path.to_string())
                        .font(TextStyle::new(12.5, 400.0).mono())
                        .color(th::green())
                        .wrap()
                        .selectable(true),
                ),
        );
    }
    let del_id = id.clone();
    body = body.child(row().child(button(
        "Borrar reel",
        format!("video/{del_id}/delete"),
        th::red().alpha(0.25),
        move |s: &mut State| {
            s.video_ui.selected = None;
            act(
                s,
                "DELETE",
                format!("/api/video/projects/{del_id}"),
                None,
                "Reel borrado.",
            );
        },
    )));
    section(
        p["title"].as_str().unwrap_or("Reel"),
        "Escribe las escenas, aprueba el costo y produce.",
        body,
    )
}

fn scene_card(id: &str, i: usize, sc: &SceneEdit, status: &str, chars: &[CharEdit]) -> El {
    let tone = match status {
        "done" => th::green(),
        "failed" => th::red(),
        "generating" => th::amber(),
        _ => th::muted_foreground(),
    };
    let key = format!("video/{id}/scene/{i}");
    let mut c = cardx().w_full().padding(14.0).gap(10.0).fill(th::glass());
    c = c.child(
        row()
            .w_full()
            .gap(10.0)
            .center_y()
            .child(icon_box(&icons::VIDEO, tone, 30.0))
            .child(
                text(format!("Escena {}", i + 1))
                    .font(TextStyle::new(13.5, 700.0))
                    .color(th::foreground()),
            )
            .child(chip(
                match status {
                    "done" => "LISTA",
                    "failed" => "FALLÓ",
                    "generating" => "GENERANDO",
                    _ => "PENDIENTE",
                },
                tone,
            ))
            .child(row().grow(1.0))
            .child(button(
                "Quitar",
                format!("{key}/remove"),
                th::glass_strong(),
                move |s: &mut State| {
                    if i < s.video_ui.scenes.len() {
                        s.video_ui.scenes.remove(i);
                    }
                },
            )),
    );
    c = c.child(pills(
        &format!("{key}/source"),
        &SOURCES,
        sc.source,
        move |s, v| {
            pick_scene(s, i).source = SOURCES
                .iter()
                .map(|x| x.0)
                .find(|x| *x == v)
                .unwrap_or("clip")
        },
    ));
    c = c.child(label("SEGUNDOS")).child(field(
        &sc.seconds,
        format!("{key}/seconds"),
        "5",
        move |s| &mut pick_scene(s, i).seconds,
    ));
    if sc.source == "card" {
        c = c.child(pills(
            &format!("{key}/kind"),
            &CARD_KINDS,
            sc.card_kind,
            move |s, v| {
                pick_scene(s, i).card_kind = CARD_KINDS
                    .iter()
                    .map(|x| x.0)
                    .find(|x| *x == v)
                    .unwrap_or("title")
            },
        ));
        c = c.child(label("TÍTULO DE LA TARJETA")).child(field(
            &sc.c_title,
            format!("{key}/ctitle"),
            "Texto principal",
            move |s| &mut pick_scene(s, i).c_title,
        ));
        if sc.card_kind == "stat" {
            c = c.child(label("CIFRA")).child(field(
                &sc.c_value,
                format!("{key}/cvalue"),
                "73 %",
                move |s| &mut pick_scene(s, i).c_value,
            ));
        }
        if matches!(sc.card_kind, "title" | "stat" | "quote" | "cta") {
            c = c.child(label("TEXTO DE APOYO")).child(field(
                &sc.c_sub,
                format!("{key}/csub"),
                "Opcional",
                move |s| &mut pick_scene(s, i).c_sub,
            ));
        }
        if matches!(sc.card_kind, "list" | "compare") {
            let hint = if sc.card_kind == "list" {
                "Un elemento por línea (hasta 5)"
            } else {
                "Dos líneas: «Antes: texto» y «Después: texto»"
            };
            c = c
                .child(label(if sc.card_kind == "list" {
                    "ELEMENTOS"
                } else {
                    "COLUMNAS"
                }))
                .child(field(
                    &sc.c_items,
                    format!("{key}/citems"),
                    hint,
                    move |s| &mut pick_scene(s, i).c_items,
                ));
        }
    } else {
        let what = if sc.source == "image" {
            "QUÉ SE VE (texto entre comillas)"
        } else {
            "QUÉ SE VE EN EL CLIP"
        };
        c = c.child(label(what)).child(field(
            &sc.prompt,
            format!("{key}/prompt"),
            "Describe la escena",
            move |s| &mut pick_scene(s, i).prompt,
        ));
        // Quién sale: solo los clips llevan personajes (hasta 2); las tarjetas y las imágenes de apoyo no.
        let saved: Vec<&CharEdit> = chars.iter().filter(|c| c.id.is_some()).collect();
        if sc.source == "clip" && !saved.is_empty() {
            let mut who = row().gap(8.0).flex_wrap();
            for ch in saved {
                let cid = ch.id.clone().unwrap_or_default();
                let on = sc.characters.contains(&cid);
                let name = ch.name.text.trim().to_string();
                let (cid2, k) = (cid.clone(), format!("{key}/who/{cid}"));
                who = who.child(pill(
                    if name.is_empty() {
                        "Personaje".to_string()
                    } else {
                        name
                    },
                    k,
                    on,
                    move |s: &mut State| {
                        let sc = pick_scene(s, i);
                        if let Some(at) = sc.characters.iter().position(|x| *x == cid2) {
                            sc.characters.remove(at);
                        } else if sc.characters.len() < 2 {
                            sc.characters.push(cid2.clone());
                        }
                    },
                ));
            }
            c = c.child(label("QUIÉN SALE (hasta 2)")).child(who);
        }
    }
    c.child(label("LO QUE SE DICE (voz en off)")).child(field(
        &sc.dialogue,
        format!("{key}/dialogue"),
        "Vacío = sin voz",
        move |s| &mut pick_scene(s, i).dialogue,
    ))
}

/// Personajes del reel: su rostro (foto propia con permiso) o una imagen que dibuja Gemini, su voz y los avatares guardados.
fn characters_panel(s: &State, id: &str, p: &Value, producing: bool) -> El {
    let u = &s.video_ui;
    let d = &s.video.shown;
    let mut r = col().w_full().gap(10.0).child(label("PERSONAJES"));
    let server: Vec<&Value> = p["characters"].as_array().into_iter().flatten().collect();
    if u.chars.is_empty() {
        r = r.child(note("Sin personajes: el reel se narra con una voz en off. Agrega uno para que salga en los clips y hable con sincronía de labios.", th::muted_foreground()));
    }
    for (i, ch) in u.chars.iter().enumerate() {
        let key = format!("video/{id}/char/{i}");
        let saved = ch
            .id
            .as_ref()
            .and_then(|cid| server.iter().find(|c| c["id"] == cid.as_str()).copied());
        let mut c = cardx().w_full().padding(14.0).gap(10.0).fill(th::glass());
        let mut head = row().w_full().gap(10.0).center_y().child(
            text(format!("Personaje {}", i + 1))
                .font(TextStyle::new(13.5, 700.0))
                .color(th::foreground()),
        );
        if let Some(sv) = saved {
            if sv["face_path"].as_str().is_some_and(|x| !x.is_empty()) {
                head = head.child(chip("ROSTRO PROPIO", th::green()));
            } else if sv["image_path"].as_str().is_some_and(|x| !x.is_empty()) {
                head = head.child(chip("IMAGEN LISTA", th::blue()));
            }
            if let Some(v) = sv["voice_name"].as_str().filter(|x| !x.is_empty()) {
                head = head.child(chip(&format!("VOZ {v}"), th::muted_foreground()));
            }
        } else {
            head = head.child(chip("SIN GUARDAR", th::amber()));
        }
        head = head.child(row().grow(1.0)).child(button(
            "Quitar",
            format!("{key}/remove"),
            th::glass_strong(),
            move |s: &mut State| {
                if i < s.video_ui.chars.len() {
                    s.video_ui.chars.remove(i);
                }
            },
        ));
        c = c.child(head);
        c = c.child(label("NOMBRE")).child(field(
            &ch.name,
            format!("{key}/name"),
            "Nombre",
            move |s| &mut pick_char(s, i).name,
        ));
        c = c.child(label("CÓMO SE VE (ropa, estilo)")).child(field(
            &ch.description,
            format!("{key}/desc"),
            "Ej.: chaqueta roja, aire profesional",
            move |s| &mut pick_char(s, i).description,
        ));
        if let (Some(sv), Some(cid)) = (saved, ch.id.clone()) {
            let has_face = sv["face_path"].as_str().is_some_and(|x| !x.is_empty());
            let mut acts = row().gap(8.0).flex_wrap();
            let (pid, cid2) = (id.to_string(), cid.clone());
            if !producing {
                acts = acts.child(button(
                    if has_face {
                        "Dibujar con mi rostro (≈0.04 USD)"
                    } else {
                        "Dibujar personaje (≈0.04 USD)"
                    },
                    format!("{key}/image"),
                    th::glass_strong(),
                    move |s: &mut State| {
                        act(
                            s,
                            "POST",
                            format!("/api/video/projects/{pid}/characters/{cid2}/image"),
                            None,
                            "Imagen del personaje lista.",
                        );
                    },
                ));
            }
            if has_face && !producing {
                let (pid, cid2) = (id.to_string(), cid.clone());
                acts = acts.child(button(
                    "Quitar rostro",
                    format!("{key}/noface"),
                    th::glass_strong(),
                    move |s: &mut State| {
                        act(
                            s,
                            "DELETE",
                            format!("/api/video/projects/{pid}/characters/{cid2}/face"),
                            None,
                            "Rostro quitado.",
                        );
                    },
                ));
            }
            c = c.child(acts);
            // Voz del personaje: la de ElevenLabs que se elija habla en sus escenas.
            if d.voice_enabled && !d.voices.is_empty() {
                let current = sv["voice_id"].as_str().map(str::to_string);
                let mut voices = row().gap(8.0).flex_wrap();
                let all: Vec<Value> = u.chars.iter().map(CharEdit::to_json).collect();
                for v in d.voices.iter().take(10) {
                    let (vid, name) = (
                        v["voice_id"].as_str().unwrap_or_default().to_string(),
                        v["name"].as_str().unwrap_or_default().to_string(),
                    );
                    let (pid, cid2, all2, vid2, name2) = (
                        id.to_string(),
                        cid.clone(),
                        all.clone(),
                        vid.clone(),
                        name.clone(),
                    );
                    voices = voices.child(pill(
                        name,
                        format!("{key}/voice/{vid}"),
                        current.as_deref() == Some(vid.as_str()),
                        move |s: &mut State| {
                            let mut list = all2.clone();
                            for c in list.iter_mut().filter(|c| c["id"] == cid2.as_str()) {
                                c["voice_id"] = json!(vid2);
                                c["voice_name"] = json!(name2);
                            }
                            act(
                                s,
                                "PATCH",
                                format!("/api/video/projects/{pid}"),
                                Some(json!({"characters": list})),
                                "Voz del personaje elegida.",
                            );
                        },
                    ));
                }
                c = c.child(label("VOZ DEL PERSONAJE")).child(voices);
            }
            // Foto propia: la ruta del archivo y la confirmación de que el rostro es suyo o tiene permiso.
            if !producing {
                let (pid, cid2) = (id.to_string(), cid.clone());
                c = c
                    .child(label("SUBIR MI ROSTRO (ruta de una foto JPEG, PNG o WebP)"))
                    .child(field(
                        &u.face_path,
                        format!("{key}/facepath"),
                        "/home/…/foto.jpg",
                        |s| &mut s.video_ui.face_path,
                    ))
                    .child(row().child(button(
                        "Elegir foto…",
                        format!("{key}/pickface"),
                        th::blue(),
                        |s: &mut State| pick_into(s, "face"),
                    )))
                    .child(toggle(
                        format!("{key}/consent"),
                        "El rostro es mío o tengo permiso: sí",
                        "El rostro es mío o tengo permiso: no",
                        u.face_consent,
                        |s: &mut State| s.video_ui.face_consent = !s.video_ui.face_consent,
                    ))
                    .child(row().child(button(
                        "Subir rostro",
                        format!("{key}/upload"),
                        th::blue(),
                        move |s: &mut State| {
                            let path = s.video_ui.face_path.text.trim().to_string();
                            let consent = s.video_ui.face_consent;
                            match std::fs::read(&path) {
                                Ok(bytes) => {
                                    use base64::Engine;
                                    let b64 =
                                        base64::engine::general_purpose::STANDARD.encode(bytes);
                                    act(
                                        s,
                                        "POST",
                                        format!("/api/video/projects/{pid}/characters/{cid2}/face"),
                                        Some(json!({"image_b64": b64, "consent": consent})),
                                        "Rostro guardado.",
                                    );
                                }
                                Err(e) => s.video.fail(format!("No pude leer la foto: {e}")),
                            }
                        },
                    )));
            }
        } else {
            c = c.child(note(
                "Guarda los cambios para poder dibujarlo, ponerle voz o subir un rostro.",
                th::muted_foreground(),
            ));
        }
        r = r.child(c);
    }
    let mut add = row().gap(8.0).flex_wrap();
    if u.chars.len() < 4 {
        add = add.child(button(
            "+ Personaje",
            format!("video/{id}/char/add"),
            th::glass_strong(),
            |s: &mut State| {
                let name = if s.video_ui.chars.is_empty() {
                    "Protagonista"
                } else {
                    "Personaje"
                };
                s.video_ui.chars.push(CharEdit::blank(name));
            },
        ));
    }
    r = r.child(add);
    // Mis avatares: rostros ya subidos, con su nombre y su voz, listos para usarse sin volver a subir la foto.
    let avatars: Vec<&Value> = d
        .avatars
        .iter()
        .filter(|a| a["available"] == true)
        .collect();
    if !avatars.is_empty() && u.chars.len() < 4 && !producing {
        let mut row_av = row().gap(8.0).flex_wrap();
        for a in avatars.iter().take(12) {
            let (aid, name) = (
                a["id"].as_str().unwrap_or_default().to_string(),
                a["name"].as_str().unwrap_or("Avatar").to_string(),
            );
            let pid = id.to_string();
            row_av = row_av.child(pill(
                format!("Usar «{name}»"),
                format!("video/{id}/avatar/{aid}"),
                false,
                move |s: &mut State| {
                    s.video_ui.loaded_for_reset();
                    act(
                        s,
                        "POST",
                        format!("/api/video/projects/{pid}/avatars/{aid}"),
                        Some(json!({})),
                        "Avatar agregado al reel.",
                    );
                },
            ));
        }
        r = r.child(label("MIS AVATARES")).child(row_av);
    }
    r
}

fn cost_panel(id: &str, p: &Value, producing: bool) -> El {
    let cost = &p["cost"];
    let total = cost["total_usd"].as_f64().unwrap_or(0.0);
    let approved = p["approved_cost_usd"].as_f64();
    let is_approved = approved.is_some_and(|a| a + 1e-9 >= total);
    let pending = cost["pending_scenes"].as_u64().unwrap_or(0);
    let mut r = col().w_full().gap(10.0).child(label("COSTO"));
    r = r.child(
        row()
            .gap(8.0)
            .flex_wrap()
            .child(chip(
                &format!("CLIPS {}", usd(&cost["estimated_usd"])),
                th::muted_foreground(),
            ))
            .child(chip(
                &format!("IMÁGENES {}", usd(&cost["images_usd"])),
                th::muted_foreground(),
            ))
            .child(chip(
                &format!("MÚSICA {}", usd(&cost["music_usd"])),
                th::muted_foreground(),
            ))
            .child(chip(
                &format!("TOTAL {}", usd(&cost["total_usd"])),
                th::amber(),
            ))
            .child(chip(
                &format!("GASTADO {}", usd(&p["spent_usd"])),
                th::muted_foreground(),
            )),
    );
    let mut actions = row().gap(10.0).flex_wrap();
    let (a_id, p_id, r_id) = (id.to_string(), id.to_string(), id.to_string());
    if pending > 0 && !is_approved && !producing {
        actions = actions.child(button(
            &format!("Aprobar {}", usd(&cost["total_usd"])),
            format!("video/{id}/approve"),
            th::blue(),
            move |s: &mut State| {
                act(
                    s,
                    "POST",
                    format!("/api/video/projects/{a_id}/approve"),
                    None,
                    "Costo aprobado.",
                )
            },
        ));
    }
    if (is_approved || pending == 0)
        && !producing
        && p["scenes"].as_array().is_some_and(|a| !a.is_empty())
        && p["final_path"].is_null()
    {
        actions = actions.child(button(
            "Producir reel",
            format!("video/{id}/produce"),
            th::green().alpha(0.35),
            move |s: &mut State| {
                act(
                    s,
                    "POST",
                    format!("/api/video/projects/{p_id}/produce"),
                    None,
                    "Producción iniciada.",
                )
            },
        ));
    }
    if is_approved && !producing {
        actions = actions.child(button(
            "Quitar aprobación",
            format!("video/{id}/revoke"),
            th::glass_strong(),
            move |s: &mut State| {
                act(
                    s,
                    "POST",
                    format!("/api/video/projects/{r_id}/revoke"),
                    None,
                    "Aprobación retirada.",
                )
            },
        ));
    }
    if producing {
        actions = actions.child(note(
            "Produciendo… esto puede tardar varios minutos.",
            th::amber(),
        ));
    }
    let redub = cost["redub_available"].as_u64().unwrap_or(0) > 0;
    if redub && !producing {
        let rid = id.to_string();
        actions = actions.child(button(
            "Rehacer la voz (sin costo de video)",
            format!("video/{id}/redub"),
            th::glass_strong(),
            move |s: &mut State| {
                act(
                    s,
                    "POST",
                    format!("/api/video/projects/{rid}/redub"),
                    None,
                    "Rehaciendo la voz.",
                )
            },
        ));
    }
    r.child(actions)
}

fn toggle(
    key: String,
    on_label: &str,
    off_label: &str,
    on: bool,
    press: impl Fn(&mut State) + 'static,
) -> El {
    pill(
        if on { on_label } else { off_label }.to_string(),
        key,
        on,
        press,
    )
}

fn finish_panel(s: &State, id: &str, p: &Value) -> El {
    let style = &p["style"];
    let mut r = col().w_full().gap(10.0).child(label("ACABADO"));
    let ident = p["identity"]["preset"]
        .as_str()
        .unwrap_or("swiss")
        .to_string();
    let idc = id.to_string();
    r = r.child(label("ESTILO VISUAL")).child(pills(
        &format!("video/{id}/preset"),
        &PRESETS,
        &ident,
        move |s, v| {
            act(
                s,
                "PATCH",
                format!("/api/video/projects/{idc}"),
                Some(json!({"identity": {"preset": v}})),
                "Estilo cambiado.",
            )
        },
    ));
    let tr = style["transition"]["type"]
        .as_str()
        .unwrap_or("fade")
        .to_string();
    let idt = id.to_string();
    r = r.child(label("TRANSICIÓN")).child(pills(
        &format!("video/{id}/transition"),
        &TRANSITIONS,
        &tr,
        move |s, v| {
            act(
                s,
                "PATCH",
                format!("/api/video/projects/{idt}"),
                Some(json!({"style": {"transition": {"type": v}}})),
                "Transición cambiada.",
            )
        },
    ));
    let (subs, music) = (p["subtitles"] == true, style["music"]["enabled"] == true);
    let (ids, idm) = (id.to_string(), id.to_string());
    r = r.child(
        row()
            .gap(8.0)
            .flex_wrap()
            .child(toggle(
                format!("video/{id}/subs"),
                "Subtítulos: sí",
                "Subtítulos: no",
                subs,
                move |s: &mut State| {
                    act(
                        s,
                        "PATCH",
                        format!("/api/video/projects/{ids}"),
                        Some(json!({"subtitles": !subs})),
                        "Subtítulos cambiados.",
                    )
                },
            ))
            .child(toggle(
                format!("video/{id}/music"),
                "Música de fondo: sí",
                "Música de fondo: no",
                music,
                move |s: &mut State| {
                    act(
                        s,
                        "PATCH",
                        format!("/api/video/projects/{idm}"),
                        Some(json!({"style": {"music": {"enabled": !music}}})),
                        "Música cambiada.",
                    )
                },
            )),
    );
    if music {
        r = r.child(label("ÁNIMO DE LA MÚSICA (opcional)")).child(field(
            &s.video_ui.mood,
            format!("video/{id}/mood"),
            "Ej.: piano cálido y tranquilo",
            |s| &mut s.video_ui.mood,
        ));
        if p["status"] == "done" {
            let idr = id.to_string();
            r = r.child(row().child(button(
                if p["music"].is_null() {
                    "Agregar música (≈0.08 USD)"
                } else {
                    "Rehacer música (≈0.08 USD)"
                },
                format!("video/{id}/remix"),
                th::glass_strong(),
                move |s: &mut State| {
                    act(
                        s,
                        "POST",
                        format!("/api/video/projects/{idr}/music"),
                        None,
                        "Componiendo la música.",
                    )
                },
            )));
        }
    }
    r
}

fn voice_panel(s: &State, id: &str, p: &Value) -> El {
    let d = &s.video.shown;
    let mut r = col().w_full().gap(10.0).child(label("VOZ EN OFF"));
    let current = p["narrator"]["voice_id"].as_str().map(str::to_string);
    let idn = id.to_string();
    let mut voices = row().gap(8.0).flex_wrap();
    voices = voices.child(pill(
        "Voz de Gemini".into(),
        format!("video/{id}/voice/none"),
        current.is_none(),
        move |s: &mut State| {
            act(
                s,
                "PATCH",
                format!("/api/video/projects/{idn}"),
                Some(json!({"narrator": Value::Null})),
                "Narra Gemini.",
            )
        },
    ));
    for v in d.voices.iter().take(12) {
        let (vid, name) = (
            v["voice_id"].as_str().unwrap_or_default().to_string(),
            v["name"].as_str().unwrap_or_default().to_string(),
        );
        let active = current.as_deref() == Some(vid.as_str());
        let idv = id.to_string();
        let (vid2, name2) = (vid.clone(), name.clone());
        voices = voices.child(pill(
            name,
            format!("video/{id}/voice/{vid}"),
            active,
            move |s: &mut State| {
                act(
                    s,
                    "PATCH",
                    format!("/api/video/projects/{idv}"),
                    Some(json!({"narrator": {"voice_id": vid2, "voice_name": name2}})),
                    "Voz elegida.",
                )
            },
        ));
    }
    r = r.child(voices);
    if !d.voice_enabled {
        r = r.child(note(
            "Para narrar con tu voz conecta una API key de ElevenLabs en Ajustes → Proveedores.",
            th::muted_foreground(),
        ));
    }
    if current.is_some() {
        let fx = p["narrator"]["voice_settings"]["fx"]
            .as_str()
            .unwrap_or("studio")
            .to_string();
        let idf = id.to_string();
        r = r.child(label("EFECTO DE VOZ")).child(pills(
            &format!("video/{id}/fx"),
            &FX,
            &fx,
            move |s, v| {
                act(
                    s,
                    "PATCH",
                    format!("/api/video/projects/{idf}"),
                    Some(json!({"narrator": {"voice_settings": {"fx": v}}})),
                    "Efecto cambiado.",
                )
            },
        ));
    }
    if d.voice_enabled {
        let u = &s.video_ui;
        r = r
            .child(label("CLONAR MI VOZ (ruta de una muestra de 1 a 5 minutos, MP3, WAV o M4A)"))
            .child(field(&u.clone_name, format!("video/{id}/clone/name"), "Nombre de la voz", |s| &mut s.video_ui.clone_name))
            .child(field(&u.clone_path, format!("video/{id}/clone/path"), "/home/…/muestra.mp3", |s| &mut s.video_ui.clone_path))
            .child(row().child(button("Elegir muestra…", format!("video/{id}/clone/pick"), th::blue(), |s: &mut State| pick_into(s, "clone"))))
            .child(toggle(
                format!("video/{id}/clone/consent"),
                "La voz es mía o tengo permiso: sí",
                "La voz es mía o tengo permiso: no",
                u.clone_consent,
                |s: &mut State| s.video_ui.clone_consent = !s.video_ui.clone_consent,
            ))
            .child(row().child(button("Clonar voz", format!("video/{id}/clone/go"), th::blue(), |s: &mut State| {
                let (name, path, consent) = (s.video_ui.clone_name.text.trim().to_string(), s.video_ui.clone_path.text.trim().to_string(), s.video_ui.clone_consent);
                match std::fs::read(&path) {
                    Ok(bytes) => {
                        use base64::Engine;
                        let mime = match path.rsplit('.').next().map(str::to_lowercase).as_deref() {
                            Some("wav") => "audio/wav",
                            Some("m4a") | Some("mp4") => "audio/mp4",
                            Some("ogg") => "audio/ogg",
                            Some("webm") => "audio/webm",
                            _ => "audio/mpeg",
                        };
                        let body = json!({"name": name, "audio": base64::engine::general_purpose::STANDARD.encode(bytes), "mime_type": mime, "consent": consent});
                        s.video.forget_voices();
                        act(s, "POST", "/api/video/voices/clone".to_string(), Some(body), "Voz clonada: ya aparece en la lista.");
                    }
                    Err(e) => s.video.fail(format!("No pude leer la muestra: {e}")),
                }
            })));
    }
    r
}

fn activity_panel(p: &Value) -> El {
    let lines = activity(p, 14);
    let mut c = col().w_full().gap(4.0).child(label("QUÉ ESTÁ PASANDO"));
    if lines.is_empty() {
        c = c.child(note("Aún no hay actividad.", th::text_muted()));
    }
    for (kind, line) in lines {
        let tone = match kind.as_str() {
            "error" => th::red(),
            "warn" => th::amber(),
            "done" => th::green(),
            _ => th::muted_foreground(),
        };
        c = c.child(
            text(line)
                .font(TextStyle::new(12.0, 400.0))
                .color(tone)
                .wrap()
                .selectable(true),
        );
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_scene_round_trips_through_its_edits() {
        let scene = json!({"id":"s1","seconds":4,"source":"card","prompt":"x","dialogue":"Hola","card":{"kind":"list","title":"Tres pasos","items":["Aprende","Aplica"]}});
        let e = SceneEdit::from_json(&scene);
        assert_eq!((e.source, e.card_kind), ("card", "list"));
        assert_eq!(e.prompt.text, "", "a card describes itself");
        let back = e.to_json();
        assert_eq!(back["id"], "s1");
        assert_eq!(back["card"]["items"], json!(["Aprende", "Aplica"]));
        assert_eq!(back["card"]["title"], "Tres pasos");
        assert_eq!(back["dialogue"], "Hola");
        assert!(back.get("prompt").is_none());
    }

    #[test]
    fn a_comparison_is_written_as_two_labeled_lines() {
        let mut e = SceneEdit::blank("card");
        e.card_kind = "compare";
        e.c_items = TextEdit::new("Antes: a mano\nDespués: con IA");
        let v = e.to_json();
        assert_eq!(
            v["card"]["columns"][0],
            json!({"label":"Antes","text":"a mano"})
        );
        assert_eq!(
            v["card"]["columns"][1],
            json!({"label":"Después","text":"con IA"})
        );
        let back = SceneEdit::from_json(&json!({"source":"card","card":v["card"]}));
        assert_eq!(back.c_items.text, "Antes: a mano\nDespués: con IA");
    }

    #[test]
    fn clips_and_images_carry_their_prompt_and_unknown_sources_become_clips() {
        let mut e = SceneEdit::blank("image");
        e.prompt = TextEdit::new("  producto sobre mesa ");
        e.seconds = TextEdit::new("7");
        let v = e.to_json();
        assert_eq!(
            (
                v["prompt"].as_str(),
                v["seconds"].as_f64(),
                v["source"].as_str()
            ),
            (Some("producto sobre mesa"), Some(7.0), Some("image"))
        );
        assert_eq!(
            SceneEdit::from_json(&json!({"source":"hologram","prompt":"x"})).source,
            "clip"
        );
        assert_eq!(SceneEdit::blank("clip").to_json()["seconds"], 5.0);
    }

    #[test]
    fn the_fields_reload_when_the_project_changes_or_finishes_producing_but_not_while_typing() {
        let mut u = VideoUi::default();
        let p1 = json!({"id":"a","status":"ready","title":"Uno","brief":"b","scenes":[{"id":"s","seconds":4,"prompt":"p"}],"style":{"music":{"mood":"suave"}}});
        u.sync_with(Some(&p1));
        assert_eq!(
            (u.title.text.as_str(), u.scenes.len(), u.mood.text.as_str()),
            ("Uno", 1, "suave")
        );
        u.title = TextEdit::new("Escribiendo…");
        // the server changes something else (status stays): the person's typing is kept
        u.sync_with(Some(
            &json!({"id":"a","status":"ready","title":"Uno","brief":"b","scenes":[],"style":{}}),
        ));
        assert_eq!(u.title.text, "Escribiendo…");
        // another project: reloaded
        u.sync_with(Some(
            &json!({"id":"b","status":"draft","title":"Dos","brief":"","scenes":[],"style":{}}),
        ));
        assert_eq!(u.title.text, "Dos");
        // producing → done: reloaded (the scenes now have their clips)
        u.sync_with(Some(
            &json!({"id":"b","status":"producing","title":"Dos","scenes":[],"style":{}}),
        ));
        u.title = TextEdit::new("x");
        u.sync_with(Some(
            &json!({"id":"b","status":"done","title":"Dos","scenes":[],"style":{}}),
        ));
        assert_eq!(u.title.text, "Dos");
    }

    #[test]
    fn a_created_reel_becomes_the_selected_one() {
        let mut u = VideoUi::default();
        *u.created.lock().unwrap() = Some("nuevo".into());
        u.sync_with(None);
        assert_eq!(u.selected.as_deref(), Some("nuevo"));
    }

    #[test]
    fn the_save_body_carries_the_text_the_mood_and_every_scene() {
        let mut u = VideoUi::default();
        u.title = TextEdit::new(" Mi reel ");
        u.mood = TextEdit::new("piano");
        u.scenes = vec![SceneEdit::blank("clip"), SceneEdit::blank("card")];
        let b = u.save_body();
        assert_eq!(
            (b["title"].as_str(), b["style"]["music"]["mood"].as_str()),
            (Some("Mi reel"), Some("piano"))
        );
        assert_eq!(b["scenes"].as_array().unwrap().len(), 2);
    }
}
