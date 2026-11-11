use crate::scrub;
use dive_core::{Entry, EntryBody, SessionMeta};
use dive_llm::types::ChatMessage;
use dive_runtime::runtime::Runtime;
use loon_dive_ipc::{
    ActivityItem, AgentInfo, Origin, PlanBrowse, Settings, ToolCatalog, ToolGroup, UiState,
    WorkspaceState, WorkspaceStatus,
};
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use tauri::Manager;

const EVENT_LINES: usize = 2000;

pub fn folder(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|dir| dir.join("snapshots"))
        .map_err(|error| error.to_string())
}

pub fn plain_zip_name(file: &str) -> bool {
    file.ends_with(".zip")
        && Path::new(file).file_name().and_then(|name| name.to_str()) == Some(file)
        && !file.starts_with('.')
}

pub fn inside(folder: &Path, path: &Path) -> bool {
    path.parent() == Some(folder)
        && path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(plain_zip_name)
}

pub struct Sources {
    pub ui: UiState,
    pub settings: Settings,
    pub runs: Vec<ActivityItem>,
    pub workspace: WorkspaceState,
    pub root: PathBuf,
    pub runtime: Option<std::sync::Arc<Runtime>>,
    pub log_dir: PathBuf,
}

pub type Files = Vec<(String, Vec<u8>)>;

pub async fn collect(sources: Sources) -> Files {
    let Sources {
        ui,
        settings,
        runs,
        workspace,
        root,
        runtime,
        log_dir,
    } = sources;
    let session_id = ui.session.clone();
    let mut files: Files = vec![
        ("README.md".to_string(), README.as_bytes().to_vec()),
        json_file("env.json", Ok(env(&workspace, runtime.as_deref()))),
        json_file("ui.json", Ok(ui_json(&ui, &settings, &runs))),
    ];
    let loaded = runtime
        .clone()
        .ok_or_else(|| "this workspace's config doesn't load".to_string());
    let session = match (&loaded, session_id) {
        (_, None) => Ok(json!({ "open": false })),
        (Err(problem), Some(_)) => Err(problem.clone()),
        (Ok(runtime), Some(id)) => session(runtime, &id).await,
    };
    files.push(json_file("session.json", session));
    match &loaded {
        Ok(runtime) => {
            let agents = crate::agents::infos(runtime);
            let browse = crate::plans::browse(runtime);
            let catalog =
                crate::tools::catalog(runtime, &root).map_err(|error| format!("{error:#}"));
            files.push(json_file(
                "items.json",
                Ok(items(
                    &agents,
                    &browse,
                    catalog.as_ref().map_err(String::clone),
                )),
            ));
            files.extend(item_files(runtime, &agents, catalog.as_ref().ok()));
        }
        Err(problem) => files.push(json_file("items.json", Err(problem.clone()))),
    }
    let packs_root = root.clone();
    let packs_runtime = runtime.clone();
    let packs = tauri::async_runtime::spawn_blocking(move || {
        crate::packs::context(packs_runtime.as_deref(), &packs_root)
    })
    .await
    .map_err(|error| error.to_string())
    .and_then(|result| result)
    .map(|context| packs(&context.installed));
    files.push(json_file("packs.json", packs));
    files.push(json_file(
        "models.json",
        Ok(models(&crate::models::view(&root))),
    ));
    files.push(json_file(
        "secrets.json",
        Ok(secrets(&crate::secrets::view(&root))),
    ));
    files.push((
        "events.jsonl".to_string(),
        event_tail(&log_dir).into_bytes(),
    ));
    files
}

pub fn write_zip(path: &Path, files: &Files) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let partial = path.with_extension("zip.partial");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&partial)?);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in files {
        zip.start_file(name.as_str(), options)
            .map_err(std::io::Error::other)?;
        zip.write_all(bytes)?;
    }
    zip.finish().map_err(std::io::Error::other)?;
    std::fs::rename(&partial, path)
}

fn json_file(name: &str, value: Result<Value, String>) -> (String, Vec<u8>) {
    let value = value.unwrap_or_else(|problem| json!({ "error": scrub::error(&problem) }));
    let text = serde_json::to_string_pretty(&value).unwrap_or_default();
    (name.to_string(), text.into_bytes())
}

fn env(workspace: &WorkspaceState, runtime: Option<&Runtime>) -> Value {
    let (status, problems) = match &workspace.status {
        WorkspaceStatus::Ready => ("ready", Vec::new()),
        WorkspaceStatus::Failed { problems } => (
            "failed",
            problems
                .iter()
                .map(|problem| scrub::error(problem))
                .collect(),
        ),
    };
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "dive": env!("DIVE_COMMIT"),
        "os": crate::events::os_version(),
        "arch": std::env::consts::ARCH,
        "release": !cfg!(debug_assertions),
        "capturedAt": now_millis(),
        "workspace": {
            "root": scrub::home(&workspace.current.root),
            "default": workspace.is_default,
            "status": status,
            "problems": problems,
        },
        "store": runtime.map(|runtime| json!({
            "backend": format!("{:?}", runtime.config.storage.backend).to_lowercase(),
            "dataDir": scrub::home(&runtime.config.settings.data_dir.display().to_string()),
            "format": dive_store::STORE_FORMAT,
        })),
    })
}

fn ui_json(ui: &UiState, settings: &Settings, runs: &[ActivityItem]) -> Value {
    let mut state = serde_json::to_value(ui).unwrap_or_default();
    state["errors"] = json!(ui
        .errors
        .iter()
        .map(|error| scrub::error(error))
        .collect::<Vec<_>>());
    json!({
        "state": state,
        "settings": settings,
        "runs": runs,
    })
}

async fn session(runtime: &Runtime, id: &str) -> Result<Value, String> {
    let store = runtime.store().map_err(|error| format!("{error:#}"))?;
    let meta = store
        .get_session(id)
        .await
        .map_err(|error| error.to_string())?;
    let entries = store
        .load_entries(id, None)
        .await
        .map_err(|error| error.to_string())?;
    Ok(session_json(meta.as_ref(), &entries))
}

pub fn session_json(meta: Option<&SessionMeta>, entries: &[Entry]) -> Value {
    json!({
        "open": true,
        "meta": meta.map(|meta| json!({
            "id": meta.id,
            "kind": meta.kind,
            "owner": meta.agent,
            "active": meta.active_agent,
            "activeRun": meta.active_run,
            "messageCount": meta.message_count,
            "createdAt": meta.created_at,
            "updatedAt": meta.updated_at,
            "attachments": meta.attachments.iter().map(|attachment| &attachment.kind).collect::<Vec<_>>(),
            "project": meta.project.as_deref().map(scrub::home),
        })),
        "entries": entries.iter().map(entry_json).collect::<Vec<_>>(),
    })
}

const STRUCTURE_FIELDS: &[&str] = &[
    "kind",
    "agent",
    "caller",
    "final",
    "status",
    "plan",
    "step",
    "tool",
    "index",
    "is_error",
    "synthetic",
    "generation",
];

fn entry_json(entry: &Entry) -> Value {
    let mut value = json!({
        "seq": entry.seq,
        "run": entry.run_id,
        "path": entry.path,
        "parent": entry.parent,
        "at": entry.at,
        "author": entry.author,
        "ms": entry.ms,
        "usage": entry.usage,
        "span": entry.span_id,
    });
    let body = match &entry.body {
        EntryBody::Message { message } => {
            let mut body = message_json(message);
            body["kind"] = json!("message");
            body
        }
        EntryBody::Handoff {
            from,
            to,
            message,
            via,
        } => json!({
            "kind": "handoff",
            "from": from,
            "to": to,
            "via": via,
            "chars": message.chars().count(),
        }),
        EntryBody::Compaction { summary } => json!({
            "kind": "compaction",
            "chars": summary.chars().count(),
        }),
        other => structure_json(other),
    };
    if let (Value::Object(fields), Value::Object(body)) = (&mut value, body) {
        fields.extend(body);
    }
    value
}

fn structure_json(body: &EntryBody) -> Value {
    let Ok(Value::Object(fields)) = serde_json::to_value(body) else {
        return json!({});
    };
    let mut kept: serde_json::Map<String, Value> = fields
        .iter()
        .filter(|(key, value)| {
            STRUCTURE_FIELDS.contains(&key.as_str()) && !value.is_object() && !value.is_array()
        })
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    if let Some(error) = fields.get("error").and_then(Value::as_str) {
        kept.insert("error".to_string(), json!(scrub::error(error)));
    }
    Value::Object(kept)
}

fn message_json(message: &ChatMessage) -> Value {
    match message {
        ChatMessage::User { content, images } => json!({
            "role": "user",
            "chars": content.chars().count(),
            "images": images.len(),
        }),
        ChatMessage::Assistant {
            content,
            tool_calls,
            thinking,
        } => json!({
            "role": "assistant",
            "chars": content.as_deref().map_or(0, |text| text.chars().count()),
            "toolCalls": tool_calls.iter().map(|call| &call.name).collect::<Vec<_>>(),
            "thinkingBlocks": thinking.len(),
        }),
        ChatMessage::ToolResult {
            content, is_error, ..
        } => {
            let mut value = json!({
                "role": "tool_result",
                "chars": content.to_string().chars().count(),
                "isError": is_error,
            });
            if *is_error {
                value["error"] = json!(crate::events::error_text(content));
            }
            value
        }
    }
}

fn items(
    agents: &[AgentInfo],
    browse: &PlanBrowse,
    catalog: Result<&ToolCatalog, String>,
) -> Value {
    let tools = catalog.map(|catalog| {
        json!({
            "tools": catalog.tools.iter().filter(|tool| tool.group != ToolGroup::Mcp).map(|tool| json!({
                "name": tool.name,
                "group": tool.group,
                "owner": tool.owner,
                "official": tool.official,
                "readOnly": tool.read_only,
                "path": tool.path.as_deref().map(scrub::home),
                "secrets": tool.secrets.iter().map(|secret| &secret.name).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "mcpServers": catalog.servers.iter().map(|server| json!({
                "name": server.name,
                "transport": server.transport,
                "missing": server.missing,
                "filtered": server.filtered,
                "savedIn": server.saved_in.as_deref().map(scrub::home),
                "everywhere": server.everywhere,
            })).collect::<Vec<_>>(),
        })
    });
    json!({
        "agents": agents.iter().map(|agent| json!({
            "name": agent.name,
            "origin": agent.origin,
            "source": scrub::home(&agent.source),
            "official": agent.official,
            "overrides": agent.overrides,
            "path": agent.path.as_deref().map(scrub::home),
            "model": agent.model,
            "tools": agent.tools,
            "subagents": agent.subagents,
            "handoffs": agent.handoffs,
        })).collect::<Vec<_>>(),
        "plans": browse.plans.iter().map(|plan| json!({
            "identifier": plan.identifier,
            "origin": plan.origin,
            "source": scrub::home(&plan.source),
            "official": plan.official,
            "overrides": plan.overrides,
            "mode": plan.mode,
            "steps": plan.steps,
        })).collect::<Vec<_>>(),
        "brokenPlans": browse.broken.iter().map(|broken| json!({
            "label": scrub::home(&broken.label),
            "reason": scrub::error(&broken.reason),
        })).collect::<Vec<_>>(),
        "tools": tools.unwrap_or_else(|problem| json!({ "error": scrub::error(&problem) })),
    })
}

fn item_files(runtime: &Runtime, agents: &[AgentInfo], catalog: Option<&ToolCatalog>) -> Files {
    let mut paths: Vec<PathBuf> = agents
        .iter()
        .filter(|agent| agent.origin != Origin::Builtin || agent.overrides)
        .filter_map(|agent| agent.path.as_ref().map(PathBuf::from))
        .collect();
    paths.extend(
        crate::plans::browse(runtime)
            .plans
            .iter()
            .filter_map(|plan| runtime.find_plan_file(&plan.identifier)),
    );
    paths.extend(runtime.packs.plans().filter_map(|doc| doc.path.clone()));
    if let Some(catalog) = catalog {
        paths.extend(
            catalog
                .tools
                .iter()
                .filter(|tool| tool.group != ToolGroup::Mcp)
                .filter_map(|tool| tool.path.as_ref().map(PathBuf::from)),
        );
    }
    paths.sort();
    paths.dedup();
    paths
        .into_iter()
        .filter_map(|path| {
            let bytes = std::fs::read(&path).ok()?;
            Some((item_entry(&path), bytes))
        })
        .collect()
}

pub fn item_entry(path: &Path) -> String {
    let shown = scrub::home(&path.display().to_string());
    format!("items/{}", shown.trim_start_matches('/'))
}

fn packs(installed: &[loon_dive_ipc::PackInfo]) -> Value {
    json!(installed
        .iter()
        .map(|pack| json!({
            "name": pack.name,
            "layer": pack.layer,
            "tag": pack.tag,
            "git": pack.git,
            "official": pack.official,
            "modified": pack.modified,
            "unmet": pack.unmet,
            "dir": scrub::home(&pack.dir),
        }))
        .collect::<Vec<_>>())
}

fn models(view: &loon_dive_ipc::ModelsView) -> Value {
    json!({
        "blocked": view.blocked.as_deref().map(scrub::error),
        "problems": view.problems.iter().map(|problem| scrub::error(problem)).collect::<Vec<_>>(),
        "providers": view.providers.iter().map(|provider| json!({
            "name": provider.name,
            "kind": provider.kind,
            "key": provider.key,
            "keyNames": provider.key_names,
            "baseUrl": provider.base_url,
            "origin": provider.origin,
            "usedBy": provider.used_by,
        })).collect::<Vec<_>>(),
        "roles": view.roles.iter().map(|role| json!({
            "role": role.role,
            "provider": role.provider,
            "model": role.model,
            "kind": role.kind,
            "origin": role.origin,
            "fallbacks": role.fallbacks.iter().map(|fallback| json!({
                "provider": fallback.provider,
                "model": fallback.model,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "unpriced": view.unpriced,
    })
}

fn secrets(view: &loon_dive_ipc::SecretsView) -> Value {
    json!({
        "storeAvailable": view.store_available,
        "storeReason": view.store_reason.as_deref().map(scrub::error),
        "problems": view.problems.iter().map(|problem| scrub::error(problem)).collect::<Vec<_>>(),
        "secrets": view.secrets.iter().map(|secret| json!({
            "name": secret.name,
            "state": secret.state,
            "inUse": secret.in_use,
            "readError": secret.read_error.as_deref().map(scrub::error),
            "usedBy": secret.used_by.iter().map(|used| json!({
                "owner": used.owner,
                "field": used.field,
                "scope": used.scope,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

pub fn event_tail(dir: &Path) -> String {
    let mut lines: Vec<String> = [crate::events::ROTATED, crate::events::FILE]
        .iter()
        .filter_map(|file| std::fs::read_to_string(dir.join(file)).ok())
        .flat_map(|text| text.lines().map(str::to_string).collect::<Vec<_>>())
        .collect();
    let skip = lines.len().saturating_sub(EVENT_LINES);
    lines.drain(..skip);
    let mut text = lines.join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    text
}

fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or_default()
}

const README: &str = "# Dive snapshot

Diagnostics captured from Dive's ⌘K palette to send with a bug report. It holds no message text, tool inputs or outputs, config values or secret values, and the home directory is written as `~`.

| File | Contents |
| --- | --- |
| `env.json` | App version, graph commit, macOS version, workspace and its load problems, store |
| `ui.json` | The open section and selection, visible errors, window size, app settings, running turns and plan runs |
| `session.json` | The open session's structure: who spoke, handoffs, tool calls, timings, tokens, errors (500 characters at most), and message lengths |
| `items.json` | Every agent, plan and tool with its source, plus plans that failed to load and MCP server names |
| `items/` | The YAML of every agent, plan and tool file that isn't built in, under its path |
| `packs.json` | Installed packs, their versions and whether their files were edited |
| `models.json` | Model roles and providers by name, and whether each provider's key is set |
| `secrets.json` | Each secret's name, whether it is set, and what uses it |
| `events.jsonl` | The last 2,000 lines of Dive's event log |

A section that couldn't be read holds `{\"error\": ...}` instead.
";

#[cfg(test)]
mod tests;
