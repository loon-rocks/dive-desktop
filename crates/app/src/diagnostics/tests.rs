use super::*;
use dive_core::EntryUsage;
use dive_llm::types::ToolCall;

const SENTINEL: &str = "PERSONAL-SENTINEL";

fn entry(seq: u64, body: EntryBody) -> Entry {
    let mut entry = dive_core::NewEntry::new("front_desk", body)
        .in_span(Some("00f067aa0ba902b7".into()))
        .into_entry(seq, "run-1", 1_000 + seq as i64);
    entry.ms = Some(40);
    entry.usage = Some(EntryUsage {
        model: "claude".into(),
        input_tokens: 10,
        output_tokens: 5,
        output_image_tokens: 0,
        cache_creation_input_tokens: 0,
        cache_read_input_tokens: 0,
    });
    entry
}

fn entries() -> Vec<Entry> {
    vec![
        entry(
            1,
            EntryBody::Message {
                message: ChatMessage::user(SENTINEL),
            },
        ),
        entry(
            2,
            EntryBody::Message {
                message: ChatMessage::Assistant {
                    content: Some(SENTINEL.into()),
                    tool_calls: vec![ToolCall {
                        id: "c1".into(),
                        name: "user__echo".into(),
                        arguments: json!({ "q": SENTINEL }),
                    }],
                    thinking: vec![json!({ "thinking": SENTINEL })],
                },
            },
        ),
        entry(
            3,
            EntryBody::Message {
                message: ChatMessage::ToolResult {
                    tool_call_id: "c1".into(),
                    content: json!({ "rows": [SENTINEL] }),
                    is_error: false,
                },
            },
        ),
        entry(
            4,
            EntryBody::Handoff {
                from: "front_desk".into(),
                to: "plan_editor".into(),
                message: SENTINEL.into(),
                via: None,
            },
        ),
        entry(
            5,
            EntryBody::AgentStarted {
                agent: "tool_drafter".into(),
                caller: "network_drafter".into(),
                input: json!({ "notes": SENTINEL }),
            },
        ),
        dive_core::NewEntry::message("tool_drafter", ChatMessage::user(SENTINEL))
            .at_path("agent:tool_drafter", Some(5))
            .into_entry(6, "run-1", 1_006),
        entry(
            7,
            EntryBody::AgentFinished {
                agent: "tool_drafter".into(),
                output: json!({ "summary": SENTINEL }),
                final_: true,
            },
        ),
        entry(
            8,
            EntryBody::Message {
                message: ChatMessage::ToolResult {
                    tool_call_id: "c2".into(),
                    content: json!({ "error": "no such repo" }),
                    is_error: true,
                },
            },
        ),
        entry(
            9,
            EntryBody::RunEnded(dive_core::store::RunEnded::failed("provider returned 400")),
        ),
    ]
}

#[test]
fn a_session_keeps_its_structure_and_drops_every_message_and_payload() {
    let value = session_json(None, &entries());
    let text = value.to_string();
    assert!(!text.contains(SENTINEL), "{text}");
    let entries = value["entries"].as_array().unwrap();
    assert_eq!(entries[0]["kind"], "message");
    assert_eq!(entries[0]["role"], "user");
    assert_eq!(entries[0]["chars"], SENTINEL.len());
    assert_eq!(entries[1]["toolCalls"], json!(["user__echo"]));
    assert_eq!(entries[1]["thinkingBlocks"], 1);
    assert_eq!(entries[1]["span"], "00f067aa0ba902b7");
    assert_eq!(entries[1]["usage"]["input_tokens"], 10);
    assert_eq!(entries[3]["to"], "plan_editor");
    assert_eq!(entries[4]["kind"], "agent_started");
    assert_eq!(entries[4]["agent"], "tool_drafter");
    assert_eq!(entries[5]["role"], "user");
    assert_eq!(entries[5]["path"], "agent:tool_drafter");
    assert_eq!(entries[5]["parent"], 5);
    assert_eq!(entries[6]["kind"], "agent_finished");
    assert_eq!(entries[6]["final"], true);
    assert_eq!(entries[7]["error"], "no such repo");
    assert_eq!(entries[8]["kind"], "run_ended");
    assert_eq!(entries[8]["status"], "failed");
    assert_eq!(entries[8]["error"], "provider returned 400");
}

#[test]
fn item_files_land_under_their_scrubbed_path() {
    let home = dirs::home_dir().unwrap();
    assert_eq!(
        item_entry(&home.join("proj/.dive/tools/echo.yaml")),
        "items/~/proj/.dive/tools/echo.yaml"
    );
    assert_eq!(
        item_entry(Path::new("/opt/plans/a.yaml")),
        "items/opt/plans/a.yaml"
    );
}

#[test]
fn the_event_tail_reads_the_rotated_file_first_and_keeps_the_last_lines() {
    let dir = tempfile::tempdir().unwrap();
    let old: String = (0..1500).map(|n| format!("old {n}\n")).collect();
    let new: String = (0..1000).map(|n| format!("new {n}\n")).collect();
    std::fs::write(dir.path().join(crate::events::ROTATED), old).unwrap();
    std::fs::write(dir.path().join(crate::events::FILE), new).unwrap();
    let tail = event_tail(dir.path());
    let lines: Vec<&str> = tail.lines().collect();
    assert_eq!(lines.len(), EVENT_LINES);
    assert_eq!(lines[0], "old 500");
    assert_eq!(lines.last(), Some(&"new 999"));
    assert_eq!(event_tail(&dir.path().join("missing")), "");
}

#[test]
fn secrets_never_carry_values_or_descriptions() {
    let secret: loon_dive_ipc::SecretItem = serde_json::from_value(json!({
        "name": "LINEAR_KEY",
        "state": "store",
        "used_by": [],
        "in_use": null,
        "env_value": SENTINEL,
        "project_value": SENTINEL,
        "shared_value": SENTINEL,
        "description": SENTINEL,
    }))
    .unwrap();
    let view = loon_dive_ipc::SecretsView {
        secrets: vec![secret],
        store_available: true,
        store_reason: None,
        problems: vec![],
        project: None,
        root: String::new(),
        global: false,
        isolated: false,
    };
    let text = secrets(&view).to_string();
    assert!(!text.contains(SENTINEL), "{text}");
    assert!(text.contains("LINEAR_KEY"));
}

#[test]
fn snapshot_zips_hold_every_file_and_only_plain_zip_names_reveal() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("snapshots/Dive snapshot.zip");
    let files: Files = vec![
        ("README.md".into(), b"hi".to_vec()),
        ("items/~/a.yaml".into(), b"name: a".to_vec()),
    ];
    write_zip(&path, &files).unwrap();
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
    assert_eq!(archive.len(), 2);
    let mut text = String::new();
    std::io::Read::read_to_string(&mut archive.by_name("items/~/a.yaml").unwrap(), &mut text)
        .unwrap();
    assert_eq!(text, "name: a");
    let folder = dir.path().join("snapshots");
    assert!(inside(&folder, &path));
    assert!(!inside(&folder, &folder.join("../x.zip")));
    assert!(!inside(&folder, &folder.join("x.png")));
    assert!(!plain_zip_name("a/b.zip"));
    assert!(!plain_zip_name(".x.zip"));
}

#[tokio::test]
async fn a_snapshot_of_a_real_workspace_carries_items_but_no_message_text() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("proj");
    std::fs::create_dir_all(root.join(".dive/tools")).unwrap();
    std::fs::write(
        root.join(".dive/config.toml"),
        format!(
            "version = 4\n[settings]\ndata_dir = \"{}\"\n[tools]\npaths = [\"{}\"]\n",
            dir.path().join("data").display(),
            root.join(".dive/tools").display()
        ),
    )
    .unwrap();
    std::fs::write(
        root.join(".dive/tools/echo.yaml"),
        "name: echo\ndescription: ITEM-MARKER\nkind: exec\ncommand: echo\nargs: ['{}']\n",
    )
    .unwrap();
    let runtime: std::sync::Arc<Runtime> =
        match crate::workspace::load(&root, dive_runtime::runtime::RuntimeOptions::default()) {
            crate::workspace::Loaded::Ready(runtime) => std::sync::Arc::from(runtime),
            crate::workspace::Loaded::Failed(problems) => panic!("{problems:?}"),
        };
    let store = runtime.store().unwrap();
    let identity = dive_core::run::Identity::default();
    let meta = store
        .create_session(dive_core::store::NewSession::chat(
            SENTINEL, "chat", &identity,
        ))
        .await
        .unwrap();
    let mut lease = store
        .start_run(dive_core::store::StartRun {
            run_id: "run-1".into(),
            session: meta.id.clone(),
            kind: dive_core::SessionKind::Chat,
            holder: "test".into(),
            token_expires_at: None,
            resumable: false,
            token: None,
            started: dive_core::store::RunStarted {
                input: json!(SENTINEL),
                identity,
                trace_id: None,
                plan: None,
                synthetic: false,
                catalog: None,
            },
        })
        .await
        .unwrap();
    let said: Vec<Entry> = [
        ChatMessage::user(SENTINEL),
        ChatMessage::Assistant {
            content: Some(SENTINEL.into()),
            tool_calls: vec![],
            thinking: vec![],
        },
    ]
    .into_iter()
    .map(|message| {
        let entry =
            dive_core::NewEntry::message("chat", message).into_entry(lease.next_seq, &lease.run, 0);
        lease.next_seq += 1;
        entry
    })
    .collect();
    store.append(&lease, &said).await.unwrap();
    store
        .end_run(
            &lease,
            dive_core::store::RunEnded::completed(Some(json!(SENTINEL))),
        )
        .await
        .unwrap();
    let workspace = crate::workspace::state(
        &root,
        dir.path(),
        WorkspaceStatus::Ready,
        &crate::workspace::Remembered::default(),
    );
    let files = collect(Sources {
        ui: UiState {
            section: "Chats".into(),
            session: Some(meta.id.clone()),
            ..UiState::default()
        },
        settings: Settings::default(),
        runs: vec![],
        workspace,
        root: root.clone(),
        runtime: Some(runtime),
        log_dir: dir.path().join("logs"),
    })
    .await;
    for (name, bytes) in &files {
        let text = String::from_utf8_lossy(bytes);
        assert!(!text.contains(SENTINEL), "{name}: {text}");
    }
    let file = |wanted: &str| {
        files
            .iter()
            .find(|(name, _)| name == wanted)
            .map(|(_, bytes)| String::from_utf8_lossy(bytes).to_string())
            .unwrap_or_else(|| panic!("no {wanted}"))
    };
    let session: Value = serde_json::from_str(&file("session.json")).unwrap();
    let kinds: Vec<&str> = session["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["kind"].as_str())
        .collect();
    assert_eq!(
        kinds,
        ["run_started", "message", "message", "run_ended"],
        "{session}"
    );
    assert_eq!(session["meta"]["id"], meta.id.as_str());
    let tool = files
        .iter()
        .find(|(name, _)| name.starts_with("items/") && name.ends_with("tools/echo.yaml"))
        .expect("the tool file is in items/");
    assert!(String::from_utf8_lossy(&tool.1).contains("ITEM-MARKER"));
    assert!(file("items.json").contains("user__echo") || file("items.json").contains("\"echo\""));
}
