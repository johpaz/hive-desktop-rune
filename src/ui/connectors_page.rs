//! Página de Conectores: tarjetas con logo, estado, conectar / desconectar y la confirmación de las tools.
//! Datos y flujo OAuth en `crate::connectors`; la referencia es `ConnectorsPage` / `ConnectorCard` de hive-ui.

use crate::ui::Tap;
use crate::ui::text;
use rune::tok::{TextStyle, type_};
use rune::{Color, El, col, row};
use std::collections::HashMap;

use super::{icons, theme as th};
use crate::State;
use crate::connectors::{CONFIRM_MODES, Confirm, Connector, StatusFilter};
use crate::i18n::{t, tn};
use crate::settings::view::{button, chip, field, header, pill};

/// Logos de los servicios (ver `assets/connectors/ATTRIBUTION.md`), por id del catálogo. Sin logo, la tarjeta usa la inicial.
const LOGOS: &[(&str, &[u8])] = &[
    (
        "ahrefs",
        include_bytes!("../../assets/connectors/ahrefs.png"),
    ),
    (
        "airtable",
        include_bytes!("../../assets/connectors/airtable.png"),
    ),
    (
        "amplitude",
        include_bytes!("../../assets/connectors/amplitude.png"),
    ),
    (
        "apollo",
        include_bytes!("../../assets/connectors/apollo.png"),
    ),
    (
        "atlassian",
        include_bytes!("../../assets/connectors/atlassian.png"),
    ),
    ("attio", include_bytes!("../../assets/connectors/attio.png")),
    (
        "basecamp",
        include_bytes!("../../assets/connectors/basecamp.png"),
    ),
    ("bitly", include_bytes!("../../assets/connectors/bitly.png")),
    ("brevo", include_bytes!("../../assets/connectors/brevo.png")),
    (
        "buffer",
        include_bytes!("../../assets/connectors/buffer.png"),
    ),
    (
        "buildkite",
        include_bytes!("../../assets/connectors/buildkite.png"),
    ),
    (
        "calcom",
        include_bytes!("../../assets/connectors/calcom.png"),
    ),
    ("canva", include_bytes!("../../assets/connectors/canva.png")),
    (
        "clickup",
        include_bytes!("../../assets/connectors/clickup.png"),
    ),
    ("close", include_bytes!("../../assets/connectors/close.png")),
    (
        "cloudflare",
        include_bytes!("../../assets/connectors/cloudflare.png"),
    ),
    (
        "cloudinary",
        include_bytes!("../../assets/connectors/cloudinary.png"),
    ),
    (
        "contentful",
        include_bytes!("../../assets/connectors/contentful.png"),
    ),
    (
        "context7",
        include_bytes!("../../assets/connectors/context7.png"),
    ),
    ("craft", include_bytes!("../../assets/connectors/craft.png")),
    (
        "fathom",
        include_bytes!("../../assets/connectors/fathom.png"),
    ),
    (
        "fireflies",
        include_bytes!("../../assets/connectors/fireflies.png"),
    ),
    (
        "gitlab",
        include_bytes!("../../assets/connectors/gitlab.png"),
    ),
    (
        "gocardless",
        include_bytes!("../../assets/connectors/gocardless.png"),
    ),
    (
        "google-calendar",
        include_bytes!("../../assets/connectors/google-calendar.png"),
    ),
    (
        "google-drive",
        include_bytes!("../../assets/connectors/google-drive.png"),
    ),
    (
        "google-gmail",
        include_bytes!("../../assets/connectors/google-gmail.png"),
    ),
    (
        "grafana",
        include_bytes!("../../assets/connectors/grafana.png"),
    ),
    (
        "granola",
        include_bytes!("../../assets/connectors/granola.png"),
    ),
    ("guru", include_bytes!("../../assets/connectors/guru.png")),
    ("hex", include_bytes!("../../assets/connectors/hex.png")),
    (
        "heygen",
        include_bytes!("../../assets/connectors/heygen.png"),
    ),
    (
        "honeycomb",
        include_bytes!("../../assets/connectors/honeycomb.png"),
    ),
    (
        "huggingface",
        include_bytes!("../../assets/connectors/huggingface.png"),
    ),
    (
        "incident-io",
        include_bytes!("../../assets/connectors/incident-io.png"),
    ),
    (
        "intercom",
        include_bytes!("../../assets/connectors/intercom.png"),
    ),
    (
        "jotform",
        include_bytes!("../../assets/connectors/jotform.png"),
    ),
    (
        "klaviyo",
        include_bytes!("../../assets/connectors/klaviyo.png"),
    ),
    (
        "launchdarkly",
        include_bytes!("../../assets/connectors/launchdarkly.png"),
    ),
    (
        "linear",
        include_bytes!("../../assets/connectors/linear.png"),
    ),
    ("lucid", include_bytes!("../../assets/connectors/lucid.png")),
    (
        "mailerlite",
        include_bytes!("../../assets/connectors/mailerlite.png"),
    ),
    ("make", include_bytes!("../../assets/connectors/make.png")),
    (
        "mercado-pago",
        include_bytes!("../../assets/connectors/mercado-pago.png"),
    ),
    (
        "metricool",
        include_bytes!("../../assets/connectors/metricool.png"),
    ),
    ("miro", include_bytes!("../../assets/connectors/miro.png")),
    (
        "mixpanel",
        include_bytes!("../../assets/connectors/mixpanel.png"),
    ),
    (
        "monday",
        include_bytes!("../../assets/connectors/monday.png"),
    ),
    ("neon", include_bytes!("../../assets/connectors/neon.png")),
    (
        "netlify",
        include_bytes!("../../assets/connectors/netlify.png"),
    ),
    (
        "notion",
        include_bytes!("../../assets/connectors/notion.png"),
    ),
    ("otter", include_bytes!("../../assets/connectors/otter.png")),
    (
        "paypal",
        include_bytes!("../../assets/connectors/paypal.png"),
    ),
    ("plaid", include_bytes!("../../assets/connectors/plaid.png")),
    ("plane", include_bytes!("../../assets/connectors/plane.png")),
    (
        "planetscale",
        include_bytes!("../../assets/connectors/planetscale.png"),
    ),
    (
        "posthog",
        include_bytes!("../../assets/connectors/posthog.png"),
    ),
    (
        "postman",
        include_bytes!("../../assets/connectors/postman.png"),
    ),
    (
        "prisma",
        include_bytes!("../../assets/connectors/prisma.png"),
    ),
    ("ramp", include_bytes!("../../assets/connectors/ramp.png")),
    (
        "readai",
        include_bytes!("../../assets/connectors/readai.png"),
    ),
    (
        "sanity",
        include_bytes!("../../assets/connectors/sanity.png"),
    ),
    (
        "semrush",
        include_bytes!("../../assets/connectors/semrush.png"),
    ),
    (
        "sentry",
        include_bytes!("../../assets/connectors/sentry.png"),
    ),
    (
        "square",
        include_bytes!("../../assets/connectors/square.png"),
    ),
    (
        "statsig",
        include_bytes!("../../assets/connectors/statsig.png"),
    ),
    (
        "stripe",
        include_bytes!("../../assets/connectors/stripe.png"),
    ),
    (
        "supabase",
        include_bytes!("../../assets/connectors/supabase.png"),
    ),
    (
        "supermetrics",
        include_bytes!("../../assets/connectors/supermetrics.png"),
    ),
    ("tally", include_bytes!("../../assets/connectors/tally.png")),
    (
        "ticktick",
        include_bytes!("../../assets/connectors/ticktick.png"),
    ),
    ("tldv", include_bytes!("../../assets/connectors/tldv.png")),
    (
        "todoist",
        include_bytes!("../../assets/connectors/todoist.png"),
    ),
    (
        "typeform",
        include_bytes!("../../assets/connectors/typeform.png"),
    ),
    (
        "vercel",
        include_bytes!("../../assets/connectors/vercel.png"),
    ),
    ("vidiq", include_bytes!("../../assets/connectors/vidiq.png")),
    (
        "webflow",
        include_bytes!("../../assets/connectors/webflow.png"),
    ),
    (
        "windsor",
        include_bytes!("../../assets/connectors/windsor.png"),
    ),
    ("wix", include_bytes!("../../assets/connectors/wix.png")),
    (
        "wordpress",
        include_bytes!("../../assets/connectors/wordpress.png"),
    ),
    (
        "zapier",
        include_bytes!("../../assets/connectors/zapier.png"),
    ),
];

/// Decodifica los logos a píxeles de Rune (una sola vez, al arrancar).
pub fn load_logos() -> HashMap<&'static str, rune::Pixels> {
    LOGOS
        .iter()
        .map(|(id, bytes)| (*id, crate::load_png(bytes)))
        .collect()
}

/// El orden de las categorías en pantalla (las desconocidas van al final).
const CATEGORY_ORDER: &[&str] = &[
    "productividad",
    "diseno",
    "desarrollo",
    "datos",
    "ventas",
    "reuniones",
    "soporte",
    "finanzas",
    "automatizacion",
    "google",
];

fn group_by_category<'a>(
    list: impl IntoIterator<Item = &'a Connector>,
) -> Vec<(String, Vec<&'a Connector>)> {
    let mut groups: Vec<(String, Vec<&Connector>)> = Vec::new();
    for c in list {
        match groups.iter_mut().find(|(k, _)| *k == c.category) {
            Some((_, v)) => v.push(c),
            None => groups.push((c.category.clone(), vec![c])),
        }
    }
    let rank = |c: &str| {
        CATEGORY_ORDER
            .iter()
            .position(|x| *x == c)
            .unwrap_or(CATEGORY_ORDER.len())
    };
    groups.sort_by_key(|(k, _)| rank(k));
    groups
}

fn category_label(category: &str) -> String {
    let key = format!("connectors.categories.{category}");
    if crate::i18n::has(&key) {
        t(&key).to_string()
    } else {
        category.to_string()
    }
}

fn status_tone(status: &str) -> Color {
    match status {
        "connected" => th::green(),
        "needs_auth" | "error" => th::amber(),
        _ => th::muted_foreground(),
    }
}

fn logo(s: &State, c: &Connector) -> El {
    let frame = row()
        .size(40.0, 40.0)
        .radius(10.0)
        .center()
        .fill(Color::WHITE);
    match s.connector_logos.get(c.id.as_str()) {
        Some(px) => frame.child(
            rune::el()
                .size(28.0, 28.0)
                .pixels_fit(px, rune::SurfaceFit::Fit),
        ),
        None => frame.child(
            text(
                c.name
                    .chars()
                    .next()
                    .unwrap_or('?')
                    .to_uppercase()
                    .to_string(),
            )
            .font(TextStyle::new(18.0, 900.0))
            .color(Color::BLACK),
        ),
    }
}

fn small_button(label: &str, key: String, fill: Color, on: impl Fn(&mut State) + 'static) -> El {
    button(label, key, fill, on)
}

fn card(s: &State, c: &Connector) -> El {
    let d = &s.connectors.shown;
    let busy = d.busy_id.as_deref() == Some(c.id.as_str());
    let locked = d.busy_id.is_some();
    let tone = status_tone(&c.status);
    let id = c.id.clone();
    let mut body = col()
        .key(format!("connector/{}", c.id))
        .w(330.0)
        .max_w((s.content_width() - 56.0).max(0.0))
        .padding(16.0)
        .gap(12.0)
        .radius(14.0)
        .fill(th::card())
        .border(1.0, th::border_subtle());
    let mut head = col().grow(1.0).shrink().gap(4.0).child(
        row()
            .gap(8.0)
            .center_y()
            .flex_wrap()
            .child(
                text(c.name.clone())
                    .font(TextStyle::new(14.0, 700.0))
                    .color(th::foreground()),
            )
            .child(chip(
                &t(&format!("connectors.status.{}", c.status)).to_uppercase(),
                tone,
            )),
    );
    head = head.child(
        text(c.description.clone())
            .font(type_::LABEL)
            .color(th::muted_foreground())
            .wrap(),
    );
    if c.status == "error"
        && let Some(e) = &c.error
    {
        head = head.child(text(e.clone()).font(type_::LABEL).color(th::amber()).wrap());
    }
    body = body.child(row().gap(12.0).child(logo(s, c)).child(head));

    if c.connected() && !c.native {
        let open = s.connectors.expanded.contains(&c.id);
        let toggle_id = c.id.clone();
        body = body.child(
            row()
                .key(format!("connector/{}/tools", c.id))
                .gap(6.0)
                .center_y()
                .child(
                    rune::icon(
                        if open {
                            &icons::CHEVRON_DOWN
                        } else {
                            &icons::CHEVRON_RIGHT
                        },
                        13.0,
                    )
                    .color(th::muted_foreground()),
                )
                .child(
                    text(tn("connectors.tools.count", c.tools_count))
                        .font(type_::LABEL)
                        .color(th::muted_foreground()),
                )
                .tap(move |s: &mut State| {
                    if !s.connectors.expanded.remove(&toggle_id) {
                        s.connectors.expanded.insert(toggle_id.clone());
                    }
                }),
        );
        if open {
            let mut list = col()
                .w_full()
                .gap(4.0)
                .padding(8.0)
                .radius(8.0)
                .fill(th::glass());
            for tool in &c.tools {
                list = list.child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            text(tool.name.clone())
                                .font(TextStyle::new(11.5, 500.0).mono())
                                .color(th::foreground())
                                .grow(1.0),
                        )
                        .child(
                            text(t(if tool.read_only {
                                "connectors.tools.readOnly"
                            } else {
                                "connectors.tools.modifies"
                            }))
                            .font(TextStyle::new(10.0, 400.0))
                            .color(th::muted_foreground()),
                        ),
                );
            }
            body = body.child(list);
        }
        let mut modes = col().w_full().gap(6.0).child(
            row()
                .gap(6.0)
                .center_y()
                .child(rune::icon(&icons::SHIELD, 13.0).color(th::muted_foreground()))
                .child(
                    text(t("connectors.confirm.label"))
                        .font(type_::LABEL)
                        .color(th::muted_foreground()),
                ),
        );
        let mut modes_row = row().w_full().gap(6.0).flex_wrap();
        for m in CONFIRM_MODES {
            let id = c.id.clone();
            modes_row = modes_row.child(
                pill(
                    t(&format!("connectors.confirm.modes.{}", m.code())).to_string(),
                    format!("connector/{}/confirm/{}", c.id, m.code()),
                    c.confirm == m,
                    move |s: &mut State| set_confirm(s, &id, m),
                )
                .max_w((s.content_width() - 88.0).clamp(0.0, 298.0)),
            );
        }
        modes = modes.child(modes_row);
        body = body.child(modes);
    }

    let mut actions = row().w_full().gap(8.0).center_y().flex_wrap();
    if c.native {
        if !c.available {
            actions = actions.child(
                text(t("connectors.native.notConfigured"))
                    .font(type_::LABEL)
                    .color(th::muted_foreground()),
            );
        } else {
            // Google se conecta desde el perfil, como en la web.
            let label = t(if c.connected() {
                "connectors.native.manage"
            } else {
                "connectors.native.connect"
            });
            actions = actions.child(small_button(
                label,
                format!("connector/{}/profile", c.id),
                th::blue_dark(),
                |s: &mut State| {
                    crate::open_screen(s, crate::Screen::Settings);
                    crate::settings::view::select_tab(s, crate::settings::Tab::Profile);
                },
            ));
        }
    } else if busy {
        actions = actions.child(
            text(t(if c.connected() || !d.waiting {
                "connectors.busy.processing"
            } else {
                "connectors.busy.waiting"
            }))
            .font(type_::LABEL)
            .color(th::muted_foreground()),
        );
        if !c.connected() && d.waiting {
            actions = actions.child(small_button(
                t("connectors.disconnect.cancel"),
                format!("connector/{}/cancel", c.id),
                th::glass_strong(),
                |s: &mut State| s.connectors.cancel(),
            ));
        }
    } else if c.connected() {
        if s.connectors.confirm_disconnect.as_deref() == Some(c.id.as_str()) {
            let yes = id.clone();
            actions = actions
                .child(
                    text(t("connectors.disconnect.body"))
                        .font(type_::LABEL)
                        .color(th::muted_foreground())
                        .wrap(),
                )
                .child(small_button(
                    t("connectors.disconnect.confirm"),
                    format!("connector/{}/disconnect-yes", c.id),
                    th::red(),
                    move |s: &mut State| {
                        s.connectors.confirm_disconnect = None;
                        if let Some(conn) = s.settings.conn.clone() {
                            s.connectors.disconnect(&conn, &yes);
                        }
                    },
                ))
                .child(small_button(
                    t("connectors.disconnect.cancel"),
                    format!("connector/{}/disconnect-no", c.id),
                    th::glass_strong(),
                    |s: &mut State| s.connectors.confirm_disconnect = None,
                ));
        } else {
            actions = actions.child(small_button(
                t("connectors.disconnect.confirm"),
                format!("connector/{}/disconnect", c.id),
                th::glass_strong(),
                move |s: &mut State| s.connectors.confirm_disconnect = Some(id.clone()),
            ));
        }
    } else {
        let id = id.clone();
        let fill = if locked {
            th::glass_strong()
        } else {
            th::blue_dark()
        };
        actions = actions.child(small_button(
            t(if c.status == "needs_auth" {
                "connectors.actions.reconnect"
            } else {
                "connectors.actions.connect"
            }),
            format!("connector/{}/connect", c.id),
            fill,
            move |s: &mut State| {
                if s.connectors.shown.busy_id.is_none()
                    && let Some(conn) = s.settings.conn.clone()
                {
                    s.connectors.connect(&conn, &id);
                }
            },
        ));
    }
    if let Some(url) = c.homepage.clone().filter(|u| u.starts_with("https://")) {
        actions = actions.child(
            row()
                .key(format!("connector/{}/more", c.id))
                .child(
                    text(t("connectors.moreInfo"))
                        .font(type_::LABEL)
                        .color(th::muted_foreground()),
                )
                .tap(move |_: &mut State| {
                    let _ = crate::a2ui::images::open_in_browser(&url);
                }),
        );
    }
    body.child(actions)
}

fn set_confirm(s: &mut State, id: &str, mode: Confirm) {
    if let Some(conn) = s.settings.conn.clone() {
        s.connectors.set_confirm(&conn, id, mode);
    }
}

/// El buscador y las dos filas de filtros: por estado y por categoría.
fn filters(s: &State) -> El {
    let c = &s.connectors;
    let all = &c.shown.connectors;
    let on = all.iter().filter(|x| x.connected()).count();
    let mut status = row().w_full().gap(8.0).flex_wrap();
    for (filter, code, label, count) in [
        (StatusFilter::All, "all", "connectors.all", all.len()),
        (StatusFilter::On, "on", "connectors.status.connected", on),
        (
            StatusFilter::Off,
            "off",
            "connectors.status.disconnected",
            all.len() - on,
        ),
    ] {
        status = status.child(pill(
            format!("{} ({count})", t(label)),
            format!("connectors/status/{code}"),
            c.status_filter == filter,
            move |s: &mut State| s.connectors.status_filter = filter,
        ));
    }
    let mut categories = row().w_full().gap(8.0).flex_wrap();
    for (category, _) in group_by_category(all) {
        let active = c.category_filter.as_ref() == Some(&category);
        let label = category_label(&category);
        let key = format!("connectors/category/{category}");
        // Tocar la categoría activa la quita.
        categories = categories.child(pill(label, key, active, move |s: &mut State| {
            s.connectors.category_filter = (!active).then(|| category.clone());
        }));
    }
    col()
        .w_full()
        .gap(12.0)
        .child(
            row()
                .w(360.0)
                .max_w((s.content_width() - 56.0).max(0.0))
                .child(field(
                    &c.query,
                    "connectors/search".into(),
                    t("connectors.search"),
                    |s: &mut State| &mut s.connectors.query,
                )),
        )
        .child(status)
        .child(categories)
}

pub fn view(s: &State) -> El {
    let d = &s.connectors.shown;
    let mut content = col().w_full().gap(22.0).child(header(
        &t("connectors.eyebrow"),
        &t("connectors.title"),
        "",
        &t("connectors.subtitle"),
        Some(super::work_pages::refresh_row(
            "connectors/refresh",
            &t("connectors.refresh"),
            s.connectors.is_busy(),
            |s: &mut State| {
                if let Some(c) = s.settings.conn.clone() {
                    s.connectors.refresh(&c);
                }
            },
        )),
    ));
    if let Some(e) = &d.error {
        content = content.child(text(e.clone()).font(type_::LABEL).color(th::amber()).wrap());
    }
    if let Some(k) = &d.flow_error {
        content = content.child(
            text(t(k))
                .font(type_::LABEL)
                .color(th::red())
                .wrap()
                .key("connectors/flow-error"),
        );
    }
    if let Some(k) = &d.notice {
        content = content.child(
            text(t(k))
                .font(type_::LABEL)
                .color(th::green())
                .wrap()
                .key("connectors/notice"),
        );
    }
    if !d.loaded || d.connectors.is_empty() {
        content = content.child(super::work_pages::empty(&t(if d.loaded {
            "connectors.empty"
        } else {
            "connectors.loading"
        })));
    }
    let visible = s.connectors.visible();
    if !d.connectors.is_empty() {
        content = content.child(filters(s));
        if visible.is_empty() {
            content = content.child(super::work_pages::empty(t("connectors.no_match")));
        }
    }
    for (category, items) in group_by_category(visible) {
        let mut grid = row().w_full().gap(16.0).flex_wrap();
        for c in items {
            grid = grid.child(card(s, c));
        }
        content = content
            .child(
                text(category_label(&category).to_uppercase())
                    .font(type_::LABEL)
                    .color(th::muted_foreground()),
            )
            .child(grid);
    }
    super::work_pages::page(content)
}
