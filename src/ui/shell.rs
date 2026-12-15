//! Marco común de la app, igual que `AppLayout` de la web: barra lateral con la navegación y cabecera
//! con el logo y el estado de la conexión.

use crate::ui::Tap;
use crate::ui::text;
use rune::tok::{radius, type_};
use rune::{Color, El, Icon, col, row};

use super::icons;
use super::theme as th;
use crate::settings::Tab;
use crate::{Screen, State, open_screen};

/// A dónde lleva una entrada de la barra lateral.
#[derive(Clone, Copy, PartialEq)]
enum Target {
    Screen(Screen),
    /// Una pestaña de Ajustes (en la web, Agentes, Canales y Providers son páginas propias).
    Settings(Tab),
}

struct Item {
    key: &'static str,
    label: &'static str,
    icon: &'static Icon,
    target: Target,
}

const ITEMS: &[Item] = &[
    Item {
        key: "nav/dashboard",
        label: "nav.dashboard",
        icon: &icons::DASHBOARD,
        target: Target::Screen(Screen::Dashboard),
    },
    Item {
        key: "nav/chat",
        label: "nav.chat",
        icon: &icons::CHAT,
        target: Target::Screen(Screen::Chat),
    },
    Item {
        key: "nav/live",
        label: "nav.live",
        icon: &icons::LIVE,
        target: Target::Screen(Screen::Live),
    },
    Item {
        key: "nav/agents",
        label: "nav.agents",
        icon: &icons::BOT,
        target: Target::Screen(Screen::Agents),
    },
    Item {
        key: "nav/runs",
        label: "nav.runs",
        icon: &icons::ACTIVITY,
        target: Target::Screen(Screen::Runs),
    },
    Item {
        key: "nav/channels",
        label: "nav.channels",
        icon: &icons::CHAT,
        target: Target::Settings(Tab::Channels),
    },
    Item {
        key: "nav/providers",
        label: "nav.providers",
        icon: &icons::BRAIN,
        target: Target::Settings(Tab::Providers),
    },
    Item {
        key: "nav/connectors",
        label: "nav.connectors",
        icon: &icons::NETWORK,
        target: Target::Screen(Screen::Connectors),
    },
    Item {
        key: "nav/office",
        label: "nav.office",
        icon: &icons::HEXAGON,
        target: Target::Screen(Screen::Office),
    },
    Item {
        key: "nav/panel",
        label: "nav.panel",
        icon: &icons::LAYERS,
        target: Target::Screen(Screen::Panel),
    },
    Item {
        key: "nav/video",
        label: "nav.video",
        icon: &icons::SPARKLES,
        target: Target::Screen(Screen::Video),
    },
    Item {
        key: "nav/meeting",
        label: "nav.meeting",
        icon: &icons::VIDEO,
        target: Target::Screen(Screen::Meeting),
    },
    Item {
        key: "nav/api",
        label: "nav.api",
        icon: &icons::GLOBE,
        target: Target::Screen(Screen::ApiClient),
    },
];

/// El grupo «Cognitivo» de la web.
const COGNITIVE: &[Item] = &[
    Item {
        key: "nav/notes",
        label: "nav.notes",
        icon: &icons::FILE,
        target: Target::Screen(Screen::Notes),
    },
    Item {
        key: "nav/cron",
        label: "nav.cron",
        icon: &icons::CLOCK,
        target: Target::Screen(Screen::Cron),
    },
];

/// «Ajustes» abre las herramientas; queda activo con cualquiera de sus pestañas propias.
const SETTINGS_ITEM: Item = Item {
    key: "nav/settings",
    label: "nav.settings",
    icon: &icons::SLIDERS,
    target: Target::Settings(Tab::Tools),
};

fn is_active(s: &State, item: &Item) -> bool {
    match item.target {
        Target::Screen(sc) => s.screen == sc,
        Target::Settings(tab) if item.key == "nav/settings" => {
            s.screen == Screen::Settings
                && matches!(
                    s.settings.tab,
                    Tab::Tools
                        | Tab::Skills
                        | Tab::Mcp
                        | Tab::Ocr
                        | Tab::Computer
                        | Tab::Ethics
                        | Tab::Profile
                        | Tab::Display
                        | Tab::Updates
                )
                && tab == Tab::Tools
        }
        Target::Settings(tab) => s.screen == Screen::Settings && s.settings.tab == tab,
    }
}

fn go(s: &mut State, target: Target) {
    match target {
        Target::Screen(sc) => open_screen(s, sc),
        Target::Settings(tab) => {
            open_screen(s, Screen::Settings);
            crate::settings::view::select_tab(s, tab);
        }
    }
}

fn nav_item(s: &State, item: &Item, collapsed: bool) -> El {
    let available = match item.target {
        Target::Screen(target) => crate::screen_available(s, target),
        Target::Settings(_) => !crate::chat_only(s),
    };
    let active = is_active(s, item);
    let fg = if active {
        th::blue()
    } else {
        th::sidebar_foreground()
    };
    let target = item.target;
    let mut r = row()
        .key(item.key)
        .gap(12.0)
        .center_y()
        .px(if collapsed { 0.0 } else { 16.0 })
        .h(36.0)
        .radius(10.0)
        .child(rune::icon(item.icon, 16.0).color(fg));
    if collapsed {
        r = r.w(40.0).center();
    } else {
        r = r.w_full().child(
            text(crate::i18n::t(item.label))
                .font(type_::BODY.lh(20.0))
                .color(fg)
                .grow(1.0),
        );
        // La insignia del Panel interactivo: cuántas superficies hay activas.
        let n = s.a2.store.surfaces.len();
        if item.key == "nav/panel" && n > 0 {
            r = r.child(
                row()
                    .size(20.0, 20.0)
                    .radius(10.0)
                    .center()
                    .fill(th::blue_dark())
                    .child(
                        text(n.to_string())
                            .font(type_::LABEL)
                            .color(rune::Color::WHITE),
                    ),
            );
        }
    }
    if active {
        // Resalte de la web: fondo azul muy oscuro, borde azul y un brillo suave.
        r = r
            .fill(th::nav_active_fill())
            .border(1.5, th::blue().alpha(0.6))
            .shadow(0.0, 10.0, th::blue().alpha(0.28));
    }
    if available {
        r.tap(move |s: &mut State| go(s, target))
    } else {
        r.child(text("—").font(type_::LABEL).color(th::muted_foreground()))
    }
}

fn section(label: &str) -> El {
    text(label.to_string())
        .font(type_::LABEL)
        .color(th::muted_foreground())
        .px(16.0)
        .py(4.0)
}

pub fn sidebar(s: &State) -> El {
    let collapsed = s.sidebar_is_collapsed();
    // Todo lo navegable va en una columna con desplazamiento (en ventanas bajas no cabe); «Cerrar sesión» queda fijo al pie.
    let mut c = col().w_full().gap(4.0);
    if !collapsed {
        c = c.child(section(crate::i18n::t("nav.group.navigation")));
    }
    for item in ITEMS {
        c = c.child(nav_item(s, item, collapsed));
    }
    c = c.child(col().h(12.0));
    if !collapsed {
        c = c.child(section(crate::i18n::t("nav.group.cognitive")));
    }
    for item in COGNITIVE {
        c = c.child(nav_item(s, item, collapsed));
    }
    c = c.child(col().h(12.0));
    if !collapsed {
        c = c.child(section(crate::i18n::t("nav.group.system")));
    }
    c = c.child(nav_item(s, &SETTINGS_ITEM, collapsed));
    // Las páginas de Ajustes cuelgan de «Ajustes», como en la web, mientras se está en una de ellas.
    let in_env =
        s.screen == Screen::Settings && !matches!(s.settings.tab, Tab::Providers | Tab::Channels);
    if in_env && !collapsed {
        type NavItem<'a> = (&'a str, &'a str, &'static Icon, Tab);
        type Group<'a> = (&'a str, &'a [NavItem<'a>]);
        let groups: [Group; 3] = [
            (
                "nav.group.environment",
                &[
                    ("nav/tools", "nav.tools", &icons::WRENCH, Tab::Tools),
                    ("nav/mcp", "nav.mcp", &icons::NETWORK, Tab::Mcp),
                    ("nav/skills", "nav.skills", &icons::ZAP, Tab::Skills),
                    ("nav/ocr", "nav.ocr", &icons::FILE_TEXT, Tab::Ocr),
                    (
                        "nav/computer",
                        "nav.computer",
                        &icons::MONITOR_COG,
                        Tab::Computer,
                    ),
                    (
                        "nav/ethics",
                        "nav.ethics",
                        &icons::SHIELD_ALERT,
                        Tab::Ethics,
                    ),
                ],
            ),
            (
                "nav.group.user",
                &[("nav/profile", "nav.profile", &icons::USER, Tab::Profile)],
            ),
            (
                "nav.group.system",
                &[
                    (
                        "nav/display",
                        "nav.display",
                        &icons::MONITOR_COG,
                        Tab::Display,
                    ),
                    ("nav/updates", "nav.updates", &icons::UPDATE, Tab::Updates),
                ],
            ),
        ];
        for (title, items) in groups {
            c = c.child(section(crate::i18n::t(title)));
            for (key, label, icon, tab) in items.iter().copied() {
                let on = s.settings.tab == tab;
                let fg = if on {
                    th::blue()
                } else {
                    th::sidebar_foreground()
                };
                c = c.child(
                    row()
                        .key(key)
                        .gap(10.0)
                        .center_y()
                        .px(28.0)
                        .h(32.0)
                        .radius(8.0)
                        .fill(if on {
                            th::sidebar_accent()
                        } else {
                            th::sidebar().alpha(0.0)
                        })
                        .child(rune::icon(icon, 14.0).color(fg))
                        .child(
                            text(crate::i18n::t(label))
                                .font(type_::BODY.lh(18.0))
                                .color(fg),
                        )
                        .tap(move |s: &mut State| crate::settings::view::select_tab(s, tab)),
                );
            }
        }
    }
    // Cerrar sesión, al pie, solo si hay una sesión con token.
    col()
        .key("sidebar")
        .w(if collapsed {
            th::SIDEBAR_COLLAPSED_W
        } else {
            th::SIDEBAR_W
        })
        .h_full()
        .fill(th::sidebar())
        .border(1.0, th::sidebar_border())
        .padding(8.0)
        .gap(4.0)
        .child(col().h(th::TOPBAR_H - 8.0))
        .child(
            c.scroll(rune::ScrollSpec {
                stick_bottom: false,
            })
            .grow(1.0)
            .min_h(0.0),
        )
        .children(crate::has_session().then(|| {
            row()
                .key("set/sign-out")
                .gap(12.0)
                .center_y()
                .px(if collapsed { 0.0 } else { 16.0 })
                .h(36.0)
                .radius(10.0)
                .w_full()
                .child(rune::icon(&icons::PHONE_OFF, 16.0).color(th::sidebar_foreground()))
                .children((!collapsed).then(|| {
                    text(crate::i18n::t("nav.sign_out"))
                        .font(type_::BODY.lh(20.0))
                        .color(th::sidebar_foreground())
                }))
                .tap(|s: &mut State| crate::sign_out(s))
        }))
}

fn window_controls() -> El {
    let button = |key: &'static str, symbol: El, action: fn(&mut rune::Tx)| {
        let title = crate::i18n::t(key);
        row()
            .key(key)
            .size(34.0, 32.0)
            .center()
            .radius(radius::SM)
            .label(title)
            .help(title)
            .cursor(rune::Cursor::Pointer)
            .hover(if key == "window.close" {
                th::red().alpha(0.25)
            } else {
                th::hover_veil()
            })
            .press(th::press_veil())
            .child(symbol)
            .on_press_tx(move |_: &mut State, tx| action(tx))
    };
    let ink = th::sidebar_foreground();
    row()
        .child(button(
            "window.minimize",
            rune::icon(&icons::MINUS, 16.0).color(ink),
            rune::Tx::minimize,
        ))
        .child(button(
            "window.maximize",
            rune::el().size(11.0, 11.0).radius(2.0).border(1.3, ink),
            rune::Tx::toggle_maximized,
        ))
        .child(button(
            "window.close",
            rune::icon(&icons::X, 16.0).color(ink),
            rune::Tx::close_window,
        ))
}

pub fn topbar(s: &State) -> El {
    let (label, dot) = if s.chat_ready {
        ("WS: connected".to_string(), th::green())
    } else {
        (
            crate::header_line(s),
            if s.shown.chat_error.is_some() {
                th::red()
            } else {
                th::amber()
            },
        )
    };
    let compact = s.content_width() < 480.0;
    row()
        .key("topbar")
        .h(th::TOPBAR_H)
        .w_full()
        .px(if compact { 6.0 } else { 12.0 })
        .gap(if compact { 4.0 } else { 10.0 })
        .center_y()
        .fill(th::sidebar().alpha(0.0))
        .border(1.0, th::border_subtle())
        .child(
            row()
                .key("sidebar/toggle")
                .size(32.0, 32.0)
                .radius(radius::SM)
                .center()
                .child(rune::icon(&icons::PANEL_LEFT, 16.0).color(th::sidebar_foreground()))
                .tap(|s: &mut State| {
                    if s.win.0 < crate::NARROW {
                        s.sidebar_open_narrow = !s.sidebar_open_narrow
                    } else {
                        s.sidebar_collapsed = !s.sidebar_collapsed
                    }
                }),
        )
        .child(
            rune::el()
                .size(24.0, 24.0)
                .pixels_fit(&s.logo, rune::SurfaceFit::Fit),
        )
        .children((!compact).then(|| {
            text("Hive")
                .font(type_::BODY.lh(20.0))
                .color(th::foreground())
                .w(30.0)
                .min_w(30.0)
                .truncate()
        }))
        // El logo de Rust (CC-BY), porque la app está hecha con Rune: negro sobre crema, blanco sobre oscuro.
        .children((!compact).then(|| {
            rune::el().key("topbar/rust").size(20.0, 20.0).pixels_fit(
                if th::is_light() {
                    &s.rust_dark
                } else {
                    &s.rust_light
                },
                rune::SurfaceFit::Fit,
            )
        }))
        .child(col().grow(1.0))
        .child(
            rune::el()
                .size(8.0, 8.0)
                .radius(4.0)
                .fill(dot)
                .help(label.clone()),
        )
        .children((s.content_width() >= 370.0).then(|| {
            text(label.clone())
                .font(type_::LABEL)
                .color(th::muted_foreground())
                .truncate()
                .help(label.clone())
        }))
        .child(
            row()
                .key("theme/toggle")
                .size(32.0, 32.0)
                .radius(radius::SM)
                .center()
                .child(
                    rune::icon(
                        if th::is_light() {
                            &icons::MOON
                        } else {
                            &icons::SUN
                        },
                        16.0,
                    )
                    .color(th::sidebar_foreground()),
                )
                .tap(|_: &mut State| {
                    th::set_light(!th::is_light());
                    th::save();
                }),
        )
        .children(cfg!(target_os = "linux").then(window_controls))
}

/// Pantalla completa: barra lateral a la izquierda y, a la derecha, la cabecera sobre la página.
pub fn frame(s: &State, page: El) -> El {
    let overlay = s.win.0 < crate::NARROW && s.sidebar_open_narrow;
    let nav = if overlay {
        col()
            .w(th::SIDEBAR_COLLAPSED_W)
            .h_full()
            .fill(th::sidebar())
    } else {
        sidebar(s)
    };
    let frame = row()
        .w_full()
        .h_full()
        .fill(th::background())
        .child(nav)
        .child(
            col()
                .grow(1.0)
                .h_full()
                .min_w(0.0)
                .child(topbar(s))
                .child(page),
        );
    // El loader de la abeja cubre toda la app mientras un canal se conecta (o se vincula WhatsApp).
    let panel_busy = s.a2.waiting_since.is_some()
        && matches!(s.screen, crate::Screen::Panel | crate::Screen::Chat);
    let loading = s.settings.shown.loader.clone().or_else(|| {
        s.settings
            .shown
            .whatsapp
            .as_ref()
            .filter(|w| w.status == "starting")
            .map(|_| crate::i18n::t("settings.channels.connecting").to_string())
    })
    .or_else(|| panel_busy.then(|| crate::i18n::t("panel.updating").to_string()))
    .or_else(|| s.video.shown.writing.clone());
    let frame = match loading {
        Some(label) => frame.child(crate::settings::view::bee_loader(&label)),
        None => frame,
    };
    if overlay {
        frame
            .child(
                col()
                    .key("sidebar/dismiss")
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .fill(Color::BLACK.alpha(0.4))
                    .tap(|s: &mut State| s.sidebar_open_narrow = false),
            )
            .child(
                sidebar(s).absolute(0.0, 0.0).child(
                    row()
                        .key("sidebar/close-narrow")
                        .absolute(12.0, 8.0)
                        .size(30.0, 30.0)
                        .radius(6.0)
                        .center()
                        .child(rune::icon(&icons::PANEL_LEFT, 16.0).color(th::foreground()))
                        .tap(|s: &mut State| s.sidebar_open_narrow = false),
                ),
            )
    } else {
        frame
    }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn dashboard_window_controls_fit_across_sidebar_breakpoint() {
    for width in [360.0, 480.0, 640.0, 1079.0, 1080.0, 1440.0] {
        let mut state = State::offline();
        crate::demo_dashboard(&mut state);
        state.win = (width, 640.0);
        let size = state.win;
        let mut rt = rune::Runtime::new(
            state,
            crate::view,
            size,
            rune::Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.reduced_motion = true;
        rt.frame(0.0);
        let elements = rt.elements();
        let mut end = 0.0;
        for key in [
            "theme/toggle",
            "window.minimize",
            "window.maximize",
            "window.close",
        ] {
            let button = elements
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap();
            let [x, y, w, h] = button.rect;
            assert!(
                x >= end
                    && w >= 32.0
                    && h >= 32.0
                    && x + w <= width
                    && y >= 0.0
                    && y + h <= th::TOPBAR_H,
                "{key} at {width}: {:?}",
                button.rect
            );
            end = x + w;
        }
    }
}
