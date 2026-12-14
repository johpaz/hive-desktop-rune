//! Ejecuciones (runs) de los agentes: lista con filtros, estadísticas y detalle de una. Contrato de
//! `packages/hive-ui/src/modules/runs/types.ts` sobre `GET /api/runs`, `/api/runs/stats` y `/api/runs/:id`.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::settings::api::{ApiError, Conn, request};

pub const STATUSES: [&str; 5] = ["running", "completed", "failed", "interrupted", "aborted"];
pub const KINDS: [&str; 5] = ["chat", "worker", "goal", "cron", "project"];
/// Mientras haya una corrida en curso se relee cada tanto (la web: 5 s la lista, 4 s el detalle).
const WHILE_RUNNING: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub id: String,
    pub agent_id: String,
    pub kind: String,
    pub status: String,
    pub iterations_used: u64,
    pub max_iterations: u64,
    pub tokens_used: u64,
    pub goal: Option<String>,
    pub error: Option<String>,
    pub created_at: i64,
    pub duration_ms: u64,
    /// Cuándo terminó (ms), si ya terminó.
    pub finished_at: Option<i64>,
    /// Chat de origen: `discord`, `telegram`, `webchat`…
    pub channel: Option<String>,
    pub turns_used: u64,
    pub thread_id: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trace {
    pub id: String,
    pub agent_name: String,
    pub tool: Option<String>,
    pub input: String,
    pub output: String,
    pub success: bool,
    pub error: Option<String>,
    pub duration_ms: Option<u64>,
    pub tokens: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Task {
    pub id: String,
    pub name: String,
    pub status: String,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Narration {
    pub id: String,
    pub agent_name: String,
    pub label: String,
    pub created_at: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Detail {
    pub run: Run,
    pub acceptance: Vec<String>,
    pub traces: Vec<Trace>,
    pub tasks: Vec<Task>,
    pub narration: Vec<Narration>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub total: u64,
    pub completed: u64,
    pub failed: u64,
    pub tokens: u64,
    pub avg_duration_ms: u64,
}

fn s(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_string()
}
fn opt(v: &Value, k: &str) -> Option<String> {
    v[k].as_str().filter(|x| !x.is_empty()).map(str::to_string)
}

pub fn parse_run(v: &Value) -> Run {
    Run {
        id: s(v, "id"),
        agent_id: s(v, "agentId"),
        kind: s(v, "kind"),
        status: s(v, "status"),
        iterations_used: v["iterationsUsed"].as_u64().unwrap_or(0),
        max_iterations: v["maxIterations"].as_u64().unwrap_or(0),
        tokens_used: v["tokensUsed"].as_u64().unwrap_or(0),
        goal: opt(v, "goal"),
        error: opt(v, "error"),
        created_at: v["createdAt"].as_i64().unwrap_or(0),
        duration_ms: v["durationMs"].as_u64().unwrap_or(0),
        finished_at: v["finishedAt"].as_i64(),
        channel: opt(v, "channel"),
        turns_used: v["turnsUsed"].as_u64().unwrap_or(0),
        thread_id: opt(v, "threadId"),
    }
}

pub fn parse_list(v: &Value) -> (Vec<Run>, Option<i64>) {
    (
        v["runs"]
            .as_array()
            .map(|a| a.iter().map(parse_run).collect())
            .unwrap_or_default(),
        v["nextCursor"].as_i64(),
    )
}

pub fn parse_stats(v: &Value) -> Stats {
    Stats {
        total: v["total"].as_u64().unwrap_or(0),
        completed: v["byStatus"]["completed"].as_u64().unwrap_or(0),
        failed: v["byStatus"]["failed"].as_u64().unwrap_or(0),
        tokens: v["tokens"].as_u64().unwrap_or(0),
        avg_duration_ms: v["avgDurationMs"].as_f64().unwrap_or(0.0) as u64,
    }
}

pub fn parse_detail(v: &Value) -> Detail {
    let list = |k: &str| v[k].as_array().cloned().unwrap_or_default();
    Detail {
        run: parse_run(&v["run"]),
        acceptance: list("acceptance")
            .iter()
            .map(|c| s(c, "description"))
            .collect(),
        traces: list("traces")
            .iter()
            .map(|t| Trace {
                id: s(t, "id"),
                agent_name: s(t, "agentName"),
                tool: opt(t, "tool"),
                input: s(t, "input"),
                output: s(t, "output"),
                success: t["success"].as_bool().unwrap_or(false),
                error: opt(t, "error"),
                duration_ms: t["durationMs"].as_u64(),
                tokens: t["tokens"].as_u64(),
            })
            .collect(),
        tasks: list("tasks")
            .iter()
            .map(|t| Task {
                id: s(t, "id"),
                name: s(t, "name"),
                status: s(t, "status"),
                error: opt(t, "error"),
            })
            .collect(),
        narration: list("narration")
            .iter()
            .map(|n| Narration {
                id: s(n, "id"),
                agent_name: s(n, "agentName"),
                label: s(n, "label"),
                created_at: n["createdAt"].as_i64().unwrap_or(0),
            })
            .collect(),
    }
}

/// «850 ms», «12 s», «3 min 4 s», «1 h 5 min» (igual que `formatDuration` de la web).
pub fn format_duration(ms: u64) -> String {
    if ms < 1000 {
        return format!("{ms} ms");
    }
    let s = (ms as f64 / 1000.0).round() as u64;
    if s < 60 {
        return format!("{s} s");
    }
    let m = s / 60;
    if m < 60 {
        crate::i18n::tf("runs.duration_min_s", &[("m", &m.to_string()), ("s", &(s % 60).to_string())])
    } else {
        crate::i18n::tf("runs.duration_h_min", &[("h", &(m / 60).to_string()), ("m", &(m % 60).to_string())])
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    pub runs: Vec<Run>,
    pub next_cursor: Option<i64>,
    pub stats: Option<Stats>,
    pub loaded: bool,
    pub error: Option<String>,
    pub detail: Option<Detail>,
    pub detail_error: bool,
    pub unauthorized: bool,
}

#[derive(Default)]
pub struct Runs {
    data: Arc<Mutex<Data>>,
    pub shown: Data,
    busy: Arc<AtomicBool>,
    last: Option<Instant>,
    /// Filtros (vacío = todos). Con `fixed_agent` la lista queda atada a un agente (el detalle del agente).
    pub agent: String,
    pub status: String,
    pub kind: String,
    pub fixed_agent: Option<String>,
    pub filters_open: bool,
    pub open_id: Option<String>,
}

fn query(agent: &str, status: &str, kind: &str, cursor: Option<i64>) -> String {
    let mut q = String::from("limit=30");
    for (k, v) in [("agentId", agent), ("status", status), ("kind", kind)] {
        if !v.is_empty() {
            q.push_str(&format!("&{k}={}", crate::chat::urlenc(v)));
        }
    }
    if let Some(c) = cursor {
        q.push_str(&format!("&cursor={c}"));
    }
    q
}

fn fail(d: &mut Data, e: ApiError) {
    d.unauthorized |= e == ApiError::Unauthorized;
    d.error = Some(e.to_string());
}

impl Runs {
    pub fn sync(&mut self) -> bool {
        let now = self.data.lock().unwrap().clone();
        if now == self.shown {
            return false;
        }
        self.shown = now;
        true
    }

    pub fn seed(&mut self, d: Data) {
        *self.data.lock().unwrap() = d.clone();
        self.shown = d;
    }

    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::SeqCst)
    }

    fn effective_agent(&self) -> String {
        self.fixed_agent
            .clone()
            .unwrap_or_else(|| self.agent.clone())
    }

    /// Relee la lista y las estadísticas con los filtros de ahora.
    pub fn refresh(&mut self, conn: &Conn) {
        if self.busy.swap(true, Ordering::SeqCst) {
            return;
        }
        self.last = Some(Instant::now());
        let (agent, status, kind) = (
            self.effective_agent(),
            self.status.clone(),
            self.kind.clone(),
        );
        let (conn, data, busy) = (conn.clone(), self.data.clone(), self.busy.clone());
        std::thread::spawn(move || {
            let list = request(
                &conn,
                "GET",
                &format!("/api/runs?{}", query(&agent, &status, &kind, None)),
                None,
            );
            let stats_path = if agent.is_empty() {
                "/api/runs/stats".to_string()
            } else {
                format!("/api/runs/stats?agentId={}", crate::chat::urlenc(&agent))
            };
            let stats = request(&conn, "GET", &stats_path, None);
            let mut d = data.lock().unwrap();
            d.loaded = true;
            match list {
                Ok(v) => {
                    let (runs, next) = parse_list(&v);
                    d.runs = runs;
                    d.next_cursor = next;
                    d.error = None;
                }
                Err(e) => fail(&mut d, e),
            }
            if let Ok(v) = stats {
                d.stats = Some(parse_stats(&v));
            }
            drop(d);
            busy.store(false, Ordering::SeqCst);
        });
    }

    pub fn load_more(&mut self, conn: &Conn) {
        let Some(cursor) = self.shown.next_cursor else {
            return;
        };
        if self.busy.swap(true, Ordering::SeqCst) {
            return;
        }
        let (agent, status, kind) = (
            self.effective_agent(),
            self.status.clone(),
            self.kind.clone(),
        );
        let (conn, data, busy) = (conn.clone(), self.data.clone(), self.busy.clone());
        std::thread::spawn(move || {
            let r = request(
                &conn,
                "GET",
                &format!("/api/runs?{}", query(&agent, &status, &kind, Some(cursor))),
                None,
            );
            let mut d = data.lock().unwrap();
            match r {
                Ok(v) => {
                    let (runs, next) = parse_list(&v);
                    d.runs.extend(runs);
                    d.next_cursor = next;
                }
                Err(e) => fail(&mut d, e),
            }
            drop(d);
            busy.store(false, Ordering::SeqCst);
        });
    }

    /// Abre (o cierra, si ya estaba abierta) una corrida y lee su detalle.
    pub fn toggle(&mut self, conn: &Conn, id: &str) {
        if self.open_id.as_deref() == Some(id) {
            self.open_id = None;
            return;
        }
        self.open_id = Some(id.to_string());
        {
            let mut d = self.data.lock().unwrap();
            d.detail = None;
            d.detail_error = false;
        }
        self.shown.detail = None;
        self.read_detail(conn, id);
    }

    fn read_detail(&self, conn: &Conn, id: &str) {
        let (conn, data, id) = (conn.clone(), self.data.clone(), id.to_string());
        std::thread::spawn(move || {
            let r = request(
                &conn,
                "GET",
                &format!("/api/runs/{}", crate::chat::urlenc(&id)),
                None,
            );
            let mut d = data.lock().unwrap();
            match r {
                Ok(v) => {
                    let det = parse_detail(&v);
                    // Una respuesta tardía de otra corrida no pisa la que se mira.
                    if det.run.id == id {
                        d.detail = Some(det);
                        d.detail_error = false;
                    }
                }
                Err(_) => d.detail_error = true,
            }
        });
    }

    /// Con corridas en curso, vuelve a leer cada pocos segundos; devuelve si lanzó una lectura.
    pub fn tick(&mut self, conn: Option<&Conn>) -> bool {
        let Some(conn) = conn else { return false };
        let running = self.shown.runs.iter().any(|r| r.status == "running");
        if running && !self.is_busy() && self.last.is_none_or(|t| t.elapsed() >= WHILE_RUNNING) {
            self.refresh(conn);
            if let Some(id) = self.open_id.clone() {
                self.read_detail(conn, &id);
            }
            return true;
        }
        false
    }

    pub fn set_filter(
        &mut self,
        conn: &Conn,
        status: Option<&str>,
        kind: Option<&str>,
        agent: Option<&str>,
    ) {
        if let Some(v) = status {
            self.status = v.into();
        }
        if let Some(v) = kind {
            self.kind = v.into();
        }
        if let Some(v) = agent {
            self.agent = v.into();
        }
        self.open_id = None;
        // La lectura en curso (si hay) devolvería datos del filtro anterior: se espera a que termine y se vuelve a pedir.
        let t = Instant::now();
        while self.busy.load(Ordering::SeqCst) && t.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(2));
        }
        self.refresh(conn);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::fake_http;
    use serde_json::json;

    fn run_json(id: &str, status: &str) -> Value {
        json!({"id": id, "threadId": "t", "agentId": "a1", "channel": null, "kind": "chat", "status": status, "iterationsUsed": 3, "maxIterations": 10,
               "turnsUsed": 1, "tokensUsed": 120, "maxTokens": null, "goal": "Hacer algo", "error": null, "createdAt": 1790000000000i64, "updatedAt": 1, "finishedAt": null, "durationMs": 65000})
    }

    #[test]
    fn durations_read_like_the_webs() {
        assert_eq!(format_duration(850), "850 ms");
        assert_eq!(format_duration(12_000), "12 s");
        assert_eq!(format_duration(65_000), "1 min 5 s");
        assert_eq!(format_duration(3_900_000), "1 h 5 min");
    }

    #[test]
    fn the_list_stats_and_detail_are_parsed() {
        let (runs, next) =
            parse_list(&json!({"runs": [run_json("r1", "running")], "nextCursor": 5}));
        assert_eq!(
            (runs[0].tokens_used, runs[0].duration_ms, next),
            (120, 65000, Some(5))
        );
        let st = parse_stats(
            &json!({"total": 4, "byStatus": {"completed": 3, "failed": 1}, "tokens": 900, "avgDurationMs": 2500.4}),
        );
        assert_eq!(
            (st.total, st.completed, st.failed, st.avg_duration_ms),
            (4, 3, 1, 2500)
        );
        let d = parse_detail(
            &json!({"run": run_json("r1", "failed"), "acceptance": [{"id": "1", "description": "Debe existir"}],
            "traces": [{"id": "x", "agentName": "Bee", "tool": "web_search", "input": "q", "output": "o", "success": true, "error": null, "durationMs": 10, "tokens": null}],
            "tasks": [{"id": "k", "name": "paso", "status": "done", "progress": 1, "error": null}],
            "narration": [{"id": "n", "kind": "k", "status": "s", "agentName": "Bee", "label": "empezó", "createdAt": 1}]}),
        );
        assert_eq!(
            (
                d.acceptance.len(),
                d.traces[0].tool.as_deref(),
                d.tasks.len(),
                d.narration[0].label.as_str()
            ),
            (1, Some("web_search"), 1, "empezó")
        );
    }

    #[test]
    fn filters_go_to_the_query_string() {
        assert_eq!(query("", "", "", None), "limit=30");
        assert_eq!(
            query("a b", "failed", "cron", Some(9)),
            "limit=30&agentId=a%20b&status=failed&kind=cron&cursor=9"
        );
    }

    #[test]
    fn refresh_reads_list_and_stats_with_the_agent_fixed() {
        let (port, server) = fake_http(
            |m, p, _, _| match (m, p) {
                ("GET", "/api/runs?limit=30&agentId=a1") => (
                    200,
                    json!({"runs": [run_json("r1", "completed")], "nextCursor": null}),
                ),
                ("GET", "/api/runs/stats?agentId=a1") => (
                    200,
                    json!({"total": 1, "byStatus": {"completed": 1}, "tokens": 5, "avgDurationMs": 10}),
                ),
                _ => (404, json!({})),
            },
            2,
        );
        let mut r = Runs::default();
        r.fixed_agent = Some("a1".into());
        r.refresh(&Conn {
            base: format!("http://127.0.0.1:{port}"),
            token: None,
        });
        let t = Instant::now();
        while !r.sync() && t.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(r.shown.runs.len(), 1);
        assert_eq!(r.shown.stats.as_ref().unwrap().total, 1);
        server.join().unwrap();
    }
}
