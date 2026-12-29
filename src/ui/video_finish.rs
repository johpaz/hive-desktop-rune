//! Acabado del reel (identidad, subtítulos, transición, música, gráficos), la vista previa del estilo y los controles
//! de voz de ElevenLabs. Cada cambio se guarda al instante: se aplica al unir los clips, no cuesta nada ni regenera video.

use std::sync::Arc;

use rune::tok::TextStyle;
use rune::{El, col, row};
use serde_json::{Value, json};

use super::theme as th;
use super::video_page::{FX, act, label, name_of, note, pills, toggle};
use super::video_parts::{caption, color_of, hint, preset_cards, slider, swatches};
use crate::State;
use crate::settings::view::{button, pill};
use crate::ui::text;

const SUB_PRESETS: [(&str, &str); 5] = [
    ("classic", "video.capstyle.classic"),
    ("karaoke", "video.capstyle.karaoke"),
    ("box", "video.capstyle.box"),
    ("pop", "video.capstyle.pop"),
    ("minimal", "video.capstyle.minimal"),
];
const POSITIONS: [(&str, &str); 3] = [("top", "video.pos.top"), ("middle", "video.pos.middle"), ("bottom", "video.pos.bottom")];
const SIZES: [(&str, &str); 3] = [("s", "video.size.s"), ("m", "video.size.m"), ("l", "video.size.l")];
const FONTS: [(&str, &str); 3] = [
    ("montserrat", "Montserrat"),
    ("sans", "Sans"),
    ("serif", "Serif"),
];
const ALL_TRANSITIONS: [(&str, &str); 15] = [
    ("none", "video.trans.none"),
    ("fade", "video.trans.fade"),
    ("fadeblack", "video.trans.fadeblack"),
    ("fadewhite", "video.trans.fadewhite"),
    ("dissolve", "video.trans.dissolve"),
    ("wipeleft", "video.trans.wipeleft"),
    ("wiperight", "video.trans.wiperight"),
    ("slideleft", "video.trans.slideleft"),
    ("slideright", "video.trans.slideright"),
    ("circleopen", "video.trans.circleopen"),
    ("circleclose", "video.trans.circleclose"),
    ("zoomin", "video.trans.zoomin"),
    ("pixelize", "video.trans.pixelize"),
    ("radial", "video.trans.radial"),
    ("smoothleft", "video.trans.smoothleft"),
];
const MODES: [(&str, &str, &str); 4] = [
    (
        "lips",
        "video.mode.lips.title",
        "video.mode.lips.desc",
    ),
    (
        "sync",
        "video.mode.sync.title",
        "video.mode.sync.desc",
    ),
    (
        "convert",
        "video.mode.convert.title",
        "video.mode.convert.desc",
    ),
    (
        "narration",
        "video.mode.narration.title",
        "video.mode.narration.desc",
    ),
];

fn patch(s: &mut State, id: &str, body: Value) {
    act(
        s,
        "PATCH",
        format!("/api/video/projects/{id}"),
        Some(body),
        crate::i18n::t("video.finish.saved"),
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
                        text(crate::i18n::t("video.finish.preview_hook"))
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
    r = r
        .child(label(crate::i18n::t("video.finish.identity_caps")))
        .child(hint(crate::i18n::t("video.finish.identity_help")));
    let current = identity["preset"].as_str().unwrap_or("swiss").to_string();
    let idp = id.to_string();
    r = r.child(preset_cards(
        s,
        &format!("video/{id}/preset"),
        &current,
        move |s, v| patch(s, &idp, json!({"identity": {"preset": v}})),
    ));
    for (field, name) in [
        ("bg", crate::i18n::t("video.finish.background")),
        ("fg", crate::i18n::t("video.finish.text")),
        ("accent", crate::i18n::t("video.finish.accent")),
    ] {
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
    r = r
        .child(caption(crate::i18n::t("video.finish.title_font_caps")))
        .child(pills(
            &format!("video/{id}/id/font"),
            &FONTS,
            identity["heading_font"].as_str().unwrap_or("montserrat"),
            move |s, v| patch(s, &idc, identity_patch(&ident, ("heading_font", v))),
        ));

    // Subtítulos.
    let ids = id.to_string();
    r = r.child(row().gap(8.0).child(toggle(
        format!("video/{id}/subs"),
        crate::i18n::t("video.finish.subs_on"),
        crate::i18n::t("video.finish.subs_off"),
        subs,
        move |s: &mut State| patch(s, &ids, json!({"subtitles": !subs})),
    )));
    if subs {
        let preset = st["preset"].as_str().unwrap_or("classic");
        r = r
            .child(caption(crate::i18n::t("video.finish.style_caps")))
            .child(choice(id, "subtitles", "preset", &SUB_PRESETS, preset))
            .child(hint(match preset {
                "karaoke" => crate::i18n::t("video.finish.style_karaoke"),
                "box" => crate::i18n::t("video.finish.style_box"),
                "pop" => crate::i18n::t("video.finish.style_pop"),
                "minimal" => crate::i18n::t("video.finish.style_minimal"),
                _ => crate::i18n::t("video.finish.style_classic"),
            }))
            .child(caption(crate::i18n::t("video.finish.position_caps")))
            .child(choice(
                id,
                "subtitles",
                "position",
                &POSITIONS,
                st["position"].as_str().unwrap_or("bottom"),
            ))
            .child(caption(crate::i18n::t("video.finish.size_caps")))
            .child(choice(
                id,
                "subtitles",
                "size",
                &SIZES,
                st["size"].as_str().unwrap_or("m"),
            ));
        for (field, name) in [
            ("color", crate::i18n::t("video.finish.text")),
            ("highlight", crate::i18n::t("video.finish.highlight")),
        ] {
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
                (
                    crate::i18n::t("video.finish.caps_on"),
                    crate::i18n::t("video.finish.caps_off"),
                ),
            ))
            .child(caption(crate::i18n::t("video.finish.font_caps")))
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
    r = r
        .child(label(crate::i18n::t("video.finish.transition_caps")))
        .child(choice(id, "transition", "type", &ALL_TRANSITIONS, kind));
    if kind != "none" {
        let (idc, d) = (id.to_string(), tr["duration"].as_f64().unwrap_or(0.4));
        r = r.child(slider(
            &format!("video/{id}/transition/duration"),
            crate::i18n::t("video.finish.duration"),
            d,
            (0.2, 1.0, 0.1),
            format!("{d:.1} s"),
            crate::i18n::t("video.finish.overlap_help"),
            move |s, v| patch(s, &idc, json!({"style": {"transition": {"duration": v}}})),
        ));
    }

    // Música.
    let music = &style["music"];
    let on = music["enabled"] == true;
    r = r
        .child(label(crate::i18n::t("video.finish.music_caps")))
        .child(flag(
            id,
            "music",
            "enabled",
            on,
            (
                crate::i18n::t("video.finish.bgm_on"),
                crate::i18n::t("video.finish.bgm_off"),
            ),
        ));
    if on {
        let (idc, v) = (id.to_string(), music["volume"].as_f64().unwrap_or(0.14));
        r = r
            .child(hint(&crate::i18n::tf("video.finish.bgm_note", &[("composed", if p["music"].is_null() { "" } else { crate::i18n::t("video.finish.bgm_composed") })])))
            .child(slider(
                &format!("video/{id}/music/volume"),
                crate::i18n::t("video.finish.music_volume"),
                v,
                (0.04, 0.4, 0.02),
                format!("{} %", (v * 100.0).round()),
                "",
                move |s, v| patch(s, &idc, json!({"style": {"music": {"volume": v}}})),
            ))
            .child(label(crate::i18n::t("video.finish.music_style_caps")))
            .child(crate::settings::view::field(
                &s.video_ui.mood,
                format!("video/{id}/mood"),
                crate::i18n::t("video.finish.music_style_hint"),
                |s| &mut s.video_ui.mood,
            ));
    }
    r = r
        .child(flag(
            id,
            "trim",
            "enabled",
            style["trim"]["enabled"] == true,
            (
                crate::i18n::t("video.finish.trim_on"),
                crate::i18n::t("video.finish.trim_off"),
            ),
        ))
        .child(hint(crate::i18n::t("video.finish.trim_help")));

    // Gráficos.
    let g = &style["graphics"];
    let gon = g["enabled"] == true;
    r = r.child(flag(
        id,
        "graphics",
        "enabled",
        gon,
        (
            crate::i18n::t("video.finish.graphics_on"),
            crate::i18n::t("video.finish.graphics_off"),
        ),
    ));
    if gon {
        let idc = id.to_string();
        r = r
            .child(swatches(
                &format!("video/{id}/graphics/accent"),
                crate::i18n::t("video.finish.accent_color"),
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
                    crate::i18n::t("video.finish.progress_on"),
                    crate::i18n::t("video.finish.progress_off"),
                ),
            ));
    }
    r = r.child(hint(crate::i18n::t("video.finish.graphics_help")));

    row()
        .w_full()
        .gap(18.0)
        .flex_wrap()
        .child(
            col()
                .grow(1.0)
                .min_w((s.content_width() - 96.0).clamp(0.0, 300.0))
                .child(r),
        )
        .child(
            col()
                .gap(6.0)
                .items_center()
                .child(caption(crate::i18n::t("video.finish.preview_caps")))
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
        "lips" => crate::i18n::tf("video.finish.summary_lips", &[("model", &short)]),
        "sync" => crate::i18n::tf("video.finish.summary_sync", &[("model", &short)]),
        "convert" => crate::i18n::t("video.finish.summary_convert").to_string(),
        _ => crate::i18n::tf("video.finish.summary_narration", &[("model", &short)]),
    };
    let k = key.to_string();
    let mut c = col().w_full().gap(10.0).child(
        row()
            .gap(10.0)
            .center_y()
            .child(button(
                if open {
                    crate::i18n::t("video.finish.hide_eleven")
                } else {
                    crate::i18n::t("video.finish.eleven")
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
        c = c.child(caption(crate::i18n::t("video.finish.voice_mode_caps")));
    }
    for (m, title, desc) in MODES.iter().filter(|_| !hide_mode).copied() {
        let a = apply.clone();
        c = c
            .child(pill(
                name_of(title).to_string(),
                format!("{key}/mode/{m}"),
                mode == m,
                move |s: &mut State| a(s, json!({"mode": m})),
            ))
            .child(hint(if mode == m { name_of(desc) } else { "" }));
    }
    // «Primero la voz» usa la cuenta de HeyGen: si falta algo en este equipo, se dice aquí y no a mitad de la producción.
    if let Some(why) = d.status["lips_missing"].as_str().filter(|_| mode == "lips") {
        c = c.child(note(
            &crate::i18n::tf("video.finish.lips_missing", &[("why", why)]),
            th::amber(),
        ));
    }
    if uses_tts {
        c = c.child(caption(crate::i18n::t("video.finish.model_caps")));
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
        for (v, name) in [
            (0.0, crate::i18n::t("video.finish.stab_creative")),
            (0.5, crate::i18n::t("video.finish.stab_natural")),
            (1.0, crate::i18n::t("video.finish.stab_stable")),
        ] {
            let a = apply.clone();
            levels = levels.child(pill(
                name.to_string(),
                format!("{key}/stability/{name}"),
                (stability - v).abs() < 1e-6,
                move |s: &mut State| a(s, json!({"stability": v})),
            ));
        }
        c = c
            .child(caption(crate::i18n::t("video.finish.stability_caps")))
            .child(levels)
            .child(hint(crate::i18n::t("video.finish.stability_help")));
    } else {
        c = c.child(slider(
            &format!("{key}/stability"),
            crate::i18n::t("video.finish.stability"),
            stability,
            (0.0, 1.0, 0.05),
            pct(stability),
            crate::i18n::t("video.finish.stability_hint"),
            ap(&apply, "stability"),
        ));
    }
    let similarity = num("similarity", 0.75);
    c = c.child(slider(
        &format!("{key}/similarity"),
        crate::i18n::t("video.finish.similarity"),
        similarity,
        (0.0, 1.0, 0.05),
        pct(similarity),
        crate::i18n::t("video.finish.similarity_hint"),
        ap(&apply, "similarity"),
    ));
    if !uses_tts {
        c = c.child(hint(crate::i18n::t("video.finish.sts_note")));
    } else if expressive {
        c = c.child(hint(crate::i18n::t("video.finish.v4_note")));
    } else {
        let style = num("style", 0.0);
        let speed = num("speed", 1.0);
        let boost = vs["speaker_boost"] == true;
        let a = apply.clone();
        c = c
            .child(slider(
                &format!("{key}/style"),
                crate::i18n::t("video.finish.style"),
                style,
                (0.0, 1.0, 0.05),
                pct(style),
                crate::i18n::t("video.finish.style_hint"),
                ap(&apply, "style"),
            ))
            .child(slider(
                &format!("{key}/speed"),
                crate::i18n::t("video.finish.speed"),
                speed,
                (0.7, 1.2, 0.05),
                format!("{speed:.2}x"),
                "",
                ap(&apply, "speed"),
            ))
            .child(toggle(
                format!("{key}/boost"),
                crate::i18n::t("video.finish.boost_on"),
                crate::i18n::t("video.finish.boost_off"),
                boost,
                move |s: &mut State| a(s, json!({"speaker_boost": !boost})),
            ));
    }
    let volume = num("volume", 1.0);
    c = c.child(slider(
        &format!("{key}/volume"),
        crate::i18n::t("video.finish.voice_volume"),
        volume,
        (0.5, 2.0, 0.05),
        pct(volume),
        crate::i18n::t("video.finish.voice_volume_hint"),
        ap(&apply, "volume"),
    ));
    if mode == "narration" {
        let ambient = num("ambient_volume", 0.3);
        c = c.child(slider(
            &format!("{key}/ambient"),
            crate::i18n::t("video.finish.ambient"),
            ambient,
            (0.0, 1.0, 0.05),
            pct(ambient),
            crate::i18n::t("video.finish.ambient_hint"),
            ap(&apply, "ambient_volume"),
        ));
    }
    // Efecto de voz.
    let fx = vs["fx"].as_str().unwrap_or("studio").to_string();
    let a = apply.clone();
    c = c
        .child(caption(crate::i18n::t("video.finish.voice_fx_caps")))
        .child(pills(&format!("{key}/fx"), &FX, &fx, move |s, v| {
            a(s, json!({"fx": v}))
        }))
        .child(hint(crate::i18n::t("video.finish.voice_fx_help")));
    // Probar la voz.
    let max = d.status["voice_preview_max_chars"].as_u64().unwrap_or(300);
    c = c
        .child(caption(crate::i18n::t("video.finish.test_voice_caps")))
        .child(crate::settings::view::field(
            &s.video_ui.voice_test,
            format!("{key}/test/text"),
            crate::i18n::t("video.card.short_phrase"),
            |s| &mut s.video_ui.voice_test,
        ));
    let (settings, vid) = (vs.clone(), voice_id);
    c = c
        .child(button(
            crate::i18n::t("video.finish.test_with"),
            format!("{key}/test/go"),
            th::blue(),
            move |s: &mut State| {
                let text = s.video_ui.voice_test.text.trim().to_string();
                let Some(voice) = vid.clone() else {
                    s.video.fail(crate::i18n::t("video.finish.pick_voice_first").into());
                    return;
                };
                if text.is_empty() {
                    s.video.fail(crate::i18n::t("video.finish.type_phrase").into());
                    return;
                }
                if let Some(conn) = s.settings.conn.clone() {
                    s.video.preview_voice(&conn, json!({"voice_id": voice, "text": text, "settings": settings}));
                }
            },
        ))
        .child(note(
            &crate::i18n::tf("video.finish.preview_cost", &[("count", &s.video_ui.voice_test.text.chars().count().to_string()), ("max", &max.to_string())]),
            th::muted_foreground(),
        ));
    c
}
