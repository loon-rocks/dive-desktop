use super::interlocutor::{Asks, OnWait, UiInterlocutor};
use super::sink::ChannelSink;
use super::Emit;
use crate::attachment::Attached;
use dive_core::Store;
use dive_runtime::cancel::CancelHandle;
use dive_runtime::chat::{ChatSession, ChatStart, StoreLost};
use dive_runtime::runtime::{PipelineHooks, Runtime};
use dive_runtime::workbench::agents::Start;
use loon_dive_ipc::SendResult;
use std::path::PathBuf;
use std::sync::Arc;

pub struct Target<'a> {
    pub session: Option<String>,
    pub agent: Option<&'a str>,
    pub draft: Option<Start>,
    pub root: PathBuf,
    pub retry_of: Option<String>,
}

const REAP_LIMIT: usize = 16;

async fn start(
    runtime: &Runtime,
    store: Arc<dyn Store>,
    target: Target<'_>,
) -> anyhow::Result<ChatStart> {
    let start = match (target.session, target.draft) {
        (None, Some(draft)) => ChatStart::draft(runtime, store, draft).await?,
        (session, _) => ChatStart::resolve(runtime, store, target.agent, session.map(Some)).await?,
    };
    Ok(start.with_root(target.root))
}

pub async fn open(
    runtime: &Runtime,
    store: Arc<dyn Store>,
    session: String,
    root: PathBuf,
) -> Result<Option<ChatSession>, String> {
    let start = start(
        runtime,
        store,
        Target {
            session: Some(session),
            agent: None,
            draft: None,
            root,
            retry_of: None,
        },
    )
    .await
    .map_err(|error| format!("{error:#}"))?;
    if start.attachments().is_empty() {
        return Ok(None);
    }
    let sink: Arc<dyn dive_core::EventSink> = Arc::new(dive_core::NullSink);
    start
        .open(runtime, sink, PipelineHooks::default(), None)
        .await
        .map(Some)
        .map_err(|error| format!("{error:#}"))
}

#[cfg(test)]
pub async fn chat_turn(
    runtime: &Runtime,
    store: Arc<dyn Store>,
    message: &str,
    emit: Emit,
    asks: Arc<Asks>,
    on_wait: OnWait,
    cancel: CancelHandle,
) -> Result<SendResult, String> {
    send(
        runtime,
        store,
        Target {
            session: None,
            agent: None,
            draft: None,
            root: std::env::temp_dir(),
            retry_of: None,
        },
        Some(message),
        Vec::new(),
        emit,
        asks,
        on_wait,
        cancel,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn send(
    runtime: &Runtime,
    store: Arc<dyn Store>,
    target: Target<'_>,
    message: Option<&str>,
    images: Vec<String>,
    emit: Emit,
    asks: Arc<Asks>,
    on_wait: OnWait,
    cancel: CancelHandle,
) -> Result<SendResult, String> {
    let hooks = PipelineHooks {
        interlocutor: Some(Arc::new(UiInterlocutor::new(emit.clone(), asks, on_wait))),
        cancel: Some(cancel),
        ..Default::default()
    };
    if let (Some(session), Some(run)) = (&target.session, &target.retry_of) {
        clear_lost(store.as_ref(), session, run).await?;
    }
    let attached = Attached::new();
    let sink = Arc::new(ChannelSink::new(emit.clone()).attached(attached.clone()));
    let mut chat = start(runtime, store, target)
        .await
        .map_err(|error| format!("{error:#}"))?
        .open(runtime, sink, hooks, Some("chat".to_string()))
        .await
        .map_err(|error| format!("{error:#}"))?;
    attached.hold(chat.hosts());
    for attachment in crate::attachment::views(&chat.attachments()) {
        emit(loon_dive_ipc::RunEvent::Attachment {
            attachment: Box::new(attachment),
        });
    }
    let report = match message {
        Some(message) => chat.send_with(message, images).await,
        None => chat.begin().await,
    }
    .map_err(|error| failed(error, &emit))?;
    Ok(SendResult {
        session_id: chat.session().map(|meta| meta.id.clone()),
        active: report.turn.active,
    })
}

async fn holds(store: &dyn Store, session: &str, run: &str) -> Result<bool, String> {
    let meta = store
        .get_session(session)
        .await
        .map_err(|error| format!("{error:#}"))?;
    Ok(meta.and_then(|meta| meta.active_run).as_deref() == Some(run))
}

async fn clear_lost(store: &dyn Store, session: &str, run: &str) -> Result<(), String> {
    if !holds(store, session, run).await? {
        return Ok(());
    }
    store
        .reap_expired(REAP_LIMIT)
        .await
        .map_err(|error| format!("{error:#}"))?;
    if holds(store, session, run).await? {
        return Err(loon_dive_ipc::LOST_NOT_EXPIRED.to_string());
    }
    Ok(())
}

fn failed(error: anyhow::Error, emit: &Emit) -> String {
    if let Some(lost) = error.downcast_ref::<StoreLost>() {
        emit(loon_dive_ipc::RunEvent::StoreLost {
            session_id: lost.session.clone(),
            run_id: lost.run.clone(),
            last_seq: lost.last_seq,
            reason: lost.reason.clone(),
        });
        return lost.to_string();
    }
    turn_error(error)
}

pub fn turn_error(error: anyhow::Error) -> String {
    if error
        .downcast_ref::<dive_runtime::chat::SessionBusy>()
        .is_some()
    {
        return loon_dive_ipc::TURN_IN_PROGRESS.to_string();
    }
    format!("{error:#}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use dive_config::{ModelChoice, ModelRoles};
    use dive_core::pipeline::{AskOutcome, AskRequest, Interlocutor};
    use dive_llm::types::{ChatRequest, ChatResponse, EventStream, StopReason, StreamEvent, Usage};
    use dive_llm::{ChatProvider, LlmError, ModelRouter};
    use dive_runtime::packs::InstalledPacks;
    use dive_runtime::runtime::RuntimeOptions;
    use futures::StreamExt;
    use loon_dive_ipc::RunEvent;
    use std::collections::HashMap;
    use std::sync::Mutex;

    struct Streaming;

    #[async_trait]
    impl ChatProvider for Streaming {
        async fn chat(&self, _: ChatRequest) -> Result<ChatResponse, LlmError> {
            Err(LlmError::Unsupported("stream only".to_string()))
        }

        async fn chat_stream(&self, _: ChatRequest) -> Result<EventStream, LlmError> {
            let done = ChatResponse {
                content: Some("Hello there".to_string()),
                tool_calls: Vec::new(),
                thinking: Vec::new(),
                structured: None,
                stop_reason: StopReason::EndTurn,
                usage: Usage::default(),
            };
            Ok(futures::stream::iter(vec![
                Ok(StreamEvent::TextDelta("Hello ".to_string())),
                Ok(StreamEvent::TextDelta("there".to_string())),
                Ok(StreamEvent::Completed(done)),
            ])
            .boxed())
        }
    }

    fn isolated(dir: &std::path::Path) -> dive_runtime::runtime::Workspace {
        std::fs::create_dir_all(dir.join(".dive")).unwrap();
        std::fs::write(
            dir.join(".dive").join("config.toml"),
            format!(
                "version = {}\n[project]\nisolate = true\n",
                dive_config::CONFIG_FORMAT
            ),
        )
        .unwrap();
        dive_runtime::runtime::Workspace::new(dir)
    }

    fn runtime(dir: &std::path::Path) -> Runtime {
        let mut config = dive_config::Config::default();
        config.tools.paths = Vec::new();
        config.plans.paths = Vec::new();
        let provider: Arc<dyn ChatProvider> = Arc::new(Streaming);
        let router = ModelRouter::with_providers(
            HashMap::from([("scripted".to_string(), provider)]),
            ModelRoles::from([(
                "default",
                ModelChoice {
                    kind: None,
                    provider: "scripted".to_string(),
                    model: "scripted".to_string(),
                    temperature: None,
                    description: None,
                    fallbacks: Vec::new(),
                    context_window: None,
                    images: None,
                },
            )]),
        );
        let options = RuntimeOptions {
            storage_backend: Some("memory".to_string()),
            capture_content: false,
            ..Default::default()
        };
        Runtime::with_router(config, InstalledPacks::default(), options, router)
            .unwrap()
            .on_workspace(&isolated(dir))
    }

    fn collector() -> (Emit, Arc<Mutex<Vec<RunEvent>>>) {
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = events.clone();
        (
            Arc::new(move |event| sink.lock().unwrap().push(event)),
            events,
        )
    }

    #[tokio::test]
    async fn a_turn_streams_its_events_in_emission_order() {
        let home = tempfile::tempdir().unwrap();
        let runtime = runtime(home.path());
        let store = runtime.store().unwrap();
        let (emit, events) = collector();
        chat_turn(
            &runtime,
            store,
            "hi",
            emit,
            Arc::new(Asks::default()),
            Arc::new(|_| {}),
            CancelHandle::new(),
        )
        .await
        .unwrap();
        let events = events.lock().unwrap().clone();
        assert!(matches!(events.first(), Some(RunEvent::Started { name, .. }) if name == "chat"));
        let text: String = events
            .iter()
            .filter_map(|event| match event {
                RunEvent::TextDelta { text } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(text, "Hello there");
        let finished = events
            .iter()
            .position(|event| {
                matches!(
                    event,
                    RunEvent::Finished {
                        is_error: false,
                        ..
                    }
                )
            })
            .expect("the run finishes");
        let last_delta = events
            .iter()
            .rposition(|event| matches!(event, RunEvent::TextDelta { .. }))
            .unwrap();
        assert!(last_delta < finished);
    }

    struct Hanging;

    #[async_trait]
    impl ChatProvider for Hanging {
        async fn chat(&self, _: ChatRequest) -> Result<ChatResponse, LlmError> {
            Err(LlmError::Unsupported("stream only".to_string()))
        }

        async fn chat_stream(&self, _: ChatRequest) -> Result<EventStream, LlmError> {
            tokio::time::sleep(std::time::Duration::from_secs(10)).await;
            Err(LlmError::Unsupported("too slow".to_string()))
        }
    }

    #[tokio::test]
    async fn a_draft_start_records_a_network_that_reopens_with_the_session() {
        let home = tempfile::tempdir().unwrap();
        let runtime = runtime(home.path());
        let store = runtime.store().unwrap();
        let (emit, _) = collector();
        let root = tempfile::tempdir().unwrap();
        let sent = send(
            &runtime,
            store.clone(),
            Target {
                session: None,
                agent: None,
                draft: Some(Start::FrontDesk),
                root: root.path().to_path_buf(),
                retry_of: None,
            },
            Some("build me a release notes network"),
            Vec::new(),
            emit,
            Arc::new(Asks::default()),
            Arc::new(|_| {}),
            CancelHandle::new(),
        )
        .await
        .unwrap();
        let session = sent.session_id.unwrap();
        let session = open(&runtime, store, session, root.path().to_path_buf())
            .await
            .unwrap()
            .expect("the session has a network attachment");
        let views = crate::attachment::views(&session.attachments());
        assert!(matches!(
            views.as_slice(),
            [loon_dive_ipc::AttachmentView::Network(view)] if view.state == loon_dive_ipc::AttachmentState::Open
        ));
    }

    #[tokio::test]
    async fn an_edit_opens_its_item_with_the_evidence_and_proposes_without_a_message() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("tools")).unwrap();
        std::fs::write(
            dir.path().join("tools/word_count.yaml"),
            "name: word_count\ndescription: Counts words\nkind: exec\ncommand: wc\nargs: [-l]\n",
        )
        .unwrap();
        let mut config = dive_config::Config::default();
        config.tools.paths = vec![dir.path().join("tools")];
        config.plans.paths = Vec::new();
        let provider: Arc<dyn ChatProvider> = Arc::new(Streaming);
        let router = ModelRouter::with_providers(
            HashMap::from([("scripted".to_string(), provider)]),
            ModelRoles::from([(
                "default",
                ModelChoice {
                    kind: None,
                    provider: "scripted".to_string(),
                    model: "scripted".to_string(),
                    temperature: None,
                    description: None,
                    fallbacks: Vec::new(),
                    context_window: None,
                    images: None,
                },
            )]),
        );
        let options = RuntimeOptions {
            storage_backend: Some("memory".to_string()),
            capture_content: false,
            ..Default::default()
        };
        let home = tempfile::tempdir().unwrap();
        let runtime = Runtime::with_router(config, InstalledPacks::default(), options, router)
            .unwrap()
            .on_workspace(&isolated(home.path()));
        let store = runtime.store().unwrap();
        let (emit, events) = collector();
        let evidence = dive_runtime::evidence::Evidence {
            thread: "source".to_string(),
            call: Some("c1".to_string()),
            item: dive_runtime::evidence::Item {
                kind: dive_runtime::workbench::ArtifactKind::Tool,
                name: "word_count".to_string(),
            },
            input: serde_json::json!({"text": "one two"}),
            output: None,
            error: Some("counted lines".to_string()),
            trace: Vec::new(),
            turn: false,
            focus: None,
        };
        let sent = send(
            &runtime,
            store.clone(),
            Target {
                session: None,
                agent: None,
                draft: Some(Start::Edit {
                    items: Vec::new(),
                    evidence: Some(Box::new(evidence)),
                }),
                root: dir.path().to_path_buf(),
                retry_of: None,
            },
            None,
            Vec::new(),
            emit,
            Arc::new(Asks::default()),
            Arc::new(|_| {}),
            CancelHandle::new(),
        )
        .await
        .unwrap();
        assert_eq!(sent.active, "network_editor");
        let streamed: Vec<&'static str> = events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|event| match event {
                RunEvent::Attachment { attachment } => Some(match attachment.as_ref() {
                    loon_dive_ipc::AttachmentView::Network(_) => "network",
                    loon_dive_ipc::AttachmentView::Evidence(_) => "evidence",
                }),
                _ => None,
            })
            .take(2)
            .collect();
        assert_eq!(streamed, ["network", "evidence"]);
        let session = sent.session_id.unwrap();
        let meta = store.get_session(&session).await.unwrap().unwrap();
        assert_eq!(meta.title, "Fix tool word_count");
        let session = open(&runtime, store, session, dir.path().to_path_buf())
            .await
            .unwrap()
            .expect("an edit session has attachments");
        let views = crate::attachment::views(&session.attachments());
        match views.as_slice() {
            [loon_dive_ipc::AttachmentView::Network(network), loon_dive_ipc::AttachmentView::Evidence(evidence)] =>
            {
                let node = &network.network.nodes[0];
                assert_eq!(node.name, "word_count");
                assert_eq!(node.origin, "file");
                assert!(node.base.is_some() && !node.changed);
                assert!(network.network.is_edit());
                assert_eq!(evidence.error.as_deref(), Some("counted lines"));
                assert_eq!(evidence.item.name, "word_count");
            }
            other => panic!("expected the network and the evidence, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn a_plain_chat_has_no_attachments_to_open() {
        let home = tempfile::tempdir().unwrap();
        let runtime = runtime(home.path());
        let store = runtime.store().unwrap();
        let (emit, _) = collector();
        let sent = chat_turn(
            &runtime,
            store.clone(),
            "hi",
            emit,
            Arc::new(Asks::default()),
            Arc::new(|_| {}),
            CancelHandle::new(),
        )
        .await
        .unwrap();
        let session = open(
            &runtime,
            store,
            sent.session_id.unwrap(),
            std::env::temp_dir(),
        )
        .await
        .unwrap();
        assert!(session.is_none());
    }

    #[tokio::test]
    async fn stopping_a_run_ends_it_during_the_model_call() {
        let provider: Arc<dyn ChatProvider> = Arc::new(Hanging);
        let mut config = dive_config::Config::default();
        config.tools.paths = Vec::new();
        config.plans.paths = Vec::new();
        let router = ModelRouter::with_providers(
            HashMap::from([("scripted".to_string(), provider)]),
            ModelRoles::from([(
                "default",
                ModelChoice {
                    kind: None,
                    provider: "scripted".to_string(),
                    model: "scripted".to_string(),
                    temperature: None,
                    description: None,
                    fallbacks: Vec::new(),
                    context_window: None,
                    images: None,
                },
            )]),
        );
        let options = RuntimeOptions {
            storage_backend: Some("memory".to_string()),
            capture_content: false,
            ..Default::default()
        };
        let home = tempfile::tempdir().unwrap();
        let runtime = Runtime::with_router(config, InstalledPacks::default(), options, router)
            .unwrap()
            .on_workspace(&isolated(home.path()));
        let store = runtime.store().unwrap();
        let (emit, _) = collector();
        let cancel = CancelHandle::new();
        let stopper = cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            stopper.cancel();
        });
        let started = std::time::Instant::now();
        let result = chat_turn(
            &runtime,
            store,
            "hi",
            emit,
            Arc::new(Asks::default()),
            Arc::new(|_| {}),
            cancel,
        )
        .await;
        assert_eq!(result.unwrap_err(), "cancelled");
        assert!(started.elapsed() < std::time::Duration::from_secs(1));
    }

    fn request() -> AskRequest {
        AskRequest {
            path: dive_core::pipeline::StepPath::top("E0"),
            call_stack: Vec::new(),
            prompt: "Which repo?".to_string(),
            schema: serde_json::json!({"type": "object", "properties": {"repo": {"type": "string"}}}),
            default: None,
            detail: None,
        }
    }

    async fn ask_and_reply(reply: Option<serde_json::Value>) -> (AskOutcome, Vec<bool>) {
        let asks = Arc::new(Asks::default());
        let waits = Arc::new(Mutex::new(Vec::new()));
        let seen = waits.clone();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let emit: Emit = Arc::new(move |event| {
            let _ = tx.send(event);
        });
        let interlocutor = UiInterlocutor::new(
            emit,
            asks.clone(),
            Arc::new(move |waiting| seen.lock().unwrap().push(waiting)),
        );
        let answerer = tokio::spawn(async move {
            while let Some(event) = rx.recv().await {
                if let RunEvent::Ask { id, prompt, .. } = event {
                    assert_eq!(prompt, "Which repo?");
                    assert!(asks.answer(id, reply.clone()));
                    assert!(!asks.answer(id, reply), "an answer is delivered once");
                    break;
                }
            }
        });
        let outcome = interlocutor.ask(request()).await;
        answerer.await.unwrap();
        let waits = waits.lock().unwrap().clone();
        (outcome, waits)
    }

    #[tokio::test]
    async fn an_answered_question_resumes_with_the_value() {
        let (outcome, waits) = ask_and_reply(Some(serde_json::json!({"repo": "graph"}))).await;
        match outcome {
            AskOutcome::Answered(value) => assert_eq!(value["repo"], "graph"),
            other => panic!("expected an answer, got {other:?}"),
        }
        assert_eq!(waits, vec![true, false]);
    }

    #[tokio::test]
    async fn a_declined_question_resumes_as_declined() {
        let (outcome, _) = ask_and_reply(None).await;
        assert!(matches!(outcome, AskOutcome::Declined));
    }

    #[tokio::test]
    async fn concurrent_runs_keep_their_events_apart() {
        let home = tempfile::tempdir().unwrap();
        let runtime = Arc::new(runtime(home.path()));
        let (first, first_events) = collector();
        let (second, second_events) = collector();
        let a = {
            let runtime = runtime.clone();
            tokio::spawn(async move {
                let store = runtime.store().unwrap();
                chat_turn(
                    &runtime,
                    store,
                    "one",
                    first,
                    Arc::new(Asks::default()),
                    Arc::new(|_| {}),
                    CancelHandle::new(),
                )
                .await
            })
        };
        let b = {
            let runtime = runtime.clone();
            tokio::spawn(async move {
                let store = runtime.store().unwrap();
                chat_turn(
                    &runtime,
                    store,
                    "two",
                    second,
                    Arc::new(Asks::default()),
                    Arc::new(|_| {}),
                    CancelHandle::new(),
                )
                .await
            })
        };
        a.await.unwrap().unwrap();
        b.await.unwrap().unwrap();
        for events in [first_events, second_events] {
            let events = events.lock().unwrap();
            assert_eq!(
                events
                    .iter()
                    .filter(|e| matches!(e, RunEvent::Started { .. }))
                    .count(),
                1
            );
            assert_eq!(
                events
                    .iter()
                    .filter(|e| matches!(e, RunEvent::Finished { .. }))
                    .count(),
                1
            );
        }
    }

    #[test]
    fn a_lost_store_is_emitted_and_returned_as_its_message() {
        let (emit, events) = collector();
        let lost = StoreLost {
            run: "r1".into(),
            session: "s1".into(),
            last_seq: 7,
            reason: "its lease was lost".into(),
        };
        let message = lost.to_string();
        assert_eq!(failed(anyhow::Error::new(lost), &emit), message);
        assert!(message.contains("after entry 7"));
        assert_eq!(
            events.lock().unwrap().as_slice(),
            [RunEvent::StoreLost {
                session_id: "s1".into(),
                run_id: "r1".into(),
                last_seq: 7,
                reason: "its lease was lost".into(),
            }]
        );
        let (emit, events) = collector();
        assert_eq!(failed(anyhow::anyhow!("boom"), &emit), "boom");
        assert!(events.lock().unwrap().is_empty());
    }

    fn clocked() -> (Arc<dyn Store>, Arc<std::sync::atomic::AtomicI64>) {
        let now = Arc::new(std::sync::atomic::AtomicI64::new(1_000_000));
        let read = now.clone();
        let store = dive_store::MemoryStore::with_clock(Arc::new(move || {
            read.load(std::sync::atomic::Ordering::SeqCst)
        }));
        (Arc::new(store), now)
    }

    async fn lost_turn(runtime: &Runtime, store: &Arc<dyn Store>) -> (String, String) {
        let (emit, _) = collector();
        let session = chat_turn(
            runtime,
            store.clone(),
            "hi",
            emit,
            Arc::new(Asks::default()),
            Arc::new(|_| {}),
            CancelHandle::new(),
        )
        .await
        .unwrap()
        .session_id
        .unwrap();
        let run = "lost-run".to_string();
        store
            .start_run(dive_core::store::StartRun {
                run_id: run.clone(),
                session: session.clone(),
                kind: dive_core::store::SessionKind::Chat,
                holder: "gone".into(),
                token_expires_at: None,
                started: dive_core::store::RunStarted {
                    input: serde_json::Value::Null,
                    identity: dive_core::run::Identity::default(),
                    trace_id: None,
                    plan: None,
                    synthetic: false,
                    catalog: None,
                },
                resumable: false,
                token: None,
            })
            .await
            .unwrap();
        (session, run)
    }

    async fn resend(
        runtime: &Runtime,
        store: Arc<dyn Store>,
        session: &str,
        retry_of: &str,
    ) -> Result<SendResult, String> {
        let (emit, _) = collector();
        send(
            runtime,
            store,
            Target {
                session: Some(session.to_string()),
                agent: None,
                draft: None,
                root: std::env::temp_dir(),
                retry_of: Some(retry_of.to_string()),
            },
            Some("hi again"),
            Vec::new(),
            emit,
            Arc::new(Asks::default()),
            Arc::new(|_| {}),
            CancelHandle::new(),
        )
        .await
    }

    #[tokio::test]
    async fn a_retry_reaps_the_lost_run_and_sends_again() {
        let home = tempfile::tempdir().unwrap();
        let runtime = runtime(home.path());
        let (store, now) = clocked();
        let (session, run) = lost_turn(&runtime, &store).await;
        now.fetch_add(
            dive_core::store::LEASE_EXPIRES_AFTER.as_millis() as i64 + 1,
            std::sync::atomic::Ordering::SeqCst,
        );
        let sent = resend(&runtime, store.clone(), &session, &run)
            .await
            .unwrap();
        assert_eq!(sent.session_id.as_deref(), Some(session.as_str()));
        let lost = store.get_run(&run).await.unwrap().unwrap();
        assert_eq!(lost.status, dive_core::store::RunStatus::Failed);
        let meta = store.get_session(&session).await.unwrap().unwrap();
        assert_ne!(meta.active_run.as_deref(), Some(run.as_str()));
    }

    #[tokio::test]
    async fn a_retry_before_the_lost_run_expires_asks_to_wait() {
        let home = tempfile::tempdir().unwrap();
        let runtime = runtime(home.path());
        let (store, _) = clocked();
        let (session, run) = lost_turn(&runtime, &store).await;
        assert_eq!(
            resend(&runtime, store.clone(), &session, &run)
                .await
                .unwrap_err(),
            loon_dive_ipc::LOST_NOT_EXPIRED
        );
        let meta = store.get_session(&session).await.unwrap().unwrap();
        assert_eq!(meta.active_run.as_deref(), Some(run.as_str()));
    }

    #[tokio::test]
    async fn a_retry_of_another_run_leaves_a_busy_session_busy() {
        let home = tempfile::tempdir().unwrap();
        let runtime = runtime(home.path());
        let (store, now) = clocked();
        let (session, run) = lost_turn(&runtime, &store).await;
        now.fetch_add(
            dive_core::store::LEASE_EXPIRES_AFTER.as_millis() as i64 + 1,
            std::sync::atomic::Ordering::SeqCst,
        );
        assert_eq!(
            resend(&runtime, store.clone(), &session, "another-run")
                .await
                .unwrap_err(),
            loon_dive_ipc::TURN_IN_PROGRESS
        );
        let meta = store.get_session(&session).await.unwrap().unwrap();
        assert_eq!(meta.active_run.as_deref(), Some(run.as_str()));
    }

    #[test]
    fn a_busy_session_refuses_the_turn_as_turn_in_progress() {
        let busy = anyhow::Error::new(dive_runtime::chat::SessionBusy {
            session: "s".into(),
            run: "r".into(),
        });
        assert_eq!(turn_error(busy), loon_dive_ipc::TURN_IN_PROGRESS);
        assert_eq!(turn_error(anyhow::anyhow!("boom")), "boom");
    }
}
