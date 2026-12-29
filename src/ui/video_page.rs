//! La página del Estudio de video: crear un reel, escribir sus escenas (clip de Gemini, tarjeta de gráficos o
//! imagen con movimiento), ver el costo, aprobarlo, producir y seguir la bitácora en vivo. Los datos y las
//! llamadas viven en `video`; aquí solo el estado de la vista y el diseño.

use crate::ui::Tap;
use crate::ui::text;
use std::sync::{Arc, Mutex};

use rune::tok::{TextStyle, type_};
use rune::{Color, El, TextEdit, col, row};
use serde_json::{Value, json};

use super::video_parts::{area, hint, preset_cards, step_card, thumb};
use super::{icons, theme as th};
use crate::State;
use crate::settings::view::{button, cardx, chip, field, header, icon_box, mono, pill};
use crate::video::{create_body, status_label};

pub const RESOLUTIONS: [&str; 3] = ["360p", "720p", "1080p"];
pub const ASPECTS: [&str; 2] = ["9:16", "16:9"];
/// `(id, etiqueta)` de los estilos visuales.
pub const PRESETS: [(&str, &str); 6] = [
    ("swiss", "video.preset.swiss"),
    ("velvet", "video.preset.velvet"),
    ("soft", "video.preset.soft"),
    ("maximal", "video.preset.maximal"),
    ("drift", "video.preset.drift"),
    ("shadow", "video.preset.shadow"),
];
pub const SOURCES: [(&str, &str); 3] = [
    ("clip", "video.source.clip"),
    ("card", "video.source.card"),
    ("image", "video.source.image"),
];
pub const CARD_KINDS: [(&str, &str); 6] = [
    ("title", "video.card.title"),
    ("stat", "video.card.stat"),
    ("list", "video.card.list"),
    ("quote", "video.card.quote"),
    ("compare", "video.card.compare"),
    ("cta", "video.card.cta"),
];
pub const FX: [(&str, &str); 9] = [
    ("none", "video.fx.none"),
    ("studio", "video.fx.studio"),
    ("podcast", "video.fx.podcast"),
    ("intimate", "video.fx.intimate"),
    ("radio", "video.fx.radio"),
    ("telephone", "video.fx.telephone"),
    ("megaphone", "video.fx.megaphone"),
    ("cinematic", "video.fx.cinematic"),
    ("hall", "video.fx.hall"),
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
    /// Vestuario y escenografía (los decide el Director de video; se pueden afinar a mano).
    pub wardrobe: TextEdit,
    pub setting: TextEdit,
    /// Efecto de voz propio de la escena (`None` = el del personaje o el narrador).
    pub fx: Option<String>,
    /// Gráfico animado encima del clip: tipo, texto y subtexto.
    pub g_kind: &'static str,
    pub g_text: TextEdit,
    pub g_sub: TextEdit,
    /// Barra (0 a 100, opcional) de la tarjeta de cifra.
    pub c_fill: TextEdit,
    /// Las dos columnas de la comparación: etiqueta y texto.
    pub col_label: [TextEdit; 2],
    pub col_text: [TextEdit; 2],
}

pub const GRAPHICS: [(&str, &str); 5] = [
    ("none", "video.graphic.none"),
    ("title", "video.graphic.title"),
    ("lower_third", "video.graphic.lower_third"),
    ("stat", "video.graphic.stat"),
    ("cta", "video.graphic.cta"),
];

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
            wardrobe: TextEdit::new(""),
            setting: TextEdit::new(""),
            fx: None,
            g_kind: "none",
            g_text: TextEdit::new(""),
            g_sub: TextEdit::new(""),
            c_fill: TextEdit::new(""),
            col_label: [TextEdit::new(""), TextEdit::new("")],
            col_text: [TextEdit::new(""), TextEdit::new("")],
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
        let items: Vec<String> = card["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|i| i.as_str().map(str::to_string))
            .collect();
        let column =
            |i: usize, k: &str| TextEdit::new(card["columns"][i][k].as_str().unwrap_or_default());
        let graphic = &s["graphic"];
        let g_kind = GRAPHICS
            .iter()
            .map(|x| x.0)
            .find(|x| *x == graphic["kind"].as_str().unwrap_or("none"))
            .unwrap_or("none");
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
            wardrobe: TextEdit::new(&get("wardrobe")),
            setting: TextEdit::new(&get("setting")),
            fx: s["fx"].as_str().map(str::to_string),
            g_kind,
            g_text: TextEdit::new(graphic["text"].as_str().unwrap_or_default()),
            g_sub: TextEdit::new(graphic["sub"].as_str().unwrap_or_default()),
            c_fill: TextEdit::new(
                &card["fill"]
                    .as_i64()
                    .map_or(String::new(), |n| n.to_string()),
            ),
            col_label: [column(0, "label"), column(1, "label")],
            col_text: [column(0, "text"), column(1, "text")],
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
            let columns: Vec<Value> = (0..2)
                .map(|i| json!({"label": self.col_label[i].text.trim(), "text": self.col_text[i].text.trim()}))
                .collect();
            let fill = self
                .c_fill
                .text
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite());
            v["card"] = json!({"kind": self.card_kind, "title": self.c_title.text.trim(), "sub": self.c_sub.text.trim(), "value": self.c_value.text.trim(), "fill": fill, "items": lines, "columns": columns});
        } else {
            v["prompt"] = json!(self.prompt.text.trim());
            v["character_ids"] = json!(self.characters);
            v["wardrobe"] = json!(self.wardrobe.text.trim());
            v["setting"] = json!(self.setting.text.trim());
        }
        v["graphic"] = json!({"kind": self.g_kind, "text": self.g_text.text.trim(), "sub": self.g_sub.text.trim()});
        v["fx"] = json!(self.fx);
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
    /// El formulario «Nuevo reel» está abierto (sin reel elegido).
    pub creating: bool,
    pub new_title: TextEdit,
    pub new_brief: TextEdit,
    pub new_res: &'static str,
    pub new_aspect: &'static str,
    pub new_preset: &'static str,
    /// Segundos que se quieren para el reel: al crearlo y en el que está abierto.
    pub new_target: TextEdit,
    pub target: TextEdit,
    pub new_narrator: Option<String>,
    pub title: TextEdit,
    pub brief: TextEdit,
    pub mood: TextEdit,
    /// Texto de la prueba de voz y de qué voz están abiertos los controles de ElevenLabs.
    pub voice_test: TextEdit,
    pub voice_open: Option<String>,
    /// Color en hexadecimal que se escribe a mano para aplicarlo a una paleta.
    pub hex: TextEdit,
    /// Título e idea en edición (si no, se ven como resumen), bitácora desplegada y borrado pendiente de confirmar.
    pub editing_basics: bool,
    pub log_open: bool,
    pub confirm_delete: bool,
    /// Lo guardado la última vez que se cargó el reel: sirve para saber si hay cambios sin guardar.
    baseline: String,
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
    pub script: TextEdit,
}

impl Default for VideoUi {
    fn default() -> Self {
        Self {
            selected: None,
            creating: false,
            new_title: TextEdit::new(""),
            new_brief: TextEdit::new(""),
            new_res: "720p",
            new_aspect: "9:16",
            new_preset: "swiss",
            new_target: TextEdit::new("15"),
            target: TextEdit::new(""),
            new_narrator: None,
            title: TextEdit::new(""),
            brief: TextEdit::new(""),
            mood: TextEdit::new(""),
            voice_test: TextEdit::new("Hola, esta es mi voz en el reel."),
            voice_open: None,
            hex: TextEdit::new(""),
            editing_basics: true,
            log_open: false,
            confirm_delete: false,
            baseline: String::new(),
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
            script: TextEdit::new(""),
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
            self.creating = false;
        }
        if let Some((target, path)) = self.picked.lock().unwrap().take() {
            if target == "face" {
                self.face_path = TextEdit::new(&path);
            } else {
                self.clone_path = TextEdit::new(&path);
            }
        }
        if project.is_none()
            && let Some((kind, v)) = self.ai.lock().unwrap().take()
            && kind == "improve"
        {
            // La IA escribió desde el formulario de un reel nuevo: el título y la idea van a sus campos.
            self.new_title = TextEdit::new(v["title"].as_str().unwrap_or_default());
            self.new_brief = TextEdit::new(v["brief"].as_str().unwrap_or_default());
        }
        let Some(p) = project else { return };
        if let Some((kind, v)) = self.ai.lock().unwrap().take() {
            if kind == "improve" {
                self.title = TextEdit::new(v["title"].as_str().unwrap_or_default());
                self.brief = TextEdit::new(v["brief"].as_str().unwrap_or_default());
            } else {
                self.script = TextEdit::new(v["script"].as_str().unwrap_or_default());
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
        self.target = TextEdit::new(&p["target_seconds"].as_f64().unwrap_or(15.0).round().to_string());
        self.mood = TextEdit::new(p["style"]["music"]["mood"].as_str().unwrap_or_default());
        self.scenes = p["scenes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(SceneEdit::from_json)
            .collect();
        self.script = TextEdit::new(p["script"].as_str().unwrap_or_default());
        self.chars = p["characters"]
            .as_array()
            .into_iter()
            .flatten()
            .map(CharEdit::from_json)
            .collect();
        self.editing_basics = self.brief.text.trim().is_empty();
        self.confirm_delete = false;
        self.baseline = self.save_body().to_string();
    }

    /// ¿Hay cambios sin guardar?
    pub fn dirty(&self) -> bool {
        self.baseline != self.save_body().to_string()
    }

    /// Lo que se guarda al pulsar «Guardar cambios».
    pub fn save_body(&self) -> Value {
        // Una duración que no sirve se manda tal cual: el gateway la rechaza y dice entre cuánto y cuánto.
        let target = reel_seconds(&self.target.text).map_or(json!(self.target.text.trim()), |n| json!(n));
        json!({
            "title": self.title.text.trim(), "brief": self.brief.text.trim(),
            "target_seconds": target,
            "script": self.script.text,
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

pub(super) fn label(t: &str) -> El {
    text(t.to_string())
        .font(mono(10.0, 1.2))
        .color(th::text_muted())
}

pub(super) fn note(t: &str, tone: Color) -> El {
    text(t.to_string()).font(type_::LABEL).color(tone).wrap().selectable(true)
}

pub(super) fn act(
    s: &mut State,
    method: &'static str,
    path: String,
    body: Option<Value>,
    done: &'static str,
) {
    if let Some(c) = s.settings.conn.clone() {
        s.video.act(&c, method, path, body, done);
    }
}

/// Duraciones que se ofrecen con un toque; cualquier otra se escribe.
const TARGETS: [&str; 5] = ["15", "30", "45", "60", "90"];

/// Los segundos escritos para el reel, si están entre los que admite el gateway (3 a 90).
fn reel_seconds(text: &str) -> Option<i64> {
    let n = text.trim().replace(',', ".").parse::<f64>().ok()?;
    (3.0..=90.0).contains(&n).then(|| n.round() as i64)
}

/// Los segundos del reel, o el aviso de que falta una duración válida.
fn need_seconds(s: &mut State, text: &str) -> Option<i64> {
    let n = reel_seconds(text);
    if n.is_none() {
        s.video.shown.error = Some(crate::i18n::t("video.f.target_bad").into());
    }
    n
}

/// «Duración del reel»: botones con las más usadas y un campo para otra.
fn target_picker(
    value: &TextEdit,
    key: &str,
    at: impl Fn(&mut State) -> &mut TextEdit + Copy + 'static,
) -> El {
    let mut quick = row().gap(8.0).flex_wrap();
    for n in TARGETS {
        quick = quick.child(pill(
            format!("{n} s"),
            format!("{key}/{n}"),
            value.text.trim() == n,
            move |s: &mut State| *at(s) = TextEdit::new(n),
        ));
    }
    col()
        .w_full()
        .gap(8.0)
        .child(label(crate::i18n::t("video.f.target_caps")))
        .child(quick)
        .child(hint(crate::i18n::t("video.f.target_custom")))
        .child(field(value, format!("{key}/other"), "15", at))
        .child(hint(crate::i18n::t("video.f.target_hint")))
}

/// Pide a la IA que mejore el título y la idea, o que proponga el guion y las escenas con lo que hay escrito.
fn ask_ai(s: &mut State, project: &Value, script: bool) {
    let Some(conn) = s.settings.conn.clone() else {
        return;
    };
    let typed = s.video_ui.target.text.clone();
    let Some(target) = need_seconds(s, &typed) else {
        return;
    };
    let u = &s.video_ui;
    let characters: Vec<Value> = project["characters"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            // Voz natural, sin saltos de emoción: la IA no usa etiquetas de audio ([excited], [whispering]…); el tono lo
            // lleva la puntuación y el ritmo del texto.
            json!({"id": c["id"], "name": c["name"], "description": c["description"], "voice_expressive": false})
        })
        .collect();
    let mode = if characters.is_empty() {
        "voiceover"
    } else {
        "avatar"
    };
    let body = json!({
        "title": u.title.text.trim(), "brief": u.brief.text.trim(), "aspect_ratio": project["aspect_ratio"],
        "target_seconds": target, "characters": characters, "mode": mode,
    });
    let slot = s.video_ui.ai.clone();
    let (path, kind) = if script {
        ("/api/video/script", "script")
    } else {
        ("/api/video/improve", "improve")
    };
    s.video.ask(&conn, path, body, kind, slot);
}

/// «Mejorar con IA» / «Investigar y escribir» desde el formulario de un reel nuevo: usa el título y la idea
/// escritos y deja el resultado en esos mismos campos. El gateway lo hace con el modelo del coordinador.
fn ask_new(s: &mut State, research: bool) {
    let Some(conn) = s.settings.conn.clone() else {
        return;
    };
    let u = &s.video_ui;
    let (title, brief) = (u.new_title.text.trim().to_string(), u.new_brief.text.trim().to_string());
    if title.is_empty() && brief.is_empty() {
        s.video.shown.error = Some(crate::i18n::t("video.ai.write_first").into());
        return;
    }
    let (aspect, typed) = (u.new_aspect, u.new_target.text.clone());
    let Some(target) = need_seconds(s, &typed) else {
        return;
    };
    let body = json!({"title": title, "brief": brief, "aspect_ratio": aspect, "target_seconds": target, "characters": []});
    let slot = s.video_ui.ai.clone();
    if research {
        s.video.research(&conn, body, slot);
    } else {
        s.video.ask(&conn, "/api/video/improve", body, "improve", slot);
    }
}

/// «Investigar y escribir»: busca en la web y propone un título y una idea nuevos.
fn research_ai(s: &mut State, project: &Value) {
    let Some(conn) = s.settings.conn.clone() else {
        return;
    };
    let typed = s.video_ui.target.text.clone();
    let Some(target) = need_seconds(s, &typed) else {
        return;
    };
    let u = &s.video_ui;
    let names: Vec<Value> = project["characters"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| c["name"].clone())
        .collect();
    let body = json!({"title": u.title.text.trim(), "brief": u.brief.text.trim(), "aspect_ratio": project["aspect_ratio"], "target_seconds": target, "characters": names});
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
    let line = |msg: &str, tone: Color, key: &str| {
        row()
            .w_full()
            .gap(10.0)
            .center_y()
            .child(col().grow(1.0).min_w(0.0).child(note(msg, tone)))
            .child(button(
                crate::i18n::t("common.close"),
                key.to_string(),
                th::glass_strong(),
                |s: &mut State| s.video.dismiss(),
            ))
    };
    if let Some(e) = &d.error {
        b = b.child(line(e, th::red(), "video/banner/close-error"));
    }
    if let Some(n) = &d.notice {
        b = b.child(line(n, th::green(), "video/banner/close"));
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

/// Por debajo de este ancho de contenido la lista de reels pasa encima del editor, en vez de al lado.
const SIDE_BY_SIDE: f32 = 900.0;
const SIDEBAR_W: f32 = 270.0;

pub fn view(s: &State) -> El {
    let d = &s.video.shown;
    let mut top = col().w_full().gap(16.0).child(header(
        crate::i18n::t("video.title_pre"),
        "Estudio",
        crate::i18n::t("video.title_accent"),
        crate::i18n::t("video.sub"),
        Some(refresh_button(s)),
    ));
    top = top.child(banner(s));
    if d.loaded && !d.enabled {
        top = top.child(note(crate::i18n::t("video.need_gemini"), th::amber()));
    }
    let main = main_area(s);
    if s.content_width() >= SIDE_BY_SIDE {
        // Como en Hive: la lista de reels fija a la izquierda y el editor a la derecha, cada uno con su desplazamiento.
        let body = row()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(20.0)
            .child(
                col()
                    .w(SIDEBAR_W)
                    .h_full()
                    .shrink()
                    .gap(12.0)
                    .child(reel_list(s, true)),
            )
            .child(
                col()
                    .key("video/main")
                    .grow(1.0)
                    .min_w(0.0)
                    .h_full()
                    .padding(2.0)
                    .gap(16.0)
                    .child(main)
                    .scroll(rune::ScrollSpec {
                        stick_bottom: false,
                    }),
            );
        return col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(28.0)
            .gap(16.0)
            .child(top)
            .child(body);
    }
    page(col().w_full().gap(20.0).child(top).child(reel_list(s, false)).child(main))
}

/// Lo que ocupa la zona principal: el formulario de un reel nuevo, el editor del elegido o una invitación a crear uno.
fn main_area(s: &State) -> El {
    let d = &s.video.shown;
    let chosen = s
        .video_ui
        .selected
        .as_deref()
        .and_then(|id| s.video.project(id));
    if let Some(p) = chosen.filter(|_| !s.video_ui.creating) {
        return editor(s, p);
    }
    if s.video_ui.creating || (d.loaded && d.projects.is_empty()) {
        return new_reel(s);
    }
    col()
        .w_full()
        .padding(40.0)
        .gap(12.0)
        .center()
        .child(
            text(crate::i18n::t("video.pick_or_create"))
                .font(type_::BODY)
                .color(th::muted_foreground())
                .wrap(),
        )
        .child(button(
            crate::i18n::t("video.new_reel"),
            "video/new/open".into(),
            th::blue(),
            |s: &mut State| open_new_reel(s),
        ))
}

fn open_new_reel(s: &mut State) {
    s.video_ui.creating = true;
    s.video_ui.selected = None;
}

/// Un punto de estado con su texto («Gemini conectado»).
fn status_line(on: bool, label: String) -> El {
    row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            row()
                .size(8.0, 8.0)
                .radius(4.0)
                .fill(if on { th::green() } else { th::muted_foreground().alpha(0.5) }),
        )
        .child(
            text(label)
                .font(TextStyle::new(11.5, 400.0))
                .color(th::muted_foreground())
                .wrap(),
        )
}

/// «Escena 2 de 5 · Generando…» → «Esc. 2/5 · Generando…» para que quepa en la lista.
fn short_phase(label: &str) -> String {
    let t = label.trim();
    if let Some(rest) = t.strip_prefix("Escena ")
        && let Some((nums, tail)) = rest.split_once(" · ")
        && let Some((n, m)) = nums.split_once(" de ")
    {
        return format!("Esc. {n}/{m} · {tail}");
    }
    t.to_string()
}

/// La lista de reels: botón de nuevo reel, un renglón por reel (con la fase mientras se produce) y el estado de los servicios.
fn reel_list(s: &State, side: bool) -> El {
    let d = &s.video.shown;
    let mut items = col().w_full().gap(6.0);
    if d.projects.is_empty() {
        items = items.child(
            text(
                if d.loaded {
                    crate::i18n::t("video.none")
                } else {
                    crate::i18n::t("common.loading")
                }
                .to_string(),
            )
            .font(TextStyle::new(12.0, 400.0))
            .color(th::text_muted())
            .wrap(),
        );
    }
    for p in &d.projects {
        let id = p["id"].as_str().unwrap_or_default().to_string();
        let open = !s.video_ui.creating && s.video_ui.selected.as_deref() == Some(id.as_str());
        let status = p["status"].as_str().unwrap_or_default();
        let producing = p["producing"] == true || status == "producing";
        let tone = match status {
            "done" => th::green(),
            "failed" => th::red(),
            "producing" => th::amber(),
            _ => th::muted_foreground(),
        };
        let scenes = p["scenes"].as_array().map_or(0, Vec::len);
        let sub = match (producing, p["phase"]["label"].as_str()) {
            (true, Some(label)) => short_phase(label),
            _ => format!(
                "{} · {}",
                status_label(status),
                crate::i18n::tn("video.scenes_short", scenes as u64)
            ),
        };
        items = items.child(
            col()
                .key(format!("video/project/{id}"))
                .w_full()
                .px(12.0)
                .py(9.0)
                .gap(3.0)
                .radius(10.0)
                .fill(if open { th::nav_active_fill() } else { th::card() })
                .border(1.0, if open { th::blue().alpha(0.4) } else { th::border_subtle() })
                .child(
                    text(p["title"].as_str().unwrap_or_default().to_string())
                        .font(TextStyle::new(13.5, 600.0))
                        .color(th::foreground())
                        .wrap(),
                )
                .child(
                    text(sub)
                        .font(TextStyle::new(11.0, 500.0))
                        .color(tone)
                        .wrap(),
                )
                .tap(move |s: &mut State| {
                    s.video_ui.selected = Some(id.clone());
                    s.video_ui.creating = false;
                    s.video_ui.loaded_for_reset();
                }),
        );
    }
    let list = if side {
        // En la barra lateral los reels se desplazan solos; el estado queda siempre a la vista.
        items
            .scroll(rune::ScrollSpec {
                stick_bottom: false,
            })
            .grow(1.0)
            .min_h(0.0)
    } else {
        items
    };
    let folder = d.status["folder"].as_str().unwrap_or_default();
    let mut services = col()
        .w_full()
        .gap(6.0)
        .child(row().w_full().h(1.0).fill(th::border_subtle()))
        .child(status_line(
            d.enabled,
            crate::i18n::t(if d.enabled {
                "video.gemini_on"
            } else {
                "video.gemini_off"
            })
            .to_string(),
        ))
        .child(status_line(
            d.voice_enabled,
            crate::i18n::t(if d.voice_enabled {
                "video.eleven_on"
            } else {
                "video.eleven_off"
            })
            .to_string(),
        ));
    if !folder.is_empty() {
        services = services.child(
            text(crate::i18n::tf("video.folder_at", &[("path", folder)]))
                .font(TextStyle::new(10.5, 400.0).mono())
                .color(th::text_muted())
                .wrap(),
        );
    }
    let mut panel = col()
        .key("video/list")
        .w_full()
        .gap(12.0)
        .child(button(
            crate::i18n::t("video.new_reel"),
            "video/new/open".into(),
            th::blue(),
            |s: &mut State| open_new_reel(s),
        ))
        .child(list)
        .child(services);
    if side {
        panel = panel.h_full().padding(14.0).radius(14.0).fill(th::card()).border(1.0, th::border_subtle());
    }
    panel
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
                crate::i18n::t("common.refreshing_caps")
            } else {
                crate::i18n::t("common.refresh_caps")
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

/// Las etiquetas de las listas fijas son claves de traducción; lo que no lo es (una fuente, una resolución) se muestra tal cual.
pub(super) fn name_of(name: &'static str) -> &'static str {
    if crate::i18n::has(name) {
        crate::i18n::t(name)
    } else {
        name
    }
}

pub(super) fn pills(
    key: &str,
    items: &[(&'static str, &'static str)],
    current: &str,
    on: impl Fn(&mut State, &'static str) + Clone + 'static,
) -> El {
    let mut r = row().gap(8.0).flex_wrap();
    for (id, name) in items {
        let (id, on) = (*id, on.clone());
        r = r.child(pill(
            name_of(name).to_string(),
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
        .child(label(crate::i18n::t("video.f.title_caps")))
        .child(field(
            &u.new_title,
            "video/new/title".into(),
            crate::i18n::t("video.f.title_hint"),
            |s| &mut s.video_ui.new_title,
        ))
        .child(label(crate::i18n::t("video.f.idea_optional_caps")))
        .children((s.content_width() < 440.0).then(|| hint(crate::i18n::t("video.f.idea_hint"))))
        .child(field(
            &u.new_brief,
            "video/new/brief".into(),
            if s.content_width() < 440.0 {
                ""
            } else {
                crate::i18n::t("video.f.idea_hint")
            },
            |s| &mut s.video_ui.new_brief,
        ))
        .child(target_picker(&u.new_target, "video/new/target", |s| {
            &mut s.video_ui.new_target
        }))
        .child(label(crate::i18n::t("video.ai.caps")))
        .child(
            row()
                .gap(8.0)
                .flex_wrap()
                .child(button(
                    crate::i18n::t("video.ai.research"),
                    "video/new/ai/research".into(),
                    th::purple(),
                    |s: &mut State| ask_new(s, true),
                ))
                .child(button(
                    crate::i18n::t("video.ai.improve"),
                    "video/new/ai/improve".into(),
                    th::purple(),
                    |s: &mut State| ask_new(s, false),
                )),
        )
        .child(hint(crate::i18n::t("video.ai.uses_coordinator")))
        .child(label(crate::i18n::t("video.f.resolution_caps")))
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
        .child(label(crate::i18n::t("video.f.format_caps")))
        .child(pills(
            "video/new/aspect",
            &ASPECTS.map(|r| (r, r)),
            u.new_aspect,
            |s, v| {
                s.video_ui.new_aspect = ASPECTS.iter().find(|r| **r == v).copied().unwrap_or("9:16")
            },
        ))
        .child(label(crate::i18n::t("video.f.style_caps")))
        .child(preset_cards(s, "video/new/preset", u.new_preset, |s, v| {
            s.video_ui.new_preset = PRESETS
                .iter()
                .map(|p| p.0)
                .find(|p| *p == v)
                .unwrap_or("swiss")
        }));
    if !d.voice_enabled {
        body = body
            .child(label(crate::i18n::t("video.f.voice_optional_caps")))
            .child(eleven_needed("video/new/eleven"));
    }
    if d.voice_enabled && d.voices.is_empty() {
        body = body
            .child(label(crate::i18n::t("video.f.voice_optional_caps")))
            .child(eleven_no_voices(s, "video/new/retryvoices"));
    }
    body = body.child(hint(crate::i18n::t("video.new_face_hint")));
    if d.voice_enabled && !d.voices.is_empty() {
        body = body.child(label(crate::i18n::t("video.f.voice_optional_caps")));
        let mut r = row().gap(8.0).flex_wrap();
        r = r.child(pill(
            crate::i18n::t("video.f.gemini_voice").into(),
            "video/new/voice/none".into(),
            u.new_narrator.is_none(),
            |s: &mut State| s.video_ui.new_narrator = None,
        ));
        for v in d.voices.iter().take(24) {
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
        crate::i18n::t("video.create"),
        "video/new/create".into(),
        th::blue(),
        |s: &mut State| {
            let u = &s.video_ui;
            let title = u.new_title.text.trim().to_string();
            if title.is_empty() {
                s.video.shown.error = Some(crate::i18n::t("video.need_title").into());
                return;
            }
            let typed = u.new_target.text.clone();
            let Some(target) = need_seconds(s, &typed) else {
                return;
            };
            let u = &s.video_ui;
            let mut body = create_body(
                &title,
                &u.new_brief.text,
                u.new_res,
                u.new_aspect,
                u.new_preset,
                u.new_narrator.as_deref(),
            );
            body["target_seconds"] = json!(target);
            let created = s.video_ui.created.clone();
            if let Some(c) = s.settings.conn.clone() {
                s.video.create(&c, body, created);
            }
            s.video_ui.new_title = TextEdit::new("");
            s.video_ui.new_brief = TextEdit::new("");
        },
    )));
    section(
        crate::i18n::t("video.new"),
        crate::i18n::t("video.new_sub"),
        body,
    )
}

impl VideoUi {
    /// Fuerza a recargar los campos del proyecto elegido la próxima vez.
    pub fn loaded_for_reset(&mut self) {
        self.loaded_for = None;
    }
}

/// «Tiempo del reel»: una franja con cada escena a su duración, lo que se solapa por las transiciones y el total
/// que queda frente al límite. Las cuentas son las mismas del gateway al unir los clips.
fn timeline_panel(u: &VideoUi, p: &Value, max_total: f64) -> El {
    let secs: Vec<f64> = u
        .scenes
        .iter()
        .map(|sc| sc.seconds.text.trim().parse::<f64>().unwrap_or(0.0).max(0.0))
        .collect();
    let sum: f64 = secs.iter().sum();
    let kind = p["style"]["transition"]["type"].as_str().unwrap_or("fade");
    let wanted = p["style"]["transition"]["duration"].as_f64().unwrap_or(0.4);
    let shortest = secs.iter().cloned().fold(f64::INFINITY, f64::min);
    // Igual que el gateway: el efecto no pasa del 40 % de la escena más corta.
    let overlap = if kind == "none" || secs.len() < 2 { 0.0 } else { wanted.min(shortest * 0.4).max(0.0) };
    let joins = secs.len().saturating_sub(1) as f64;
    let total = (sum - overlap * joins).max(0.0);
    let mut strip = row().w_full().gap(3.0);
    let mut at = 0.0;
    for (i, (sc, d)) in u.scenes.iter().zip(&secs).enumerate() {
        let tone = match sc.source {
            "card" => th::purple(),
            "image" => th::green(),
            _ => th::blue(),
        };
        strip = strip.child(
            col()
                .grow((*d as f32).max(0.5))
                .min_w(34.0)
                .h(46.0)
                .padding(6.0)
                .radius(8.0)
                .fill(tone.alpha(0.18))
                .border(1.0, tone.alpha(0.6))
                .child(
                    text(format!("{}", i + 1))
                        .font(TextStyle::new(12.0, 700.0))
                        .color(th::foreground()),
                )
                .child(
                    text(format!("{} s", fmt_secs(*d)))
                        .font(TextStyle::new(10.5, 500.0))
                        .color(th::muted_foreground()),
                ),
        );
        at += d - overlap;
    }
    let _ = at;
    let over = total > max_total;
    col()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .radius(10.0)
        .fill(th::glass())
        .border(1.0, th::border_subtle())
        .child(
            text(crate::i18n::t("video.timeline.title").to_string())
                .font(TextStyle::new(13.0, 700.0))
                .color(th::foreground()),
        )
        .child(strip)
        .child(note(
            &crate::i18n::tf(
                "video.timeline.sum",
                &[
                    ("total", &fmt_secs(total)),
                    ("sum", &fmt_secs(sum)),
                    ("overlap", &fmt_secs(overlap * joins)),
                    ("max", &max_total.round().to_string()),
                ],
            ),
            if over { th::red() } else { th::foreground() },
        ))
        .child(hint(&crate::i18n::tf(
            "video.timeline.how",
            &[
                ("kind", crate::i18n::t(&format!("video.trans.{kind}"))),
                ("dur", &fmt_secs(overlap)),
            ],
        )))
}

/// Segundos sin ceros de más: «4», «4.5».
fn fmt_secs(v: f64) -> String {
    let r = (v * 10.0).round() / 10.0;
    if (r - r.round()).abs() < 1e-9 { format!("{}", r.round() as i64) } else { format!("{r:.1}") }
}

/// Guarda lo que hay en el editor (título, idea, guion, personajes y escenas) en el reel.
pub(super) fn save_now(s: &mut State, id: &str) {
    let body = s.video_ui.save_body();
    s.video_ui.loaded_for_reset();
    act(
        s,
        "PATCH",
        format!("/api/video/projects/{id}"),
        Some(body),
        crate::i18n::t("video.saved"),
    );
}

fn editor(s: &State, p: &Value) -> El {
    let id = p["id"].as_str().unwrap_or_default().to_string();
    let u = &s.video_ui;
    let producing = p["producing"] == true || p["status"] == "producing";
    let dirty = u.dirty();
    let local: f64 = u
        .scenes
        .iter()
        .map(|sc| sc.seconds.text.trim().parse::<f64>().unwrap_or(0.0))
        .sum();
    let limits = &s.video.shown.status["limits"];
    let max_total = limits["max_project_seconds"].as_f64().unwrap_or(90.0);
    let mut page_body = col().w_full().gap(16.0);

    // Encabezado: título, datos del reel y las dos acciones del proyecto.
    let (sid, save_producing) = (id.clone(), producing);
    let mut actions = row().gap(10.0).flex_wrap().center_y();
    if dirty {
        actions = actions.child(chip(crate::i18n::t("video.unsaved_caps"), th::amber()));
    }
    actions = actions.child(button(
        crate::i18n::t("video.save_changes"),
        format!("video/{id}/save"),
        if dirty {
            th::blue()
        } else {
            th::glass_strong()
        },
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
                crate::i18n::t("video.saved"),
            );
        },
    ));
    let del_id = id.clone();
    actions = actions.child(if u.confirm_delete {
        button(
            crate::i18n::t("video.delete_confirm"),
            format!("video/{id}/delete"),
            th::red().alpha(0.4),
            move |s: &mut State| {
                s.video_ui.selected = None;
                s.video_ui.confirm_delete = false;
                act(
                    s,
                    "DELETE",
                    format!("/api/video/projects/{del_id}"),
                    None,
                    crate::i18n::t("video.deleted"),
                );
            },
        )
    } else {
        button(
            crate::i18n::t("video.delete"),
            format!("video/{id}/delete"),
            th::red().alpha(0.25),
            |s: &mut State| s.video_ui.confirm_delete = true,
        )
    });
    page_body = page_body.child(
        row()
            .w_full()
            .gap(12.0)
            .flex_wrap()
            .justify_between()
            .child(
                col()
                    .shrink()
                    .gap(3.0)
                    .child(
                        text(
                            p["title"]
                                .as_str()
                                .unwrap_or(crate::i18n::t("video.reel"))
                                .to_string(),
                        )
                        .font(TextStyle::new(22.0, 800.0))
                        .color(th::foreground())
                        .wrap()
                        .selectable(true),
                    )
                    .child(hint(&crate::i18n::tf("video.project_meta", &[("aspect", p["aspect_ratio"].as_str().unwrap_or("9:16")), ("resolution", p["resolution"].as_str().unwrap_or("720p")), ("target", &p["target_seconds"].as_f64().unwrap_or(0.0).round().to_string()), ("scenes", &local.round().to_string())]))),
            )
            .child(actions.max_w((s.content_width() - 8.0).max(0.0))),
    );
    if let Some(err) = p["error"].as_str().filter(|e| !e.is_empty()) {
        page_body = page_body.child(note(err, th::red()));
    }

    // 1 · Idea y guion
    let mut idea = col().w_full().gap(10.0);
    let toggle_basics = button(
        if u.editing_basics {
            crate::i18n::t("settings.kitten.ready")
        } else {
            crate::i18n::t("video.edit_basics")
        },
        format!("video/{id}/basics"),
        th::glass_strong(),
        |s: &mut State| s.video_ui.editing_basics = !s.video_ui.editing_basics,
    );
    if u.editing_basics {
        idea = idea
            .child(label(crate::i18n::t("video.f.title_caps")))
            .child(field(
                &u.title,
                format!("video/{id}/title"),
                crate::i18n::t("video.reel_title"),
                |s| &mut s.video_ui.title,
            ))
            .child(label(crate::i18n::t("video.idea_caps")))
            .child(area(
                &u.brief,
                format!("video/{id}/brief"),
                crate::i18n::t("video.idea_hint"),
                84.0,
                |s| &mut s.video_ui.brief,
            ));
    } else {
        idea = idea.child(
            col()
                .w_full()
                .padding(12.0)
                .gap(4.0)
                .radius(10.0)
                .fill(th::glass())
                .border(1.0, th::border_subtle())
                .child(
                    text(if u.title.text.trim().is_empty() {
                        crate::i18n::t("video.untitled").to_string()
                    } else {
                        u.title.text.trim().to_string()
                    })
                    .font(TextStyle::new(14.0, 700.0))
                    .color(th::foreground())
                    .wrap()
                    .selectable(true),
                )
                .child(
                    text(if u.brief.text.trim().is_empty() {
                        crate::i18n::t("video.no_idea").to_string()
                    } else {
                        u.brief.text.trim().to_string()
                    })
                    .font(TextStyle::new(13.0, 400.0))
                    .color(th::muted_foreground())
                    .wrap()
                    .selectable(true),
                ),
        );
    }
    let (pj_a, pj_b, pj_c) = (p.clone(), p.clone(), p.clone());
    let writer = row()
        .gap(8.0)
        .flex_wrap()
        .child(button(
            crate::i18n::t("video.ai.research"),
            format!("video/{id}/ai/research"),
            th::purple(),
            move |s: &mut State| research_ai(s, &pj_c),
        ))
        .child(button(
            crate::i18n::t("video.ai.improve"),
            format!("video/{id}/ai/improve"),
            th::purple(),
            move |s: &mut State| ask_ai(s, &pj_a, false),
        ))
        .child(
            button(
                crate::i18n::t("video.ai.script"),
                format!("video/{id}/ai/script"),
                th::purple(),
                move |s: &mut State| ask_ai(s, &pj_b, true),
            )
            .max_w((s.content_width() - 96.0).max(0.0)),
        );
    idea = idea
        .child(target_picker(&u.target, &format!("video/{id}/target"), |s| {
            &mut s.video_ui.target
        }))
        .child(label(crate::i18n::t("video.ai.caps")))
        .child(writer)
        .child(label(crate::i18n::t("video.script_caps")))
        .child(area(
            &u.script,
            format!("video/{id}/script"),
            crate::i18n::t("video.script_hint"),
            130.0,
            |s| &mut s.video_ui.script,
        ));
    page_body = page_body.child(step_card(
        1,
        crate::i18n::t("video.step.idea"),
        crate::i18n::t("video.step.idea_sub"),
        Some(toggle_basics),
        idea,
    ));

    // 2 · Personajes
    page_body = page_body.child(step_card(
        2,
        crate::i18n::t("video.step.characters"),
        crate::i18n::t("video.step.characters_sub"),
        None,
        characters_panel(s, &id, p, producing),
    ));

    // 3 · Escenas
    let mut scenes = col().w_full().gap(12.0);
    if !u.scenes.is_empty() {
        scenes = scenes.child(timeline_panel(u, p, max_total));
    }
    if u.chars.is_empty() {
        scenes = scenes.child(voice_panel(s, &id, p));
    }
    if u.scenes.is_empty() {
        scenes = scenes.child(note(
            crate::i18n::t("video.scenes_empty"),
            th::muted_foreground(),
        ));
    }
    if local > max_total {
        scenes = scenes.child(note(
            &crate::i18n::tf("video.scenes_over", &[("total", &local.round().to_string()), ("max", &max_total.round().to_string())]),
            th::red(),
        ));
    }
    for (i, sc) in u.scenes.iter().enumerate() {
        scenes = scenes.child(scene_card(s, &id, i, sc, p));
    }
    let id_add = id.clone();
    let can_add = (u.scenes.len() as u64) < limits["max_scenes"].as_u64().unwrap_or(20);
    let mut add = row().gap(8.0).flex_wrap();
    if can_add {
        add = add
            .child(button(
                crate::i18n::t("video.add_clip"),
                format!("video/{id_add}/add/clip"),
                th::glass_strong(),
                |s: &mut State| {
                    let mut scene = SceneEdit::blank("clip");
                    // Con un solo protagonista guardado, las escenas nuevas ya lo llevan: no hay que pedírselo cada vez.
                    let saved: Vec<&CharEdit> = s.video_ui.chars.iter().filter(|c| c.id.is_some()).collect();
                    if let [only] = saved.as_slice() {
                        scene.characters = only.id.clone().into_iter().collect();
                    }
                    s.video_ui.scenes.push(scene);
                },
            ))
            .child(button(
                crate::i18n::t("video.add_card"),
                format!("video/{id_add}/add/card"),
                th::glass_strong(),
                |s: &mut State| s.video_ui.scenes.push(SceneEdit::blank("card")),
            ))
            .child(button(
                crate::i18n::t("video.add_image"),
                format!("video/{id_add}/add/image"),
                th::glass_strong(),
                |s: &mut State| s.video_ui.scenes.push(SceneEdit::blank("image")),
            ));
    }
    let suggested: Vec<Option<String>> = (0..u.scenes.len())
        .map(|i| p["fx_suggestions"][i]["id"].as_str().map(str::to_string))
        .collect();
    if u.scenes
        .iter()
        .any(|sc| !sc.dialogue.text.trim().is_empty())
    {
        add = add.child(button(
            crate::i18n::t("video.voice_fx_suggested"),
            format!("video/{id}/fx/suggest"),
            th::blue().alpha(0.35),
            move |s: &mut State| {
                for (i, sc) in s.video_ui.scenes.iter_mut().enumerate() {
                    if let Some(Some(fx)) = suggested.get(i)
                        && !sc.dialogue.text.trim().is_empty()
                    {
                        sc.fx = Some(fx.clone());
                    }
                }
            },
        ));
    }
    page_body = page_body.child(step_card(
        3,
        crate::i18n::t("video.step.scenes"),
        &crate::i18n::tf("video.scenes_help", &[("min", &limits["min_clip_seconds"].as_u64().unwrap_or(3).to_string()), ("max", &limits["max_clip_seconds"].as_u64().unwrap_or(15).to_string())]),
        None,
        scenes.child(add),
    ));

    // 4 · Acabado
    page_body = page_body.child(step_card(
        4,
        crate::i18n::t("video.step.finish"),
        crate::i18n::t("video.step.finish_sub"),
        None,
        super::video_finish::finish_panel(s, &id, p),
    ));

    // 5 · Costo y producción
    page_body = page_body.child(step_card(
        5,
        crate::i18n::t("video.step.cost"),
        crate::i18n::t("video.step.cost_sub"),
        None,
        super::video_run::cost_panel(s, &id, p, producing, dirty),
    ));

    // 6 · Reel terminado
    if let Some(done) = super::video_run::finished_panel(&id, p) {
        page_body = page_body.child(step_card(
            6,
            crate::i18n::t("video.step.done"),
            crate::i18n::t("video.step.done_sub"),
            None,
            done,
        ));
    }
    page_body
}

/// Caracteres de diálogo que caben por segundo de clip (referencia del backend).
const DIALOGUE_CHARS_PER_SECOND: f64 = 14.0;
/// Etiquetas de audio que entiende Eleven v4: dirigen la entonación y no cuentan para el tiempo.
const AUDIO_TAGS: [&str; 7] = [
    "[curious]",
    "[excited]",
    "[serious]",
    "[whispering]",
    "[sighs]",
    "[laughing]",
    "[sarcastic]",
];

/// El texto sin las etiquetas de audio (lo que de verdad se pronuncia).
fn strip_tags(t: &str) -> String {
    let mut out = String::new();
    let mut rest = t;
    while let Some(open) = rest.find('[') {
        match rest[open..].find(']') {
            Some(close) if close <= 41 && !rest[open..open + close].contains('\n') => {
                out.push_str(&rest[..open]);
                rest = &rest[open + close + 1..];
            }
            _ => {
                out.push_str(&rest[..=open]);
                rest = &rest[open + 1..];
            }
        }
    }
    out.push_str(rest);
    out.trim().to_string()
}

fn fx_label(id: &str) -> &str {
    FX.iter().find(|f| f.0 == id).map_or(id, |f| name_of(f.1))
}

fn card_hint(kind: &str) -> &'static str {
    match kind {
        "title" => crate::i18n::t("video.card.title_help"),
        "stat" => crate::i18n::t("video.card.stat_help"),
        "list" => crate::i18n::t("video.card.list_help"),
        "quote" => crate::i18n::t("video.card.quote_help"),
        "compare" => crate::i18n::t("video.card.compare_help"),
        _ => crate::i18n::t("video.card.cta_help"),
    }
}

/// El editor de una tarjeta de gráficos según su tipo.
fn card_editor(key: &str, i: usize, sc: &SceneEdit) -> El {
    let (title_label, sub_label): (&str, Option<&str>) = match sc.card_kind {
        "title" => (
            crate::i18n::t("video.card.title_chars_caps"),
            Some(crate::i18n::t("video.card.subtitle_caps")),
        ),
        "stat" => (
            crate::i18n::t("video.card.stat_meaning_caps"),
            Some(crate::i18n::t("video.card.source_caps")),
        ),
        "list" => (crate::i18n::t("video.card.heading_caps"), None),
        "quote" => (
            crate::i18n::t("video.card.quote_caps"),
            Some(crate::i18n::t("video.card.author_caps")),
        ),
        "compare" => (crate::i18n::t("video.card.heading_caps"), None),
        _ => (
            crate::i18n::t("video.card.cta_what_caps"),
            Some(crate::i18n::t("video.card.cta_link_caps")),
        ),
    };
    let mut c = col().w_full().gap(8.0).child(pills(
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
    c = c.child(hint(card_hint(sc.card_kind)));
    if sc.card_kind == "stat" {
        c = c
            .child(label(crate::i18n::t("video.card.stat_caps")))
            .child(field(
                &sc.c_value,
                format!("{key}/cvalue"),
                "73 %",
                move |s| &mut pick_scene(s, i).c_value,
            ))
            .child(label(crate::i18n::t("video.card.bar_caps")))
            .child(field(
                &sc.c_fill,
                format!("{key}/cfill"),
                "auto",
                move |s| &mut pick_scene(s, i).c_fill,
            ));
    }
    c = c.child(label(title_label)).child(field(
        &sc.c_title,
        format!("{key}/ctitle"),
        crate::i18n::t("video.card.main_text"),
        move |s| &mut pick_scene(s, i).c_title,
    ));
    if sc.card_kind == "list" {
        c = c
            .child(label(crate::i18n::t("video.card.items_caps")))
            .child(area(
                &sc.c_items,
                format!("{key}/citems"),
                crate::i18n::t("video.card.items_hint"),
                90.0,
                move |s| &mut pick_scene(s, i).c_items,
            ));
    }
    if sc.card_kind == "compare" {
        let mut cols = row().w_full().gap(10.0);
        for n in 0..2usize {
            cols = cols.child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(6.0)
                    .child(field(
                        &sc.col_label[n],
                        format!("{key}/clabel{n}"),
                        if n == 0 {
                            crate::i18n::t("video.card.before")
                        } else {
                            crate::i18n::t("video.card.after")
                        },
                        move |s| &mut pick_scene(s, i).col_label[n],
                    ))
                    .child(field(
                        &sc.col_text[n],
                        format!("{key}/ctext{n}"),
                        crate::i18n::t("video.card.short_phrase"),
                        move |s| &mut pick_scene(s, i).col_text[n],
                    )),
            );
        }
        c = c.child(cols);
    }
    if let Some(sub) = sub_label {
        c = c.child(label(sub)).child(field(
            &sc.c_sub,
            format!("{key}/csub"),
            crate::i18n::t("common.optional"),
            move |s| &mut pick_scene(s, i).c_sub,
        ));
    }
    c
}

fn scene_card(s: &State, id: &str, i: usize, sc: &SceneEdit, p: &Value) -> El {
    let chars = &s.video_ui.chars;
    let server = &p["scenes"][i];
    let status = server["status"].as_str().unwrap_or("pending");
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
            .flex_wrap()
            .w_full()
            .gap(10.0)
            .center_y()
            .child(icon_box(&icons::VIDEO, tone, 30.0))
            .child(
                text(crate::i18n::tf("video.scene_n", &[("n", &(i + 1).to_string())]))
                    .font(TextStyle::new(13.5, 700.0))
                    .color(th::foreground()),
            )
            .child(chip(
                match status {
                    "done" => crate::i18n::t("video.scene.done_caps"),
                    "failed" => crate::i18n::t("video.scene.failed_caps"),
                    "generating" => crate::i18n::t("video.scene.generating_caps"),
                    _ => crate::i18n::t("video.scene.pending_caps"),
                },
                tone,
            ))
            .child(row().grow(1.0))
            .child(button(
                crate::i18n::t("video.scene.remove"),
                format!("{key}/remove"),
                th::glass_strong(),
                move |s: &mut State| {
                    if i < s.video_ui.scenes.len() {
                        s.video_ui.scenes.remove(i);
                    }
                },
            )),
    );
    if let Some(look) = server["look_artifact_id"]
        .as_str()
        .filter(|a| !a.is_empty())
    {
        c = c
            .child(label(crate::i18n::t("video.scene.image_caps")))
            .child(thumb(s, format!("{key}/look"), Some(look), 108.0, 192.0));
    }
    if let Some(poster) = server["poster_artifact_id"]
        .as_str()
        .filter(|a| !a.is_empty())
    {
        c = c
            .child(label(crate::i18n::t("video.scene.frame_caps")))
            .child(thumb(
                s,
                format!("{key}/poster"),
                Some(poster),
                108.0,
                192.0,
            ));
    }
    c = c
        .child(pills(
            &format!("{key}/source"),
            &SOURCES,
            sc.source,
            move |s, v| {
                let sc = pick_scene(s, i);
                sc.source = SOURCES
                    .iter()
                    .map(|x| x.0)
                    .find(|x| *x == v)
                    .unwrap_or("clip");
                if sc.source != "clip" {
                    sc.characters.clear();
                }
            },
        ))
        .child(hint(match sc.source {
            "card" => crate::i18n::t("video.source.card_help"),
            "image" => crate::i18n::t("video.source.image_help"),
            _ => crate::i18n::t("video.source.clip_help"),
        }));
    c = c
        .child(label(crate::i18n::t("video.scene.seconds_caps")))
        .child(field(
            &sc.seconds,
            format!("{key}/seconds"),
            "5",
            move |s| &mut pick_scene(s, i).seconds,
        ));
    if sc.source == "card" {
        c = c.child(card_editor(&key, i, sc));
    } else {
        let what = if sc.source == "image" {
            crate::i18n::t("video.scene.what_image_caps")
        } else {
            crate::i18n::t("video.scene.what_clip_caps")
        };
        c = c.child(label(what)).child(area(
            &sc.prompt,
            format!("{key}/prompt"),
            crate::i18n::t("video.scene.what_hint"),
            64.0,
            move |s| &mut pick_scene(s, i).prompt,
        ));
        if sc.source == "clip" {
            c = c
                .child(label(crate::i18n::t("video.scene.wardrobe_caps")))
                .child(field(
                    &sc.wardrobe,
                    format!("{key}/wardrobe"),
                    crate::i18n::t("video.scene.director_decides"),
                    move |s| &mut pick_scene(s, i).wardrobe,
                ))
                .child(label(crate::i18n::t("video.scene.set_caps")))
                .child(field(
                    &sc.setting,
                    format!("{key}/setting"),
                    crate::i18n::t("video.scene.set_hint"),
                    move |s| &mut pick_scene(s, i).setting,
                ));
        }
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
                        crate::i18n::t("video.character").to_string()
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
            c = c
                .child(label(crate::i18n::t("video.scene.who_caps")))
                .child(who);
        }
    }
    // Diálogo con su cupo de caracteres.
    let max = (sc.seconds.text.trim().parse::<f64>().unwrap_or(0.0) * DIALOGUE_CHARS_PER_SECOND)
        .floor() as usize;
    let spoken = strip_tags(&sc.dialogue.text).chars().count();
    c = c
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(label(if sc.source == "clip" {
                    crate::i18n::t("video.scene.dialogue_caps")
                } else {
                    crate::i18n::t("video.scene.said_caps")
                }))
                .child(chip(
                    &format!("{spoken}/{max}"),
                    if spoken > max {
                        th::red()
                    } else {
                        th::muted_foreground()
                    },
                )),
        )
        .child(area(
            &sc.dialogue,
            format!("{key}/dialogue"),
            if sc.source == "clip" {
                crate::i18n::t("video.scene.dialogue_hint")
            } else {
                crate::i18n::t("video.scene.narration_hint")
            },
            64.0,
            move |s| &mut pick_scene(s, i).dialogue,
        ));
    // Quien habla en la escena: el primer personaje con voz; si su modelo es expresivo se ofrecen etiquetas de audio.
    let speaker = sc
        .characters
        .iter()
        .filter_map(|cid| {
            p["characters"]
                .as_array()?
                .iter()
                .find(|c| c["id"] == cid.as_str())
        })
        .find(|c| c["voice_id"].as_str().is_some_and(|v| !v.is_empty()));
    let expressive = speaker.is_some_and(|c| {
        c["voice_settings"]["mode"] != "convert"
            && s.video.shown.status["voice_models"]
                .as_array()
                .is_some_and(|m| {
                    m.iter().any(|x| {
                        x["id"] == c["voice_settings"]["model_id"] && x["expressive"] == true
                    })
                })
    });
    if expressive {
        let mut tags = row().gap(6.0).flex_wrap().center_y();
        tags = tags.child(hint(crate::i18n::t("video.scene.audio_tags")));
        for (n, tag) in AUDIO_TAGS.iter().enumerate() {
            tags = tags.child(button(
                tag,
                format!("{key}/tag/{n}"),
                th::glass_strong(),
                move |s: &mut State| {
                    let d = &mut pick_scene(s, i).dialogue;
                    let sep = if d.text.is_empty() || d.text.ends_with(' ') {
                        ""
                    } else {
                        " "
                    };
                    *d = TextEdit::new(&format!("{}{sep}{tag} ", d.text));
                },
            ));
        }
        c = c.child(tags);
    }
    // Efecto de voz de la escena.
    if !sc.dialogue.text.trim().is_empty() {
        let inherited = match sc.characters.first().and_then(|cid| {
            p["characters"]
                .as_array()?
                .iter()
                .find(|c| c["id"] == cid.as_str())
        }) {
            Some(ch) => ch["voice_settings"]["fx"]
                .as_str()
                .unwrap_or("none")
                .to_string(),
            None if sc.characters.is_empty() && p["narrator"]["voice_id"].as_str().is_some() => {
                p["narrator"]["voice_settings"]["fx"]
                    .as_str()
                    .unwrap_or("none")
                    .to_string()
            }
            None => "none".to_string(),
        };
        let who = if sc.characters.is_empty() {
            crate::i18n::t("video.who_narrator")
        } else {
            crate::i18n::t("video.who_character")
        };
        let current = sc.fx.clone().unwrap_or_else(|| inherited.clone());
        let mut fxs = row().gap(6.0).flex_wrap();
        fxs = fxs.child(pill(
            crate::i18n::tf("video.fx_inherit", &[("who", who), ("fx", fx_label(&inherited))]),
            format!("{key}/fx/inherit"),
            sc.fx.is_none(),
            move |s: &mut State| pick_scene(s, i).fx = None,
        ));
        for (fid, name) in FX {
            fxs = fxs.child(pill(
                name_of(name).to_string(),
                format!("{key}/fx/{fid}"),
                sc.fx.as_deref() == Some(fid),
                move |s: &mut State| pick_scene(s, i).fx = Some(fid.to_string()),
            ));
        }
        c = c
            .child(label(crate::i18n::t("video.scene.voice_fx_caps")))
            .child(fxs);
        let sug = &p["fx_suggestions"][i];
        if let Some(sid) = sug["id"].as_str().filter(|x| *x != current) {
            let sid = sid.to_string();
            let reason = sug["reason"].as_str().unwrap_or_default();
            c = c.child(button(
                &crate::i18n::tf("video.fx_suggested", &[("fx", fx_label(&sid)), ("reason", reason)]),
                format!("{key}/fx/suggested"),
                th::blue().alpha(0.35),
                move |s: &mut State| pick_scene(s, i).fx = Some(sid.clone()),
            ));
        }
    }
    // Gráfico animado.
    c = c
        .child(label(crate::i18n::t("video.scene.graphic_caps")))
        .child(pills(
            &format!("{key}/gkind"),
            &GRAPHICS,
            sc.g_kind,
            move |s, v| {
                pick_scene(s, i).g_kind = GRAPHICS
                    .iter()
                    .map(|x| x.0)
                    .find(|x| *x == v)
                    .unwrap_or("none")
            },
        ));
    if sc.g_kind != "none" {
        let (text_label, text_hint) = match sc.g_kind {
            "title" => (
                crate::i18n::t("video.f.title_caps"),
                crate::i18n::t("video.scene.hook_hint"),
            ),
            "lower_third" => (crate::i18n::t("common.name_caps"), "Ana García"),
            "stat" => (crate::i18n::t("video.scene.number_caps"), "73 %"),
            _ => (
                crate::i18n::t("video.scene.call_caps"),
                crate::i18n::t("video.scene.call_hint"),
            ),
        };
        c = c.child(label(text_label)).child(field(
            &sc.g_text,
            format!("{key}/gtext"),
            text_hint,
            move |s| &mut pick_scene(s, i).g_text,
        ));
        if matches!(sc.g_kind, "lower_third" | "stat") {
            c = c
                .child(label(if sc.g_kind == "stat" {
                    crate::i18n::t("video.scene.meaning_caps")
                } else {
                    crate::i18n::t("video.scene.role_caps")
                }))
                .child(field(&sc.g_sub, format!("{key}/gsub"), "", move |s| {
                    &mut pick_scene(s, i).g_sub
                }));
        }
    }
    if let Some(err) = server["error"].as_str().filter(|e| !e.is_empty()) {
        c = c.child(note(err, th::red()));
    }
    c
}

/// Personajes del reel: su rostro (foto propia con permiso) o una imagen que dibuja Gemini, su voz y los avatares guardados.
/// Hay clave de ElevenLabs pero no llegaron voces: dice por qué y deja reintentar.
fn eleven_no_voices(s: &State, key: &str) -> El {
    let why = s.video.shown.voices_error.clone();
    let mut c = col().w_full().gap(6.0).child(note(
        &match &why {
            Some(e) => crate::i18n::tf("video.eleven_voices_failed", &[("err", e)]),
            None => crate::i18n::t("video.no_eleven_voices").to_string(),
        },
        th::amber(),
    ));
    c = c.child(row().child(button(
        crate::i18n::t("video.retry_voices"),
        key.to_string(),
        th::glass_strong(),
        |s: &mut State| {
            s.video.forget_voices();
            if let Some(conn) = s.settings.conn.clone() {
                s.video.refresh(&conn);
            }
        },
    )));
    c
}

/// Una caja suave con título y una línea de ayuda: agrupa «Rostro» y «Voz» dentro de la tarjeta del personaje.
fn sub_card(title: &str, sub: &str) -> El {
    col()
        .w_full()
        .padding(12.0)
        .gap(10.0)
        .radius(10.0)
        .fill(th::glass())
        .border(1.0, th::border_subtle())
        .child(
            text(title.to_string())
                .font(TextStyle::new(13.0, 700.0))
                .color(th::foreground()),
        )
        .child(hint(sub))
}

/// Un paso numerado: el círculo con el número, lo que se hace y debajo el control.
fn step_row(n: u32, title: &str, body: El) -> El {
    row()
        .w_full()
        .gap(10.0)
        .child(
            col()
                .w(22.0)
                .h(22.0)
                .radius(11.0)
                .fill(th::blue())
                .center()
                .child(
                    text(n.to_string())
                        .font(TextStyle::new(11.5, 700.0))
                        .color(th::hsl(0.0, 0.0, 100.0)),
                ),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(6.0)
                .child(
                    text(title.to_string())
                        .font(TextStyle::new(12.5, 600.0))
                        .color(th::foreground()),
                )
                .child(body),
        )
}

/// Una casilla de verdad: cuadro que se llena y muestra ✓ al marcarlo, con su frase al lado.
fn check_box(key: String, label: &str, on: bool, press: impl Fn(&mut State) + 'static) -> El {
    row()
        .key(key)
        .gap(10.0)
        .center_y()
        .child(
            col()
                .w(22.0)
                .h(22.0)
                .radius(6.0)
                .fill(if on { th::blue() } else { th::glass_strong() })
                .border(1.5, if on { th::blue() } else { th::border_base() })
                .center()
                .children(on.then(|| {
                    text("✓")
                        .font(TextStyle::new(14.0, 800.0))
                        .color(th::hsl(0.0, 0.0, 100.0))
                })),
        )
        .child(
            text(label.to_string())
                .font(TextStyle::new(12.5, 500.0))
                .color(th::foreground())
                .wrap(),
        )
        .tap(press)
}

/// Aviso cuando no hay clave de ElevenLabs: dice qué hacer y lleva directo a Ajustes → Proveedores.
fn eleven_needed(key: &str) -> El {
    col()
        .w_full()
        .gap(6.0)
        .child(note(
            crate::i18n::t("video.need_elevenlabs"),
            th::muted_foreground(),
        ))
        .child(row().child(button(
            crate::i18n::t("video.open_providers"),
            key.to_string(),
            th::blue(),
            |s: &mut State| {
                s.settings.tab = crate::settings::Tab::Providers;
                crate::open_screen(s, crate::Screen::Settings);
            },
        )))
}

fn characters_panel(s: &State, id: &str, p: &Value, producing: bool) -> El {
    let u = &s.video_ui;
    let d = &s.video.shown;
    let mut r = col()
        .w_full()
        .gap(10.0)
        .child(label(crate::i18n::t("video.characters_caps")));
    let server: Vec<&Value> = p["characters"].as_array().into_iter().flatten().collect();
    if u.chars.is_empty() {
        r = r.child(note(
            crate::i18n::t("video.no_characters"),
            th::muted_foreground(),
        ));
    }
    for (i, ch) in u.chars.iter().enumerate() {
        let key = format!("video/{id}/char/{i}");
        let saved = ch
            .id
            .as_ref()
            .and_then(|cid| server.iter().find(|c| c["id"] == cid.as_str()).copied());
        let mut c = cardx().w_full().padding(14.0).gap(10.0).fill(th::glass());
        let mut head = row().w_full().flex_wrap().gap(10.0).center_y().child(
            text(crate::i18n::tf("video.character_n", &[("n", &(i + 1).to_string())]))
                .font(TextStyle::new(13.5, 700.0))
                .color(th::foreground()),
        );
        if let Some(sv) = saved {
            if sv["face_path"].as_str().is_some_and(|x| !x.is_empty()) {
                head = head.child(chip(crate::i18n::t("video.own_face_caps"), th::green()));
            } else if sv["image_path"].as_str().is_some_and(|x| !x.is_empty()) {
                head = head.child(chip(crate::i18n::t("video.image_ready_caps"), th::blue()));
            }
            if let Some(v) = sv["voice_name"].as_str().filter(|x| !x.is_empty()) {
                head = head.child(chip(&crate::i18n::tf("video.voice_chip", &[("name", v)]), th::muted_foreground()));
            }
        } else {
            head = head.child(chip(
                crate::i18n::t("video.unsaved_short_caps"),
                th::amber(),
            ));
        }
        head = head.child(row().grow(1.0)).child(button(
            crate::i18n::t("common.remove"),
            format!("{key}/remove"),
            th::glass_strong(),
            move |s: &mut State| {
                if i < s.video_ui.chars.len() {
                    s.video_ui.chars.remove(i);
                }
            },
        ));
        c = c.child(head);
        if let Some(sv) = saved {
            let art = sv["face_artifact_id"]
                .as_str()
                .filter(|a| !a.is_empty())
                .or_else(|| sv["image_artifact_id"].as_str());
            if art.is_some_and(|a| !a.is_empty()) {
                c = c.child(thumb(s, format!("{key}/thumb"), art, 96.0, 128.0));
            }
        }
        c = c
            .child(label(crate::i18n::t("common.name_caps")))
            .child(field(
                &ch.name,
                format!("{key}/name"),
                crate::i18n::t("common.name"),
                move |s| &mut pick_char(s, i).name,
            ));
        c = c
            .child(label(crate::i18n::t("video.char.look_caps")))
            .child(field(
                &ch.description,
                format!("{key}/desc"),
                crate::i18n::t("video.char.look_hint"),
                move |s| &mut pick_char(s, i).description,
            ));
        if let (Some(sv), Some(cid)) = (saved, ch.id.clone()) {
            let has_face = sv["face_path"].as_str().is_some_and(|x| !x.is_empty());

            // ── Rostro: tres pasos en orden ────────────────────────────────────────────────────────────
            let mut face = sub_card(
                crate::i18n::t("video.char.face_title"),
                crate::i18n::t("video.char.face_sub"),
            );
            if !producing {
                let (pid, cid2) = (id.to_string(), cid.clone());
                let path_ok = !u.face_path.text.trim().is_empty();
                let ready = path_ok && u.face_consent;
                face = face
                    .child(step_row(
                        1,
                        crate::i18n::t("video.char.step_photo"),
                        row()
                            .w_full()
                            .gap(8.0)
                            .center_y()
                            .child(
                                field(
                                    &u.face_path,
                                    format!("{key}/facepath"),
                                    "/home/…/foto.jpg",
                                    |s| &mut s.video_ui.face_path,
                                )
                                .grow(1.0)
                                .min_w(0.0),
                            )
                            .child(button(
                                crate::i18n::t("video.char.pick_photo"),
                                format!("{key}/pickface"),
                                th::blue(),
                                |s: &mut State| pick_into(s, "face"),
                            )),
                    ))
                    .child(step_row(
                        2,
                        crate::i18n::t("video.char.step_consent"),
                        check_box(
                            format!("{key}/consent"),
                            crate::i18n::t("video.char.consent_label"),
                            u.face_consent,
                            |s: &mut State| s.video_ui.face_consent = !s.video_ui.face_consent,
                        ),
                    ))
                    .child(step_row(
                        3,
                        crate::i18n::t("video.char.step_upload"),
                        row().gap(10.0).center_y().flex_wrap().child(button(
                            crate::i18n::t("video.char.upload"),
                            format!("{key}/upload"),
                            if ready { th::blue() } else { th::glass_strong() },
                            move |s: &mut State| {
                                let path = s.video_ui.face_path.text.trim().to_string();
                                if path.is_empty() {
                                    s.video.fail(crate::i18n::t("video.char.need_photo").to_string());
                                    return;
                                }
                                if !s.video_ui.face_consent {
                                    s.video.fail(crate::i18n::t("video.char.need_consent").to_string());
                                    return;
                                }
                                match std::fs::read(&path) {
                                    Ok(bytes) => {
                                        use base64::Engine;
                                        let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
                                        act(
                                            s,
                                            "POST",
                                            format!("/api/video/projects/{pid}/characters/{cid2}/face"),
                                            Some(json!({"image_b64": b64, "consent": true})),
                                            crate::i18n::t("video.char.face_saved"),
                                        );
                                    }
                                    Err(e) => s.video.fail(crate::i18n::tf(
                                        "video.photo_read_failed",
                                        &[("err", &e.to_string())],
                                    )),
                                }
                            },
                        ))
                        .children((!ready).then(|| {
                            hint(if path_ok {
                                crate::i18n::t("video.char.need_consent")
                            } else {
                                crate::i18n::t("video.char.need_photo")
                            })
                        })),
                    ));
                // O que la IA lo dibuje / quitar el rostro.
                let (pid, cid2) = (id.to_string(), cid.clone());
                let mut more = row().gap(8.0).flex_wrap().center_y().child(hint(crate::i18n::t("video.char.or")));
                more = more.child(button(
                    if has_face {
                        crate::i18n::t("video.char.draw_face")
                    } else {
                        crate::i18n::t("video.char.draw")
                    },
                    format!("{key}/image"),
                    th::glass_strong(),
                    move |s: &mut State| {
                        act(
                            s,
                            "POST",
                            format!("/api/video/projects/{pid}/characters/{cid2}/image"),
                            None,
                            crate::i18n::t("video.char.image_ready"),
                        );
                    },
                ));
                if has_face {
                    let (pid, cid2) = (id.to_string(), cid.clone());
                    more = more.child(button(
                        crate::i18n::t("video.char.remove_face"),
                        format!("{key}/noface"),
                        th::glass_strong(),
                        move |s: &mut State| {
                            act(
                                s,
                                "DELETE",
                                format!("/api/video/projects/{pid}/characters/{cid2}/face"),
                                None,
                                crate::i18n::t("video.char.face_removed"),
                            );
                        },
                    ));
                }
                face = face.child(more);
            }
            c = c.child(face);

            // ── Voz del personaje: la de ElevenLabs que se elija habla en sus escenas ──────────────────
            let mut voice = sub_card(
                crate::i18n::t("video.char.voice_title"),
                crate::i18n::t("video.char.voice_sub"),
            );
            if !d.voice_enabled {
                voice = voice.child(eleven_needed(&format!("{key}/eleven")));
            } else if d.voices.is_empty() {
                voice = voice.child(eleven_no_voices(s, &format!("{key}/retryvoices")));
            } else {
                let current = sv["voice_id"].as_str().map(str::to_string);
                let mut voices = row().gap(8.0).flex_wrap();
                let all: Vec<Value> = u.chars.iter().map(CharEdit::to_json).collect();
                for v in d.voices.iter().take(10) {
                    let (vid, name) = (
                        v["voice_id"].as_str().unwrap_or_default().to_string(),
                        v["name"].as_str().unwrap_or_default().to_string(),
                    );
                    let (pid, cid2, all2, vid2, name2) =
                        (id.to_string(), cid.clone(), all.clone(), vid.clone(), name.clone());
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
                                crate::i18n::t("video.char.voice_chosen"),
                            );
                        },
                    ));
                }
                voice = voice.child(voices);
                if current.is_some() {
                    let (pidv, cidv, allv) = (id.to_string(), cid.clone(), all.clone());
                    let apply: std::sync::Arc<dyn Fn(&mut State, Value)> =
                        std::sync::Arc::new(move |s, patch| {
                            let mut list = allv.clone();
                            for c in list.iter_mut().filter(|c| c["id"] == cidv.as_str()) {
                                c["voice_settings"] = patch.clone();
                            }
                            act(
                                s,
                                "PATCH",
                                format!("/api/video/projects/{pidv}"),
                                Some(json!({"characters": list})),
                                crate::i18n::t("video.char.voice_tuned"),
                            );
                        });
                    voice = voice.child(super::video_finish::voice_controls(
                        s,
                        &format!("{key}/vc"),
                        &sv["voice_settings"],
                        current.clone(),
                        false,
                        apply,
                    ));
                }
            }
            c = c.child(voice);
        } else {
            c = c.child(note(
                crate::i18n::t("video.char.save_first"),
                th::muted_foreground(),
            ));
        }
        r = r.child(c);
    }
    let mut add = row().gap(8.0).flex_wrap();
    if u.chars.len() < 4 {
        let pid = id.to_string();
        add = add.child(button(
            crate::i18n::t("video.add_character"),
            format!("video/{id}/char/add"),
            th::glass_strong(),
            move |s: &mut State| {
                let name = if s.video_ui.chars.is_empty() {
                    crate::i18n::t("video.protagonist")
                } else {
                    crate::i18n::t("video.character")
                };
                s.video_ui.chars.push(CharEdit::blank(name));
                // Se guarda de inmediato: así el personaje ya tiene id y se le puede subir el rostro y elegir la voz.
                if !producing {
                    let body = s.video_ui.save_body();
                    s.video_ui.loaded_for_reset();
                    act(
                        s,
                        "PATCH",
                        format!("/api/video/projects/{pid}"),
                        Some(body),
                        crate::i18n::t("video.char.added"),
                    );
                }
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
                a["name"]
                    .as_str()
                    .unwrap_or(crate::i18n::t("video.avatar"))
                    .to_string(),
            );
            let pid = id.to_string();
            row_av = row_av.child(pill(
                crate::i18n::tf("video.use_avatar", &[("name", &name.to_string())]),
                format!("video/{id}/avatar/{aid}"),
                false,
                move |s: &mut State| {
                    s.video_ui.loaded_for_reset();
                    act(
                        s,
                        "POST",
                        format!("/api/video/projects/{pid}/avatars/{aid}"),
                        Some(json!({})),
                        crate::i18n::t("video.avatar_added"),
                    );
                },
            ));
        }
        r = r
            .child(label(crate::i18n::t("video.my_avatars_caps")))
            .child(row_av);
    }
    r
}

pub(super) fn toggle(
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

fn voice_panel(s: &State, id: &str, p: &Value) -> El {
    let d = &s.video.shown;
    let mut r = col()
        .w_full()
        .gap(10.0)
        .child(label(crate::i18n::t("video.voiceover_caps")));
    let current = p["narrator"]["voice_id"].as_str().map(str::to_string);
    let idn = id.to_string();
    let mut voices = row().gap(8.0).flex_wrap();
    voices = voices.child(pill(
        crate::i18n::t("video.f.gemini_voice").into(),
        format!("video/{id}/voice/none"),
        current.is_none(),
        move |s: &mut State| {
            act(
                s,
                "PATCH",
                format!("/api/video/projects/{idn}"),
                Some(json!({"narrator": Value::Null})),
                crate::i18n::t("video.gemini_narrates"),
            )
        },
    ));
    for v in d.voices.iter().take(24) {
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
                    crate::i18n::t("video.voice_chosen"),
                )
            },
        ));
    }
    r = r.child(voices);
    if !d.voice_enabled {
        r = r.child(note(
            crate::i18n::t("video.need_elevenlabs"),
            th::muted_foreground(),
        ));
    }
    if let Some(vid) = current.clone() {
        let mut vs = p["narrator"]["voice_settings"].clone();
        vs["mode"] = json!("narration");
        let idn2 = id.to_string();
        let apply: std::sync::Arc<dyn Fn(&mut State, Value)> =
            std::sync::Arc::new(move |s, mut patch| {
                patch["mode"] = json!("narration");
                act(
                    s,
                    "PATCH",
                    format!("/api/video/projects/{idn2}"),
                    Some(json!({"narrator": {"voice_settings": patch}})),
                    crate::i18n::t("video.char.voice_tuned"),
                );
            });
        r = r.child(super::video_finish::voice_controls(
            s,
            &format!("video/{id}/narrator"),
            &vs,
            Some(vid),
            true,
            apply,
        ));
    }
    if d.voice_enabled {
        let u = &s.video_ui;
        r = r
            .child(label(crate::i18n::t("video.clone.caps")))
            .child(field(&u.clone_name, format!("video/{id}/clone/name"), crate::i18n::t("video.clone.name"), |s| &mut s.video_ui.clone_name))
            .child(field(&u.clone_path, format!("video/{id}/clone/path"), "/home/…/muestra.mp3", |s| &mut s.video_ui.clone_path))
            .child(row().child(button(crate::i18n::t("video.clone.pick"), format!("video/{id}/clone/pick"), th::blue(), |s: &mut State| pick_into(s, "clone"))))
            .child(toggle(
                format!("video/{id}/clone/consent"),
                crate::i18n::t("video.clone.consent_yes"),
                crate::i18n::t("video.clone.consent_no"),
                u.clone_consent,
                |s: &mut State| s.video_ui.clone_consent = !s.video_ui.clone_consent,
            ))
            .child(row().child(button(crate::i18n::t("video.clone.do"), format!("video/{id}/clone/go"), th::blue(), |s: &mut State| {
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
                        act(s, "POST", "/api/video/voices/clone".to_string(), Some(body), crate::i18n::t("video.clone.done"));
                    }
                    Err(e) => s.video.fail(crate::i18n::tf("video.sample_read_failed", &[("err", &e.to_string())])),
                }
            })));
    }
    r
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
    fn audio_tags_do_not_count_as_spoken_text() {
        assert_eq!(
            strip_tags("[excited] Hola [whispering] a todos"),
            "Hola  a todos"
        );
        assert_eq!(strip_tags("Sin etiquetas"), "Sin etiquetas");
        assert_eq!(
            strip_tags("Un [corchete sin cerrar"),
            "Un [corchete sin cerrar"
        );
    }

    #[test]
    fn a_comparison_keeps_its_two_labeled_columns() {
        let mut e = SceneEdit::blank("card");
        e.card_kind = "compare";
        e.col_label = [TextEdit::new("Antes"), TextEdit::new("Después")];
        e.col_text = [TextEdit::new("a mano"), TextEdit::new("con IA")];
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
        assert_eq!(back.col_label[1].text, "Después");
        assert_eq!(back.col_text[0].text, "a mano");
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
