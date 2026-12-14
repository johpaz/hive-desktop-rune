//! Piezas que comparten los paneles del Estudio de video: la tarjeta numerada de cada paso, el deslizador,
//! la paleta de colores, el campo de varias líneas y la cifra con etiqueta.

use std::sync::Arc;

use rune::tok::{TextStyle, radius, type_};
use rune::{Color, El, TextEdit, col, row, text_input};

use super::theme as th;
use crate::State;
use crate::settings::view::{cardx, mono};
use crate::ui::Tap;
use crate::ui::text;

/// Un color `#RRGGBB` de los datos del reel (blanco si no se entiende).
pub fn color_of(hex: &str) -> Color {
    rune::color::hex(hex).unwrap_or(Color::WHITE)
}

/// Campo de texto de varias líneas (el guion, el diálogo, la lista de una tarjeta).
pub fn area(
    edit: &TextEdit,
    key: String,
    hint: &str,
    min_h: f32,
    pick: impl for<'a> Fn(&'a mut State) -> &'a mut TextEdit + 'static,
) -> El {
    row()
        .w_full()
        .min_h(min_h)
        .px(10.0)
        .py(8.0)
        .radius(radius::SM)
        .fill(th::glass_strong())
        .border(1.0, th::border_base())
        .child(
            text_input(edit, type_::BODY.lh(22.0))
                .key(key)
                .grow(1.0)
                .color(th::foreground())
                .placeholder(hint, th::text_muted())
                .on_edit(pick),
        )
}

/// Etiqueta pequeña sobre un control.
pub fn caption(t: &str) -> El {
    text(t.to_string())
        .font(mono(10.0, 1.2))
        .color(th::text_muted())
}

/// Texto de ayuda bajo un control.
pub fn hint(t: &str) -> El {
    text(t.to_string())
        .font(TextStyle::new(11.5, 400.0))
        .color(th::text_muted())
        .wrap()
}

/// La tarjeta numerada de un paso (Idea y guion, Personajes, Escenas…), con una acción opcional a la derecha.
pub fn step_card(step: u32, title: &str, sub: &str, action: Option<El>, body: El) -> El {
    let badge = row()
        .size(26.0, 26.0)
        .radius(13.0)
        .center()
        .fill(th::blue().alpha(0.18))
        .border(1.0, th::blue().alpha(0.5))
        .child(
            text(step.to_string())
                .font(mono(11.0, 0.0))
                .color(th::blue()),
        );
    let mut head = row()
        .w_full()
        .flex_wrap()
        .gap(10.0)
        .center_y()
        .child(badge)
        .child(
            col()
                .grow(1.0)
                .min_w(122.0)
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
        );
    if let Some(a) = action {
        head = head.child(a);
    }
    cardx()
        .w_full()
        .padding(20.0)
        .gap(14.0)
        .child(head)
        .child(body)
}

/// Una cifra con su etiqueta (Por producir, Costo estimado…).
pub fn stat(label: &str, value: &str, tone: Color) -> El {
    col()
        .px(12.0)
        .py(9.0)
        .gap(3.0)
        .radius(10.0)
        .fill(th::glass())
        .border(1.0, th::border_subtle())
        .child(caption(&label.to_uppercase()))
        .child(
            text(value.to_string())
                .font(TextStyle::new(15.0, 700.0))
                .color(tone),
        )
}

const TRACK_W: f32 = 180.0;

/// Deslizador con su valor: se arrastra la pista (al soltar se guarda) o se afina con − y +.
pub fn slider(
    key: &str,
    label: &str,
    value: f64,
    range: (f64, f64, f64),
    shown: String,
    help: &str,
    set: impl Fn(&mut State, f64) + 'static,
) -> El {
    let (min, max, step) = range;
    let set: Arc<dyn Fn(&mut State, f64)> = Arc::new(set);
    let frac = if max > min {
        ((value - min) / (max - min)).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let nudge = |sign: f64, glyph: &str, suffix: &str| {
        let set = set.clone();
        row()
            .key(format!("{key}/{suffix}"))
            .size(28.0, 28.0)
            .radius(radius::SM)
            .fill(th::glass_strong())
            .border(1.0, th::border_base())
            .center()
            .child(
                text(glyph.to_string())
                    .font(type_::BODY)
                    .color(th::foreground()),
            )
            .tap(move |s: &mut State| {
                let next = ((value + sign * step).clamp(min, max) * 1e6).round() / 1e6;
                set(s, next);
            })
    };
    let drag = set.clone();
    let track = row()
        .key(format!("{key}/track"))
        .w(TRACK_W)
        .shrink()
        .h(20.0)
        .radius(10.0)
        .fill(th::glass_strong())
        .child(
            rune::el()
                .grow(frac)
                .min_w(8.0)
                .h(20.0)
                .radius(10.0)
                .fill(th::blue().alpha(0.6)),
        )
        .child(rune::el().grow(1.0 - frac))
        .on_drag(move |s: &mut State, d: &mut rune::Drag, _| {
            if d.phase == rune::Phase::Up && !d.cancelled() {
                drag(s, crate::a2ui::view::slider_value(d.x, d.w, min, max, step));
            }
        });
    let mut c = col()
        .w_full()
        .gap(4.0)
        .child(
            row()
                .w_full()
                .justify_between()
                .child(caption(&label.to_uppercase()))
                .child(text(shown).font(mono(11.0, 0.0)).color(th::blue())),
        )
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(nudge(-1.0, "−", "dec"))
                .child(track)
                .child(nudge(1.0, "+", "inc")),
        );
    if !help.is_empty() {
        c = c.child(hint(help));
    }
    c
}

/// Colores a elegir (el reel guarda `#RRGGBB`). Si el actual no está en la paleta, se muestra primero.
pub const PALETTE: [&str; 10] = [
    "#FFFFFF", "#FACC15", "#F97316", "#EF4444", "#EC4899", "#8B5CF6", "#2563EB", "#06B6D4",
    "#22C55E", "#111827",
];

pub fn swatches(
    key: &str,
    label: &str,
    current: &str,
    hex_edit: &TextEdit,
    set: impl Fn(&mut State, String) + 'static,
) -> El {
    let set: Arc<dyn Fn(&mut State, String)> = Arc::new(set);
    let apply = set.clone();
    let mut all: Vec<String> = Vec::new();
    if !PALETTE.iter().any(|c| c.eq_ignore_ascii_case(current)) {
        all.push(current.to_uppercase());
    }
    all.extend(PALETTE.iter().map(|c| c.to_string()));
    let mut r = row().gap(6.0).flex_wrap().center_y();
    for hex in all {
        let on = hex.eq_ignore_ascii_case(current);
        let set = set.clone();
        let pick = hex.clone();
        r = r.child(
            row()
                .key(format!("{key}/{}", hex.trim_start_matches('#')))
                .size(24.0, 24.0)
                .radius(12.0)
                .fill(color_of(&hex))
                .border(
                    if on { 2.5 } else { 1.0 },
                    if on { th::blue() } else { th::border_strong() },
                )
                .tap(move |s: &mut State| set(s, pick.clone())),
        );
    }
    let custom = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(row().w(150.0).child(crate::settings::view::field(
            hex_edit,
            format!("{key}/hex"),
            "#RRGGBB",
            |s| &mut s.video_ui.hex,
        )))
        .child(crate::settings::view::button(
            crate::i18n::t("video.apply_color"),
            format!("{key}/apply"),
            th::glass_strong(),
            move |s: &mut State| {
                let t = s.video_ui.hex.text.trim().to_string();
                let t = if t.starts_with('#') {
                    t
                } else {
                    format!("#{t}")
                };
                if t.len() == 7 && t[1..].chars().all(|c| c.is_ascii_hexdigit()) {
                    apply(s, t.to_uppercase());
                } else {
                    s.video
                        .fail(crate::i18n::t("video.color_format").into());
                }
            },
        ));
    col()
        .gap(5.0)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(caption(&label.to_uppercase()))
                .child(
                    text(current.to_uppercase())
                        .font(mono(10.0, 0.0))
                        .color(th::text_muted()),
                ),
        )
        .child(r)
        .child(custom)
}

/// Miniatura de un artifact de imagen del gateway (rostro, avatar, imagen de escena). Sin id muestra un marco vacío.
pub fn thumb(s: &State, key: String, artifact: Option<&str>, width: f32, tall: f32) -> El {
    use crate::a2ui::images::Status;
    let frame = |inner: Option<El>| {
        let mut f = col()
            .key(key.clone())
            .w(width)
            .h(tall)
            .radius(8.0)
            .fill(th::glass())
            .border(1.0, th::border_subtle())
            .center();
        if let Some(i) = inner {
            f = f.child(i);
        }
        f
    };
    let Some(id) = artifact.filter(|a| !a.is_empty()) else {
        return frame(None);
    };
    let slot = s.a2.images.get(&format!("/api/artifacts/{id}/download"));
    match slot.status {
        Status::Ready => col()
            .key(key)
            .w(width)
            .h(tall)
            .radius(8.0)
            .border(1.0, th::border_subtle())
            .child(
                rune::el()
                    .w(width)
                    .h(tall)
                    .radius(8.0)
                    .pixels_fit(&slot.pixels, rune::SurfaceFit::Fit),
            ),
        Status::Loading => frame(Some(hint("…"))),
        Status::Failed(_) => frame(Some(hint(crate::i18n::t("video.no_preview")))),
    }
}
