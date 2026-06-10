//! The walking-skeleton WS/HTTP server (§6.2/§6.3).
//!
//! Effects are injected through the [`AgentHost`] port, so this crate stays free of tmux/git/process
//! deps (the `orcd` composition root supplies a tmux-backed host) — preserving the one-way
//! dependency graph (`api → store → engine`). The server boots (reconcile against the live fleet),
//! binds `127.0.0.1`, runs the auth handshake, round-trips idempotent commands, and streams a
//! launched agent's pane output to subscribers via the monotonic-sequence [`TopicLog`] + [`Hub`].

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, Query as AxumQuery, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use tokio::sync::{oneshot, Mutex};
use tokio::task::JoinHandle;

use orc_engine::{fold, EngineCommand, EngineEvent, FleetState};
use orc_protocol::domain::{
    AgentObservation, CommandKind, EventKind, LivenessFact, PromptAnswer, RunId, RunState,
};
use orc_protocol::wire::{
    ClientMessage, Command, CommandOutcome, CommandResult, Delta, QueryKind, QueryResult,
    QueryResultKind, Seq, ServerMessage, Snapshot, Subscribe, Topic, WireError,
};
use orc_store::Db;

use crate::auth::{bind_addr, AuthConfig};
use crate::cursor::TopicLog;
use crate::hub::Hub;
use crate::idempotency::IdempotencyRegistry;

/// The durable topic the walking skeleton streams over.
const TOPIC: &str = "fleet";

/// What an agent run is launched as — the harness and role flow into the spawn event and (in the
/// full Phase-1 port) the adapter argv. The worktree/persona/session-id are resolved supervisor-side.
pub struct LaunchRequest {
    pub run_id: String,
    pub harness: orc_protocol::domain::Harness,
    pub role: orc_protocol::domain::AgentRole,
    pub label: String,
}

/// One agent re-discovered by the boot reconcile sweep — its run id, its tmux pane, and whether the
/// process is dead (rebuilt from durable pane metadata, never from a fresh capture).
pub struct ReconciledAgent {
    pub run: String,
    pub pane: String,
    pub dead: bool,
}

/// The effect port: launching agents, driving them, and observing their panes. Implemented by the
/// composition root (`orcd`) over the tmux supervisor; mockable in tests. The `api` crate drives all
/// supervision through this port and stays free of tmux/git/process dependencies.
pub trait AgentHost: Send + Sync + 'static {
    /// Launch an agent run interactively, returning its tmux pane id.
    fn launch(&self, req: &LaunchRequest) -> Result<String>;
    /// One-step typed observation of a pane (the supervisor resolves the harness from the pane's
    /// identity cache and yields the adapter's `AgentObservation`). `None` if nothing is observable.
    fn observe(&self, pane_id: &str) -> Result<Option<AgentObservation>>;
    /// The raw [`LivenessFact`] for a pane — the supervisor's observation mapped to a fact, or a
    /// `Heartbeat` when nothing decisive is observed. This is the **only** health signal the api
    /// feeds the engine (the supervisor never names a domain-health state).
    fn liveness(&self, pane_id: &str) -> Result<LivenessFact>;
    /// Capture a pane's current visible content.
    fn capture(&self, pane_id: &str) -> Result<String>;
    /// Whether the pane's process is still alive.
    fn is_alive(&self, pane_id: &str) -> Result<bool>;
    /// Deliver a prompt to a running agent (readiness-gated; the supervisor owns the write path).
    fn send_prompt(&self, pane_id: &str, text: &str) -> Result<()>;
    /// Answer a running agent's permission/question prompt with a typed answer.
    fn answer_prompt(&self, pane_id: &str, answer: &PromptAnswer) -> Result<()>;
    /// Auto-respawn a stalled agent **in its existing worktree** (an engine effect): returns the new
    /// pane id. The agent's identity (run/role/harness) and cwd are preserved.
    fn respawn(&self, pane_id: &str) -> Result<String>;
    /// Reap a running agent (the terminal effect of a user `Halt`): tear its pane down.
    fn reap(&self, pane_id: &str) -> Result<()>;
    /// Every agent pane currently in the fleet (run id + pane + dead), rebuilt from durable pane
    /// metadata — the boot reconcile sweep that survives a daemon restart.
    fn reconcile(&self) -> Result<Vec<ReconciledAgent>>;
}

/// Server configuration.
pub struct ServeConfig {
    pub token: String,
    pub db: Db,
    pub version: String,
}

struct Inner {
    db: Db,
    fleet: FleetState,
    /// The run → tmux pane id registry, so a `SendPrompt`/`AnswerPrompt`/`Halt` for a run resolves to
    /// the pane to drive. Populated on launch; the durable-signal rebuild on reconnect is Phase-1 §8.
    panes: HashMap<RunId, String>,
    hub: Hub,
    log: TopicLog,
    idem: IdempotencyRegistry,
}

struct AppState<H: AgentHost> {
    auth: AuthConfig,
    host: H,
    version: String,
    inner: Mutex<Inner>,
}

/// A running server handle; `shutdown` stops it gracefully.
pub struct RunningServer {
    pub addr: SocketAddr,
    shutdown: oneshot::Sender<()>,
    join: JoinHandle<()>,
}

impl RunningServer {
    /// The `ws://` URL for a client to connect with a token.
    pub fn ws_url(&self, token: &str) -> String {
        format!("ws://{}/ws?token={}", self.addr, token)
    }

    pub async fn shutdown(self) {
        let _ = self.shutdown.send(());
        let _ = self.join.await;
    }
}

/// Boot the daemon and bind `127.0.0.1:port` (0 = ephemeral), then serve until shut down. The boot
/// sequence is: migrate (done in `Db::open`) → **reconcile** against the live tmux fleet → **rebuild
/// liveness from durable signals** (pane metadata, never a fresh capture) → **resume** observation of
/// every re-discovered agent exactly once → **replay** any pending write-intents.
pub async fn serve<H: AgentHost>(config: ServeConfig, host: H, port: u16) -> Result<RunningServer> {
    let reconciled = host.reconcile()?;
    // Rebuild the run→pane registry and the fleet liveness from durable pane metadata.
    let mut panes = HashMap::new();
    let mut runs = Vec::new();
    for agent in &reconciled {
        let run = RunId::new(&agent.run);
        panes.insert(run.clone(), agent.pane.clone());
        runs.push((
            run,
            if agent.dead {
                RunState::Dead
            } else {
                RunState::Working
            },
        ));
    }
    let fleet = FleetState::reconciled(runs);

    let state = Arc::new(AppState {
        auth: AuthConfig::new(config.token),
        host,
        version: config.version,
        inner: Mutex::new(Inner {
            db: config.db,
            fleet,
            panes,
            hub: Hub::new(),
            log: TopicLog::new(),
            idem: IdempotencyRegistry::new(),
        }),
    });

    // Resume observation of every re-discovered **live** agent exactly once, and replay any prompts
    // that were journaled but never acked (crash mid-write → delivered once on boot).
    resume_after_boot(&state, &reconciled).await;

    let app = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/ws", get(ws_handler::<H>))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(bind_addr(port)).await?;
    let addr = listener.local_addr()?;
    let (shutdown, rx) = oneshot::channel();
    let join = tokio::spawn(async move {
        let svc = app.into_make_service_with_connect_info::<SocketAddr>();
        let _ = axum::serve(listener, svc)
            .with_graceful_shutdown(async {
                let _ = rx.await;
            })
            .await;
    });
    Ok(RunningServer {
        addr,
        shutdown,
        join,
    })
}

/// Resume supervision after boot: replay any journaled-but-unacked prompts exactly once, then spawn
/// one observation task per re-discovered **live** agent (a dead agent needs no observer; its pane
/// metadata already recorded the death). Each agent's task is independent — one wedged pane can never
/// stall the daemon or another agent.
async fn resume_after_boot<H: AgentHost>(state: &Arc<AppState<H>>, reconciled: &[ReconciledAgent]) {
    // Replay pending write-intents (a crash between journal and ack). The journal id dedups, so a
    // prompt is delivered exactly once across the restart.
    let pending = {
        let inner = state.inner.lock().await;
        inner.db.pending_writes().unwrap_or_default()
    };
    for intent in pending {
        if state.host.send_prompt(&intent.pane, &intent.text).is_ok() {
            let inner = state.inner.lock().await;
            let _ = inner.db.ack_write(&intent.id);
        }
    }
    // Resume observation of each live agent exactly once.
    for agent in reconciled {
        if !agent.dead {
            tokio::spawn(supervise_pane(state.clone(), RunId::new(&agent.run)));
        }
    }
}

async fn ws_handler<H: AgentHost>(
    ws: WebSocketUpgrade,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    AxumQuery(params): AxumQuery<HashMap<String, String>>,
    headers: HeaderMap,
    State(state): State<Arc<AppState<H>>>,
) -> Response {
    let token = params.get("token").map(String::as_str);
    let origin = headers.get("origin").and_then(|v| v.to_str().ok());
    if state.auth.authorize(peer.ip(), token, origin).is_err() {
        return (StatusCode::UNAUTHORIZED, "unauthorized").into_response();
    }
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket<H: AgentHost>(socket: WebSocket, state: Arc<AppState<H>>) {
    // Register a per-client bounded buffer (backpressure) and split the socket.
    let mut rx = {
        let mut inner = state.inner.lock().await;
        inner.hub.connect(256).1
    };
    let (mut sink, mut stream) = socket.split();
    // Everything already delivered to this client (replay watermark for dedup on subscribe).
    let mut delivered_through = Seq::ZERO;

    loop {
        tokio::select! {
            maybe_delta = rx.recv() => {
                match maybe_delta {
                    Some(delta) => {
                        if delta.seq > delivered_through {
                            delivered_through = delta.seq;
                            if send(&mut sink, ServerMessage::Delta(delta)).await.is_err() {
                                break;
                            }
                        }
                    }
                    None => break,
                }
            }
            msg = stream.next() => {
                match msg {
                    Some(Ok(Message::Text(text))) => {
                        if handle_text(&state, &mut sink, &text, &mut delivered_through).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => {} // ignore binary/ping/pong
                    Some(Err(_)) => break,
                }
            }
        }
    }
}

type Sink = futures_util::stream::SplitSink<WebSocket, Message>;

async fn send(sink: &mut Sink, msg: ServerMessage) -> Result<(), axum::Error> {
    let text = serde_json::to_string(&msg).expect("serialize ServerMessage");
    sink.send(Message::Text(text)).await
}

async fn handle_text<H: AgentHost>(
    state: &Arc<AppState<H>>,
    sink: &mut Sink,
    text: &str,
    delivered_through: &mut Seq,
) -> Result<(), axum::Error> {
    match serde_json::from_str::<ClientMessage>(text) {
        Ok(ClientMessage::Command(cmd)) => {
            let resp = handle_command(state, cmd).await;
            send(sink, resp).await
        }
        Ok(ClientMessage::Query(q)) => {
            let agents = state.inner.lock().await.fleet.len() as u32;
            let kind = match q.kind {
                QueryKind::DaemonStatus => QueryResultKind::DaemonStatus {
                    version: state.version.clone(),
                    agents,
                },
            };
            send(
                sink,
                ServerMessage::QueryResult(QueryResult { id: q.id, kind }),
            )
            .await
        }
        Ok(ClientMessage::Subscribe(sub)) => subscribe(state, sink, sub, delivered_through).await,
        Ok(ClientMessage::Unsubscribe(_)) => Ok(()),
        Err(e) => {
            send(
                sink,
                ServerMessage::Error(WireError::BadRequest {
                    detail: e.to_string(),
                }),
            )
            .await
        }
    }
}

/// Snapshot-then-delta: send the current head, replay deltas after the client's cursor, and set the
/// watermark so the live Hub stream does not re-deliver them (no loss, no dup).
async fn subscribe<H: AgentHost>(
    state: &Arc<AppState<H>>,
    sink: &mut Sink,
    sub: Subscribe,
    delivered_through: &mut Seq,
) -> Result<(), axum::Error> {
    let from = sub.from.unwrap_or(Seq::ZERO);
    let (head, replay) = {
        let inner = state.inner.lock().await;
        let head = inner.log.latest();
        let replay: Vec<Delta> = inner
            .log
            .since(from)
            .map(|(seq, event)| Delta {
                topic: sub.topic.clone(),
                seq: *seq,
                event: event.clone(),
            })
            .collect();
        (head, replay)
    };
    send(
        sink,
        ServerMessage::Snapshot(Snapshot {
            topic: sub.topic.clone(),
            seq: head,
        }),
    )
    .await?;
    for delta in replay {
        *delivered_through = delta.seq;
        send(sink, ServerMessage::Delta(delta)).await?;
    }
    if head > *delivered_through {
        *delivered_through = head;
    }
    Ok(())
}

async fn handle_command<H: AgentHost>(state: &Arc<AppState<H>>, cmd: Command) -> ServerMessage {
    let mut inner = state.inner.lock().await;
    if inner.idem.seen(&cmd.idempotency_key).is_some() {
        // Already applied: replay as a duplicate; the effect does not run again.
        return ServerMessage::CommandResult(CommandResult {
            id: cmd.id,
            outcome: CommandOutcome::Duplicate,
        });
    }

    let (outcome, to_stream) = match &cmd.kind {
        CommandKind::Ping { .. } => (CommandOutcome::Applied, None),
        CommandKind::Launch {
            harness,
            role,
            label,
        } => {
            let run_id = RunId::new(format!("run-{}", ulid::Ulid::new()));
            let req = LaunchRequest {
                run_id: run_id.as_str().to_owned(),
                harness: *harness,
                role: *role,
                label: label.clone(),
            };
            match state.host.launch(&req) {
                Ok(pane) => {
                    inner.panes.insert(run_id.clone(), pane);
                    apply_engine(
                        &state.host,
                        &mut inner,
                        EngineEvent::AgentSpawned {
                            run: run_id.clone(),
                            role: *role,
                            harness: *harness,
                        },
                    );
                    (CommandOutcome::Applied, Some(run_id))
                }
                Err(e) => (rejected(e), None),
            }
        }
        CommandKind::SendPrompt { run, text } => match inner.panes.get(run).cloned() {
            Some(pane) => {
                // Write-intent journal: record the prompt *pending* before sending, ack only on
                // success. A crash between journal and ack leaves it pending → replayed once on boot
                // (the idempotency key dedups, so it is never delivered twice).
                let intent = orc_store::WriteIntent {
                    id: cmd.idempotency_key.as_str().to_owned(),
                    run: run.as_str().to_owned(),
                    pane: pane.clone(),
                    text: text.clone(),
                };
                let _ = inner.db.journal_write(&intent);
                match state.host.send_prompt(&pane, text) {
                    Ok(()) => {
                        let _ = inner.db.ack_write(&intent.id);
                        (CommandOutcome::Applied, None)
                    }
                    Err(e) => (rejected(e), None),
                }
            }
            None => (unknown_run(run), None),
        },
        CommandKind::AnswerPrompt { run, answer } => match inner.panes.get(run).cloned() {
            Some(pane) => match state.host.answer_prompt(&pane, answer) {
                Ok(()) => (CommandOutcome::Applied, None),
                Err(e) => (rejected(e), None),
            },
            None => (unknown_run(run), None),
        },
        CommandKind::Halt { run } => {
            if inner.panes.contains_key(run) {
                // Vocabulary triple: Halt (user) → engine `Reap` effect → `AgentReaped` fact.
                apply_engine(
                    &state.host,
                    &mut inner,
                    EngineEvent::HaltRequested { run: run.clone() },
                );
                (CommandOutcome::Applied, None)
            } else {
                (unknown_run(run), None)
            }
        }
    };
    inner.idem.record(&cmd.idempotency_key, outcome.clone());
    drop(inner);

    if let Some(run) = to_stream {
        tokio::spawn(supervise_pane(state.clone(), run));
    }
    ServerMessage::CommandResult(CommandResult {
        id: cmd.id,
        outcome,
    })
}

fn rejected(e: anyhow::Error) -> CommandOutcome {
    CommandOutcome::Rejected {
        reason: e.to_string(),
    }
}

fn unknown_run(run: &RunId) -> CommandOutcome {
    CommandOutcome::Rejected {
        reason: format!("unknown run: {run}"),
    }
}

/// Append an event to the topic log (assigning the monotonic sequence), persist the cursor
/// synchronously, and fan it out to subscribers.
fn publish(inner: &mut Inner, event: EventKind) {
    let seq = inner.log.append(event.clone());
    let _ = inner.db.save_cursor(TOPIC, seq.value());
    inner.hub.broadcast(Delta {
        topic: Topic::Fleet,
        seq,
        event,
    });
}

/// Run an engine event through the pure fold and perform the effects it emits — publishing wire
/// events and executing the engine-internal `Respawn`/`Reap` effects through the port (the api owns
/// no tmux/process effects; it only routes the engine's commands to the host).
fn apply_engine<H: AgentHost>(host: &H, inner: &mut Inner, event: EngineEvent) {
    let (next, commands) = fold(&inner.fleet, event);
    inner.fleet = next;
    for cmd in commands {
        match cmd {
            EngineCommand::Publish(event) => publish(inner, event),
            EngineCommand::Respawn { run } => {
                // Auto-respawn in the existing worktree; track the new pane for this run.
                if let Some(pane) = inner.panes.get(&run).cloned() {
                    if let Ok(new_pane) = host.respawn(&pane) {
                        inner.panes.insert(run, new_pane);
                    }
                }
            }
            EngineCommand::Reap { run } => {
                if let Some(pane) = inner.panes.get(&run).cloned() {
                    let _ = host.reap(&pane);
                }
                inner.panes.remove(&run);
            }
            EngineCommand::Capacity { .. } => {
                // An informational throttle; routing it into the Inbox is the orchestration/UI phase.
            }
        }
    }
}

/// Supervise one agent: stream its output and fold its liveness facts through the `HealthPolicy`
/// until it dies or is reaped. Re-reads the run's current pane each tick so a respawn (which gives the
/// run a new pane) and a reap (which removes it) are both followed correctly.
async fn supervise_pane<H: AgentHost>(state: Arc<AppState<H>>, run_id: RunId) {
    let mut last = String::new();
    let mut ticker = tokio::time::interval(Duration::from_millis(100));
    let start = tokio::time::Instant::now();
    loop {
        ticker.tick().await;
        let now_ms = start.elapsed().as_millis() as u64;
        // The run's current pane (changes across a respawn; gone after a reap).
        let pane = { state.inner.lock().await.panes.get(&run_id).cloned() };
        let Some(pane) = pane else { break };

        // Stream output deltas.
        let frame = state.host.capture(&pane).unwrap_or_default();
        if frame != last && !frame.is_empty() {
            last = frame.clone();
            let mut inner = state.inner.lock().await;
            publish(
                &mut inner,
                EventKind::AgentOutput {
                    run: run_id.clone(),
                    chunk: frame,
                },
            );
        }

        // Fold the raw liveness fact through the engine's HealthPolicy.
        let fact = state
            .host
            .liveness(&pane)
            .unwrap_or(LivenessFact::Heartbeat);
        let mut inner = state.inner.lock().await;
        apply_engine(
            &state.host,
            &mut inner,
            EngineEvent::Liveness {
                run: run_id.clone(),
                fact,
                now_ms,
            },
        );
        if matches!(inner.fleet.run_state(&run_id), Some(RunState::Dead)) {
            break;
        }
    }
}
