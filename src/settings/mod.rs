//! Pantalla de ajustes: proveedores, agentes y canales.
//!
//! Las llamadas REST corren en hilos; el resultado vuelve por `data` y `sync` lo copia a la vista.
//! Nunca se muestra una clave guardada (solo la versión enmascarada que manda el servidor) y la
//! que se escribe se borra del campo en cuanto se envía.

pub mod api;
pub mod view;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    thread,
};

use api::{Agent, ApiError, Channel, Conn, McpServer, Provider, Skill, Tool};
use rune::TextEdit;
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Providers,
    Channels,
    Tools,
    Skills,
    Mcp,
    Ocr,
    Computer,
    Browser,
    Ethics,
    Profile,
    Display,
    Updates,
}

/// Cómo va el montaje del modelo de un agente en su servidor (Hive Agents), tras cambiárselo.
#[derive(Clone, Debug, PartialEq)]
pub enum MountState {
    Mounting,
    /// Listo, tras estos milisegundos.
    Ready(u64),
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mount {
    pub agent: String,
    pub model: String,
    pub state: MountState,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    pub providers: Vec<Provider>,
    /// Estado de la voz local (Kitten): fase, instalación, voces.
    pub local_voice: Option<serde_json::Value>,
    /// Voces del proveedor HiveAgents (`None` hasta cargarlas).
    pub hive_voices: Option<Vec<serde_json::Value>>,
    /// Las voces de todos los servicios con cuenta (ElevenLabs y HiveAgents), tal como las lista el estudio de video.
    pub voice_list: Option<Vec<serde_json::Value>>,
    pub agents: Vec<Agent>,
    pub channels: Vec<Channel>,
    pub tools: Vec<Tool>,
    pub skills: Vec<Skill>,
    pub mcp: Vec<McpServer>,
    /// Herramientas y skills se leen la primera vez que se abre su pestaña.
    pub extras_loaded: bool,
    /// Operaciones en vuelo.
    pub busy: u32,
    pub loaded: bool,
    pub error: Option<String>,
    pub notice: Option<String>,
    /// El gateway rechazó el token: hay que volver a iniciar sesión.
    pub unauthorized: bool,
    /// Vinculación de WhatsApp en curso (el QR se renueva solo mientras se espera el escaneo).
    pub whatsapp: Option<WhatsApp>,
    /// El loader de la abeja de toda la app (como el de Hive): lo que se está haciendo.
    pub loader: Option<String>,
    /// El modelo que se está montando (o se montó) tras guardar un agente con Hive Agents.
    pub mount: Option<Mount>,
    /// El resultado de guardar o verificar la clave de un proveedor, junto a su tarjeta: `(proveedor, bien, texto)`.
    pub key_result: Option<(String, bool, String)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WhatsApp {
    pub channel: String,
    /// `starting`, `qr`, `connected`, `error` o `timeout`.
    pub status: String,
    pub qr: Option<String>,
    /// Por qué no se pudo vincular (lo que dice el gateway; nunca un secreto).
    pub reason: Option<String>,
}

/// Un campo vacío; los secretos se escriben ocultos.
pub fn blank(secret: bool) -> TextEdit {
    let edit = TextEdit::new("");
    if secret { edit.secure() } else { edit }
}

/// Un dato que pide un canal para arrancar, con el nombre exacto con que el gateway lo guarda.
pub struct ChannelField {
    pub key: &'static str,
    /// Clave de i18n del texto de ayuda.
    pub hint: &'static str,
    pub secret: bool,
    pub shape: Shape,
}

/// Cómo se manda lo escrito en un campo.
#[derive(Clone, Copy, PartialEq)]
pub enum Shape {
    /// Tal cual, sin espacios alrededor.
    Text,
    /// Una lista de textos separada por comas (ids de canal de Discord o Slack).
    Ids,
    /// Una lista de enteros separada por comas (ids de chat de Telegram).
    Numbers,
    /// Una lista de teléfonos separada por comas, normalizados a dígitos con `+`.
    Phones,
}

const TELEGRAM: &[ChannelField] = &[
    ChannelField {
        key: "bot_token",
        hint: "channel.hint.telegram_token",
        secret: true,
        shape: Shape::Text,
    },
    ChannelField {
        key: "allowed_chat_ids",
        hint: "channel.hint.telegram_chats",
        secret: false,
        shape: Shape::Numbers,
    },
];
const DISCORD: &[ChannelField] = &[
    ChannelField {
        key: "bot_token",
        hint: "channel.hint.bot_token",
        secret: true,
        shape: Shape::Text,
    },
    ChannelField {
        key: "allowed_channel_ids",
        hint: "channel.hint.discord_channels",
        secret: false,
        shape: Shape::Ids,
    },
];
const SLACK: &[ChannelField] = &[
    ChannelField {
        key: "bot_token",
        hint: "channel.hint.slack_bot",
        secret: true,
        shape: Shape::Text,
    },
    ChannelField {
        key: "app_token",
        hint: "channel.hint.slack_app",
        secret: true,
        shape: Shape::Text,
    },
    ChannelField {
        key: "allowed_channel_ids",
        hint: "channel.hint.slack_channels",
        secret: false,
        shape: Shape::Ids,
    },
];
const WHATSAPP: &[ChannelField] = &[
    ChannelField {
        key: "access_token",
        hint: "channel.hint.meta_token",
        secret: true,
        shape: Shape::Text,
    },
    ChannelField {
        key: "phone_number_id",
        hint: "Phone number id",
        secret: false,
        shape: Shape::Text,
    },
    ChannelField {
        key: "app_secret",
        hint: "channel.hint.app_secret",
        secret: true,
        shape: Shape::Text,
    },
    ChannelField {
        key: "verify_token",
        hint: "Verify token",
        secret: true,
        shape: Shape::Text,
    },
    ChannelField {
        key: "allowed_numbers",
        hint: "channel.hint.numbers",
        secret: false,
        shape: Shape::Phones,
    },
];
const WHATSAPP_QR: &[ChannelField] = &[ChannelField {
    key: "allowed_numbers",
    hint: "channel.hint.numbers",
    secret: false,
    shape: Shape::Phones,
}];

/// Los datos que pide cada tipo de canal: el token y la lista de permitidos, sin la cual el
/// gateway no arranca el canal. Vacío para un tipo que no se configura (el chat web).
pub fn channel_fields(kind: &str) -> &'static [ChannelField] {
    match kind {
        "telegram" => TELEGRAM,
        "discord" => DISCORD,
        "slack" => SLACK,
        "whatsapp" => WHATSAPP,
        "whatsapp_qr" => WHATSAPP_QR,
        _ => &[],
    }
}

/// Los tipos que se pueden añadir.
pub const CHANNEL_KINDS: [(&str, &str); 5] = [
    ("telegram", "Telegram"),
    ("discord", "Discord"),
    ("slack", "Slack"),
    ("whatsapp", "WhatsApp Cloud"),
    ("whatsapp_qr", "WhatsApp QR"),
];

fn list(text: &str) -> Vec<&str> {
    text.split([',', ';', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

/// El `config` de un canal a partir de lo escrito en sus campos; el error es lo que se le dice a la
/// persona. Se pide todo porque el gateway guarda la configuración completa y la reemplaza.
pub fn channel_config(
    fields: &HashMap<&'static str, TextEdit>,
    kind: &str,
) -> Result<serde_json::Value, &'static str> {
    let mut config = json!({});
    for f in channel_fields(kind) {
        let text = fields.get(f.key).map(|e| e.text.trim()).unwrap_or("");
        if text.is_empty() {
            // Las listas de permitidos son opcionales al conectar: sin ellas el canal no ejecuta nada
            // y le dice a cada chat su id para que lo añadas.
            if f.key.starts_with("allowed_") {
                config[f.key] = json!([]);
                continue;
            }
            return Err(crate::i18n::t("settings.err.channel_incomplete"));
        }
        match f.shape {
            Shape::Text => config[f.key] = json!(text),
            Shape::Ids => config[f.key] = json!(list(text)),
            Shape::Numbers => {
                let ids: Result<Vec<i64>, _> = list(text).iter().map(|s| s.parse()).collect();
                match ids {
                    Ok(ids) => config[f.key] = json!(ids),
                    Err(_) => {
                        return Err(crate::i18n::t("settings.err.telegram_ids"));
                    }
                }
            }
            Shape::Phones => {
                let numbers: Vec<String> = list(text)
                    .iter()
                    .map(|s| {
                        format!(
                            "+{}",
                            s.chars().filter(char::is_ascii_digit).collect::<String>()
                        )
                    })
                    .collect();
                config[f.key] = json!(numbers);
            }
        }
    }
    Ok(config)
}

/// QR → RGBA8: módulos de 6 px y margen de 4 módulos, negro sobre blanco para que lo lea cualquier teléfono.
pub fn qr_rgba(code: &str) -> Result<(u32, u32, Vec<u8>), String> {
    use qrcode::{Color, QrCode};
    const SCALE: usize = 6;
    const QUIET: usize = 4;
    let qr = QrCode::new(code.as_bytes()).map_err(|e| e.to_string())?;
    let n = qr.width();
    let side = (n + 2 * QUIET) * SCALE;
    let mut rgba = vec![255u8; side * side * 4];
    for (i, c) in qr.to_colors().into_iter().enumerate() {
        if c != Color::Dark {
            continue;
        }
        let (mx, my) = (i % n + QUIET, i / n + QUIET);
        for y in my * SCALE..(my + 1) * SCALE {
            for x in mx * SCALE..(mx + 1) * SCALE {
                let o = (y * side + x) * 4;
                rgba[o..o + 3].fill(0);
            }
        }
    }
    Ok((side as u32, side as u32, rgba))
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Refresh,
    ToggleProvider {
        id: String,
        active: bool,
    },
    ToggleModel {
        id: String,
        active: bool,
    },
    DefaultModel {
        id: String,
        purpose: String,
    },
    SyncModels {
        id: String,
    },
    /// Una operación de la voz local: `status`, `start`, `stop` o `speak`.
    LocalVoice {
        operation: String,
        payload: serde_json::Value,
    },
    /// Lee las voces que ofrecen los servicios (ElevenLabs, HiveAgents) y la voz local, para los selectores de los canales.
    ChannelVoices,
    /// Las voces de HiveAgents: `voices` las lista y `speak` prueba la elegida.
    HiveVoice {
        operation: &'static str,
    },
    SetKey {
        id: String,
    },
    ClearKey {
        id: String,
    },
    VerifyKey {
        id: String,
    },
    ToggleChannel {
        id: String,
        active: bool,
    },
    LinkWhatsApp {
        id: String,
    },
    CreateChannel,
    /// Interruptores de WhatsApp por QR: solo el chat propio y grupos.
    WaOptions {
        id: String,
        self_only: bool,
        groups: bool,
    },
    /// Elige el modelo de voz o de imágenes de un canal (`key`: `stt_model_id`, `tts_model_id`, …); vacío = el del sistema.
    ChannelVoice {
        id: String,
        key: String,
        value: String,
    },
    /// Desvincula el teléfono de un canal de WhatsApp por QR.
    UnlinkWhatsApp {
        id: String,
    },
    /// Guarda la configuración completa del canal y lo reconecta.
    SaveChannelConfig {
        id: String,
    },
    /// Guarda el formulario completo del panel de Agentes (nombre, descripción, prompt, tono, iteraciones, activo).
    SaveAgentForm,
    /// Crea un agente con el formulario «Desplegar nodo».
    CreateAgent,
    /// Pasa a especialista a los agentes marcados como coordinador que sobran (solo puede haber uno).
    DemoteExtraCoordinators,
    RefreshExtras,
    ToggleTool {
        id: String,
        active: bool,
    },
    ToggleSkill {
        id: String,
        active: bool,
    },
}

/// El formulario «Desplegar nodo»: lo que pide la web al crear un agente.
#[derive(Default)]
pub struct NewAgent {
    pub name: TextEdit,
    pub desc: TextEdit,
    pub prompt: TextEdit,
    pub workspace: TextEdit,
    /// Posición en la lista de proveedores de lenguaje con clave, y en la de sus modelos activos.
    pub provider: usize,
    pub model: usize,
    /// Lista desplegada: 0 = ninguna, 1 = proveedor, 2 = modelo.
    pub open: u8,
}

impl NewAgent {
    /// El cuerpo del `POST /api/agents`; el error es lo que se le dice a la persona.
    pub fn body(&self, providers: &[Provider]) -> Result<serde_json::Value, &'static str> {
        let name = self.name.text.trim();
        if name.is_empty() {
            return Err(crate::i18n::t("settings.err.agent_name"));
        }
        let mut body = json!({"name": name, "description": self.desc.text.trim()});
        let usable = Self::usable(providers);
        if let Some(p) = usable.get(self.provider) {
            body["providerId"] = json!(p.id);
            let models: Vec<_> = p.models.iter().filter(|m| m.for_agent()).collect();
            if let Some(m) = models.get(self.model) {
                body["modelId"] = json!(m.id);
            }
        } // sin elección, el servidor usa el modelo predeterminado
        let ws = self.workspace.text.trim();
        if !ws.is_empty() {
            body["workspace"] = json!(ws);
        }
        Ok(body)
    }

    /// Proveedores de lenguaje activos y con clave: los únicos con los que un agente puede funcionar.
    pub fn usable(providers: &[Provider]) -> Vec<&Provider> {
        providers
            .iter()
            .filter(|p| {
                (p.category.is_empty() || p.category == "llm")
                    && p.enabled
                    && p.active
                    && p.has_api_key
            })
            .collect()
    }
}

/// El formulario de configuración de un agente (pantalla Agentes).
pub struct AgentForm {
    pub id: String,
    pub name: TextEdit,
    pub desc: TextEdit,
    pub prompt: TextEdit,
    pub tone: TextEdit,
    pub iters: TextEdit,
    pub enabled: bool,
    /// El motor del agente: proveedor y modelo (vacíos si no tiene uno propio).
    pub provider: String,
    pub model: String,
    /// Lista desplegada: 0 = ninguna, 1 = proveedor, 2 = modelo.
    pub open: u8,
    /// Es el coordinador: puede dar su motor a todos los especialistas de una vez.
    pub coordinator: bool,
    /// Al guardar el coordinador, poner su proveedor y modelo también a todos los especialistas.
    pub apply_all: bool,
    /// El prompt del sistema en edición dentro de su diálogo; `None` con el diálogo cerrado. Cambiarlo
    /// cambia cómo responde el agente en toda la app, así que no se edita en el formulario.
    pub prompt_draft: Option<TextEdit>,
}

impl AgentForm {
    pub fn from(a: &Agent) -> AgentForm {
        AgentForm {
            id: a.id.clone(),
            name: TextEdit::new(a.name.clone()),
            desc: TextEdit::new(a.description.clone()),
            prompt: TextEdit::new(a.system_prompt.clone()),
            tone: TextEdit::new(a.tone.clone()),
            iters: TextEdit::new(a.max_iterations.map(|n| n.to_string()).unwrap_or_default()),
            enabled: a.enabled,
            provider: a.provider_id.clone(),
            model: a.model_id.clone(),
            open: 0,
            coordinator: a.role == "coordinator",
            apply_all: false,
            prompt_draft: None,
        }
    }

    /// Proveedor y modelo, para el `PUT` de este agente o el de cada especialista.
    pub fn engine(&self) -> Option<serde_json::Value> {
        (!self.provider.is_empty() && !self.model.is_empty())
            .then(|| json!({"providerId": self.provider, "modelId": self.model}))
    }

    /// El cuerpo del `PUT /api/agents/:id`; el error es lo que se le dice a la persona.
    pub fn patch(&self) -> Result<serde_json::Value, &'static str> {
        let name = self.name.text.trim();
        if name.is_empty() {
            return Err(crate::i18n::t("settings.err.agent_name"));
        }
        let iters = self.iters.text.trim();
        let mut patch = json!({
            "name": name,
            "description": self.desc.text.trim(),
            "systemPrompt": self.prompt.text,
            "tone": self.tone.text.trim(),
            "enabled": self.enabled,
        });
        if let Some(engine) = self.engine() {
            patch["providerId"] = engine["providerId"].clone();
            patch["modelId"] = engine["modelId"].clone();
        } else if self.apply_all {
            return Err(crate::i18n::t("settings.err.agent_engine"));
        }
        if !iters.is_empty() {
            match iters.parse::<u64>() {
                Ok(n) if (1..=200).contains(&n) => patch["maxIterations"] = json!(n),
                _ => return Err(crate::i18n::t("settings.err.iterations")),
            }
        }
        Ok(patch)
    }
}

#[derive(Default)]
pub struct Settings {
    /// Agente en edición en la pantalla de Agentes.
    pub agent_form: Option<AgentForm>,
    /// Formulario «Desplegar nodo», si está abierto.
    pub new_agent: Option<NewAgent>,
    pub data: Arc<Mutex<Data>>,
    /// Copia de `data` que pinta la vista.
    pub shown: Data,
    pub conn: Option<Conn>,
    pub tab: Tab,
    /// Campo de clave por proveedor (siempre secreto).
    pub keys: HashMap<String, TextEdit>,
    /// Proveedor cuya clave está a punto de borrarse, a la espera de confirmación.
    pub confirm_clear: Option<String>,
    /// Proveedor con la lista de modelos desplegada.
    pub models_open: Option<String>,
    /// Proveedor o canal con su panel de configuración abierto (como el «CONFIG» de la web).
    pub config_open: Option<String>,
    /// La lista desplegable de voz o imágenes abierta de un canal (`canal/clave`).
    pub voice_open: Option<String>,
    /// Pestaña de proveedores: 0 = lenguaje, 1 = imagen, 2 = voz.
    pub prov_cat: u8,
    /// Filtro de canales: 0 = todos, 1 = activos, 2 = inactivos.
    pub chan_filter: u8,
    /// El formulario «Nuevo canal» desplegado.
    pub add_open: bool,
    /// Categoría elegida en las galerías de herramientas y de skills.
    pub tool_cat: Option<String>,
    pub skill_cat: Option<String>,
    /// Campos de configuración de cada canal (los secretos se borran al enviarlos).
    pub channel_fields: HashMap<String, HashMap<&'static str, TextEdit>>,
    /// Campos del formulario «Añadir canal».
    pub add_fields: HashMap<&'static str, TextEdit>,
    /// Tipo elegido en el formulario «Añadir canal».
    pub add_kind: Option<String>,
    /// Imagen del QR de WhatsApp y el texto con que se dibujó.
    pub qr_pixels: rune::Pixels,
    qr_drawn: Option<String>,
    /// Pausa entre consultas del estado de WhatsApp (2 s; las pruebas la acortan).
    pub whatsapp_poll_ms: Option<u64>,
    /// Búsqueda en herramientas y skills.
    pub filter: TextEdit,
    pub voice_text: TextEdit,
    /// Voz elegida para «Probar voz» (Lucía es la predeterminada).
    pub voice_choice: String,
    /// Voz de HiveAgents elegida para la prueba (la primera si está vacío).
    pub hive_voice_choice: String,
}

type Snapshot = (Vec<Provider>, Vec<Agent>, Vec<Channel>);
type Extras = (Vec<Tool>, Vec<Skill>, Vec<McpServer>);

fn load_extras(conn: &Conn) -> Result<Extras, ApiError> {
    Ok((
        api::tools(conn)?,
        api::skills(conn)?,
        api::mcp_servers(conn)?,
    ))
}

/// ¿Este canal todavía se está poniendo en marcha? Recién arrancado el gateway, un canal encendido
/// figura «disconnected» hasta que su adaptador conecta.
fn settling(c: &Channel) -> bool {
    c.status == "connecting" || (c.enabled && c.active && matches!(c.status.as_str(), "" | "disconnected") && c.kind != "webchat")
}

/// Tras guardar o encender un canal el gateway tarda unos segundos en conectarlo: la lista ya se
/// mostró; esto la vuelve a leer en segundo plano hasta que ninguno esté «connecting» (o pasan
/// ~18 s), para que el loader se apague y aparezca el estado final.
fn follow_connecting(conn: Conn, data: std::sync::Arc<std::sync::Mutex<Data>>) {
    thread::spawn(move || {
        for _ in 0..12 {
            let pending = data
                .lock()
                .unwrap()
                .channels
                .iter()
                .any(settling);
            if !pending {
                data.lock().unwrap().loader = None;
                return;
            }
            thread::sleep(std::time::Duration::from_millis(1500));
            if let Ok((p, a, c)) = load(&conn) {
                let mut d = data.lock().unwrap();
                (d.providers, d.agents, d.channels) = (p, a, c);
            }
        }
        data.lock().unwrap().loader = None;
    });
}

fn load(conn: &Conn) -> Result<Snapshot, ApiError> {
    Ok((
        api::providers(conn)?,
        api::agents(conn)?,
        api::channels(conn)?,
    ))
}

impl Settings {
    /// Copia lo que dejaron los hilos y prepara los campos nuevos. Devuelve si cambió algo visible.
    pub fn sync(&mut self) -> bool {
        let now = self.data.lock().unwrap().clone();
        if now == self.shown {
            return false;
        }
        // El QR se redibuja solo cuando cambia su texto.
        let wanted = now.whatsapp.as_ref().and_then(|w| w.qr.clone());
        if wanted != self.qr_drawn {
            if let Some(Ok((w, h, rgba))) = wanted.as_deref().map(qr_rgba) {
                self.qr_pixels.set(w, h, rgba);
            }
            self.qr_drawn = wanted;
        }
        self.shown = now;
        true
    }

    fn note(&self, msg: &str) {
        let mut d = self.data.lock().unwrap();
        d.notice = Some(msg.to_string());
        d.error = None;
    }

    /// Reconecta un canal de WhatsApp por QR y consulta su estado hasta que se vincule, falle o
    /// pasen ~3 min. El tipo del canal es el que dice la lista (`whatsapp_qr`).
    fn link_whatsapp(&mut self, conn: Conn, id: String) {
        let data = self.data.clone();
        let row = self.shown.channels.iter().find(|c| c.id == id);
        let kind = row
            .map(|c| c.kind.clone())
            .unwrap_or_else(|| "whatsapp_qr".to_string());
        // Vincular exige que el canal esté encendido: si no lo está, se enciende al pedirlo.
        let on = row.is_some_and(|c| c.enabled && c.active);
        let configured = row.is_some_and(|c| c.is_configured);
        let pause = std::time::Duration::from_millis(self.whatsapp_poll_ms.unwrap_or(2000));
        {
            let mut d = data.lock().unwrap();
            if d.whatsapp
                .as_ref()
                .is_some_and(|w| matches!(w.status.as_str(), "starting" | "qr"))
            {
                return; // ya hay una vinculación en curso
            }
            d.whatsapp = Some(WhatsApp {
                channel: id.clone(),
                status: "starting".into(),
                qr: None,
                reason: None,
            });
        }
        thread::spawn(move || {
            let set = |status: &str, qr: Option<String>, reason: Option<String>| {
                data.lock().unwrap().whatsapp = Some(WhatsApp {
                    channel: id.clone(),
                    status: status.into(),
                    qr,
                    reason,
                });
            };
            let first = if on {
                Ok(())
            } else {
                api::toggle_channel(&conn, &id, true)
            };
            // Sin configuración el gateway no arranca el canal: se declara una lista vacía, que
            // vincula el teléfono pero no contesta a nadie hasta que se añadan números.
            let relink = if configured {
                api::reconnect_channel(&conn, &id)
            } else {
                api::save_channel_config(&conn, &id, json!({"allowed_numbers": []}))
            };
            if let Err(e) = first.and_then(|()| relink) {
                let mut d = data.lock().unwrap();
                d.unauthorized |= e == ApiError::Unauthorized;
                d.error = Some(e.to_string());
                d.whatsapp = None;
                return;
            }
            for _ in 0..90 {
                thread::sleep(pause);
                match api::channel_status(&conn, &kind, &id) {
                    Ok(st) => match (st.status.as_str(), st.qr) {
                        ("qr", Some(code)) => set("qr", Some(code), None),
                        ("connected", _) => {
                            set("connected", None, None);
                            if let Ok((p, a, c)) = load(&conn) {
                                let mut d = data.lock().unwrap();
                                (d.providers, d.agents, d.channels) = (p, a, c);
                            }
                            return;
                        }
                        ("error", _) => return set("error", None, st.error),
                        _ => {} // starting o disconnected: el QR se renueva solo
                    },
                    Err(ApiError::Unauthorized) => {
                        data.lock().unwrap().unauthorized = true;
                        return set("error", None, None);
                    }
                    Err(_) => {} // fallo de red puntual: se sigue consultando
                }
            }
            set("timeout", None, None);
        });
    }

    pub fn key_edit(&self, id: &str) -> Option<&TextEdit> {
        self.keys.get(id)
    }

    /// Lanza una acción en un hilo y, si cambia algo en el servidor, vuelve a leer las listas.
    pub fn dispatch(&mut self, action: Action) {
        let Some(conn) = self.conn.clone() else {
            return;
        };
        self.confirm_clear = None;

        // Lo que se escribe en la interfaz se toma aquí, en el hilo de la UI.
        let mut key = String::new();
        let mut patch = None;
        let mut new_prompt = String::new();
        let kind_for_create = self.add_kind.clone();
        let form_target = self.agent_form.as_ref().map(|f| f.id.clone());
        // «Aplicar a todos»: los especialistas que reciben el proveedor y el modelo del coordinador.
        let (bulk, engine): (Vec<String>, Option<Value>) = match &self.agent_form {
            Some(f) if matches!(action, Action::SaveAgentForm) && f.coordinator && f.apply_all => (
                self.shown
                    .agents
                    .iter()
                    .filter(|a| a.id != f.id && a.role != "coordinator")
                    .map(|a| a.id.clone())
                    .collect(),
                f.engine(),
            ),
            _ => (Vec::new(), None),
        };
        // Un modelo de Hive Agents nuevo para el agente hay que montarlo en el servidor: tras guardar se
        // monta y el editor lo muestra cargando hasta que el servidor lo sirve (o dice por qué no).
        let mount: Option<(String, String)> = match &self.agent_form {
            Some(f) if matches!(action, Action::SaveAgentForm) && f.provider == "hiveagents" && !f.model.is_empty() => {
                let before = self.shown.agents.iter().find(|a| a.id == f.id);
                let changed = engine.is_some()
                    || before.is_none_or(|a| a.provider_id != f.provider || a.model_id != f.model);
                changed.then(|| (f.id.clone(), f.model.clone()))
            }
            _ => None,
        };
        // Se aplica una vez: el siguiente guardado del coordinador ya no toca a los especialistas.
        if engine.is_some()
            && let Some(f) = self.agent_form.as_mut()
        {
            f.apply_all = false;
        }
        let demote: Vec<String> = if matches!(action, Action::DemoteExtraCoordinators) {
            api::extra_coordinators(&self.shown.agents)
                .iter()
                .map(|a| a.id.clone())
                .collect()
        } else {
            Vec::new()
        };
        match &action {
            Action::SetKey { id } | Action::VerifyKey { id } => {
                key = self
                    .keys
                    .get(id)
                    .map(|e| e.text.trim().to_string())
                    .unwrap_or_default();
                if key.is_empty() {
                    self.data.lock().unwrap().key_result = Some((
                        id.clone(),
                        false,
                        crate::i18n::t("settings.err.key_first").to_string(),
                    ));
                    return;
                }
                if matches!(action, Action::SetKey { .. })
                    && let Some(e) = self.keys.get_mut(id)
                {
                    e.clear(); // la clave no se queda en pantalla
                }
            }
            Action::CreateChannel => {
                let Some(kind) = self.add_kind.clone() else {
                    return self.note(crate::i18n::t("settings.err.channel_type_first"));
                };
                match channel_config(&self.add_fields, &kind) {
                    Ok(config) => patch = Some(config),
                    Err(e) => return self.note(e),
                }
                // Los secretos no se quedan en pantalla y el formulario se cierra.
                for f in channel_fields(&kind).iter().filter(|f| f.secret) {
                    if let Some(e) = self.add_fields.get_mut(f.key) {
                        e.clear();
                    }
                }
                self.add_kind = None;
            }
            Action::SaveChannelConfig { id } => {
                let kind = self
                    .shown
                    .channels
                    .iter()
                    .find(|c| c.id == *id)
                    .map(|c| c.kind.clone())
                    .unwrap_or_default();
                let empty = HashMap::new();
                match channel_config(self.channel_fields.get(id).unwrap_or(&empty), &kind) {
                    Ok(config) => patch = Some(config),
                    Err(e) => return self.note(e),
                }
                if let Some(fields) = self.channel_fields.get_mut(id) {
                    for f in channel_fields(&kind).iter().filter(|f| f.secret) {
                        if let Some(e) = fields.get_mut(f.key) {
                            e.clear(); // los secretos no se quedan en pantalla
                        }
                    }
                }
            }
            Action::CreateAgent => {
                let Some(form) = &self.new_agent else { return };
                match form.body(&self.shown.providers) {
                    Ok(b) => patch = Some(b),
                    Err(e) => return self.note(e),
                }
                new_prompt = self
                    .new_agent
                    .as_ref()
                    .map(|f| f.prompt.text.clone())
                    .unwrap_or_default();
                self.new_agent = None; // el formulario se cierra al enviarlo
            }
            Action::SaveAgentForm => {
                let Some(form) = &self.agent_form else { return };
                match form.patch() {
                    Ok(p) => patch = Some(p),
                    Err(e) => return self.note(e),
                }
            }
            _ => {}
        }

        if let Action::LinkWhatsApp { id } = &action {
            return self.link_whatsapp(conn, id.clone());
        }

        if let Action::HiveVoice { operation } = &action {
            let operation = *operation;
            let data = self.data.clone();
            if data.lock().unwrap().busy > 0 {
                return;
            }
            let voice = if !self.hive_voice_choice.is_empty() {
                self.hive_voice_choice.clone()
            } else {
                data.lock()
                    .unwrap()
                    .hive_voices
                    .as_ref()
                    .and_then(|v| v.first())
                    .and_then(|v| v["voice_id"].as_str())
                    .unwrap_or_default()
                    .to_owned()
            };
            let text = self.voice_text.text.trim().to_owned();
            data.lock().unwrap().busy += 1;
            let output = crate::audio_prefs::load().output;
            thread::spawn(move || {
                let result = if operation == "voices" {
                    api::request(&conn, "GET", "/api/providers/hiveagents/voices", None)
                } else {
                    api::request(
                        &conn,
                        "POST",
                        "/api/providers/hiveagents/speak",
                        Some(json!({
                            "voice": voice,
                            "text": if text.is_empty() { "Hola, esta es una prueba de voz de HiveAgents." } else { text.as_str() },
                        })),
                    )
                    .and_then(|value| {
                        play_local_voice(&value, output.as_deref()).map_err(ApiError::Net)?;
                        Ok(value)
                    })
                };
                let mut d = data.lock().unwrap();
                d.busy -= 1;
                match result {
                    Ok(v) => {
                        if operation == "voices" {
                            d.hive_voices = Some(v["voices"].as_array().cloned().unwrap_or_default());
                        }
                        d.error = None;
                        d.notice = Some(
                            if operation == "voices" {
                                crate::i18n::t("settings.hive_voice.loaded")
                            } else {
                                crate::i18n::t("settings.note.voice_test_done")
                            }
                            .into(),
                        );
                    }
                    Err(e) => {
                        d.unauthorized |= e == ApiError::Unauthorized;
                        d.error = Some(e.to_string());
                        d.notice = None;
                    }
                }
            });
            return;
        }

        if matches!(action, Action::ChannelVoices) {
            let data = self.data.clone();
            thread::spawn(move || {
                let listed = api::request(&conn, "GET", "/api/video/voices", None);
                let local = api::request(&conn, "GET", "/api/tts-local/status", None);
                let mut d = data.lock().unwrap();
                if let Ok(v) = listed {
                    d.voice_list = Some(v["voices"].as_array().cloned().unwrap_or_default());
                }
                if let Ok(v) = local {
                    d.local_voice = Some(v);
                }
            });
            return;
        }

        if let Action::LocalVoice { operation, payload } = &action {
            let operation = operation.clone();
            let mut payload = payload.clone();
            if operation == "speak" {
                let text = self.voice_text.text.trim();
                payload = json!({
                    "text": if text.is_empty() { "Hola, soy BIA. Esta es la voz local de Hive." } else { text },
                    "voice": if self.voice_choice.is_empty() { "lucia" } else { self.voice_choice.as_str() },
                });
            }
            let data = self.data.clone();
            if data.lock().unwrap().busy > 0 {
                return;
            }
            data.lock().unwrap().busy += 1;
            let output = crate::audio_prefs::load().output;
            thread::spawn(move || {
                let method = if operation == "status" { "GET" } else { "POST" };
                let result = api::request(
                    &conn,
                    method,
                    &format!("/api/tts-local/{operation}"),
                    if method == "GET" { None } else { Some(payload) },
                );
                let result = result.and_then(|value| {
                    if operation == "speak" {
                        play_local_voice(&value, output.as_deref()).map_err(ApiError::Net)?;
                    }
                    Ok(value)
                });
                let mut d = data.lock().unwrap();
                d.busy -= 1;
                match result {
                    Ok(v) => {
                        if operation != "speak" {
                            // `start` y `stop` devuelven `{status}`; `status`, el estado mismo.
                            d.local_voice = Some(v.get("status").cloned().unwrap_or(v));
                        }
                        d.error = None;
                        d.notice = Some(
                            match operation.as_str() {
                                "speak" => crate::i18n::t("settings.note.voice_test_done"),
                                "start" => crate::i18n::t("settings.note.voice_starting"),
                                "stop" => crate::i18n::t("settings.note.voice_stopped"),
                                _ => crate::i18n::t("settings.note.voice_status"),
                            }
                            .into(),
                        );
                    }
                    Err(e) => {
                        d.unauthorized |= e == ApiError::Unauthorized;
                        d.error = Some(e.to_string());
                        d.notice = None;
                    }
                }
                let follow =
                    operation == "start" && d.local_voice.as_ref().is_some_and(voice_is_working);
                drop(d);
                // La instalación y la carga del modelo tardan (minutos la primera vez): se sigue el estado solo.
                if follow {
                    poll_local_voice(conn, data);
                }
            });
            return;
        }
        let data = self.data.clone();
        {
            let mut d = data.lock().unwrap();
            d.busy += 1;
            // Conectar un canal tarda: la app muestra su loader hasta que el canal queda listo.
            if matches!(
                action,
                Action::SaveChannelConfig { .. }
                    | Action::CreateChannel
                    | Action::ToggleChannel { active: true, .. }
            ) {
                d.loader = Some(crate::i18n::t("settings.channels.connecting").to_string());
            }
            // Verificar o guardar una clave llama al proveedor: se ve que está trabajando y el resultado anterior se va.
            if matches!(action, Action::VerifyKey { .. } | Action::SetKey { .. }) {
                d.loader = Some(crate::i18n::t("settings.providers.verifying").to_string());
                d.key_result = None;
            }
        }
        thread::spawn(move || {
            let extras_action = matches!(
                action,
                Action::RefreshExtras | Action::ToggleTool { .. } | Action::ToggleSkill { .. }
            );
            let mutates = !matches!(
                action,
                Action::Refresh | Action::RefreshExtras | Action::VerifyKey { .. }
            );
            let result: Result<&'static str, ApiError> = match &action {
                Action::LocalVoice { .. } | Action::HiveVoice { .. } | Action::ChannelVoices => unreachable!(),
                Action::Refresh | Action::RefreshExtras => Ok(""),
                Action::ToggleTool { id, active } => api::toggle_tool(&conn, id, *active)
                    .map(|_| crate::i18n::t("settings.note.tool_updated")),
                Action::ToggleSkill { id, active } => api::toggle_skill(&conn, id, *active)
                    .map(|_| crate::i18n::t("settings.note.skill_updated")),
                Action::DefaultModel { id, purpose } => api::request(
                    &conn,
                    "POST",
                    &format!("/api/models/{}/default", crate::chat::urlenc(id)),
                    Some(json!({"purpose":purpose})),
                )
                .map(|_| crate::i18n::t("settings.note.default_model_saved")),
                Action::SyncModels { id } => api::request(
                    &conn,
                    "POST",
                    &format!("/api/providers/{}/sync-models", crate::chat::urlenc(id)),
                    Some(json!({})),
                )
                .map(|_| crate::i18n::t("settings.note.catalog_updated")),
                Action::ToggleModel { id, active } => api::toggle_model(&conn, id, *active)
                    .map(|_| crate::i18n::t("settings.note.model_updated")),
                Action::ToggleProvider { id, active } => api::toggle_provider(&conn, id, *active)
                    .map(|_| crate::i18n::t("settings.note.provider_updated")),
                Action::SetKey { id } => api::set_api_key(&conn, id, &key)
                    .map(|_| crate::i18n::t("settings.providers.key_saved")),
                Action::ClearKey { id } => api::clear_api_key(&conn, id).map(|_| "Clave eliminada"),
                Action::VerifyKey { id } => api::verify_key(&conn, id, &key)
                    .map(|_| crate::i18n::t("settings.note.key_valid")),
                Action::SaveChannelConfig { id } => {
                    api::save_channel_config(&conn, id, patch.clone().unwrap_or_default())
                        .map(|_| crate::i18n::t("settings.note.channel_saved"))
                }
                Action::LinkWhatsApp { .. } => Ok(""),
                Action::WaOptions {
                    id,
                    self_only,
                    groups,
                } => api::set_wa_options(&conn, id, *self_only, *groups)
                    .map(|_| crate::i18n::t("settings.note.channel_updated")),
                Action::ChannelVoice { id, key, value } => {
                    api::set_channel_voice(&conn, id, key, value)
                        .map(|_| crate::i18n::t("settings.note.channel_updated"))
                }
                Action::UnlinkWhatsApp { id } => api::unlink_channel(&conn, id)
                    .map(|_| crate::i18n::t("settings.channels.wa_unlinked")),
                Action::CreateChannel => {
                    let kind = kind_for_create.clone().unwrap_or_default();
                    api::create_channel(&conn, &kind, patch.clone().unwrap_or_default())
                        .map(|_| crate::i18n::t("settings.note.channel_created"))
                }
                Action::ToggleChannel { id, active } => api::toggle_channel(&conn, id, *active)
                    .map(|_| crate::i18n::t("settings.note.channel_updated")),
                Action::CreateAgent => api::create_agent(&conn, patch.clone().unwrap_or_default())
                    .and_then(|id| {
                        // El servidor da `coordinator` a todo agente que crea por REST y solo puede haber uno: se corrige en
                        // el acto a especialista, y de paso se guarda el prompt (el servidor no lo acepta al crear).
                        let mut fix = json!({"role": "worker"});
                        if !new_prompt.trim().is_empty() {
                            fix["systemPrompt"] = json!(new_prompt);
                        }
                        api::update_agent(&conn, &id, fix)
                    })
                    .map(|_| crate::i18n::t("settings.note.agent_created")),
                Action::DemoteExtraCoordinators => demote
                    .iter()
                    .try_for_each(|id| api::update_agent(&conn, id, json!({"role": "worker"})))
                    .map(|_| crate::i18n::t("settings.note.coordinators_fixed")),
                Action::SaveAgentForm => api::update_agent(
                    &conn,
                    form_target.as_deref().unwrap_or(""),
                    patch.clone().unwrap_or_default(),
                )
                .and_then(|_| match &engine {
                    Some(engine) => bulk
                        .iter()
                        .try_for_each(|id| api::update_agent(&conn, id, engine.clone()))
                        .map(|_| crate::i18n::t("settings.note.agents_engine_all")),
                    None => Ok(crate::i18n::t("settings.note.agent_saved")),
                }),
            };
            // Tras un cambio, o al refrescar, se vuelven a leer las listas.
            let fresh = (!extras_action && (mutates || matches!(action, Action::Refresh)))
                .then(|| load(&conn));
            let fresh_extras = (extras_action
                && (mutates || matches!(action, Action::RefreshExtras)))
            .then(|| load_extras(&conn));
            let mut d = data.lock().unwrap();
            d.busy -= 1;
            d.loaded = true;
            if let Action::VerifyKey { id } | Action::SetKey { id } = &action {
                d.key_result = Some(match &result {
                    Ok(msg) => (id.clone(), true, msg.to_string()),
                    Err(e) => (id.clone(), false, e.to_string()),
                });
            }
            let mount = mount.filter(|_| result.is_ok());
            if let Some((agent, model)) = &mount {
                d.mount = Some(Mount { agent: agent.clone(), model: model.clone(), state: MountState::Mounting });
            }
            match result {
                Ok(msg) => {
                    d.notice = (!msg.is_empty()).then(|| msg.to_string());
                    d.error = None;
                }
                Err(e) => {
                    d.unauthorized |= e == ApiError::Unauthorized;
                    d.error = Some(e.to_string());
                    d.notice = None;
                }
            }
            match fresh_extras {
                Some(Ok((t, sk, m))) => {
                    (d.tools, d.skills, d.mcp) = (t, sk, m);
                    d.extras_loaded = true;
                }
                Some(Err(e)) if d.error.is_none() => {
                    d.unauthorized |= e == ApiError::Unauthorized;
                    d.error = Some(e.to_string());
                }
                _ => {}
            }
            let follow = matches!(&fresh, Some(Ok((_, _, c))) if c.iter().any(settling));
            match fresh {
                Some(Ok((p, a, c))) => {
                    (d.providers, d.agents, d.channels) = (p, a, c);
                }
                Some(Err(e)) if d.error.is_none() => {
                    d.unauthorized |= e == ApiError::Unauthorized;
                    d.error = Some(e.to_string());
                }
                _ => {}
            }
            if !follow {
                d.loader = None;
            }
            drop(d);
            if let Some((agent, model)) = mount {
                prepare_model(conn.clone(), data.clone(), agent, model);
            }
            if follow {
                follow_connecting(conn.clone(), data.clone());
            }
        });
    }
}

/// Monta en su servidor el modelo recién elegido para un agente y deja dicho cómo fue. Si mientras
/// tanto se eligió otro, el resultado de este ya no se muestra.
fn prepare_model(conn: Conn, data: Arc<Mutex<Data>>, agent: String, model: String) {
    thread::spawn(move || {
        let state = match api::prepare_agent_model(&conn, &agent) {
            Ok(ms) => MountState::Ready(ms.unwrap_or(0)),
            Err(e) => MountState::Failed(e.to_string()),
        };
        let mut d = data.lock().unwrap();
        if d.mount.as_ref().is_some_and(|m| m.agent == agent && m.model == model) {
            d.mount = Some(Mount { agent, model, state });
        }
    });
}

/// ¿La voz local está instalándose o cargando el modelo (y por tanto el estado va a cambiar)?
pub(crate) fn voice_is_working(status: &serde_json::Value) -> bool {
    matches!(status["phase"].as_str(), Some("installing" | "starting"))
}

/// Consulta el estado cada 2 s hasta que termina de instalar o cargar (tope de 15 min).
fn poll_local_voice(conn: Conn, data: Arc<Mutex<Data>>) {
    thread::spawn(move || {
        for _ in 0..450 {
            thread::sleep(std::time::Duration::from_secs(2));
            let Ok(status) = api::request(&conn, "GET", "/api/tts-local/status", None) else {
                return;
            };
            let working = voice_is_working(&status);
            data.lock().unwrap().local_voice = Some(status);
            if !working {
                return;
            }
        }
    });
}

fn play_local_voice(value: &serde_json::Value, output: Option<&str>) -> Result<(), String> {
    use base64::Engine;
    let audio = value["audio"]
        .as_str()
        .ok_or(crate::i18n::t("settings.err.no_local_audio"))?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(audio)
        .map_err(|_| crate::i18n::t("settings.err.bad_local_audio"))?;
    let (samples, rate) = crate::a2ui::audio::decode(bytes, 60)?;
    let pcm = crate::a2ui::audio::to_pcm16_24k(&samples, rate);
    let player = hive_media::Player::start(output, None).map_err(|e| e.message)?;
    player.enqueue(&pcm);
    std::thread::sleep(std::time::Duration::from_millis(
        pcm.len() as u64 * 1000 / 48000 + 150,
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn the_qr_is_black_on_white_with_a_quiet_zone_and_whole_modules() {
        let (w, h, rgba) = super::qr_rgba("2@abc123,def456,ghi789==").unwrap();
        assert_eq!(w, h);
        assert_eq!(rgba.len(), (w * h * 4) as usize);
        assert_eq!(w % 6, 0, "módulos de 6 px");
        let px = |x: u32, y: u32| rgba[((y * w + x) * 4) as usize];
        assert_eq!(px(0, 0), 255, "el margen es blanco");
        assert_eq!(px(w - 1, w - 1), 255);
        assert_eq!(px(4 * 6, 4 * 6), 0, "primer módulo del patrón de búsqueda");
        assert!(
            rgba.chunks(4)
                .all(|p| (p[0] == 0 || p[0] == 255) && p[3] == 255),
            "solo negro y blanco opacos"
        );
    }

    #[test]
    fn an_oversized_code_is_an_error_not_a_panic() {
        assert!(super::qr_rgba(&"x".repeat(9000)).is_err());
    }

    #[test]
    fn every_channel_kind_sends_the_names_and_lists_the_gateway_reads() {
        let fields = |pairs: &[(&'static str, &str)]| -> HashMap<&'static str, TextEdit> {
            pairs.iter().map(|(k, v)| (*k, TextEdit::new(*v))).collect()
        };
        assert_eq!(
            channel_config(
                &fields(&[("bot_token", "1:abc"), ("allowed_chat_ids", " 42, -100 ")]),
                "telegram"
            )
            .unwrap(),
            json!({"bot_token": "1:abc", "allowed_chat_ids": [42, -100]})
        );
        assert_eq!(
            channel_config(
                &fields(&[
                    ("bot_token", "DCTOKEN"),
                    ("allowed_channel_ids", "111, 222")
                ]),
                "discord"
            )
            .unwrap(),
            json!({"bot_token": "DCTOKEN", "allowed_channel_ids": ["111", "222"]})
        );
        assert_eq!(
            channel_config(
                &fields(&[
                    ("bot_token", "xoxb-1"),
                    ("app_token", "xapp-1"),
                    ("allowed_channel_ids", "D0123")
                ]),
                "slack"
            )
            .unwrap(),
            json!({"bot_token": "xoxb-1", "app_token": "xapp-1", "allowed_channel_ids": ["D0123"]})
        );
        assert_eq!(
            channel_config(
                &fields(&[
                    ("access_token", "EAAB"),
                    ("phone_number_id", "1055"),
                    ("app_secret", "shh"),
                    ("verify_token", "vt"),
                    ("allowed_numbers", "+57 300 111 2222")
                ]),
                "whatsapp"
            )
            .unwrap(),
            json!({"access_token": "EAAB", "phone_number_id": "1055", "app_secret": "shh",
                "verify_token": "vt", "allowed_numbers": ["+573001112222"]})
        );
        assert_eq!(
            channel_config(
                &fields(&[("allowed_numbers", "573001112233")]),
                "whatsapp_qr"
            )
            .unwrap(),
            json!({"allowed_numbers": ["+573001112233"]})
        );
        // Telegram conecta solo con el token (sin chats permitidos no ejecuta nada).
        assert_eq!(
            channel_config(&fields(&[("bot_token", "1:abc")]), "telegram").unwrap(),
            json!({"bot_token": "1:abc", "allowed_chat_ids": []})
        );
        assert!(channel_config(&fields(&[]), "telegram").is_err());
        // La lista de permitidos es opcional: vacía vincula el teléfono y no contesta a nadie.
        assert_eq!(
            channel_config(&fields(&[]), "whatsapp_qr").unwrap(),
            json!({"allowed_numbers": []})
        );
        // Los chats de Telegram son ids numéricos.
        assert!(
            channel_config(
                &fields(&[("bot_token", "1:abc"), ("allowed_chat_ids", "@canal")]),
                "telegram"
            )
            .is_err()
        );
        // Un tipo sin configuración (el chat web) no pide nada.
        assert_eq!(channel_config(&fields(&[]), "webchat").unwrap(), json!({}));
    }

    #[test]
    fn the_agent_form_builds_the_patch_and_rejects_bad_input() {
        let a: Agent = serde_json::from_value(json!({"id": "a1", "name": "Código", "description": "d", "systemPrompt": "# ROL", "tone": "professional", "maxIterations": 20, "enabled": true})).unwrap();
        let mut f = AgentForm::from(&a);
        assert_eq!(
            f.patch().unwrap(),
            json!({"name": "Código", "description": "d", "systemPrompt": "# ROL", "tone": "professional", "enabled": true, "maxIterations": 20})
        );
        f.name = TextEdit::new("   ");
        assert_eq!(f.patch(), Err("El agente necesita un nombre"));
        f.name = TextEdit::new(" Nuevo nombre ");
        f.iters = TextEdit::new("0");
        assert_eq!(
            f.patch(),
            Err("Las iteraciones deben ser un número entre 1 y 200")
        );
        f.iters = TextEdit::new("201");
        assert!(f.patch().is_err());
        f.iters = TextEdit::new("abc");
        assert!(f.patch().is_err());
        f.iters = TextEdit::new("");
        let p = f.patch().unwrap();
        assert_eq!(p["name"], "Nuevo nombre", "el nombre se recorta");
        assert!(p.get("maxIterations").is_none(), "vacío = no se toca");
        f.enabled = false;
        assert_eq!(f.patch().unwrap()["enabled"], false);
    }
}
