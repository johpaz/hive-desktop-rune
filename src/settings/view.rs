//! Vista de Rune de los ajustes, con el diseño de las páginas de la web: Providers, Canales, Herramientas, Skills y
//! Servidores MCP (cada una con su cabecera, sus filtros y su rejilla de tarjetas con interruptores).

use crate::ui::Tap;
use crate::ui::text;
use crate::ui::text_input;
use rune::tok::{TextStyle, radius, type_};
use rune::{Color, El, ScrollSpec, TextEdit, col, row};

use super::{Action, Tab, api::Provider};
use crate::State;
use crate::ui::{icons, theme as th};

/// Filas que se pintan como máximo en las listas largas (hay cientos de herramientas).
const MAX_ROWS: usize = 60;
/// Ancho mínimo de una tarjeta de la rejilla: tres por fila en una ventana normal.
const CARD_W: f32 = 280.0;
/// Tope al que crece una tarjeta cuando sobra espacio en su fila (evita tarjetas gigantes con 1–2 por fila).
const CARD_MAX_W: f32 = 380.0;

pub(crate) fn button(
    label: &str,
    key: String,
    fill: Color,
    on: impl Fn(&mut State) + 'static,
) -> El {
    // Sobre el azul sólido el texto va en blanco (con el tema claro el texto normal es oscuro).
    let ink = if fill == th::blue_dark() || fill == th::blue() || fill == th::purple() {
        th::hsl(0.0, 0.0, 100.0)
    } else {
        th::foreground()
    };
    row()
        .key(key)
        .px(12.0)
        .py(7.0)
        .radius(radius::SM)
        .fill(fill)
        .center()
        .child(text(label.to_string()).font(type_::LABEL).color(ink))
        .tap(on)
}

/// Cambia de página de Ajustes; herramientas, skills y MCP se leen del gateway la primera vez.
pub fn select_tab(s: &mut State, tab: Tab) {
    s.settings.tab = tab;
    s.settings.config_open = None;
    s.settings.filter = TextEdit::new("");
    if matches!(tab, Tab::Tools | Tab::Skills | Tab::Mcp)
        && !s.settings.shown.extras_loaded
        && s.settings.shown.busy == 0
    {
        s.settings.dispatch(Action::RefreshExtras);
    }
    let conn = s.settings.conn.clone();
    match (tab, conn) {
        (Tab::Ethics, Some(c)) if !s.sys.shown.ethics_loaded => {
            s.sys.refresh(&c, crate::system::Part::Ethics)
        }
        (Tab::Profile, Some(c)) if !s.sys.shown.profile_loaded => {
            s.sys.refresh(&c, crate::system::Part::Profile)
        }
        (Tab::Updates, Some(c)) if s.sys.shown.version.is_none() => {
            s.sys.refresh(&c, crate::system::Part::Dashboard)
        }
        (Tab::Ocr, Some(c)) if !s.ocr.shown.loaded => s.ocr.refresh(&c),
        (Tab::Computer, Some(c)) if !s.computer.remote.shown.loaded => s.computer.load(&c),
        (Tab::Browser, Some(c)) if !s.browser.remote.shown.loaded => s.browser.load(&c),
        _ => {}
    }
    if tab == Tab::Display {
        s.audio.load();
    }
}

pub(crate) fn field(
    edit: &TextEdit,
    key: String,
    hint: &str,
    pick: impl for<'a> Fn(&'a mut State) -> &'a mut TextEdit + 'static,
) -> El {
    row()
        .w_full()
        .px(10.0)
        .py(7.0)
        .radius(radius::SM)
        .fill(th::glass_strong())
        .border(1.0, th::border_base())
        .child(
            text_input(edit, type_::BODY.lh(24.0))
                .key(key)
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .color(th::foreground())
                .placeholder(hint, th::text_muted())
                .on_edit(pick),
        )
}

// ─── piezas comunes ──────────────────────────────────────────────────────────

pub(crate) fn mono(size: f32, tracking: f32) -> TextStyle {
    TextStyle::new(size, 600.0).mono().tracking(tracking)
}

/// El loader de Hive (`bee-loader.tsx`): una capa sobre toda la app, con la abeja de alas batiendo
/// en el centro y debajo el mensaje de lo que se está haciendo. Tapa la pantalla y absorbe los clics.
pub(crate) fn bee_loader(label: &str) -> El {
    const SIZE: f32 = 128.0;
    let flap = |phase: f32| rune::Cycle {
        period: 0.28,
        phase,
        stops: &[(0.0, 1.0), (0.5, 0.2), (1.0, 1.0)],
        still: 0.8,
        fps: 30.0,
    };
    let layer = |i: &'static rune::Icon| rune::icon(i, SIZE).absolute(0.0, 0.0);
    let bee = rune::el()
        .size(SIZE, SIZE)
        .child(
            layer(&icons::BEE_WING_L)
                .color(th::blue().alpha(0.55))
                .cycle(flap(0.0)),
        )
        .child(
            layer(&icons::BEE_WING_R)
                .color(th::blue().alpha(0.55))
                .cycle(flap(0.5)),
        )
        .child(layer(&icons::BEE_BODY).color(th::amber()))
        .child(layer(&icons::BEE_MARKS).color(th::foreground()));
    col()
        .key("bee-loader")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .gap(24.0)
        .fill(th::background().alpha(0.72))
        .child(bee)
        .child(
            text(label.to_owned())
                .font(TextStyle::new(18.0, 500.0))
                .color(th::amber()),
        )
        .tap(|_: &mut State| {})
}

pub(crate) fn cardx() -> El {
    col()
        .radius(14.0)
        .fill(th::card())
        .border(1.0, th::border_subtle())
}

pub(crate) fn grid() -> El {
    row().w_full().gap(16.0).flex_wrap()
}

/// Cabecera de página: etiqueta con punto azul, título con una palabra en azul y subtítulo.
pub(crate) fn header(eyebrow: &str, pre: &str, accent: &str, sub: &str, right: Option<El>) -> El {
    let left = col()
        .shrink()
        .min_w(232.0)
        .grow(1.0)
        .gap(8.0)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(rune::el().size(6.0, 6.0).radius(3.0).fill(th::blue()))
                .child(
                    text(eyebrow.to_uppercase())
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
                    text(pre.to_string())
                        .font(TextStyle::new(32.0, 800.0))
                        .color(th::foreground()),
                )
                .child(
                    text(accent.to_string())
                        .font(TextStyle::new(32.0, 800.0).italic())
                        .color(th::blue()),
                ),
        )
        .child(
            text(sub.to_string())
                .font(type_::BODY.lh(20.0))
                .color(th::muted_foreground()),
        );
    row()
        .w_full()
        .gap(16.0)
        .flex_wrap()
        .justify_between()
        .items_end()
        .child(left)
        .children(right)
}

/// El interruptor de la web: «ON»/«OFF» y una píldora azul cuando está encendido.
pub(crate) fn switch(key: String, on: bool, press: impl Fn(&mut State) + 'static) -> El {
    let knob = rune::el()
        .size(18.0, 18.0)
        .radius(9.0)
        .fill(Color::WHITE)
        .absolute(if on { 23.0 } else { 3.0 }, 3.0);
    row()
        .key(key)
        .gap(8.0)
        .center_y()
        .child(
            text(if on { "ON" } else { "OFF" })
                .font(mono(9.5, 1.2))
                .color(if on { th::blue() } else { th::text_muted() }),
        )
        .child(
            row()
                .size(44.0, 24.0)
                .radius(12.0)
                .fill(if on { th::blue_dark() } else { th::muted() })
                .child(knob),
        )
        .tap(press)
}

/// Un filtro en píldora (TODOS · ACTIVOS · …).
pub(crate) fn pill(
    label: String,
    key: String,
    active: bool,
    press: impl Fn(&mut State) + 'static,
) -> El {
    row()
        .key(key)
        .px(14.0)
        .py(7.0)
        .radius(16.0)
        .fill(if active {
            th::blue_dark()
        } else {
            th::glass_strong()
        })
        .border(
            1.0,
            if active {
                th::blue().alpha(0.6)
            } else {
                th::border_base()
            },
        )
        .center()
        .child(
            text(label.to_uppercase())
                .font(mono(10.0, 1.2))
                .color(if active {
                    Color::WHITE
                } else {
                    th::muted_foreground()
                }),
        )
        .tap(press)
}

pub(crate) fn chip(label: &str, tone: Color) -> El {
    row()
        .px(9.0)
        .py(2.0)
        .radius(9.0)
        .fill(tone.alpha(0.12))
        .border(1.0, tone.alpha(0.3))
        .child(text(label.to_string()).font(mono(9.0, 0.8)).color(tone))
}

pub(crate) fn icon_box(icon: &'static rune::Icon, tone: Color, size: f32) -> El {
    row()
        .size(size, size)
        .radius(size * 0.28)
        .center()
        .fill(tone.alpha(0.1))
        .border(1.0, tone.alpha(0.25))
        .child(rune::icon(icon, size * 0.46).color(tone))
}

pub(crate) fn short(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max).collect::<String>().trim_end())
    }
}

fn banners(s: &State) -> El {
    let st = &s.settings;
    let mut b = col().w_full().gap(6.0);
    if let Some(e) = &st.shown.error {
        b = b.child(text(e.clone()).font(type_::LABEL).color(th::red()).wrap());
    }
    if let Some(n) = &st.shown.notice {
        b = b.child(text(n.clone()).font(type_::LABEL).color(th::green()).wrap());
    }
    if st.shown.unauthorized {
        b = b.child(
            text(crate::i18n::t("settings.session_expired"))
                .font(type_::LABEL)
                .color(th::red())
                .wrap(),
        );
    }
    if !st.shown.loaded && st.shown.busy > 0 {
        b = b.child(
            text(crate::i18n::t("common.loading"))
                .font(type_::LABEL)
                .color(th::muted_foreground()),
        );
    }
    b
}

pub(crate) fn refresh_button(s: &State, label: &str) -> El {
    row()
        .key("set/refresh")
        .gap(8.0)
        .center_y()
        .px(14.0)
        .py(9.0)
        .radius(10.0)
        .fill(th::glass_strong())
        .border(1.0, th::border_base())
        .child(rune::icon(&icons::REFRESH, 13.0).color(th::muted_foreground()))
        .child(
            text(if s.settings.shown.busy > 0 {
                crate::i18n::t("common.working_caps").to_string()
            } else {
                label.to_uppercase()
            })
            .font(mono(10.5, 1.2))
            .color(th::foreground()),
        )
        .tap(|s: &mut State| {
            let conn = s.settings.conn.clone();
            match (s.settings.tab, conn) {
                (Tab::Ethics, Some(c)) => s.sys.refresh(&c, crate::system::Part::Ethics),
                (Tab::Updates, Some(c)) => s.sys.refresh(&c, crate::system::Part::Dashboard),
                (Tab::Tools | Tab::Skills | Tab::Mcp, _) => {
                    s.settings.dispatch(Action::RefreshExtras)
                }
                _ => s.settings.dispatch(Action::Refresh),
            }
        })
}

pub fn settings_view(s: &State) -> El {
    // Las páginas del sistema traen su propio marco y su desplazamiento.
    match s.settings.tab {
        Tab::Ocr => return crate::ocr::page(s),
        Tab::Computer => return crate::computer::page(s),
        Tab::Browser => return crate::browser::page(s),
        Tab::Ethics => return crate::ui::system_pages::ethics(s),
        Tab::Profile => return crate::ui::system_pages::profile(s),
        Tab::Display => return crate::ui::system_pages::display(s),
        Tab::Updates => return crate::ui::system_pages::updates(s),
        _ => {}
    }
    let page = match s.settings.tab {
        Tab::Providers => providers(s),
        Tab::Channels => channels(s),
        Tab::Tools => tools(s),
        Tab::Skills => skills(s),
        Tab::Mcp => mcp(s),
        _ => col(),
    };
    col().w_full().grow(1.0).min_h(0.0).child(
        col()
            .w_full()
            .padding(settings_margin(s))
            .gap(20.0)
            .child(banners(s))
            .child(page)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .grow(1.0)
            .min_h(0.0),
    )
}

// ─── Providers ───────────────────────────────────────────────────────────────

fn provider_in_cat(p: &Provider, cat: u8) -> bool {
    p.models.iter().any(|m| m.in_category(cat))
        || match cat {
            0 => p.category.is_empty() || p.category == "llm",
            1 => matches!(p.category.as_str(), "vision" | "image" | "ocr"),
            _ => matches!(p.category.as_str(), "stt" | "tts" | "voice" | "audio"),
        }
}

fn providers(s: &State) -> El {
    let cat = s.settings.prov_cat;
    let all = &s.settings.shown.providers;
    let list: Vec<&Provider> = all.iter().filter(|p| provider_in_cat(p, cat)).collect();
    let active = list.iter().filter(|p| p.enabled && p.active).count();
    let count = |c: u8| all.iter().filter(|p| provider_in_cat(p, c)).count();
    let mut tabs = row().w_full().gap(8.0).flex_wrap();
    for (i, name) in [
        crate::i18n::t("settings.tab.providers"),
        crate::i18n::t("settings.tab.image"),
        crate::i18n::t("settings.tab.voice"),
    ]
    .iter()
    .enumerate()
    {
        let i = i as u8;
        tabs = tabs.child(pill(
            format!("{name} ({})", count(i)),
            format!("prov/cat/{i}"),
            cat == i,
            move |s: &mut State| s.settings.prov_cat = i,
        ));
    }
    let mut g = grid();
    for p in &list {
        g = g.child(provider_card(s, p));
    }
    let empty = list.is_empty() && s.settings.shown.loaded;
    col()
        .w_full()
        .gap(20.0)
        .child(header(
            crate::i18n::t("settings.providers.eyebrow"),
            "Providers",
            "de IA",
            crate::i18n::t("settings.providers.sub"),
            Some(refresh_button(s, crate::i18n::t("settings.providers.sync"))),
        ))
        .child(tabs)
        .children((cat > 0).then(|| {
            text(if cat == 1 {
                crate::i18n::t("settings.providers.image_sub")
            } else {
                crate::i18n::t("settings.providers.voice_sub")
            })
            .font(type_::LABEL)
            .color(th::muted_foreground())
            .wrap()
        }))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .flex_wrap()
                .justify_between()
                .center_y()
                .child(
                    text(crate::i18n::t("settings.providers.title_caps"))
                        .font(mono(11.5, 2.2))
                        .color(th::blue()),
                )
                .child(chip(
                    &crate::i18n::tf(
                        "settings.providers.active_total",
                        &[
                            ("active", &active.to_string()),
                            ("total", &list.len().to_string()),
                        ],
                    ),
                    th::blue(),
                )),
        )
        .children(empty.then(|| {
            text(crate::i18n::t("settings.providers.none"))
                .font(type_::LABEL)
                .color(th::muted_foreground())
        }))
        .child(g)
}

fn provider_card(s: &State, p: &Provider) -> El {
    let id = p.id.clone();
    let on = p.enabled && p.active;
    let name = if p.name.is_empty() {
        id.clone()
    } else {
        p.name.clone()
    };
    let fg = if on {
        th::foreground()
    } else {
        th::muted_foreground()
    };
    let toggle_id = id.clone();
    let key_line = if p.id == "kitten" {
        (
            crate::i18n::t("settings.providers.local_tts").to_string(),
            true,
        )
    } else {
        match (&p.masked_api_key, p.has_api_key) {
            (Some(m), true) => (m.clone(), true),
            (None, true) => (
                crate::i18n::t("settings.providers.key_saved").to_string(),
                true,
            ),
            _ => (
                crate::i18n::t("settings.providers.no_key").to_string(),
                false,
            ),
        }
    };
    let models: Vec<_> = p
        .models
        .iter()
        .filter(|m| m.in_category(s.settings.prov_cat))
        .collect();
    let enabled: Vec<_> = models.iter().filter(|m| m.is_active()).collect();
    let mut chips = row().w_full().gap(6.0).flex_wrap();
    for m in enabled.iter().take(3) {
        let label = if m.name.is_empty() { &m.id } else { &m.name };
        chips = chips.child(
            row()
                .px(8.0)
                .py(3.0)
                .radius(8.0)
                .border(1.0, th::border_base())
                .child(
                    text(short(label, 22).to_uppercase())
                        .font(mono(8.5, 0.4))
                        .color(fg),
                ),
        );
    }
    if enabled.len() > 3 {
        chips = chips.child(
            row()
                .px(8.0)
                .py(3.0)
                .radius(8.0)
                .border(1.0, th::border_subtle())
                .child(
                    text(format!("+{}", enabled.len() - 3))
                        .font(mono(8.5, 0.4))
                        .color(th::text_muted()),
                ),
        );
    }
    let open = s.settings.config_open.as_deref() == Some(id.as_str());
    let cfg_id = id.clone();
    let mut c = cardx()
        .key(format!("prov/{id}"))
        .w(CARD_W.min(s.content_width() - 2.0 * settings_margin(s)))
        .min_w(CARD_W.min(s.content_width() - 2.0 * settings_margin(s)))
        .grow(1.0)
        .padding(18.0)
        .gap(12.0)
        .border(
            1.0,
            if on {
                th::blue().alpha(0.25)
            } else {
                th::border_subtle()
            },
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(8.0)
                .justify_between()
                .center_y()
                .child(
                    row()
                        .min_w(158.0)
                        .shrink()
                        .grow(1.0)
                        .gap(12.0)
                        .center_y()
                        .child(icon_box(
                            &icons::CPU,
                            if on {
                                th::blue()
                            } else {
                                th::muted_foreground()
                            },
                            40.0,
                        ))
                        .child(
                            col()
                                .shrink()
                                .gap(1.0)
                                .child(
                                    text(name.to_uppercase())
                                        .font(TextStyle::new(15.0, 800.0))
                                        .color(fg),
                                )
                                .child(
                                    text(id.clone())
                                        .font(TextStyle::new(10.0, 400.0).mono())
                                        .color(th::text_muted()),
                                ),
                        ),
                )
                .child(switch(
                    format!("prov/{id}/toggle"),
                    on,
                    move |s: &mut State| {
                        s.settings.dispatch(Action::ToggleProvider {
                            id: toggle_id.clone(),
                            active: !on,
                        })
                    },
                )),
        )
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(rune::icon(&icons::SHIELD, 13.0).color(if key_line.1 {
                    th::green()
                } else {
                    th::text_muted()
                }))
                .child(
                    text(key_line.0)
                        .font(TextStyle::new(11.5, 400.0).mono())
                        .color(if key_line.1 {
                            th::foreground()
                        } else {
                            th::text_muted()
                        }),
                ),
        )
        .child(col().w_full().h(1.0).fill(th::border_subtle()))
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    text(crate::i18n::t("settings.providers.models_caps"))
                        .font(mono(9.5, 1.6))
                        .color(th::muted_foreground()),
                )
                .child(chip(
                    &format!("{}/{}", enabled.len(), models.len()),
                    th::muted_foreground(),
                )),
        )
        .child(chips)
        .child(
            row().w_full().justify_end().child(
                row()
                    .key(format!("prov/{id}/config"))
                    .gap(7.0)
                    .center_y()
                    .px(14.0)
                    .py(7.0)
                    .radius(9.0)
                    .border(
                        1.0,
                        if open {
                            th::blue().alpha(0.6)
                        } else {
                            th::border_base()
                        },
                    )
                    .child(rune::icon(&icons::SETTINGS, 13.0).color(th::muted_foreground()))
                    .child(
                        text(crate::i18n::t("settings.providers.config_caps"))
                            .font(mono(10.0, 1.4))
                            .color(th::foreground()),
                    )
                    .tap(move |s: &mut State| {
                        s.settings.config_open =
                            if s.settings.config_open.as_deref() == Some(cfg_id.as_str()) {
                                None
                            } else {
                                Some(cfg_id.clone())
                            }
                    }),
            ),
        );
    if open {
        c = c.child(provider_config(s, p));
    } else if on && s.settings.prov_cat > 0 && p.id != "kitten" {
        c = c.child(provider_models(s, p));
    }
    c
}

/// Lo que se configura de un proveedor: su clave (nunca se muestra la guardada) y sus modelos.
fn provider_config(s: &State, p: &Provider) -> El {
    if p.id == "kitten" {
        return kitten_config(s);
    }
    let id = p.id.clone();
    let accent = th::amber();
    let (edit_id, set_id, verify_id, ask_id, yes_id) =
        (id.clone(), id.clone(), id.clone(), id.clone(), id.clone());
    let temp = TextEdit::new("").secure();
    let edit = s.settings.key_edit(&id).unwrap_or(&temp);
    let mut c = col()
        .w_full()
        .gap(10.0)
        .py(6.0)
        .border(1.0, th::border_subtle())
        .child(field(
            edit,
            format!("prov/{id}/key"),
            crate::i18n::t("settings.providers.new_key"),
            move |s: &mut State| {
                s.settings
                    .keys
                    .entry(edit_id.clone())
                    .or_insert_with(|| TextEdit::new("").secure())
            },
        ));
    let confirming = s.settings.confirm_clear.as_deref() == Some(id.as_str());
    let mut actions = row()
        .gap(6.0)
        .flex_wrap()
        .child(button(
            crate::i18n::t("settings.providers.save_key"),
            format!("prov/{id}/save"),
            accent.alpha(0.5),
            move |s: &mut State| s.settings.dispatch(Action::SetKey { id: set_id.clone() }),
        ))
        .child(button(
            crate::i18n::t("settings.providers.verify"),
            format!("prov/{id}/verify"),
            th::glass_strong(),
            move |s: &mut State| {
                s.settings.dispatch(Action::VerifyKey {
                    id: verify_id.clone(),
                })
            },
        ));
    if p.has_api_key {
        actions = if confirming {
            actions
                .child(
                    text(crate::i18n::t("settings.providers.delete_key_q"))
                        .font(type_::LABEL)
                        .color(th::red()),
                )
                .child(button(
                    crate::i18n::t("common.yes_delete"),
                    format!("prov/{id}/clear-yes"),
                    th::red().alpha(0.6),
                    move |s: &mut State| {
                        s.settings.dispatch(Action::ClearKey { id: yes_id.clone() })
                    },
                ))
                .child(button(
                    "No",
                    format!("prov/{id}/clear-no"),
                    th::glass_strong(),
                    |s: &mut State| s.settings.confirm_clear = None,
                ))
        } else {
            actions.child(button(
                crate::i18n::t("settings.providers.remove_key"),
                format!("prov/{id}/clear"),
                th::glass_strong(),
                move |s: &mut State| s.settings.confirm_clear = Some(ask_id.clone()),
            ))
        };
    }
    c = c.child(actions);
    // El resultado de guardar o verificar, aquí mismo y no arriba de la página, donde no se ve.
    if let Some((who, ok, message)) = &s.settings.shown.key_result
        && *who == p.id
    {
        c = c.child(
            text(format!("{} {message}", if *ok { "✓" } else { "✕" }))
                .font(type_::LABEL)
                .color(if *ok { th::green() } else { th::red() })
                .wrap(),
        );
    }
    if p.enabled && p.active && p.id != "kitten" {
        let sync_id = p.id.clone();
        c = c.child(button(
            crate::i18n::t("settings.providers.refresh_catalog"),
            format!("prov/{id}/sync-models"),
            th::glass_strong(),
            move |s: &mut State| {
                s.settings.dispatch(Action::SyncModels {
                    id: sync_id.clone(),
                })
            },
        ));
    }
    if p.id == "hiveagents" && p.has_api_key {
        c = c.child(hive_voices(s));
    }
    if s.settings.prov_cat > 0 {
        c = c.child(provider_models(s, p));
    } else if !p.models.is_empty() {
        let open = s.settings.models_open.as_deref() == Some(id.as_str());
        let open_id = id.clone();
        c = c.child(button(
            if open {
                crate::i18n::t("settings.providers.hide_models")
            } else {
                crate::i18n::t("settings.providers.show_models")
            },
            format!("prov/{id}/models"),
            th::glass_strong(),
            move |s: &mut State| {
                s.settings.models_open = if open { None } else { Some(open_id.clone()) }
            },
        ));
        if open {
            c = c.child(provider_models(s, p));
        }
    }
    c
}

fn hive_voice_action(label: &str, key: &str, operation: &'static str) -> El {
    button(
        label,
        format!("hiveagents/{key}"),
        th::glass_strong(),
        move |s: &mut State| s.settings.dispatch(Action::HiveVoice { operation }),
    )
}

/// Las voces de HiveAgents: `GET /v1/audio/voices` y la prueba con `POST /v1/audio/speech`.
fn hive_voices(s: &State) -> El {
    let mut c = col()
        .w_full()
        .gap(8.0)
        .child(
            text(crate::i18n::t("settings.hive_voice.title"))
                .font(type_::LABEL)
                .color(th::foreground()),
        )
        .child(hive_voice_action(
            crate::i18n::t("settings.hive_voice.load"),
            "load",
            "voices",
        ));
    let Some(voices) = &s.settings.shown.hive_voices else {
        return c.child(
            text(crate::i18n::t("settings.hive_voice.hint"))
                .font(type_::LABEL)
                .color(th::muted_foreground())
                .wrap(),
        );
    };
    if voices.is_empty() {
        return c.child(
            text(crate::i18n::t("settings.hive_voice.none"))
                .font(type_::LABEL)
                .color(th::muted_foreground())
                .wrap(),
        );
    }
    let chosen = if s.settings.hive_voice_choice.is_empty() {
        voices[0]["voice_id"].as_str().unwrap_or_default()
    } else {
        s.settings.hive_voice_choice.as_str()
    };
    for voice in voices {
        let id = voice["voice_id"].as_str().unwrap_or_default().to_owned();
        let name = voice["name"].as_str().unwrap_or(&id).to_owned();
        let pick = id.clone();
        c = c.child(button(
            &if id == chosen {
                crate::i18n::tf("settings.kitten.voice_selected", &[("name", &name)])
            } else {
                crate::i18n::tf("settings.kitten.use_voice", &[("name", &name)])
            },
            format!("hiveagents/voice/{id}"),
            if id == chosen {
                th::blue().alpha(0.3)
            } else {
                th::glass_strong()
            },
            move |s: &mut State| s.settings.hive_voice_choice = pick.clone(),
        ));
    }
    c.child(field(
        &s.settings.voice_text,
        "hiveagents/text".into(),
        crate::i18n::t("settings.kitten.test_text"),
        |s: &mut State| &mut s.settings.voice_text,
    ))
    .child(hive_voice_action(
        crate::i18n::t("settings.kitten.test_voice"),
        "speak",
        "speak",
    ))
}

fn voice_action(label: &str, key: &str, operation: &str, payload: serde_json::Value) -> El {
    let operation = operation.to_string();
    button(
        label,
        format!("kitten/{key}"),
        th::glass_strong(),
        move |s: &mut State| {
            s.settings.dispatch(Action::LocalVoice {
                operation: operation.clone(),
                payload: payload.clone(),
            })
        },
    )
}
fn kitten_config(s: &State) -> El {
    use serde_json::json;
    let mut c = col()
        .w_full()
        .gap(10.0)
        .child(
            text(crate::i18n::t("settings.kitten.title"))
                .font(type_::LABEL)
                .color(th::foreground()),
        )
        .child(voice_action(
            crate::i18n::t("settings.kitten.check"),
            "refresh",
            "status",
            json!({}),
        ));
    let Some(status) = &s.settings.shown.local_voice else {
        return c.child(
            text(crate::i18n::t("settings.kitten.hint"))
                .font(type_::LABEL)
                .color(th::muted_foreground())
                .wrap(),
        );
    };
    let phase = status["phase"].as_str().unwrap_or("stopped");
    let installed = status["installed"] == true;
    let running = status["running"] == true;
    let working = matches!(phase, "installing" | "starting");
    let line = match phase {
        "ready" => crate::i18n::t("settings.kitten.ready").to_owned(),
        "installing" => crate::i18n::t("settings.kitten.installing").to_owned(),
        "starting" => crate::i18n::t("settings.kitten.loading_model").to_owned(),
        "error" => crate::i18n::tf(
            "settings.kitten.needs_attention",
            &[(
                "error",
                status["error"]
                    .as_str()
                    .unwrap_or(crate::i18n::t("settings.kitten.unknown_error")),
            )],
        ),
        _ if installed => crate::i18n::t("settings.kitten.stopped").to_owned(),
        _ => crate::i18n::t("settings.kitten.pending").to_owned(),
    };
    c = c.child(
        text(line)
            .font(type_::LABEL)
            .color(match phase {
                "ready" => th::green(),
                "error" => th::red(),
                _ => th::muted_foreground(),
            })
            .wrap(),
    );
    if running {
        c = c.child(voice_action(
            crate::i18n::t("settings.kitten.stop"),
            "service",
            "stop",
            json!({}),
        ));
    } else if !working {
        c = c.child(voice_action(
            if installed {
                crate::i18n::t("settings.kitten.start")
            } else {
                crate::i18n::t("settings.kitten.install_start")
            },
            "service",
            "start",
            json!({}),
        ));
    }
    if running {
        let chosen = if s.settings.voice_choice.is_empty() {
            "lucia"
        } else {
            s.settings.voice_choice.as_str()
        };
        for voice in status["voices"].as_array().into_iter().flatten() {
            let id = voice["id"].as_str().unwrap_or_default().to_owned();
            let name = voice["name"].as_str().unwrap_or(&id).to_owned();
            let picked = id == chosen;
            let pick = id.clone();
            c = c.child(button(
                &if picked {
                    crate::i18n::tf("settings.kitten.voice_selected", &[("name", &name)])
                } else {
                    crate::i18n::tf("settings.kitten.use_voice", &[("name", &name)])
                },
                format!("kitten/voice/{id}"),
                if picked {
                    th::blue().alpha(0.3)
                } else {
                    th::glass_strong()
                },
                move |s: &mut State| s.settings.voice_choice = pick.clone(),
            ));
        }
        c = c
            .child(field(
                &s.settings.voice_text,
                "kitten/text".into(),
                crate::i18n::t("settings.kitten.test_text"),
                |s: &mut State| &mut s.settings.voice_text,
            ))
            .child(voice_action(
                crate::i18n::t("settings.kitten.test_voice"),
                "speak",
                "speak",
                json!({}),
            ));
    }
    c
}

fn provider_models(s: &State, p: &Provider) -> El {
    let mut c = col().w_full().gap(10.0);
    if !p.enabled || !p.active {
        return c.child(
            text(crate::i18n::t("settings.providers.enable_to_configure"))
                .font(type_::LABEL)
                .color(th::muted_foreground()),
        );
    }
    let models: Vec<_> = p
        .models
        .iter()
        .filter(|m| m.in_category(s.settings.prov_cat))
        .collect();
    for m in models.iter().take(MAX_ROWS) {
        let (mid, on) = (m.id.clone(), m.is_active());
        let label = if m.name.is_empty() { &m.id } else { &m.name };
        let mut item = col().w_full().gap(6.0).child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    col()
                        .grow(1.0)
                        .gap(3.0)
                        .child(
                            text(label.clone())
                                .font(type_::LABEL)
                                .color(th::foreground())
                                .wrap(),
                        )
                        .child(
                            text(m.kind_label())
                                .font(type_::LABEL)
                                .color(th::muted_foreground()),
                        ),
                )
                .child(switch(
                    format!("model/{}/toggle", m.id),
                    on,
                    move |s: &mut State| {
                        s.settings.dispatch(Action::ToggleModel {
                            id: mid.clone(),
                            active: !on,
                        })
                    },
                )),
        );
        if !m.availability_note.is_empty() {
            item = item.child(
                text(m.availability_note.clone())
                    .font(type_::LABEL)
                    .color(th::muted_foreground())
                    .wrap(),
            );
        }
        if on && let Some(purpose) = m.purpose(s.settings.prov_cat) {
            let chosen = m.default_for.iter().any(|p| p == purpose);
            let id = m.id.clone();
            let name = match purpose {
                "vision" => crate::i18n::t("settings.providers.use_vision"),
                "image" => crate::i18n::t("settings.providers.use_image"),
                "stt" => crate::i18n::t("settings.providers.use_stt"),
                _ => crate::i18n::t("settings.providers.use_tts"),
            };
            item = item.child(button(
                if chosen {
                    crate::i18n::t("common.default")
                } else {
                    &name
                },
                format!("model/{}/{purpose}/default", m.id),
                if chosen {
                    th::blue().alpha(0.3)
                } else {
                    th::glass_strong()
                },
                move |s: &mut State| {
                    s.settings.dispatch(Action::DefaultModel {
                        id: id.clone(),
                        purpose: purpose.into(),
                    })
                },
            ));
        }
        c = c.child(item);
    }
    if models.len() > MAX_ROWS {
        c = c.child(
            text(crate::i18n::tf(
                "settings.providers.models_shown",
                &[
                    ("max", &MAX_ROWS.to_string()),
                    ("total", &models.len().to_string()),
                ],
            ))
            .font(type_::LABEL)
            .color(th::muted_foreground()),
        );
    }
    c
}

// ─── Canales ─────────────────────────────────────────────────────────────────

fn settings_margin(s: &State) -> f32 {
    if s.content_width() < 440.0 {
        14.0
    } else {
        28.0
    }
}

fn channel_field(
    edit: &TextEdit,
    key: String,
    label: &str,
    pick: impl for<'a> Fn(&'a mut State) -> &'a mut TextEdit + 'static,
) -> El {
    col()
        .w_full()
        .gap(4.0)
        .child(text(label).font(type_::LABEL).color(th::muted_foreground()))
        .child(field(edit, key, "", pick))
}

fn channels(s: &State) -> El {
    let all = &s.settings.shown.channels;
    let is_active = |c: &super::api::Channel| c.enabled && c.active;
    let (n_all, n_act) = (all.len(), all.iter().filter(|c| is_active(c)).count());
    let filter = s.settings.chan_filter;
    let shown: Vec<&super::api::Channel> = all
        .iter()
        .filter(|c| match filter {
            1 => is_active(c),
            2 => !is_active(c),
            _ => true,
        })
        .collect();
    let mut tabs = row().w_full().gap(6.0).flex_wrap();
    for (i, (name, n)) in [
        (crate::i18n::t("common.all"), n_all),
        (crate::i18n::t("common.active_pl"), n_act),
        (crate::i18n::t("common.inactive_pl"), n_all - n_act),
    ]
    .iter()
    .enumerate()
    {
        let i = i as u8;
        tabs = tabs.child(pill(
            format!("{name} ({n})"),
            format!("chan/filter/{i}"),
            filter == i,
            move |s: &mut State| s.settings.chan_filter = i,
        ));
    }
    let new_btn = row()
        .key("chan/new")
        .gap(8.0)
        .center_y()
        .px(18.0)
        .py(10.0)
        .radius(10.0)
        .fill(th::blue_dark())
        .shadow(0.0, 14.0, th::blue().alpha(0.3))
        .child(rune::icon(&icons::PLUS, 14.0).color(Color::WHITE))
        .child(
            text(crate::i18n::t("settings.channels.new_caps"))
                .font(mono(10.5, 1.4))
                .color(Color::WHITE),
        )
        .tap(|s: &mut State| s.settings.add_open = !s.settings.add_open);
    let compact = s.content_width() < 370.0;
    let top = (if s.content_width() < 700.0 {
        col()
    } else {
        row().justify_between().items_end()
    })
    .w_full()
    .gap(16.0)
    .child(
        row()
            .shrink()
            .grow(1.0)
            .gap(14.0)
            .items_end()
            .child(icon_box(&icons::LAYERS, th::blue(), 44.0))
            .child(
                col()
                    .shrink()
                    .gap(6.0)
                    .child(
                        text(crate::i18n::t("settings.channels.title_caps"))
                            .font(TextStyle::new(32.0, 800.0))
                            .color(th::foreground()),
                    )
                    .child(
                        text(crate::i18n::t("settings.channels.sub"))
                            .font(type_::BODY.lh(20.0))
                            .color(th::muted_foreground()),
                    ),
            ),
    )
    .child(
        (if compact { col().w_full() } else { row() })
            .gap(10.0)
            .child(refresh_button(s, crate::i18n::t("settings.providers.sync")))
            .child(new_btn),
    );
    let status = cardx()
        .w_full()
        .padding(if compact { 12.0 } else { 16.0 })
        .child(
            row()
                .w_full()
                .justify_between()
                .gap(10.0)
                .center_y()
                .flex_wrap()
                .child(
                    row()
                        .shrink()
                        .gap(12.0)
                        .center_y()
                        .child(icon_box(&icons::ZAP, th::blue(), 36.0))
                        .child(
                            col()
                                .shrink()
                                .gap(3.0)
                                .child(
                                    text(crate::i18n::t("settings.channels.status_caps"))
                                        .font(mono(9.5, 1.8))
                                        .color(th::blue()),
                                )
                                .child(
                                    text(crate::i18n::tn(
                                        "settings.channels.processing",
                                        n_act as u64,
                                    ))
                                    .font(type_::BODY)
                                    .color(th::foreground()),
                                ),
                        ),
                )
                .child(
                    text("HIVE NODE SECURE")
                        .font(mono(9.5, 1.6))
                        .color(th::text_muted()),
                ),
        );
    let mut g = grid();
    for ch in shown {
        g = g.child(channel_card(s, ch));
    }
    col()
        .w_full()
        .gap(if compact { 12.0 } else { 20.0 })
        .child(top)
        .child(status)
        .child(tabs)
        .children(s.settings.add_open.then(|| add_channel(s)))
        .children((all.is_empty() && s.settings.shown.loaded).then(|| {
            text(crate::i18n::t("settings.channels.none"))
                .font(type_::LABEL)
                .color(th::muted_foreground())
        }))
        .child(g)
}

fn channel_card(s: &State, ch: &super::api::Channel) -> El {
    let id = ch.id.clone();
    let active = ch.enabled && ch.active;
    // Un canal por webhook no se conecta a nada: «listening» es su estado sano.
    let connected = matches!(ch.status.as_str(), "connected" | "listening");
    let configured = ch.is_configured || connected;
    let name = if ch.kind.is_empty() {
        ch.id.clone()
    } else {
        ch.kind.clone()
    };
    let tone = if connected { th::green() } else { th::blue() };
    let open = s.settings.config_open.as_deref() == Some(id.as_str());
    let open_id = id.clone();
    let width = CARD_W.min((s.content_width() - 2.0 * settings_margin(s)).max(0.0));
    let padding = if width < 300.0 { 14.0 } else { 20.0 };
    let mut tags = row().shrink().flex_wrap().gap(8.0);
    if connected {
        tags = tags.child(
            text(crate::i18n::t("common.connected_caps"))
                .font(mono(8.5, 1.4))
                .color(th::green()),
        );
    }
    tags = tags.child(
        text(if configured {
            crate::i18n::t("common.configured_caps")
        } else {
            crate::i18n::t("common.available_caps")
        })
        .font(mono(8.5, 1.4))
        .color(th::blue().alpha(0.7)),
    );
    let mut c = cardx()
        .key(format!("chan/card/{id}"))
        .w(width)
        .min_w(width)
        .max_w(CARD_MAX_W.max(width))
        .grow(1.0)
        .padding(padding)
        .gap(14.0)
        .border(
            1.0,
            if configured {
                th::border_base()
            } else {
                th::border_subtle()
            },
        )
        .child(
            row()
                .w_full()
                .justify_between()
                .items_start()
                .child(icon_box(&icons::CHAT, tone, 46.0))
                .child(tags),
        )
        .child(
            col()
                .gap(4.0)
                .child(
                    text(name.to_uppercase())
                        .font(TextStyle::new(22.0, 800.0))
                        .color(if configured {
                            th::foreground()
                        } else {
                            th::muted_foreground()
                        }),
                )
                .child(
                    text(if configured {
                        if active {
                            crate::i18n::t("common.active_caps")
                        } else {
                            crate::i18n::t("common.disabled_caps")
                        }
                    } else {
                        crate::i18n::t("settings.channels.click_configure")
                    })
                    .font(mono(9.5, 1.6))
                    .color(th::text_muted()),
                ),
        )
        .tap(move |s: &mut State| {
            s.settings.config_open = if s.settings.config_open.as_deref() == Some(open_id.as_str())
            {
                None
            } else {
                Some(open_id.clone())
            };
            // Al abrir el canal se leen las voces disponibles, para que el selector ya las tenga.
            if s.settings.config_open.is_some() && s.settings.shown.voice_list.is_none() {
                s.settings.dispatch(Action::ChannelVoices);
            }
        });
    if open {
        c = c.child(channel_config(s, ch, width - 2.0 * padding));
    }
    c
}

/// Los modelos que un canal puede elegir para un uso (`stt`, `tts`, `vision`, `image`): los habilitados de proveedores
/// activos, como `(id, nombre del modelo · proveedor)`.
pub(crate) fn voice_models(s: &State, purpose: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    for p in s.settings.shown.providers.iter().filter(|p| p.enabled && p.active) {
        for m in p.models.iter().filter(|m| m.enabled) {
            let fits = match purpose {
                "stt" => m.model_type == "stt" && !m.has("realtime"),
                "tts" => m.model_type == "tts",
                "image" => m.model_type == "image",
                _ => m.model_type == "vision" && !m.has("ocr") || m.model_type == "llm" && m.has("vision"),
            };
            if fits {
                let name = if m.name.is_empty() { &m.id } else { &m.name };
                out.push((m.id.clone(), format!("{name} · {}", p.name)));
            }
        }
    }
    out
}

/// Una lista desplegable en línea: la cabecera muestra lo elegido y, abierta, las opciones quedan debajo. Elegir una
/// la guarda y cierra la lista.
fn voice_select(
    s: &State,
    ch: &super::api::Channel,
    label: &str,
    key: &'static str,
    options: Vec<(String, String)>,
) -> El {
    let id = ch.id.clone();
    let slot = format!("{id}/{key}");
    let current = ch.voice.get(key).cloned().unwrap_or_default();
    let shown = options
        .iter()
        .find(|(value, _)| *value == current)
        .map(|(_, name)| name.clone())
        // Un modelo que ya no está entre los habilitados: se muestra tal cual, para que se vea qué quedó guardado.
        .unwrap_or_else(|| current.clone());
    let open = s.settings.voice_open.as_deref() == Some(slot.as_str());
    let toggle_slot = slot.clone();
    let head = row()
        .key(format!("chan/{slot}/select"))
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(8.0)
        .radius(radius::SM)
        .fill(th::glass_strong())
        .border(1.0, th::border_base())
        .center_y()
        .child(
            text(shown)
                .font(type_::LABEL)
                .color(th::foreground())
                .truncate()
                .min_w(0.0)
                .grow(1.0),
        )
        .child(rune::icon(&crate::ui::icons::CHEVRON_DOWN, 14.0).color(th::muted_foreground()))
        .tap(move |s: &mut State| {
            s.settings.voice_open = if s.settings.voice_open.as_deref() == Some(toggle_slot.as_str()) {
                None
            } else {
                Some(toggle_slot.clone())
            }
        });
    let mut c = col()
        .w_full()
        .gap(4.0)
        .child(text(label.to_string()).font(type_::LABEL).color(th::muted_foreground()))
        .child(head);
    if open {
        let mut list = col()
            .w_full()
            .radius(radius::SM)
            .fill(th::glass_strong())
            .border(1.0, th::border_base())
            .py(4.0);
        for (n, (value, name)) in options.into_iter().enumerate() {
            let (cid, v) = (id.clone(), value.clone());
            list = list.child(
                row()
                    .key(format!("chan/{slot}/opt/{n}"))
                    .w_full()
                    .px(12.0)
                    .py(6.0)
                    .child(
                        text(name)
                            .font(type_::LABEL)
                            .color(if value == current { th::blue() } else { th::foreground() })
                            .truncate()
                            .min_w(0.0),
                    )
                    .tap(move |s: &mut State| {
                        s.settings.voice_open = None;
                        s.settings.dispatch(Action::ChannelVoice {
                            id: cid.clone(),
                            key: key.to_string(),
                            value: v.clone(),
                        })
                    }),
            );
        }
        c = c.child(list);
    }
    c
}

/// «Voz e imágenes» de un canal: para cada uso, una lista con el modelo del sistema, ninguno o uno de los habilitados.
/// Cada elección se guarda al hacerla.
/// El código de idioma del servicio (`es-419`) con palabras que cualquiera entiende.
fn accent_label(code: &str) -> String {
    match code {
        "es-419" | "es-MX" | "es-CO" | "es-AR" | "es-US" => "Español latino".into(),
        "es-ES" => "Español de España".into(),
        "en-US" => "Inglés americano".into(),
        "en-GB" => "Inglés británico".into(),
        "en-AU" => "Inglés australiano".into(),
        "pt-BR" => "Portugués de Brasil".into(),
        "pt-PT" => "Portugués de Portugal".into(),
        "fr-FR" | "fr" => "Francés".into(),
        "it-IT" | "it" => "Italiano".into(),
        "de-DE" | "de" => "Alemán".into(),
        "ja-JP" | "ja" => "Japonés".into(),
        "zh-CN" | "zh" => "Chino".into(),
        other => match other.split('-').next() {
            Some("es") => "Español".into(),
            Some("en") => "Inglés".into(),
            _ => other.to_string(),
        },
    }
}

/// El servicio no manda idioma ni género, pero el id de las voces Kokoro los lleva: `em_alex` = español, hombre.
fn hive_voice_label(id: &str, name: &str) -> String {
    let raw = id.rsplit(':').next().unwrap_or(id);
    let mut parts = raw.chars();
    let (lang, gender, sep) = (parts.next(), parts.next(), parts.next());
    if sep != Some('_') {
        return name.to_string();
    }
    let lang = match lang {
        Some('a') => "Inglés (EE. UU.)",
        Some('b') => "Inglés (Reino Unido)",
        Some('e') => "Español",
        Some('f') => "Francés",
        Some('h') => "Hindi",
        Some('i') => "Italiano",
        Some('j') => "Japonés",
        Some('p') => "Portugués",
        Some('z') => "Chino",
        _ => return name.to_string(),
    };
    let gender = match gender {
        Some('f') => "mujer",
        Some('m') => "hombre",
        _ => return format!("{name} · {lang}"),
    };
    format!("{name} · {lang} · {gender}")
}

/// Las voces fijas de Gemini (la API no las lista): nombre y rasgo.
const GEMINI_VOICES: [(&str, &str); 30] = [
    ("Kore", "firme"), ("Puck", "animada"), ("Charon", "informativa"), ("Zephyr", "brillante"),
    ("Fenrir", "entusiasta"), ("Leda", "juvenil"), ("Orus", "firme"), ("Aoede", "tranquila"),
    ("Callirrhoe", "relajada"), ("Autonoe", "brillante"), ("Enceladus", "suave"), ("Iapetus", "clara"),
    ("Umbriel", "relajada"), ("Algieban", "suave"), ("Despina", "suave"), ("Erinome", "clara"),
    ("Algenib", "grave"), ("Rasalgethi", "informativa"), ("Laomedeia", "animada"), ("Achernar", "suave"),
    ("Alnilam", "firme"), ("Schedar", "uniforme"), ("Gacrux", "madura"), ("Pulcherrima", "directa"),
    ("Achird", "amistosa"), ("Zubenelgenubi", "informal"), ("Vindemiatrix", "amable"), ("Sadachbia", "viva"),
    ("Sadaltager", "experta"), ("Sulafat", "cálida"),
];

/// Las voces que ofrece el proveedor del modelo de voz del canal. `None`: todavía no se cargaron (o el proveedor no tiene
/// voces que elegir).
fn tts_voices(s: &State, provider: &str, model: &str) -> Option<Vec<(String, String)>> {
    let fixed = |list: &[(&str, &str)]| {
        Some(
            list.iter()
                .map(|(id, note)| (id.to_string(), if note.is_empty() { id.to_string() } else { format!("{id} · {note}") }))
                .collect(),
        )
    };
    match provider {
        "gemini" => fixed(&GEMINI_VOICES),
        "openai" => fixed(&[
            ("alloy", "neutra"), ("ash", ""), ("ballad", ""), ("coral", ""), ("echo", ""), ("fable", ""),
            ("nova", ""), ("onyx", "grave"), ("sage", ""), ("shimmer", ""),
        ]),
        "groq" if model.contains("arabic") => fixed(&[
            ("fahad", "árabe · hombre"), ("sultan", "árabe · hombre"), ("lulwa", "árabe · mujer"), ("noura", "árabe · mujer"),
        ]),
        "groq" => fixed(&[
            ("autumn", "inglés · mujer"), ("diana", "inglés · mujer"), ("hannah", "inglés · mujer"),
            ("austin", "inglés · hombre"), ("daniel", "inglés · hombre"), ("troy", "inglés · hombre"),
        ]),
        "kitten" => s.settings.shown.local_voice.as_ref()?["voices"].as_array().map(|voices| {
            voices
                .iter()
                .filter_map(|v| {
                    let id = v["id"].as_str()?;
                    Some((id.to_string(), v["name"].as_str().unwrap_or(id).to_string()))
                })
                .collect()
        }),
        "hiveagents" | "elevenlabs" => s.settings.shown.voice_list.as_ref().map(|voices| {
            voices
                .iter()
                .filter(|v| (v["category"] == "hiveagents") == (provider == "hiveagents"))
                // HiveAgents tiene varios motores (kokoro, qwen3-tts) y cada voz es de uno: se ofrecen las del modelo elegido.
                .filter(|v| {
                    provider != "hiveagents"
                        || !matches!(model, "kokoro" | "qwen3-tts")
                        || v["engine"].as_str().is_none_or(|e| e == model)
                })
                .filter_map(|v| {
                    let id = v["voice_id"].as_str()?;
                    let name = v["name"].as_str().unwrap_or(id);
                    Some((
                        id.to_string(),
                        if provider == "hiveagents" {
                            match (v["accent"].as_str(), v["gender"].as_str()) {
                                (Some(accent), gender) => {
                                    let gender = match gender {
                                        Some("female") => " · mujer",
                                        Some("male") => " · hombre",
                                        _ => "",
                                    };
                                    format!("{name} · {}{gender}", accent_label(accent))
                                }
                                _ => hive_voice_label(id, name),
                            }
                        } else {
                            match v["category"].as_str() {
                                Some(c) if c != "premade" => format!("{name} · {c}"),
                                _ => name.to_string(),
                            }
                        },
                    ))
                })
                .collect()
        }),
        _ => None,
    }
}

/// La voz con la que habla el canal: según el proveedor del modelo de voz elegido. Sin modelo elegido no se sabe de qué
/// proveedor serían las voces, así que no se ofrece.
fn channel_tts_voice(s: &State, ch: &super::api::Channel) -> El {
    // El modelo del canal; si no eligió, el predeterminado del sistema para voz; y si tampoco hay, el primero disponible.
    let active = |p: &&super::api::Provider| p.enabled && p.active;
    let by_default = || {
        s.settings
            .shown
            .providers
            .iter()
            .filter(active)
            .flat_map(|p| p.models.iter().map(move |m| (p, m)))
            .find(|(_, m)| m.enabled && m.default_for.iter().any(|x| x == "tts"))
    };
    let first = || {
        s.settings
            .shown
            .providers
            .iter()
            .filter(active)
            .flat_map(|p| p.models.iter().map(move |m| (p, m)))
            .find(|(p, m)| {
                m.enabled
                    && m.model_type == "tts"
                    && matches!(
                        p.id.as_str(),
                        "gemini" | "openai" | "groq" | "kitten" | "hiveagents" | "elevenlabs"
                    )
            })
    };
    let explicit = ch.voice.get("tts_model_id").map(String::as_str).unwrap_or("");
    if explicit == "none" {
        return col();
    }
    let found = if explicit.is_empty() {
        by_default().or_else(first)
    } else {
        s.settings
            .shown
            .providers
            .iter()
            .filter(active)
            .flat_map(|p| p.models.iter().map(move |m| (p, m)))
            .find(|(_, m)| m.id == explicit)
    };
    let (provider, chosen) = found.map_or(("", ""), |(p, m)| (p.id.as_str(), m.id.as_str()));
    let has_voices = matches!(
        provider,
        "gemini" | "openai" | "groq" | "kitten" | "hiveagents" | "elevenlabs"
    );
    if !has_voices {
        return col();
    }
    let Some(listed) = tts_voices(s, provider, chosen) else {
        return button(
            crate::i18n::t("settings.channels.voice_load"),
            format!("chan/{}/voice-load", ch.id),
            th::glass_strong(),
            |s: &mut State| s.settings.dispatch(Action::ChannelVoices),
        );
    };
    let mut options: Vec<(String, String)> =
        vec![(String::new(), crate::i18n::t("settings.channels.voice_auto").to_string())];
    options.extend(listed);
    voice_select(s, ch, crate::i18n::t("settings.channels.voice_voice"), "tts_voice_id", options)
}

fn channel_voice(s: &State, ch: &super::api::Channel) -> El {
    let mut c = col().w_full().gap(10.0).child(
        text(crate::i18n::t("settings.channels.voice_title"))
            .font(type_::LABEL)
            .color(th::foreground()),
    );
    let rows: [(&str, &'static str, &str); 4] = [
        ("stt", "stt_model_id", "settings.channels.voice_stt"),
        ("tts", "tts_model_id", "settings.channels.voice_tts"),
        ("vision", "vision_model_id", "settings.channels.voice_vision"),
        ("image", "image_model_id", "settings.channels.voice_image"),
    ];
    for (purpose, key, label) in rows {
        let mut options: Vec<(String, String)> = vec![
            (String::new(), crate::i18n::t("settings.channels.voice_system").to_string()),
            ("none".into(), crate::i18n::t("settings.channels.voice_none").to_string()),
        ];
        options.extend(voice_models(s, purpose));
        c = c.child(voice_select(s, ch, crate::i18n::t(label), key, options));
        if purpose == "tts" {
            c = c.child(channel_tts_voice(s, ch));
        }
    }
    let reply = vec![
        (String::new(), crate::i18n::t("settings.channels.reply_voice").to_string()),
        ("always".into(), crate::i18n::t("settings.channels.reply_always").to_string()),
        ("off".into(), crate::i18n::t("settings.channels.reply_off").to_string()),
    ];
    c.child(voice_select(
        s,
        ch,
        crate::i18n::t("settings.channels.voice_reply"),
        "voice_reply",
        reply,
    ))
}

/// La configuración de un canal: activarlo, los datos que pide su tipo y, en WhatsApp por QR, vincular con QR.
fn channel_config(s: &State, ch: &super::api::Channel, inner_width: f32) -> El {
    let accent = th::amber();
    let id = ch.id.clone();
    let active = ch.enabled && ch.active;
    let toggle_id = id.clone();
    let mut c = col()
        .w_full()
        .gap(10.0)
        .py(8.0)
        .border(1.0, th::border_subtle())
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text(if ch.status.is_empty() {
                        crate::i18n::t("common.no_status").to_string()
                    } else {
                        ch.status.clone()
                    })
                    .font(TextStyle::new(11.0, 400.0).mono())
                    .color(th::muted_foreground())
                    .grow(1.0),
                )
                .child(switch(
                    format!("chan/{id}/toggle"),
                    active,
                    move |s: &mut State| {
                        s.settings.dispatch(Action::ToggleChannel {
                            id: toggle_id.clone(),
                            active: !active,
                        })
                    },
                )),
        );
    if let Some(reason) = &ch.error {
        c = c.child(
            text(reason.clone())
                .font(type_::LABEL)
                .color(th::red())
                .wrap(),
        );
    }
    // El QR va primero: debajo de los campos quedaba fuera de pantalla y parecía que no pasaba nada.
    if ch.kind == "whatsapp_qr" {
        let wa = s
            .settings
            .shown
            .whatsapp
            .as_ref()
            .filter(|w| w.channel == ch.id);
        let waiting = wa.is_some_and(|w| matches!(w.status.as_str(), "starting" | "qr"));
        let wid = ch.id.clone();
        c = c.child(wa_risk(&format!("chan/{}/wa_risk", ch.id)));
        c = c.child(button(
            if waiting {
                crate::i18n::t("settings.channels.waiting_scan")
            } else {
                crate::i18n::t("settings.channels.link_qr")
            },
            format!("chan/{}/link", ch.id),
            accent.alpha(0.5),
            move |s: &mut State| {
                s.settings
                    .dispatch(Action::LinkWhatsApp { id: wid.clone() })
            },
        ));
        if let Some(w) = wa {
            let dim = th::muted_foreground();
            let side = inner_width.clamp(0.0, 240.0);
            c = match (w.status.as_str(), &w.qr) {
                ("qr", Some(_)) => c
                    .child(
                        rune::el()
                            .key(format!("chan/{}/qr", ch.id))
                            .size(side, side)
                            .radius(6.0)
                            .pixels_fit(&s.settings.qr_pixels, rune::SurfaceFit::Fit),
                    )
                    .child(
                        text(crate::i18n::t("settings.channels.qr_help"))
                            .font(type_::LABEL)
                            .color(dim)
                            .wrap(),
                    ),
                ("starting", _) => c.child(
                    text(crate::i18n::t("settings.channels.qr_generating"))
                        .font(type_::LABEL)
                        .color(dim),
                ),
                ("connected", _) => c.child(
                    text(crate::i18n::t("settings.channels.wa_linked"))
                        .font(type_::LABEL)
                        .color(th::green()),
                ),
                ("error", _) => c.child(
                    text(match &w.reason {
                        Some(reason) => crate::i18n::tf(
                            "settings.channels.link_failed_reason",
                            &[("reason", reason)],
                        ),
                        None => crate::i18n::t("settings.channels.link_failed").to_string(),
                    })
                    .font(type_::LABEL)
                    .color(dim)
                    .wrap(),
                ),
                ("timeout", _) => c.child(
                    text(crate::i18n::t("settings.channels.qr_expired"))
                        .font(type_::LABEL)
                        .color(dim),
                ),
                _ => c,
            };
        }
    }
    if ch.kind == "whatsapp_qr" {
        let (self_only, groups) = (ch.wa_self_only, ch.wa_groups);
        let (id_a, id_b, id_c) = (id.clone(), id.clone(), id.clone());
        let option = |label: &'static str, key: String, on: bool, press: Box<dyn Fn(&mut State)>| {
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text(crate::i18n::t(label))
                        .font(type_::LABEL)
                        .color(th::muted_foreground())
                        .wrap()
                        .grow(1.0),
                )
                .child(switch(key, on, press))
        };
        c = c
            .child(option(
                "settings.channels.wa_self_only",
                format!("chan/{id}/wa_self"),
                self_only,
                Box::new(move |s: &mut State| {
                    s.settings.dispatch(Action::WaOptions {
                        id: id_a.clone(),
                        self_only: !self_only,
                        groups,
                    })
                }),
            ))
            .child(option(
                "settings.channels.wa_groups",
                format!("chan/{id}/wa_groups"),
                groups,
                Box::new(move |s: &mut State| {
                    s.settings.dispatch(Action::WaOptions {
                        id: id_b.clone(),
                        self_only,
                        groups: !groups,
                    })
                }),
            ));
        if ch.status == "connected" {
            c = c.child(button(
                crate::i18n::t("settings.channels.wa_unlink"),
                format!("chan/{id}/wa_unlink"),
                th::red().alpha(0.5),
                move |s: &mut State| {
                    s.settings
                        .dispatch(Action::UnlinkWhatsApp { id: id_c.clone() })
                },
            ));
        }
    }
    // Voz e imágenes: solo con el canal ya configurado (se guardan sobre su configuración) y en los canales con API oficial.
    if ch.is_configured && !ch.kind.is_empty() {
        c = c.child(channel_voice(s, ch));
    }
    let fields = super::channel_fields(&ch.kind);
    for f in fields {
        let temp = super::blank(f.secret);
        let edit = s
            .settings
            .channel_fields
            .get(&id)
            .and_then(|all| all.get(f.key))
            .unwrap_or(&temp);
        let (pick_id, pick_key, secret) = (id.clone(), f.key, f.secret);
        c = c.child(channel_field(
            edit,
            format!("chan/{id}/field/{}", f.key),
            crate::i18n::t(f.hint),
            move |s: &mut State| {
                s.settings
                    .channel_fields
                    .entry(pick_id.clone())
                    .or_default()
                    .entry(pick_key)
                    .or_insert_with(|| super::blank(secret))
            },
        ));
    }
    if !fields.is_empty() {
        let save_id = id.clone();
        c = c
            .child(
                text(crate::i18n::t("settings.channels.secret_note"))
                    .font(type_::LABEL)
                    .color(th::muted_foreground())
                    .wrap(),
            )
            .child(button(
                crate::i18n::t("settings.channels.save_reconnect"),
                format!("chan/{id}/save"),
                accent.alpha(0.5),
                move |s: &mut State| {
                    s.settings.dispatch(Action::SaveChannelConfig {
                        id: save_id.clone(),
                    })
                },
            ));
    }
    if ch.kind == "whatsapp" {
        c = c.child(
            text(crate::i18n::tf(
                "settings.channels.webhook_help",
                &[("id", &id.to_string())],
            ))
            .font(type_::LABEL)
            .color(th::muted_foreground())
            .wrap(),
        );
    }
    c
}

/// Lo que la persona debe saber antes de usar WhatsApp por QR: decide ella, informada.
fn wa_risk(key: &str) -> El {
    rune::el().key(key.to_string()).w_full().child(
        text(crate::i18n::t("settings.channels.wa_risk"))
            .font(type_::LABEL)
            .color(th::amber())
            .wrap(),
    )
}

/// Formulario «Nuevo canal»: el tipo y los datos que pide ese tipo.
fn add_channel(s: &State) -> El {
    let accent = th::amber();
    let chosen = s.settings.add_kind.as_deref();
    let mut kinds = row().w_full().gap(6.0).flex_wrap();
    for (kind, label) in super::CHANNEL_KINDS {
        kinds = kinds.child(pill(
            label.to_string(),
            format!("chan/add/{kind}"),
            chosen == Some(kind),
            move |s: &mut State| {
                s.settings.add_kind = if s.settings.add_kind.as_deref() == Some(kind) {
                    None
                } else {
                    Some(kind.to_string())
                };
                // Lo escrito era de otro tipo (y puede ser un secreto): no se queda en el formulario.
                s.settings.add_fields.clear();
            },
        ));
    }
    let mut c = cardx()
        .w_full()
        .padding(18.0)
        .gap(10.0)
        .child(
            text(crate::i18n::t("settings.channels.new_caps"))
                .font(mono(10.5, 2.0))
                .color(th::blue()),
        )
        .child(kinds);
    if let Some(kind) = chosen {
        if kind == "whatsapp_qr" {
            c = c.child(wa_risk("chan/add/wa_risk"));
        }
        for f in super::channel_fields(kind) {
            let temp = super::blank(f.secret);
            let edit = s.settings.add_fields.get(f.key).unwrap_or(&temp);
            let (pick_key, secret) = (f.key, f.secret);
            c = c.child(channel_field(
                edit,
                format!("chan/add/field/{}", f.key),
                crate::i18n::t(f.hint),
                move |s: &mut State| {
                    s.settings
                        .add_fields
                        .entry(pick_key)
                        .or_insert_with(|| super::blank(secret))
                },
            ));
        }
        c = c.child(button(
            crate::i18n::t("settings.channels.create"),
            "chan/add/create".into(),
            accent.alpha(0.5),
            |s: &mut State| s.settings.dispatch(Action::CreateChannel),
        ));
    }
    c
}

// ─── Herramientas, Skills y MCP ──────────────────────────────────────────────

/// Texto del buscador en minúsculas; vacío = todo.
fn needle(s: &State) -> String {
    s.settings.filter.text.trim().to_lowercase()
}

fn search_box(s: &State, hint: &str) -> El {
    row()
        .w(260.0)
        .max_w((s.content_width() - 2.0 * settings_margin(s)).max(0.0))
        .shrink()
        .child(field(
            &s.settings.filter,
            "set/filter".into(),
            hint,
            |s: &mut State| &mut s.settings.filter,
        ))
}

/// Las categorías distintas (en orden alfabético) con cuántos elementos tiene cada una.
fn categories<'a>(items: impl Iterator<Item = &'a str>) -> Vec<(String, usize)> {
    let mut map: std::collections::BTreeMap<String, usize> = Default::default();
    for c in items.filter(|c| !c.is_empty()) {
        *map.entry(c.to_string()).or_default() += 1;
    }
    map.into_iter().collect()
}

fn category_pills(
    prefix: &'static str,
    total: usize,
    cats: &[(String, usize)],
    current: Option<&str>,
    set: fn(&mut State, Option<String>),
) -> El {
    let mut r = row().w_full().gap(8.0).flex_wrap().child(pill(
        crate::i18n::tf("settings.all_count", &[("total", &total.to_string())]),
        format!("{prefix}/cat/all"),
        current.is_none(),
        move |s: &mut State| set(s, None),
    ));
    for (c, n) in cats.iter().take(14) {
        let cc = c.clone();
        r = r.child(pill(
            format!("{c} ({n})"),
            format!("{prefix}/cat/{c}"),
            current == Some(c.as_str()),
            move |s: &mut State| set(s, Some(cc.clone())),
        ));
    }
    r
}

fn tools(s: &State) -> El {
    let q = needle(s);
    let all = &s.settings.shown.tools;
    let cats = categories(all.iter().map(|t| t.category.as_str()));
    let cat = s.settings.tool_cat.as_deref();
    let hits: Vec<_> = all
        .iter()
        .filter(|x| cat.is_none_or(|c| x.category == c))
        .filter(|x| {
            q.is_empty()
                || [&x.name, &x.description, &x.category]
                    .iter()
                    .any(|f| f.to_lowercase().contains(&q))
        })
        .collect();
    let mut g = grid();
    for x in hits.iter().take(MAX_ROWS) {
        let id = x.id.clone();
        let active = x.active && x.enabled;
        let title = if x.name.is_empty() { &x.id } else { &x.name };
        g =
            g.child(
                cardx()
                    .key(format!("tool/{}", x.id))
                    .w(CARD_W.min(s.content_width() - 2.0 * settings_margin(s)))
                    .min_w(CARD_W.min(s.content_width() - 2.0 * settings_margin(s)))
        .max_w(CARD_MAX_W)
                    .grow(1.0)
                    .padding(18.0)
                    .gap(12.0)
                    .border(
                        1.0,
                        if active {
                            th::blue().alpha(0.22)
                        } else {
                            th::border_subtle()
                        },
                    )
                    .child(
                        row()
                            .w_full()
                            .justify_between()
                            .center_y()
                            .child(
                                row()
                                    .size(34.0, 34.0)
                                    .radius(17.0)
                                    .center()
                                    .fill(th::blue().alpha(if active { 0.15 } else { 0.05 }))
                                    .border(1.0, th::blue().alpha(0.25))
                                    .child(rune::icon(&icons::WRENCH, 15.0).color(if active {
                                        th::blue()
                                    } else {
                                        th::muted_foreground()
                                    })),
                            )
                            .child(switch(
                                format!("tool/{}/toggle", x.id),
                                active,
                                move |s: &mut State| {
                                    s.settings.dispatch(Action::ToggleTool {
                                        id: id.clone(),
                                        active: !active,
                                    })
                                },
                            )),
                    )
                    .child(
                        text(title.to_uppercase())
                            .font(TextStyle::new(15.0, 800.0))
                            .color(if active {
                                th::foreground()
                            } else {
                                th::muted_foreground()
                            })
                            .wrap(),
                    )
                    .child(
                        text(short(&x.description, 96))
                            .font(TextStyle::new(11.5, 400.0).lh(17.0))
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
                                    .child(
                                        text(crate::i18n::t("common.type_caps"))
                                            .font(mono(8.5, 1.2))
                                            .color(th::text_muted()),
                                    )
                                    .child(
                                        text(if x.category.is_empty() {
                                            "—".to_string()
                                        } else {
                                            x.category.clone()
                                        })
                                        .font(TextStyle::new(12.0, 600.0).mono())
                                        .color(th::foreground()),
                                    ),
                            )
                            .child(
                                row()
                                    .gap(6.0)
                                    .items_end()
                                    .child(
                                        text(crate::i18n::t("common.status_caps"))
                                            .font(mono(8.5, 1.2))
                                            .color(th::text_muted()),
                                    )
                                    .child(
                                        text(if !active {
                                            "INACTIVE"
                                        } else if x.runtime_available == Some(false) {
                                            crate::i18n::t("common.configured_f_caps")
                                        } else {
                                            "ACTIVE"
                                        })
                                        .font(mono(10.0, 0.8))
                                        .color(if active { th::blue() } else { th::text_muted() }),
                                    ),
                            ),
                    ),
            );
    }
    col()
        .w_full()
        .gap(20.0)
        .child(header(
            crate::i18n::t("settings.tools.eyebrow"),
            crate::i18n::t("settings.tools.pre"),
            crate::i18n::t("settings.tools.accent"),
            crate::i18n::t("settings.tools.sub"),
            Some(refresh_button(s, crate::i18n::t("common.refresh"))),
        ))
        .child(
            row()
                .w_full()
                .gap(10.0)
                .flex_wrap()
                .justify_between()
                .center_y()
                .child(
                    row()
                        .shrink()
                        .flex_wrap()
                        .gap(10.0)
                        .center_y()
                        .child(
                            text(crate::i18n::t("settings.tools.title_caps"))
                                .font(TextStyle::new(15.0, 800.0).tracking(2.4))
                                .color(th::foreground()),
                        )
                        .child(chip(
                            &crate::i18n::tf(
                                "settings.tools.in_catalog",
                                &[("count", &all.len().to_string())],
                            ),
                            th::muted_foreground(),
                        )),
                )
                .child(search_box(s, crate::i18n::t("settings.tools.search"))),
        )
        .child(category_pills("tool", all.len(), &cats, cat, |s, c| {
            s.settings.tool_cat = c
        }))
        .child(
            text(crate::i18n::tf(
                "settings.tools.shown",
                &[
                    ("shown", &hits.len().min(MAX_ROWS).to_string()),
                    ("total", &hits.len().to_string()),
                    (
                        "more",
                        if hits.len() > MAX_ROWS {
                            crate::i18n::t("settings.tools.refine")
                        } else {
                            ""
                        },
                    ),
                ],
            ))
            .font(type_::LABEL)
            .color(th::muted_foreground()),
        )
        .child(g)
}

fn skills(s: &State) -> El {
    let q = needle(s);
    let all = &s.settings.shown.skills;
    let cats = categories(all.iter().map(|k| k.category.as_str()));
    let cat = s.settings.skill_cat.as_deref();
    let hits: Vec<_> = all
        .iter()
        .filter(|x| cat.is_none_or(|c| x.category == c))
        .filter(|x| {
            q.is_empty()
                || x.name.to_lowercase().contains(&q)
                || x.description.to_lowercase().contains(&q)
        })
        .collect();
    let on = all.iter().filter(|k| k.active).count();
    let mut g = grid();
    for x in hits.iter().take(MAX_ROWS) {
        let (id, active) = (x.id.clone(), x.active);
        let title = if x.name.is_empty() { &x.id } else { &x.name };
        let mut tags = row().gap(6.0).flex_wrap();
        if !x.version.is_empty() {
            tags = tags.child(chip(&format!("v{}", x.version), th::amber()));
        }
        if x.tool_count() > 0 {
            tags = tags.child(chip(&format!("{} tools", x.tool_count()), th::cyan()));
        }
        if x.trigger_count() > 0 {
            tags = tags.child(chip(
                &format!("{} triggers", x.trigger_count()),
                th::purple(),
            ));
        }
        g = g.child(
            cardx()
                .key(format!("skill/{}", x.id))
                .w(CARD_W.min(s.content_width() - 2.0 * settings_margin(s)))
                .min_w(CARD_W.min(s.content_width() - 2.0 * settings_margin(s)))
        .max_w(CARD_MAX_W)
                .grow(1.0)
                .padding(18.0)
                .gap(12.0)
                .border(
                    1.0,
                    if active {
                        th::blue().alpha(0.22)
                    } else {
                        th::border_subtle()
                    },
                )
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(
                            row()
                                .gap(6.0)
                                .center_y()
                                .px(10.0)
                                .py(3.0)
                                .radius(10.0)
                                .border(1.0, th::border_base())
                                .child(rune::el().size(5.0, 5.0).radius(2.5).fill(th::blue()))
                                .child(
                                    text(if x.category.is_empty() {
                                        "SKILL".to_string()
                                    } else {
                                        x.category.to_uppercase()
                                    })
                                    .font(mono(9.0, 1.0))
                                    .color(th::muted_foreground()),
                                ),
                        )
                        .child(switch(
                            format!("skill/{}/toggle", x.id),
                            active,
                            move |s: &mut State| {
                                s.settings.dispatch(Action::ToggleSkill {
                                    id: id.clone(),
                                    active: !active,
                                })
                            },
                        )),
                )
                .child(
                    row()
                        .gap(12.0)
                        .child(icon_box(&icons::ZAP, th::blue(), 44.0))
                        .child(
                            col()
                                .gap(4.0)
                                .grow(1.0)
                                .min_w(0.0)
                                .child(
                                    text(title.to_uppercase())
                                        .font(TextStyle::new(14.0, 800.0))
                                        .color(if active {
                                            th::foreground()
                                        } else {
                                            th::muted_foreground()
                                        })
                                        .wrap(),
                                )
                                .child(
                                    text(short(&x.description, 90))
                                        .font(TextStyle::new(11.0, 400.0).lh(16.0))
                                        .color(th::muted_foreground())
                                        .wrap(),
                                ),
                        ),
                )
                .child(col().w_full().h(1.0).fill(th::border_subtle()))
                .child(tags),
        );
    }
    col()
        .w_full()
        .gap(20.0)
        .child(header(
            crate::i18n::t("settings.skills.eyebrow"),
            crate::i18n::t("settings.skills.pre"),
            crate::i18n::t("settings.skills.accent"),
            crate::i18n::t("settings.skills.sub"),
            Some(refresh_button(s, crate::i18n::t("common.refresh"))),
        ))
        .child(
            row()
                .w_full()
                .gap(10.0)
                .flex_wrap()
                .justify_between()
                .center_y()
                .child(
                    row()
                        .shrink()
                        .flex_wrap()
                        .gap(10.0)
                        .center_y()
                        .child(
                            text(crate::i18n::t("settings.skills.title_caps"))
                                .font(TextStyle::new(15.0, 800.0).tracking(2.4))
                                .color(th::blue()),
                        )
                        .child(chip(
                            &crate::i18n::tf(
                                "settings.skills.active_count",
                                &[("count", &on.to_string())],
                            ),
                            th::blue(),
                        ))
                        .child(chip(
                            &crate::i18n::tf(
                                "settings.skills.total",
                                &[("count", &all.len().to_string())],
                            ),
                            th::muted_foreground(),
                        )),
                )
                .child(search_box(s, crate::i18n::t("settings.skills.search"))),
        )
        .child(category_pills("skill", all.len(), &cats, cat, |s, c| {
            s.settings.skill_cat = c
        }))
        .child(
            text(crate::i18n::tf(
                "settings.skills.shown",
                &[
                    ("shown", &hits.len().min(MAX_ROWS).to_string()),
                    ("total", &hits.len().to_string()),
                    (
                        "more",
                        if hits.len() > MAX_ROWS {
                            crate::i18n::t("settings.tools.refine")
                        } else {
                            ""
                        },
                    ),
                ],
            ))
            .font(type_::LABEL)
            .color(th::muted_foreground()),
        )
        .child(g)
}

/// Servidores MCP: solo lectura (el estado cambia solo mientras conectan; «Actualizar» lo vuelve a leer).
fn mcp(s: &State) -> El {
    let q = needle(s);
    let hits: Vec<_> = s
        .settings
        .shown
        .mcp
        .iter()
        .filter(|m| {
            q.is_empty() || m.name.to_lowercase().contains(&q) || m.id.to_lowercase().contains(&q)
        })
        .collect();
    let mut g = grid();
    for m in &hits {
        let (tone, label) = match m.status.as_str() {
            "connected" => (th::cyan(), "LIVE"),
            "error" | "failed" => (th::red(), "ERROR"),
            "" => (
                th::muted_foreground(),
                crate::i18n::t("common.no_status_caps"),
            ),
            _ => (th::amber(), crate::i18n::t("common.connecting_caps")),
        };
        let tools = m.tool_count().map_or("—".to_string(), |n| {
            format!("{n} {}", if n == 1 { "expuesta" } else { "expuestas" })
        });
        let transport = m.transport();
        g = g.child(
            cardx()
                .key(format!("mcp/{}", m.id))
                .w((CARD_W + 40.0).min(s.content_width() - 2.0 * settings_margin(s)))
                .min_w((CARD_W + 40.0).min(s.content_width() - 2.0 * settings_margin(s)))
                .grow(1.0)
                .clip_rounded(14.0)
                .border(1.0, tone.alpha(0.25))
                .child(
                    row()
                        .w_full()
                        .child(col().w(3.0).h_full().fill(tone))
                        .child(
                            col()
                                .grow(1.0)
                                .padding(18.0)
                                .gap(12.0)
                                .child(
                                    row()
                                        .w_full()
                                        .justify_between()
                                        .center_y()
                                        .child(icon_box(&icons::GLOBE, tone, 36.0))
                                        .child(
                                            row()
                                                .gap(6.0)
                                                .center_y()
                                                .px(10.0)
                                                .py(3.0)
                                                .radius(10.0)
                                                .border(1.0, tone.alpha(0.4))
                                                .child(
                                                    rune::el()
                                                        .size(5.0, 5.0)
                                                        .radius(2.5)
                                                        .fill(tone),
                                                )
                                                .child(
                                                    text(label).font(mono(9.0, 1.0)).color(tone),
                                                ),
                                        ),
                                )
                                .child(
                                    text(if m.name.is_empty() {
                                        m.id.clone()
                                    } else {
                                        m.name.clone()
                                    })
                                    .font(TextStyle::new(15.0, 700.0))
                                    .color(if m.enabled {
                                        th::foreground()
                                    } else {
                                        th::muted_foreground()
                                    }),
                                )
                                .child(
                                    text(short(&m.url(), 46))
                                        .font(TextStyle::new(10.0, 400.0).mono())
                                        .color(th::text_muted()),
                                )
                                .child(
                                    row()
                                        .gap(0.0)
                                        .child(
                                            col()
                                                .gap(2.0)
                                                .pr(14.0)
                                                .child(
                                                    text("TRANSPORT")
                                                        .font(mono(8.0, 1.0))
                                                        .color(th::text_muted()),
                                                )
                                                .child(
                                                    text(if transport.is_empty() {
                                                        "—".into()
                                                    } else {
                                                        transport
                                                    })
                                                    .font(TextStyle::new(12.0, 600.0))
                                                    .color(th::foreground()),
                                                ),
                                        )
                                        .child(col().w(1.0).h(28.0).fill(th::border_subtle()))
                                        .child(
                                            col()
                                                .gap(2.0)
                                                .pl(14.0)
                                                .child(
                                                    text("TOOLS")
                                                        .font(mono(8.0, 1.0))
                                                        .color(th::text_muted()),
                                                )
                                                .child(
                                                    text(tools)
                                                        .font(TextStyle::new(12.0, 600.0))
                                                        .color(th::foreground()),
                                                ),
                                        ),
                                ),
                        ),
                ),
        );
    }
    col()
        .w_full()
        .gap(20.0)
        .child(header(
            crate::i18n::t("settings.mcp.eyebrow"),
            crate::i18n::t("settings.mcp.pre"),
            "MCP",
            crate::i18n::t("settings.mcp.sub"),
            Some(refresh_button(s, crate::i18n::t("common.refresh"))),
        ))
        .child(
            row()
                .w_full()
                .gap(10.0)
                .flex_wrap()
                .justify_between()
                .center_y()
                .child(
                    row()
                        .shrink()
                        .flex_wrap()
                        .gap(12.0)
                        .center_y()
                        .child(icon_box(&icons::NETWORK, th::blue(), 36.0))
                        .child(
                            col()
                                .gap(2.0)
                                .child(
                                    text("MCP ECOSYSTEM")
                                        .font(TextStyle::new(14.0, 800.0).tracking(1.2))
                                        .color(th::foreground()),
                                )
                                .child(
                                    text("Model Context Protocol Servers")
                                        .font(TextStyle::new(10.0, 400.0).mono())
                                        .color(th::text_muted()),
                                ),
                        ),
                )
                .child(search_box(s, crate::i18n::t("settings.mcp.search"))),
        )
        .children(
            (hits.is_empty() && s.settings.shown.extras_loaded).then(|| {
                text(crate::i18n::t("settings.mcp.none"))
                    .font(type_::LABEL)
                    .color(th::muted_foreground())
            }),
        )
        .child(g)
}
