//! Acabado del reel (identidad, subtítulos, transición, música, gráficos), la vista previa del estilo y los controles
//! de voz de ElevenLabs. Cada cambio se guarda al instante: se aplica al unir los clips, no cuesta nada ni regenera video.

use std::sync::Arc;

use rune::tok::TextStyle;
use rune::{El, col, row};
use serde_json::{Value, json};

use super::theme as th;
use super::video_page::{FX, PRESETS, act, label, note, pills, toggle};
use super::video_parts::{caption, color_of, hint, slider, swatches};
use crate::State;
use crate::settings::view::{button, pill};
use crate::ui::text;

const SUB_PRESETS: [(&str, &str); 5] = [
    ("classic", "Clásico"),
    ("karaoke", "Karaoke"),
    ("box", "Caja"),
    ("pop", "Pop"),
    ("minimal", "Minimal"),
];
const POSITIONS: [(&str, &str); 3] = [("top", "Arriba"), ("middle", "Centro"), ("bottom", "Abajo")];
const SIZES: [(&str, &str); 3] = [("s", "Pequeño"), ("m", "Mediano"), ("l", "Grande")];
const FONTS: [(&str, &str); 3] = [
    ("montserrat", "Montserrat"),
    ("sans", "Sans"),
    ("serif", "Serif"),
];
const ALL_TRANSITIONS: [(&str, &str); 15] = [
    ("none", "Sin efecto (corte directo)"),
    ("fade", "Fundido"),
    ("fadeblack", "Fundido a negro"),
    ("fadewhite", "Fundido a blanco"),
    ("dissolve", "Disolver"),
    ("wipeleft", "Cortina ←"),
    ("wiperight", "Cortina →"),
    ("slideleft", "Deslizar ←"),
    ("slideright", "Deslizar →"),
    ("circleopen", "Círculo que se abre"),
    ("circleclose", "Círculo que se cierra"),
    ("zoomin", "Zoom"),
    ("pixelize", "Pixelar"),
    ("radial", "Radial"),
    ("smoothleft", "Suave ←"),
];
const MODES: [(&str, &str, &str); 3] = [
    (
        "sync",
        "Tu voz ajustada a los labios (recomendada)",
        "Gemini habla la línea moviendo los labios y la voz de ElevenLabs de tu personaje se genera con texto a voz (v4, con etiquetas de audio) y se ajusta palabra por palabra a los labios. Suena a tu voz.",
    ),
    (
        "convert",
        "Cambio de voz",
        "Gemini habla y ElevenLabs transforma esa voz en la de tu personaje conservando el ritmo. Mantiene más rasgos de la voz de Gemini.",
    ),
    (
        "narration",
        "Narración sobre el clip",
        "ElevenLabs narra con el modelo elegido; el personaje no mueve los labios. Conserva el sonido ambiente del clip.",
    ),
];

fn patch(s: &mut State, id: &str, body: Value) {
    act(
        s,
        "PATCH",
        format!("/api/video/projects/{id}"),
        Some(body),
        "Acabado guardado.",
    );
}

/// Un interruptor de `style.<part>.<field>`.
fn flag(id: &str, part: &'static str, field: &'static str, on: bool, texts: (&str, &str)) -> El {
    let idc = id.to_string();
    row().child(toggle(
        format!("video/{id}/{part}/{field}"),
        texts.0,
        texts.1,
        on,
        move |s: &mut State| patch(s, &idc, json!({"style": {part: {field: !on}}})),
    ))
}

/// Una elección de `style.<part>.<field>`.
fn choice(
    id: &str,
    part: &'static str,
    field: &'static str,
    options: &[(&'static str, &'static str)],
    current: &str,
) -> El {
    let idc = id.to_string();
    pills(
        &format!("video/{id}/{part}/{field}"),
        options,
        current,
        move |s, v| patch(s, &idc, json!({"style": {part: {field: v}}})),
    )
}

fn identity_patch(identity: &Value, change: (&str, &str)) -> Value {
    let mut next = json!({
        "preset": "custom",
        "bg": identity["bg"], "fg": identity["fg"], "accent": identity["accent"],
        "heading_font": identity["heading_font"], "body_font": identity["body_font"],
    });
    next[change.0] = json!(change.1);
    json!({"identity": next})
}

/// Maqueta del reel con el estilo elegido (aproximación de lo que graba ffmpeg).
pub fn style_preview(style: &Value, subtitles: bool) -> El {
    const W: f32 = 132.0;
    const H: f32 = 234.0;
    let st = &style["subtitles"];
    let g = &style["graphics"];
    let accent = color_of(g["accent"].as_str().unwrap_or("#2563EB"));
    let preset = st["preset"].as_str().unwrap_or("classic");
    let size = match st["size"].as_str() {
        Some("s") => 11.0,
        Some("l") => 17.0,
        _ => 13.5,
    } * match preset {
        "pop" => 1.12,
        "minimal" => 0.85,
        _ => 1.0,
    };
    let upper = st["uppercase"] == true || preset == "pop";
    let mut frame = col()
        .w(W)
        .h(H)
        .radius(12.0)
        .fill(color_of("#334155"))
        .border(1.0, th::border_base());
    if g["enabled"] == true && g["progress_bar"] == true {
        frame = frame.child(rune::el().w(W * 0.6).h(3.0).fill(accent).absolute(0.0, 0.0));
    }
    if g["enabled"] == true {
        frame = frame
            .child(
                row()
                    .px(6.0)
                    .py(2.0)
                    .fill(accent)
                    .absolute(18.0, 20.0)
                    .child(
                        text("El gancho del reel")
                            .font(TextStyle::new(9.0, 800.0))
                            .color(rune::Color::WHITE),
                    ),
            )
            .child(
                row()
                    .px(6.0)
                    .py(2.0)
                    .radius(2.0)
                    .fill(accent)
                    .absolute(32.0, H * 0.62)
                    .child(
                        text("Comenta ➜")
                            .font(TextStyle::new(9.0, 800.0))
                            .color(rune::Color::WHITE),
                    ),
            );
    }
    if subtitles {
        let y = match st["position"].as_str() {
            Some("top") => H * 0.12,
            Some("middle") => H * 0.46,
            _ => H * 0.72,
        };
        let main = color_of(st["color"].as_str().unwrap_or("#FFFFFF"));
        let high = color_of(st["highlight"].as_str().unwrap_or("#FACC15"));
        let words = ["¿La", "IA", "te", "va", "a"];
        let mut line = row().gap(4.0).flex_wrap().center();
        for (i, w) in words.iter().enumerate() {
            let w = if upper {
                w.to_uppercase()
            } else {
                w.to_string()
            };
            let c = if preset == "pop" || (preset == "karaoke" && i == 1) {
                high
            } else {
                main
            };
            line = line.child(
                text(w)
                    .font(TextStyle::new(
                        size,
                        if preset == "minimal" { 400.0 } else { 800.0 },
                    ))
                    .color(c),
            );
        }
        let mut holder = row().w(W - 16.0).center().absolute(8.0, y);
        if preset == "box" {
            holder = holder.fill(rune::Color::BLACK.alpha(0.65)).px(6.0).py(2.0);
        }
        frame = frame.child(holder.child(line));
    }
    frame
}

/// Acabado: identidad, subtítulos, transición, música, recorte de silencios y gráficos.
pub fn finish_panel(s: &State, id: &str, p: &Value) -> El {
    let style = &p["style"];
    let identity = &p["identity"];
    let st = &style["subtitles"];
    let subs = p["subtitles"] == true;
    let mut r = col().w_full().gap(12.0);

    // Identidad visual.
    r = r.child(label("IDENTIDAD VISUAL")).child(hint(
        "La paleta y las tipografías de las tarjetas, los gráficos y las imágenes de apoyo. Cambiarla redibuja las tarjetas (gratis).",
    ));
    let current = identity["preset"].as_str().unwrap_or("swiss").to_string();
    let idp = id.to_string();
    r = r.child(pills(
        &format!("video/{id}/preset"),
        &PRESETS,
        &current,
        move |s, v| patch(s, &idp, json!({"identity": {"preset": v}})),
    ));
    for (field, name) in [("bg", "Fondo"), ("fg", "Texto"), ("accent", "Acento")] {
        let (idc, ident) = (id.to_string(), identity.clone());
        r = r.child(swatches(
            &format!("video/{id}/id/{field}"),
            name,
            identity[field].as_str().unwrap_or("#FFFFFF"),
            &s.video_ui.hex,
            move |s, hex| patch(s, &idc, identity_patch(&ident, (field, &hex))),
        ));
    }
    let (idc, ident) = (id.to_string(), identity.clone());
    r = r.child(caption("TIPOGRAFÍA DE LOS TÍTULOS")).child(pills(
        &format!("video/{id}/id/font"),
        &FONTS,
        identity["heading_font"].as_str().unwrap_or("montserrat"),
        move |s, v| patch(s, &idc, identity_patch(&ident, ("heading_font", v))),
    ));

    // Subtítulos.
    let ids = id.to_string();
    r = r.child(row().gap(8.0).child(toggle(
        format!("video/{id}/subs"),
        "Subtítulos: sí",
        "Subtítulos: no",
        subs,
        move |s: &mut State| patch(s, &ids, json!({"subtitles": !subs})),
    )));
    if subs {
        let preset = st["preset"].as_str().unwrap_or("classic");
        r = r
            .child(caption("ESTILO"))
            .child(choice(id, "subtitles", "preset", &SUB_PRESETS, preset))
            .child(hint(match preset {
                "karaoke" => "La palabra que se dice se resalta con el color de resalte.",
                "box" => "Texto sobre una caja oscura: se lee sobre cualquier fondo.",
                "pop" => "Mayúsculas grandes con el color de resalte y una entrada con rebote.",
                "minimal" => "Pequeño y discreto.",
                _ => "Blanco con borde negro: el más legible.",
            }))
            .child(caption("POSICIÓN"))
            .child(choice(
                id,
                "subtitles",
                "position",
                &POSITIONS,
                st["position"].as_str().unwrap_or("bottom"),
            ))
            .child(caption("TAMAÑO"))
            .child(choice(
                id,
                "subtitles",
                "size",
                &SIZES,
                st["size"].as_str().unwrap_or("m"),
            ));
        for (field, name) in [("color", "Texto"), ("highlight", "Resalte")] {
            let idc = id.to_string();
            r = r.child(swatches(
                &format!("video/{id}/subtitles/{field}"),
                name,
                st[field].as_str().unwrap_or("#FFFFFF"),
                &s.video_ui.hex,
                move |s, hex| patch(s, &idc, json!({"style": {"subtitles": {field: hex}}})),
            ));
        }
        r = r
            .child(flag(
                id,
                "subtitles",
                "uppercase",
                st["uppercase"] == true,
                ("MAYÚSCULAS: sí", "MAYÚSCULAS: no"),
            ))
            .child(caption("TIPOGRAFÍA"))
            .child(choice(
                id,
                "subtitles",
                "font",
                &FONTS,
                st["font"].as_str().unwrap_or("montserrat"),
            ));
    }

    // Transición.
    let tr = &style["transition"];
    let kind = tr["type"].as_str().unwrap_or("fade");
    r = r.child(label("EFECTO ENTRE ESCENAS")).child(choice(
        id,
        "transition",
        "type",
        &ALL_TRANSITIONS,
        kind,
    ));
    if kind != "none" {
        let (idc, d) = (id.to_string(), tr["duration"].as_f64().unwrap_or(0.4));
        r = r.child(slider(
            &format!("video/{id}/transition/duration"),
            "Duración",
            d,
            (0.2, 1.0, 0.1),
            format!("{d:.1} s"),
            "Las escenas se solapan durante ese tiempo, así que el reel dura un poco menos que la suma de las escenas.",
            move |s, v| patch(s, &idc, json!({"style": {"transition": {"duration": v}}})),
        ));
    }

    // Música.
    let music = &style["music"];
    let on = music["enabled"] == true;
    r = r.child(label("MÚSICA Y RITMO")).child(flag(
        id,
        "music",
        "enabled",
        on,
        ("Música de fondo suave: sí", "Música de fondo suave: no"),
    ));
    if on {
        let (idc, v) = (id.to_string(), music["volume"].as_f64().unwrap_or(0.14));
        r = r
            .child(hint(&format!(
                "Gemini (Lyria) compone un instrumental según el tema; queda bajito y se agacha cuando alguien habla. Cuesta unos US$0,08 por reel{}.",
                if p["music"].is_null() { "" } else { " (ya está compuesta: no se vuelve a cobrar)" }
            )))
            .child(slider(
                &format!("video/{id}/music/volume"),
                "Volumen de la música",
                v,
                (0.04, 0.4, 0.02),
                format!("{} %", (v * 100.0).round()),
                "",
                move |s, v| patch(s, &idc, json!({"style": {"music": {"volume": v}}})),
            ))
            .child(label("ESTILO DE LA MÚSICA (OPCIONAL)"))
            .child(crate::settings::view::field(
                &s.video_ui.mood,
                format!("video/{id}/mood"),
                "Piano cálido, electrónica suave, cuerdas esperanzadoras…",
                |s| &mut s.video_ui.mood,
            ));
    }
    r = r
        .child(flag(id, "trim", "enabled", style["trim"]["enabled"] == true, ("Recortar silencios: sí", "Recortar silencios: no")))
        .child(hint("Gemini empieza a hablar con retraso y deja aire al final de cada clip. Al unir las escenas se corta cada una a su tramo hablado. Es gratis."));

    // Gráficos.
    let g = &style["graphics"];
    let gon = g["enabled"] == true;
    r = r.child(flag(
        id,
        "graphics",
        "enabled",
        gon,
        ("Gráficos animados: sí", "Gráficos animados: no"),
    ));
    if gon {
        let idc = id.to_string();
        r = r
            .child(swatches(
                &format!("video/{id}/graphics/accent"),
                "Color de acento",
                g["accent"].as_str().unwrap_or("#2563EB"),
                &s.video_ui.hex,
                move |s, hex| patch(s, &idc, json!({"style": {"graphics": {"accent": hex}}})),
            ))
            .child(flag(
                id,
                "graphics",
                "progress_bar",
                g["progress_bar"] == true,
                (
                    "Barra de progreso arriba: sí",
                    "Barra de progreso arriba: no",
                ),
            ));
    }
    r = r.child(hint(
        "El Director de video decide qué gráfico lleva cada escena (título, tercio inferior, dato destacado, llamada a la acción); puedes cambiarlos en cada escena.",
    ));

    row()
        .w_full()
        .gap(18.0)
        .flex_wrap()
        .child(col().grow(1.0).min_w(300.0).child(r))
        .child(
            col()
                .gap(6.0)
                .items_center()
                .child(caption("VISTA PREVIA"))
                .child(style_preview(style, subs)),
        )
}

// ─── voz de ElevenLabs ───────────────────────────────────────────────────────

/// Lo que hace un ajuste de voz: manda su trozo de `voice_settings` al reel.
pub type VoiceApply = Arc<dyn Fn(&mut State, Value)>;

/// Controles de ElevenLabs de una voz (la del narrador o la de un personaje). `apply` manda un trozo de `voice_settings`.
pub fn voice_controls(
    s: &State,
    key: &str,
    vs: &Value,
    voice_id: Option<String>,
    hide_mode: bool,
    apply: VoiceApply,
) -> El {
    let d = &s.video.shown;
    let models = d.status["voice_models"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let model_id = vs["model_id"].as_str().unwrap_or("eleven_v4").to_string();
    let model = models.iter().find(|m| m["id"] == model_id.as_str());
    let expressive = model.is_some_and(|m| m["expressive"] == true);
    let mode = vs["mode"].as_str().unwrap_or("sync").to_string();
    let uses_tts = mode != "convert";
    let open = s.video_ui.voice_open.as_deref() == Some(key);
    let short = model
        .and_then(|m| m["label"].as_str())
        .and_then(|l| l.split(" · ").next())
        .unwrap_or(&model_id)
        .to_string();
    let summary = match mode.as_str() {
        "sync" => format!("Tu voz ajustada a los labios · {short}"),
        "convert" => "Cambio de voz".to_string(),
        _ => format!("Narración · {short}"),
    };
    let k = key.to_string();
    let mut c = col().w_full().gap(10.0).child(
        row()
            .gap(10.0)
            .center_y()
            .child(button(
                if open {
                    "Ocultar controles de ElevenLabs"
                } else {
                    "Controles de ElevenLabs"
                },
                format!("{key}/open"),
                th::glass_strong(),
                move |s: &mut State| {
                    s.video_ui.voice_open = if s.video_ui.voice_open.as_deref() == Some(k.as_str())
                    {
                        None
                    } else {
                        Some(k.clone())
                    };
                },
            ))
            .child(hint(&summary)),
    );
    if !open {
        return c;
    }
    let pct = |v: f64| format!("{} %", (v * 100.0).round());
    let num = |k: &str, dflt: f64| vs[k].as_f64().unwrap_or(dflt);
    let ap = |a: &VoiceApply, field: &'static str| {
        let a = a.clone();
        move |s: &mut State, v: f64| a(s, json!({field: v}))
    };

    // Cómo se pone la voz.
    if !hide_mode {
        c = c.child(caption("CÓMO SE PONE LA VOZ"));
    }
    for (m, title, desc) in MODES.iter().filter(|_| !hide_mode).copied() {
        let a = apply.clone();
        c = c
            .child(pill(
                title.to_string(),
                format!("{key}/mode/{m}"),
                mode == m,
                move |s: &mut State| a(s, json!({"mode": m})),
            ))
            .child(hint(if mode == m { desc } else { "" }));
    }
    if uses_tts {
        c = c.child(caption("MODELO"));
        let mut row_models = row().gap(8.0).flex_wrap();
        for m in &models {
            let (mid, name) = (
                m["id"].as_str().unwrap_or_default().to_string(),
                m["label"].as_str().unwrap_or_default().to_string(),
            );
            let a = apply.clone();
            let mid2 = mid.clone();
            row_models = row_models.child(pill(
                name,
                format!("{key}/model/{mid}"),
                model_id == mid,
                move |s: &mut State| a(s, json!({"model_id": mid2})),
            ));
        }
        c = c.child(row_models);
    }
    // Estabilidad.
    let stability = num("stability", 0.0);
    if expressive && uses_tts {
        let mut levels = row().gap(8.0).flex_wrap();
        for (v, name) in [(0.0, "Creativa"), (0.5, "Natural"), (1.0, "Estable")] {
            let a = apply.clone();
            levels = levels.child(pill(
                name.to_string(),
                format!("{key}/stability/{name}"),
                (stability - v).abs() < 1e-6,
                move |s: &mut State| a(s, json!({"stability": v})),
            ));
        }
        c = c
            .child(caption("ESTABILIDAD"))
            .child(levels)
            .child(hint("Creativa varía más y responde mejor a las etiquetas de audio; Estable se mantiene más fiel a la voz."));
    } else {
        c = c.child(slider(
            &format!("{key}/stability"),
            "Estabilidad",
            stability,
            (0.0, 1.0, 0.05),
            pct(stability),
            "Más baja = más expresiva y cambiante; más alta = más uniforme.",
            ap(&apply, "stability"),
        ));
    }
    let similarity = num("similarity", 0.75);
    c = c.child(slider(
        &format!("{key}/similarity"),
        "Similitud con la voz",
        similarity,
        (0.0, 1.0, 0.05),
        pct(similarity),
        "Qué tanto se pega a la voz original. Muy alta puede arrastrar ruido de la muestra.",
        ap(&apply, "similarity"),
    ));
    if !uses_tts {
        c = c.child(hint("La voz de Gemini se convierte a la del personaje conservando el ritmo y la entonación, y se quita la música de fondo. Estilo, velocidad y etiquetas de audio no aplican en este modo."));
    } else if expressive {
        c = c.child(hint("Eleven v4 no admite estilo ni velocidad. Dirige la entonación con etiquetas de audio en el diálogo, como [whispering] o [laughing]. Para ajustar estilo y velocidad, cambia a Multilingual v2."));
    } else {
        let style = num("style", 0.0);
        let speed = num("speed", 1.0);
        let boost = vs["speaker_boost"] == true;
        let a = apply.clone();
        c = c
            .child(slider(
                &format!("{key}/style"),
                "Estilo",
                style,
                (0.0, 1.0, 0.05),
                pct(style),
                "Exagera el carácter de la voz. Más de 0 gasta más y puede ser menos estable.",
                ap(&apply, "style"),
            ))
            .child(slider(
                &format!("{key}/speed"),
                "Velocidad",
                speed,
                (0.7, 1.2, 0.05),
                format!("{speed:.2}x"),
                "",
                ap(&apply, "speed"),
            ))
            .child(toggle(
                format!("{key}/boost"),
                "Speaker boost: sí",
                "Speaker boost: no",
                boost,
                move |s: &mut State| a(s, json!({"speaker_boost": !boost})),
            ));
    }
    let volume = num("volume", 1.0);
    c = c.child(slider(
        &format!("{key}/volume"),
        "Volumen de la voz",
        volume,
        (0.5, 2.0, 0.05),
        pct(volume),
        "Lo aplica Hive al mezclar con el clip (ElevenLabs no tiene volumen). Más de 100 % usa un limitador para no distorsionar.",
        ap(&apply, "volume"),
    ));
    if mode == "narration" {
        let ambient = num("ambient_volume", 0.3);
        c = c.child(slider(
            &format!("{key}/ambient"),
            "Sonido ambiente del clip",
            ambient,
            (0.0, 1.0, 0.05),
            pct(ambient),
            "Qué tanto se oye el audio original del clip por debajo de la voz. 0 % deja solo la voz.",
            ap(&apply, "ambient_volume"),
        ));
    }
    // Efecto de voz.
    let fx = vs["fx"].as_str().unwrap_or("studio").to_string();
    let a = apply.clone();
    c = c
        .child(caption("EFECTO DE VOZ"))
        .child(pills(&format!("{key}/fx"), &FX, &fx, move |s, v| a(s, json!({"fx": v}))))
        .child(hint("Se aplica al armar el reel: cambiarlo es gratis y no regenera nada. Puedes darle otro efecto a cada escena."));
    // Probar la voz.
    let max = d.status["voice_preview_max_chars"].as_u64().unwrap_or(300);
    c = c
        .child(caption("PROBAR VOZ"))
        .child(crate::settings::view::field(
            &s.video_ui.voice_test,
            format!("{key}/test/text"),
            "Una frase corta",
            |s| &mut s.video_ui.voice_test,
        ));
    let (settings, vid) = (vs.clone(), voice_id);
    c = c
        .child(button(
            "Probar con estos ajustes",
            format!("{key}/test/go"),
            th::blue(),
            move |s: &mut State| {
                let text = s.video_ui.voice_test.text.trim().to_string();
                let Some(voice) = vid.clone() else {
                    s.video.fail("Elige una voz primero.".into());
                    return;
                };
                if text.is_empty() {
                    s.video.fail("Escribe una frase corta para probar la voz.".into());
                    return;
                }
                if let Some(conn) = s.settings.conn.clone() {
                    s.video.preview_voice(&conn, json!({"voice_id": voice, "text": text, "settings": settings}));
                }
            },
        ))
        .child(note(
            &format!("La prueba gasta unos {} caracteres de tu plan de ElevenLabs (máx. {max}). El volumen se aplica en la mezcla final, no en la prueba.", s.video_ui.voice_test.text.chars().count()),
            th::muted_foreground(),
        ));
    c
}
