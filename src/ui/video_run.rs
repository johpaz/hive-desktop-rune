//! Producción en vivo (fase, escenas, bitácora), el costo, y el reel terminado del Estudio de video.

use rune::tok::TextStyle;
use rune::{El, col, row};
use serde_json::Value;

use super::theme as th;
use super::video_page::{act, note, toggle};
use super::video_parts::{caption, hint, stat, thumb};
use crate::State;
use crate::settings::view::{button, cardx, chip};
use crate::ui::text;
use crate::video::usd;

fn clock(ms: i64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_millis_opt(ms)
        .single()
        .map_or(String::new(), |t| t.format("%H:%M:%S").to_string())
}

fn without_tags(t: &str) -> String {
    let mut out = String::new();
    let mut skip = false;
    for ch in t.chars() {
        match ch {
            '[' => skip = true,
            ']' if skip => skip = false,
            _ if !skip => out.push(ch),
            _ => {}
        }
    }
    out.trim().to_string()
}

/// Lo que la producción va haciendo: la fase, cada escena y los pasos recientes (la bitácora se pliega al terminar).
pub fn live_panel(s: &State, id: &str, p: &Value, producing: bool) -> Option<El> {
    let events: Vec<&Value> = p["activity"].as_array().into_iter().flatten().collect();
    if !producing && events.is_empty() {
        return None;
    }
    let scenes: Vec<&Value> = p["scenes"].as_array().into_iter().flatten().collect();
    let done = scenes.iter().filter(|x| x["status"] == "done").count();
    let mut body = col().w_full().gap(12.0);
    if producing && p["phase"]["label"].is_string() {
        let since = p["phase"]["since"].as_i64().unwrap_or(0);
        let now = chrono::Local::now().timestamp_millis();
        let elapsed = ((now - since) / 1000).max(0);
        body = body.child(
            col()
                .w_full()
                .padding(12.0)
                .gap(3.0)
                .radius(10.0)
                .fill(th::blue().alpha(0.1))
                .border(1.0, th::blue().alpha(0.35))
                .child(
                    text(p["phase"]["label"].as_str().unwrap_or_default().to_string())
                        .font(TextStyle::new(13.5, 700.0))
                        .color(th::foreground())
                        .wrap(),
                )
                .child(hint(&crate::i18n::tf("video.run.elapsed", &[("elapsed", &elapsed.to_string()), ("done", &done.to_string()), ("total", &scenes.len().to_string())]))),
        );
    }
    if !scenes.is_empty() {
        let mut tiles = row().w_full().gap(10.0).flex_wrap();
        for (i, sc) in scenes.iter().enumerate() {
            let (name, tone) = match sc["status"].as_str() {
                Some("done") => (crate::i18n::t("video.scene.done"), th::green()),
                Some("generating") => (crate::i18n::t("video.scene.generating"), th::blue()),
                Some("failed") => (crate::i18n::t("video.scene.failed"), th::red()),
                _ => (
                    crate::i18n::t("video.scene.pending"),
                    th::muted_foreground(),
                ),
            };
            let line = scene_line(sc);
            tiles = tiles.child(
                col()
                    .key(format!("video/{id}/live/{i}"))
                    .w(176.0)
                    .padding(10.0)
                    .gap(5.0)
                    .radius(10.0)
                    .fill(th::glass())
                    .border(1.0, th::border_subtle())
                    .child(
                        row()
                            .w_full()
                            .justify_between()
                            .child(caption(&crate::i18n::tf("video.run.scene_caps", &[("n", &(i + 1).to_string())])))
                            .child(
                                text(name.to_string())
                                    .font(TextStyle::new(11.0, 600.0))
                                    .color(tone),
                            ),
                    )
                    .child(thumb(
                        s,
                        format!("video/{id}/live/{i}/img"),
                        sc["poster_artifact_id"]
                            .as_str()
                            .or(sc["look_artifact_id"].as_str()),
                        72.0,
                        128.0,
                    ))
                    .child(
                        text(line)
                            .font(TextStyle::new(11.5, 400.0))
                            .color(th::muted_foreground())
                            .wrap(),
                    ),
            );
        }
        body = body.child(tiles);
    }
    let open = s.video_ui.log_open || producing;
    if producing || open {
        let mut log = col().w_full().gap(4.0);
        for (n, e) in events.iter().rev().take(14).enumerate() {
            let (glyph, tone) = match e["kind"].as_str() {
                Some("error") => ("⚠", th::red()),
                Some("warn") => ("⚠", th::amber()),
                Some("done") => ("✓", th::green()),
                _ if producing && n == 0 => ("…", th::blue()),
                _ => ("·", th::muted_foreground()),
            };
            log = log.child(
                row()
                    .w_full()
                    .gap(8.0)
                    .child(
                        text(glyph.to_string())
                            .font(TextStyle::new(12.0, 700.0))
                            .color(tone),
                    )
                    .child(
                        text(clock(e["at"].as_i64().unwrap_or(0)))
                            .font(TextStyle::new(11.0, 400.0).mono())
                            .color(th::text_muted()),
                    )
                    .child(
                        text(e["text"].as_str().unwrap_or_default().to_string())
                            .font(TextStyle::new(12.0, 400.0))
                            .color(if n == 0 && producing {
                                th::foreground()
                            } else {
                                tone
                            })
                            .wrap()
                            .grow(1.0)
                            .min_w(0.0)
                            .selectable(true),
                    ),
            );
        }
        body = body.child(log);
    }
    let mut c = col().w_full().gap(10.0);
    if producing {
        c = c.child(
            row()
                .gap(8.0)
                .center_y()
                .child(chip(crate::i18n::t("video.run.live_caps"), th::blue()))
                .child(caption(crate::i18n::t("video.run.in_progress_caps"))),
        );
    } else {
        let idl = id.to_string();
        c = c.child(toggle(
            format!("video/{id}/log"),
            &crate::i18n::tf("video.run.hide_log", &[("count", &events.len().to_string())]),
            &crate::i18n::tf("video.run.show_log", &[("count", &events.len().to_string())]),
            s.video_ui.log_open,
            move |s: &mut State| {
                let _ = &idl;
                s.video_ui.log_open = !s.video_ui.log_open;
            },
        ));
    }
    Some(c.child(body))
}

/// «Siguiente paso»: lo que toca hacer ahora, con su botón, para que no haya que adivinar.
fn next_step(s: &State, id: &str, p: &Value, dirty: bool, approved: bool, pending: u64, saved_scenes: usize) -> El {
    let local = s.video_ui.scenes.len();
    let (title, body, action): (&str, String, Option<El>) = if dirty && local > 0 {
        let sid = id.to_string();
        (
            crate::i18n::t("video.next.save_title"),
            crate::i18n::tn("video.next.save_body", local as u64),
            Some(button(
                &crate::i18n::tn("video.next.save_button", local as u64),
                format!("video/{id}/next/save"),
                th::blue(),
                move |s: &mut State| super::video_page::save_now(s, &sid),
            )
            .max_w((s.content_width() - 96.0).max(0.0))),
        )
    } else if saved_scenes == 0 {
        (
            crate::i18n::t("video.next.add_title"),
            crate::i18n::t("video.next.add_body").to_string(),
            None,
        )
    } else if !p["final_path"].is_null() && pending == 0 {
        (
            crate::i18n::t("video.next.done_title"),
            crate::i18n::t("video.next.done_body").to_string(),
            None,
        )
    } else if pending > 0 && !approved {
        (
            crate::i18n::t("video.next.approve_title"),
            crate::i18n::t("video.next.approve_body").to_string(),
            None,
        )
    } else {
        (
            crate::i18n::t("video.next.produce_title"),
            crate::i18n::t("video.next.produce_body").to_string(),
            None,
        )
    };
    let mut c = col()
        .w_full()
        .padding(12.0)
        .gap(6.0)
        .radius(10.0)
        .fill(th::blue().alpha(0.1))
        .border(1.0, th::blue().alpha(0.35))
        .child(
            text(title.to_string())
                .font(TextStyle::new(13.0, 700.0))
                .color(th::foreground()),
        )
        .child(note(&body, th::muted_foreground()));
    if let Some(a) = action {
        c = c.child(row().child(a));
    }
    c
}

/// Cifras del costo, avance y acciones (aprobar, producir, rehacer la voz, agregar música).
pub fn cost_panel(s: &State, id: &str, p: &Value, producing: bool, dirty: bool) -> El {
    let cost = &p["cost"];
    let total = cost["total_usd"].as_f64().unwrap_or(0.0);
    let approved = p["approved_cost_usd"].as_f64();
    let is_approved = approved.is_some_and(|a| a + 1e-9 >= total);
    let pending = cost["pending_scenes"].as_u64().unwrap_or(0);
    let scenes = p["scenes"].as_array().map_or(0, Vec::len);
    let done = p["scenes"]
        .as_array()
        .map_or(0, |a| a.iter().filter(|x| x["status"] == "done").count());
    let mut r = col().w_full().gap(10.0);
    if let Some(live) = live_panel(s, id, p, producing) {
        r = r.child(live);
    }
    if !producing {
        r = r.child(next_step(s, id, p, dirty, is_approved, pending, scenes));
    }
    let secs = cost["pending_seconds"].as_f64().unwrap_or(0.0).max(0.0) + 0.0;
    r = r.child(
        row()
            .w_full()
            .gap(10.0)
            .flex_wrap()
            .child(stat(
                crate::i18n::t("video.run.to_produce"),
                &format!("{} s", secs.round()),
                th::foreground(),
            ))
            .child(stat(
                crate::i18n::t("dashboard.estimated_cost"),
                &usd(&cost["total_usd"]),
                th::blue(),
            ))
            .child(stat(
                crate::i18n::t("video.run.spent"),
                &usd(&p["spent_usd"]),
                th::foreground(),
            ))
            .child(stat(
                crate::i18n::t("video.run.eleven_voice"),
                &crate::i18n::tf("video.run.chars", &[("count", &cost["dialogue_chars"].as_u64().unwrap_or(0).to_string())]),
                th::foreground(),
            )),
    );
    r = r.child(
        row()
            .w_full()
            .gap(8.0)
            .flex_wrap()
            .child(chip(
                &crate::i18n::tf("video.run.clips_cost", &[("cost", &usd(&cost["estimated_usd"]))]),
                th::muted_foreground(),
            ))
            .child(chip(
                &crate::i18n::tf("video.run.images_cost", &[("cost", &usd(&cost["images_usd"]))]),
                th::muted_foreground(),
            ))
            .child(chip(
                &crate::i18n::tf("video.run.music_cost", &[("cost", &usd(&cost["music_usd"]))]),
                th::muted_foreground(),
            )),
    );
    // Los créditos de HeyGen van aparte de los dólares: se ven antes de aprobar y antes de rehacer la voz.
    for (field, text) in [
        ("lips_credits", "video.run.lips_credits"),
        ("lips_redub_credits", "video.run.lips_redub_credits"),
    ] {
        let credits = cost[field].as_u64().unwrap_or(0);
        if credits > 0 {
            r = r.child(hint(&crate::i18n::tf(
                text,
                &[("credits", &credits.to_string())],
            )));
        }
    }
    if dirty {
        r = r.child(note(crate::i18n::t("video.run.unsaved"), th::amber()));
    }
    let looks = cost["looks_pending"].as_u64().unwrap_or(0);
    if looks > 0 || cost["images_usd"].as_f64().unwrap_or(0.0) > 0.0 {
        r = r.child(hint(&crate::i18n::tf("video.run.includes_looks", &[("looks", &looks.to_string()), ("cost", &usd(&cost["images_usd"]))])));
    }
    if scenes > 0 {
        let frac = done as f32 / scenes as f32;
        r = r.child(
            row()
                .w_full()
                .max_w(360.0)
                .h(8.0)
                .radius(4.0)
                .fill(th::glass_strong())
                .child(rune::el().grow(frac).h(8.0).radius(4.0).fill(th::blue()))
                .child(rune::el().grow(1.0 - frac)),
        );
        r = r.child(hint(&crate::i18n::tf("video.run.clips_ready", &[("done", &done.to_string()), ("scenes", &scenes.to_string()), ("pct", &(frac * 100.0).round().to_string()), ("note", if producing { crate::i18n::t("video.run.producing_note") } else { "" })])));
    }
    let mut actions = row().gap(10.0).flex_wrap();
    let (a_id, p_id, r_id) = (id.to_string(), id.to_string(), id.to_string());
    let finished = !p["final_path"].is_null() && pending == 0 && !dirty;
    if finished {
        actions = actions.child(note(crate::i18n::t("video.run.all_done"), th::green()));
    }
    if pending > 0 && !is_approved && !producing {
        actions = actions.child(button(
            &crate::i18n::tf("video.run.approve_cost", &[("cost", &usd(&cost["total_usd"]))]),
            format!("video/{id}/approve"),
            th::blue(),
            move |s: &mut State| {
                act(
                    s,
                    "POST",
                    format!("/api/video/projects/{a_id}/approve"),
                    None,
                    crate::i18n::t("video.run.cost_approved"),
                )
            },
        ));
    }
    if (is_approved || pending == 0) && !producing && scenes > 0 && p["final_path"].is_null() {
        actions = actions.child(button(
            if pending == 0 {
                crate::i18n::t("video.run.join_free")
            } else {
                crate::i18n::t("video.run.produce")
            },
            format!("video/{id}/produce"),
            th::green().alpha(0.35),
            move |s: &mut State| {
                act(
                    s,
                    "POST",
                    format!("/api/video/projects/{p_id}/produce"),
                    None,
                    crate::i18n::t("video.run.started"),
                )
            },
        ));
    }
    if is_approved && !producing {
        actions = actions.child(button(
            crate::i18n::t("video.run.revoke"),
            format!("video/{id}/revoke"),
            th::glass_strong(),
            move |s: &mut State| {
                act(
                    s,
                    "POST",
                    format!("/api/video/projects/{r_id}/revoke"),
                    None,
                    crate::i18n::t("video.run.revoked"),
                )
            },
        ));
    }
    if producing {
        actions = actions.child(note(crate::i18n::t("video.run.producing"), th::amber()));
    }
    if finished && !producing && p["style"]["music"]["enabled"] == true {
        let idm = id.to_string();
        actions = actions.child(button(
            if p["music"].is_null() {
                crate::i18n::t("video.run.add_music")
            } else {
                crate::i18n::t("video.run.redo_music")
            },
            format!("video/{id}/remix"),
            th::glass_strong(),
            move |s: &mut State| {
                act(
                    s,
                    "POST",
                    format!("/api/video/projects/{idm}/music"),
                    None,
                    crate::i18n::t("video.run.composing"),
                )
            },
        ));
    }
    // Voz que falta o quedó desactualizada: se pone solo esa (y la música), sin volver a generar video ni cobrar.
    let voice_pending = cost["voice_pending"].as_u64().unwrap_or(0);
    if finished && !producing && voice_pending > 0 {
        let vid = id.to_string();
        actions = actions.child(button(
            &crate::i18n::tn("video.run.put_voice", voice_pending),
            format!("video/{id}/voice"),
            th::blue(),
            move |s: &mut State| {
                act(
                    s,
                    "POST",
                    format!("/api/video/projects/{vid}/voice"),
                    None,
                    crate::i18n::t("video.run.putting_voice"),
                )
            },
        ));
    }
    let redub = cost["redub_available"].as_u64().unwrap_or(0);
    if redub > 0 && !producing {
        let rid = id.to_string();
        actions = actions.child(button(
            crate::i18n::t("video.run.redo_voice"),
            format!("video/{id}/redub"),
            th::glass_strong(),
            move |s: &mut State| {
                act(
                    s,
                    "POST",
                    format!("/api/video/projects/{rid}/redub"),
                    None,
                    crate::i18n::t("video.run.redoing_voice"),
                )
            },
        ));
    }
    r = r.child(actions);
    if redub > 0 && !producing {
        let unavailable = cost["redub_unavailable"].as_u64().unwrap_or(0);
        r = r.child(hint(&crate::i18n::tf("video.run.redo_note", &[("extra", &if unavailable > 0 { crate::i18n::tn("video.run.redo_unavailable", unavailable) } else { String::new() })])));
    }
    r.child(hint(&crate::i18n::tf("video.run.model_note", &[("model", s.video.shown.status["video_model"].as_str().unwrap_or("gemini-omni-1.2-flash"))])))
}

/// El reel terminado: avisos de la última producción, dónde quedó el archivo y cómo verlo.
pub fn finished_panel(id: &str, p: &Value) -> Option<El> {
    let path = p["final_path"]
        .as_str()
        .filter(|x| !x.is_empty())?
        .to_string();
    let acts: Vec<&Value> = p["activity"].as_array().into_iter().flatten().collect();
    let start = acts
        .iter()
        .rposition(|a| {
            a["text"]
                .as_str()
                .is_some_and(|t| t.starts_with(crate::i18n::t("video.run.starting")))
        })
        .unwrap_or(0);
    let warns: Vec<&&Value> = acts[start..]
        .iter()
        .filter(|a| a["kind"] == "warn")
        .collect();
    let mut c = col().w_full().gap(10.0);
    if !warns.is_empty() {
        let mut w = col()
            .w_full()
            .padding(12.0)
            .gap(5.0)
            .radius(10.0)
            .fill(th::amber().alpha(0.1))
            .border(1.0, th::amber().alpha(0.35))
            .child(caption(crate::i18n::t("video.run.notices_caps")));
        for a in warns.iter().rev().take(5).rev() {
            w = w.child(
                text(a["text"].as_str().unwrap_or_default().to_string())
                    .font(TextStyle::new(12.0, 400.0))
                    .color(th::amber())
                    .wrap(),
            );
        }
        c = c.child(w);
    }
    let (watch, folder) = (path.clone(), path.clone());
    c = c
        .child(
            row()
                .gap(10.0)
                .flex_wrap()
                .child(button(
                    crate::i18n::t("video.run.watch"),
                    format!("video/{id}/watch"),
                    th::green().alpha(0.35),
                    move |_: &mut State| open_with_system(&watch),
                ))
                .child(button(
                    crate::i18n::t("video.run.open_folder"),
                    format!("video/{id}/folder"),
                    th::glass_strong(),
                    move |_: &mut State| {
                        if let Some(dir) = std::path::Path::new(&folder).parent() {
                            open_with_system(&dir.to_string_lossy());
                        }
                    },
                )),
        )
        .child(
            text(path)
                .font(TextStyle::new(12.5, 400.0).mono())
                .color(th::green())
                .wrap()
                .selectable(true),
        );
    Some(cardx().w_full().padding(0.0).child(c))
}

fn open_with_system(target: &str) {
    #[cfg(not(test))]
    let _ = std::process::Command::new("xdg-open")
        .arg(target)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    #[cfg(test)]
    let _ = target;
}

/// La línea que describe una escena en la tira de producción: lo que se dice, si no lo que se ve (`prompt`) y, en una
/// tarjeta, que puede ir sin `prompt`, su título o su texto.
pub fn scene_line(sc: &Value) -> String {
    let text = |v: &Value| {
        v.as_str()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string)
    };
    if let Some(d) = text(&sc["dialogue"]) {
        return format!("“{}”", without_tags(&d));
    }
    if let Some(p) = text(&sc["prompt"]) {
        return p;
    }
    let card = &sc["card"];
    text(&card["title"])
        .or_else(|| text(&card["value"]))
        .or_else(|| text(&card["sub"]))
        .or_else(|| {
            card["items"]
                .as_array()
                .and_then(|a| a.iter().find_map(text))
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod scene_line_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_card_without_prompt_describes_itself() {
        let card = json!({"source": "card", "card": {"kind": "list", "title": "Tres pasos", "items": ["a"]}});
        assert_eq!(scene_line(&card), "Tres pasos");
        let items =
            json!({"source": "card", "card": {"kind": "list", "title": "", "items": ["Aprende"]}});
        assert_eq!(scene_line(&items), "Aprende");
        assert_eq!(
            scene_line(&json!({"prompt": "una mesa", "card": {"title": "x"}})),
            "una mesa"
        );
        assert_eq!(
            scene_line(&json!({"dialogue": "Hola [pausa]"})).starts_with('“'),
            true
        );
        assert_eq!(scene_line(&json!({"source": "card"})), "");
    }
}
