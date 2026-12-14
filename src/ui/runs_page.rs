//! Página de Ejecuciones: estadísticas, filtros, la lista y el detalle de cada corrida (`RunsPanel` / `RunDetail` de hive-ui).
//! También se incrusta en el detalle de un agente (`panel(s, true)`), atada a ese agente.

use crate::ui::Tap;
use crate::ui::text;
use rune::tok::{TextStyle, type_};
use rune::{Color, El, col, row};

use super::{icons, theme as th};
use crate::State;
use crate::i18n::{t, tf};
use crate::runs::{KINDS, Run, STATUSES, format_duration};
use crate::settings::view::{cardx, chip, header, pill};

fn status_tone(status: &str) -> Color {
    match status {
        "running" => th::blue(),
        "completed" => th::green(),
        "failed" => th::red(),
        "interrupted" => th::amber(),
        _ => th::muted_foreground(),
    }
}

fn agent_name(s: &State, id: &str) -> String {
    s.settings
        .shown
        .agents
        .iter()
        .find(|a| a.id == id)
        .map(|a| a.name.clone())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| id.to_string())
}

fn stat(key: &str, label: &str, value: String) -> El {
    cardx()
        .key(key.to_string())
        .grow(1.0)
        .w(0.0)
        .padding(10.0)
        .gap(4.0)
        .child(
            text(label.to_string())
                .font(type_::LABEL)
                .color(th::muted_foreground()),
        )
        .child(
            text(value)
                .font(TextStyle::new(22.0, 700.0))
                .color(th::foreground()),
        )
}

/// «Hoy, 13:53», «Ayer, 09:05» o «9 nov 2026, 08:00»; con `seconds`, también los segundos.
fn clock(ms: i64, seconds: bool) -> String {
    use chrono::{Datelike, Local, TimeZone};
    let Some(at) = Local.timestamp_millis_opt(ms).single() else {
        return "—".into();
    };
    let time = if seconds {
        at.format("%H:%M:%S").to_string()
    } else {
        at.format("%H:%M").to_string()
    };
    let today = Local::now().date_naive();
    let day = at.date_naive();
    if day == today {
        format!("{}, {time}", t("runs.when.today"))
    } else if today.pred_opt() == Some(day) {
        format!("{}, {time}", t("runs.when.yesterday"))
    } else {
        let month = crate::system::MONTHS[at.month0() as usize];
        format!("{} {month} {}, {time}", at.day(), at.year())
    }
}

fn when(ms: i64) -> String {
    clock(ms, false)
}

/// Una pareja «etiqueta · valor» de la cuadrícula de detalles.
fn fact(label: &str, value: String) -> El {
    col()
        .w(170.0)
        .gap(2.0)
        .child(
            text(t(label))
                .font(TextStyle::new(11.0, 600.0))
                .color(th::muted_foreground()),
        )
        .child(
            text(value)
                .font(type_::LABEL)
                .color(th::foreground())
                .wrap(),
        )
}

fn short_id(id: &str) -> String {
    id.chars().take(8).collect()
}

fn filter_row(label: &str, pills: Vec<El>) -> El {
    row()
        .w_full()
        .gap(8.0)
        .center_y()
        .flex_wrap()
        .child(
            text(label.to_string())
                .font(type_::LABEL)
                .color(th::muted_foreground()),
        )
        .children(pills)
}

fn with_conn(s: &mut State, f: impl FnOnce(&mut crate::runs::Runs, &crate::settings::api::Conn)) {
    if let Some(c) = s.settings.conn.clone() {
        f(&mut s.runs, &c);
    }
}

fn detail_view(s: &State, run: &Run) -> El {
    let d = &s.runs.shown;
    let mut c = col()
        .w_full()
        .gap(14.0)
        .padding(14.0)
        .key(format!("runs/detail/{}", run.id));
    let Some(det) = d.detail.as_ref().filter(|x| x.run.id == run.id) else {
        return c.child(
            text(t(if d.detail_error {
                "runs.detail.loadError"
            } else {
                "runs.loading"
            }))
            .font(type_::LABEL)
            .color(if d.detail_error {
                th::red()
            } else {
                th::muted_foreground()
            }),
        );
    };
    let title = |k: &str| {
        text(t(k))
            .font(TextStyle::new(13.0, 700.0))
            .color(th::foreground())
    };
    let body = |v: String| {
        text(v)
            .font(type_::LABEL)
            .color(th::muted_foreground())
            .wrap()
    };
    let r = &det.run;
    let ok = det.traces.iter().filter(|x| x.success).count();
    let mut facts = row().w_full().gap(14.0).flex_wrap();
    facts = facts
        .child(fact("runs.detail.started", clock(r.created_at, true)))
        .child(fact(
            "runs.detail.finished",
            r.finished_at
                .map(|f| clock(f, true))
                .unwrap_or_else(|| t("runs.detail.running").to_string()),
        ))
        .child(fact("runs.detail.duration", format_duration(r.duration_ms)))
        .child(fact("runs.detail.agent", agent_name(s, &r.agent_id)))
        .child(fact("runs.detail.kind", t(&format!("runs.kind.{}", r.kind)).to_string()));
    if let Some(ch) = &r.channel {
        facts = facts.child(fact("runs.detail.channel", ch.clone()));
    }
    facts = facts
        .child(fact(
            "runs.detail.iterations",
            format!("{}/{}", r.iterations_used, r.max_iterations),
        ))
        .child(fact("runs.detail.turns", r.turns_used.to_string()))
        .child(fact("runs.detail.tokens", r.tokens_used.to_string()));
    if !det.traces.is_empty() {
        facts = facts.child(fact(
            "runs.detail.summary",
            tf(
                "runs.detail.toolsOk",
                &[
                    ("ok", &ok.to_string()),
                    ("fail", &(det.traces.len() - ok).to_string()),
                ],
            ),
        ));
    }
    if let Some(th_id) = &r.thread_id {
        facts = facts.child(fact("runs.detail.thread", th_id.clone()));
    }
    facts = facts.child(fact("runs.detail.id", short_id(&r.id)));
    c = c.child(
        col()
            .gap(8.0)
            .child(title("runs.detail.facts"))
            .child(facts),
    );
    if let Some(g) = &det.run.goal {
        c = c.child(
            col()
                .gap(4.0)
                .child(title("runs.detail.goal"))
                .child(body(g.clone())),
        );
    }
    if let Some(e) = &det.run.error {
        c = c.child(
            col()
                .gap(4.0)
                .child(
                    text(t("runs.detail.error"))
                        .font(TextStyle::new(13.0, 700.0))
                        .color(th::red()),
                )
                .child(
                    text(e.clone())
                        .font(TextStyle::new(11.5, 400.0).mono())
                        .color(th::red())
                        .wrap(),
                ),
        );
    }
    if !det.acceptance.is_empty() {
        let mut l = col().gap(2.0).child(title("runs.detail.acceptance"));
        for a in &det.acceptance {
            l = l.child(body(format!("• {a}")));
        }
        c = c.child(l);
    }
    let mut tools = col().gap(8.0).child(
        text(tf(
            "runs.detail.tools",
            &[("count", &det.traces.len().to_string())],
        ))
        .font(TextStyle::new(13.0, 700.0))
        .color(th::foreground()),
    );
    if det.traces.is_empty() {
        tools = tools.child(body(t("runs.detail.noTools").to_string()));
    }
    for tr in &det.traces {
        let meta = [
            Some(tr.agent_name.clone()),
            tr.duration_ms.map(format_duration),
            tr.tokens.map(|n| format!("{n} tok")),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
        let mut item = col()
            .key(format!("runs/trace/{}", tr.id))
            .w_full()
            .padding(10.0)
            .gap(4.0)
            .radius(8.0)
            .border(1.0, th::border_subtle())
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .flex_wrap()
                    .child(
                        text(tr.tool.clone().unwrap_or_else(|| "—".into()))
                            .font(TextStyle::new(12.0, 600.0).mono())
                            .color(th::foreground()),
                    )
                    .child(chip(
                        &t(if tr.success {
                            "runs.detail.ok"
                        } else {
                            "runs.detail.failed"
                        })
                        .to_uppercase(),
                        if tr.success { th::green() } else { th::red() },
                    ))
                    .child(
                        text(meta)
                            .font(TextStyle::new(11.0, 400.0))
                            .color(th::muted_foreground()),
                    ),
            );
        if !tr.input.is_empty() {
            item = item.child(body(format!("→ {}", tr.input)));
        }
        if let Some(out) = tr
            .error
            .clone()
            .or_else(|| Some(tr.output.clone()).filter(|o| !o.is_empty()))
        {
            item = item.child(
                text(format!("← {out}"))
                    .font(type_::LABEL)
                    .color(if tr.error.is_some() {
                        th::red()
                    } else {
                        th::muted_foreground()
                    })
                    .wrap(),
            );
        }
        tools = tools.child(item);
    }
    c = c.child(tools);
    if !det.tasks.is_empty() {
        let mut l = col().gap(4.0).child(title("runs.detail.tasks"));
        for k in &det.tasks {
            l = l.child(
                col()
                    .w_full()
                    .gap(4.0)
                    .child(row().child(chip(&k.status.to_uppercase(), th::muted_foreground())))
                    .child(body(k.name.clone()))
                    .children(
                        k.error
                            .clone()
                            .map(|e| text(e).font(type_::LABEL).color(th::red()).wrap()),
                    ),
            );
        }
        c = c.child(l);
    }
    if !det.narration.is_empty() {
        let mut l = col().gap(2.0).child(title("runs.detail.timeline"));
        for n in &det.narration {
            l = l.child(body(format!(
                "{} · {} · {}",
                clock(n.created_at, true),
                n.agent_name,
                n.label
            )));
        }
        c = c.child(l);
    }
    c
}

fn run_card(s: &State, r: &Run) -> El {
    let open = s.runs.open_id.as_deref() == Some(r.id.as_str());
    let id = r.id.clone();
    let compact = s.content_width() < 760.0;
    let meta = text(format!(
        "{} · {} · {} · {}{}",
        when(r.created_at),
        format_duration(r.duration_ms),
        tf("runs.tok", &[("count", &r.tokens_used.to_string())]),
        tf(
            "runs.it",
            &[
                ("used", &r.iterations_used.to_string()),
                ("max", &r.max_iterations.to_string())
            ]
        ),
        r.channel
            .as_ref()
            .map(|c| format!(" · {c}"))
            .unwrap_or_default(),
    ))
    .font(TextStyle::new(11.0, 400.0))
    .color(th::muted_foreground());
    let status = chip(
        &t(&format!("runs.status.{}", r.status)).to_uppercase(),
        status_tone(&r.status),
    );
    let agent = text(agent_name(s, &r.agent_id))
        .font(TextStyle::new(13.0, 600.0))
        .color(th::foreground());
    let kind = text(t(&format!("runs.kind.{}", r.kind)))
        .font(type_::LABEL)
        .color(th::muted_foreground());
    let arrow = rune::icon(
        if open {
            &icons::CHEVRON_UP
        } else {
            &icons::CHEVRON_DOWN
        },
        14.0,
    )
    .color(th::muted_foreground());
    let head = (if compact {
        col()
            .gap(6.0)
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(status)
                    .child(kind)
                    .child(col().grow(1.0))
                    .child(arrow),
            )
            .child(agent)
            .child(meta)
    } else {
        row()
            .gap(12.0)
            .center_y()
            .flex_wrap()
            .child(status)
            .child(agent)
            .child(kind)
            .child(col().grow(1.0))
            .child(meta)
            .child(arrow)
    })
    .key(format!("runs/card/{}", r.id))
    .w_full()
    .padding(12.0)
    .tap(move |s: &mut State| with_conn(s, |r, c| r.toggle(c, &id)));
    let mut card = cardx().w_full().child(head);
    if open {
        card = card.child(detail_view(s, r));
    }
    card
}

fn filters(s: &State, fixed: bool) -> El {
    let mut c = col().w_full().gap(12.0);
    if !fixed {
        let mut agents = vec![pill(
            t("runs.filters.allAgents").to_string(),
            "runs/agent/all".into(),
            s.runs.agent.is_empty(),
            |s: &mut State| with_conn(s, |r, c| r.set_filter(c, None, None, Some(""))),
        )];
        for a in &s.settings.shown.agents {
            let id = a.id.clone();
            agents.push(
                pill(
                    agent_name(s, &a.id),
                    format!("runs/agent/{}", a.id),
                    s.runs.agent == a.id,
                    move |s: &mut State| {
                        with_conn(s, |r, c| r.set_filter(c, None, None, Some(&id)))
                    },
                )
                .max_w((s.content_width() - 56.0).max(0.0)),
            );
        }
        c = c.child(filter_row(t("runs.filters.agent"), agents));
    }
    let mut statuses = vec![pill(
        t("runs.filters.allStatuses").to_string(),
        "runs/status/all".into(),
        s.runs.status.is_empty(),
        |s: &mut State| with_conn(s, |r, c| r.set_filter(c, Some(""), None, None)),
    )];
    for st in STATUSES {
        statuses.push(pill(
            t(&format!("runs.status.{st}")).to_string(),
            format!("runs/status/{st}"),
            s.runs.status == st,
            move |s: &mut State| with_conn(s, |r, c| r.set_filter(c, Some(st), None, None)),
        ));
    }
    let mut kinds = vec![pill(
        t("runs.filters.allKinds").to_string(),
        "runs/kind/all".into(),
        s.runs.kind.is_empty(),
        |s: &mut State| with_conn(s, |r, c| r.set_filter(c, None, Some(""), None)),
    )];
    for k in KINDS {
        kinds.push(pill(
            t(&format!("runs.kind.{k}")).to_string(),
            format!("runs/kind/{k}"),
            s.runs.kind == k,
            move |s: &mut State| with_conn(s, |r, c| r.set_filter(c, None, Some(k), None)),
        ));
    }
    c.child(filter_row(t("runs.filters.status"), statuses))
        .child(filter_row(t("runs.filters.kind"), kinds))
}

/// Estadísticas + filtros + lista. Con `fixed` queda atada al agente del detalle (sin filtro de agente).
pub fn panel(s: &State, fixed: bool) -> El {
    let d = &s.runs.shown;
    let mut c = col().w_full().gap(14.0);
    if let Some(st) = &d.stats {
        c = c.child(
            (if s.content_width() < 580.0 {
                col()
            } else {
                row()
            })
            .w_full()
            .gap(10.0)
            .child(
                row()
                    .grow(1.0)
                    .gap(10.0)
                    .child(stat(
                        "runs/stat/total",
                        t("runs.stats.total"),
                        st.total.to_string(),
                    ))
                    .child(stat(
                        "runs/stat/completed",
                        t("runs.stats.completed"),
                        st.completed.to_string(),
                    )),
            )
            .child(
                row()
                    .grow(1.0)
                    .gap(10.0)
                    .child(stat(
                        "runs/stat/failed",
                        t("runs.stats.failed"),
                        st.failed.to_string(),
                    ))
                    .child(stat(
                        "runs/stat/avg",
                        t("runs.stats.avgDuration"),
                        if st.avg_duration_ms > 0 {
                            format_duration(st.avg_duration_ms)
                        } else {
                            "—".into()
                        },
                    )),
            ),
        );
    }
    let compact = s.content_width() < 760.0 || s.win.1 < 500.0;
    if compact {
        let mut active = Vec::new();
        if !fixed && !s.runs.agent.is_empty() {
            active.push(agent_name(s, &s.runs.agent));
        }
        if !s.runs.status.is_empty() {
            active.push(t(&format!("runs.status.{}", s.runs.status)).to_owned());
        }
        if !s.runs.kind.is_empty() {
            active.push(t(&format!("runs.kind.{}", s.runs.kind)).to_owned());
        }
        c = c.child(
            row()
                .key("runs/filters")
                .w_full()
                .center_y()
                .gap(8.0)
                .padding(10.0)
                .radius(10.0)
                .fill(th::glass_strong())
                .child(
                    text(t("runs.filters.title"))
                        .font(type_::BODY)
                        .color(th::foreground()),
                )
                .child(
                    text(active.join(" · "))
                        .grow(1.0)
                        .font(type_::LABEL)
                        .color(th::blue()),
                )
                .child(
                    rune::icon(
                        if s.runs.filters_open {
                            &icons::CHEVRON_UP
                        } else {
                            &icons::CHEVRON_DOWN
                        },
                        14.0,
                    )
                    .color(th::foreground()),
                )
                .tap(|s: &mut State| s.runs.filters_open = !s.runs.filters_open),
        );
    }
    if !compact || s.runs.filters_open {
        c = c.child(filters(s, fixed));
    }
    c = c.child(super::work_pages::refresh_row(
        "runs/refresh",
        &t("runs.refresh"),
        s.runs.is_busy(),
        |s: &mut State| with_conn(s, |r, c| r.refresh(c)),
    ));
    if let Some(e) = &d.error {
        c = c.child(
            text(format!("{} {e}", t("runs.loadError")))
                .font(type_::LABEL)
                .color(th::red())
                .wrap()
                .key("runs/error"),
        );
    } else if d.loaded && d.runs.is_empty() {
        c = c.child(super::work_pages::empty(&t("runs.empty")));
    } else if !d.loaded {
        c = c.child(super::work_pages::empty(&t("runs.loading")));
    }
    for r in &d.runs {
        c = c.child(run_card(s, r));
    }
    if d.next_cursor.is_some() {
        c = c.child(super::work_pages::refresh_row(
            "runs/more",
            &t("runs.loadMore"),
            false,
            |s: &mut State| with_conn(s, |r, c| r.load_more(c)),
        ));
    }
    c
}

pub fn view(s: &State) -> El {
    let short = s.win.1 < 500.0;
    let heading = if short || s.content_width() < 360.0 {
        let title = text(t("runs.title"))
            .font(TextStyle::new(26.0, 800.0))
            .color(th::foreground());
        col()
            .w_full()
            .gap(6.0)
            .child(title)
            .children((!short).then(|| {
                text(t("runs.subtitle"))
                    .font(type_::BODY)
                    .color(th::muted_foreground())
            }))
    } else {
        header(
            &t("nav.runs").to_uppercase(),
            t("runs.title"),
            "",
            t("runs.subtitle"),
            None,
        )
    };
    super::work_pages::page(
        col()
            .w_full()
            .gap(if short { 10.0 } else { 22.0 })
            .child(heading)
            .child(panel(s, false)),
    )
}

/// Un recuadro con el título «Ejecuciones del agente» y la lista atada a ese agente (para el detalle del agente).
pub fn agent_section(s: &State) -> El {
    cardx()
        .key("agents/runs")
        .w_full()
        .padding(if s.content_width() < 420.0 {
            12.0
        } else {
            22.0
        })
        .gap(14.0)
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(rune::icon(&icons::ACTIVITY, 16.0).color(th::muted_foreground()))
                .child(
                    text(t("runs.agent_runs"))
                        .font(TextStyle::new(16.0, 600.0))
                        .color(th::foreground()),
                ),
        )
        .child(panel(s, true))
}

/// Abre el detalle de un agente: la lista de ejecuciones queda atada a él y se lee.
pub fn bind_agent(s: &mut State, agent_id: &str) {
    s.runs.fixed_agent = Some(agent_id.to_string());
    s.runs.open_id = None;
    with_conn(s, |r, c| r.refresh(c));
}
