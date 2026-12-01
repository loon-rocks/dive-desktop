use anyhow::{bail, Context, Result};
use dive_core::user_tools::UserToolDoc;
use dive_core::user_tools::{ExecOutput, ToolKind};
use dive_core::{NullSink, ToolDef, ToolRegistry};
use dive_runtime::runtime::{Runtime, Workspace};
use loon_dive_ipc::{
    McpConnection, McpServerInfo, NeedsSignIn, NewMcpServer, Scope, ToolCatalog, ToolGroup,
    ToolInfo, ToolRuns, ToolSecret, TryResult,
};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn from_doc(
    doc: &UserToolDoc,
    name: String,
    group: ToolGroup,
    owner: &str,
    official: bool,
    scope: Scope,
) -> ToolInfo {
    ToolInfo {
        scope,
        name,
        short: doc.name.clone(),
        description: doc.description.clone(),
        group,
        owner: owner.to_string(),
        official,
        read_only: doc.read_only,
        input_schema: doc
            .input_schema
            .clone()
            .unwrap_or_else(|| serde_json::json!({"type": "object"})),
        output_schema: doc.output_schema.clone(),
        path: doc.path.as_ref().map(|p| p.display().to_string()),
        runs: Some(runs(&doc.kind)),
        yaml: source_text(doc),
        secrets: secrets(&doc.kind),
    }
}

pub fn secrets(kind: &ToolKind) -> Vec<ToolSecret> {
    let sources: Vec<(String, &str, Option<&str>)> = match kind {
        ToolKind::Exec { env, .. } => env
            .iter()
            .map(|(key, value)| (format!("env.{key}"), value.value(), value.description()))
            .collect(),
        ToolKind::Http { url, headers, .. } => {
            std::iter::once(("url".to_string(), url.as_str(), None))
                .chain(
                    headers
                        .iter()
                        .map(|(key, value)| (format!("headers.{key}"), value.as_str(), None)),
                )
                .collect()
        }
        _ => Vec::new(),
    };
    let mut found: Vec<ToolSecret> = Vec::new();
    for (field, value, description) in sources {
        for reference in dive_core::secrets::env_references(value) {
            if !dive_core::secrets::is_secret_name(reference.name)
                || found.iter().any(|secret| secret.name == reference.name)
            {
                continue;
            }
            found.push(ToolSecret {
                name: reference.name.to_string(),
                field: field.clone(),
                default: reference.default.map(str::to_string),
                description: description.map(str::to_string),
            });
        }
    }
    found
}

fn runs(kind: &ToolKind) -> ToolRuns {
    match kind {
        ToolKind::Exec {
            command,
            args,
            timeout_secs,
            output,
            env,
            ..
        } => ToolRuns {
            kind: "exec".to_string(),
            command: Some(command_line(command, args)),
            output: Some(
                match output {
                    ExecOutput::Json => "json",
                    ExecOutput::Text => "text",
                }
                .to_string(),
            ),
            model: None,
            timeout_secs: *timeout_secs,
            env: env
                .iter()
                .map(|(key, value)| (key.clone(), value.value().to_string()))
                .collect(),
        },
        ToolKind::Prompt { model, .. } => ToolRuns {
            kind: "prompt".to_string(),
            model: Some(model.clone().unwrap_or_else(|| "chat".to_string())),
            ..ToolRuns::default()
        },
        ToolKind::Reshape { .. } => ToolRuns {
            kind: "reshape".to_string(),
            ..ToolRuns::default()
        },
        ToolKind::Http {
            method,
            url,
            timeout_secs,
            output,
            ..
        } => ToolRuns {
            kind: "http".to_string(),
            command: Some(format!("{} {url}", method.as_str())),
            output: Some(
                match output {
                    ExecOutput::Json => "json",
                    ExecOutput::Text => "text",
                }
                .to_string(),
            ),
            timeout_secs: *timeout_secs,
            ..ToolRuns::default()
        },
        ToolKind::Decision { model, .. } => ToolRuns {
            kind: "decision".to_string(),
            model: model.clone(),
            ..ToolRuns::default()
        },
        ToolKind::Image { model, .. } => ToolRuns {
            kind: "image".to_string(),
            model: Some(model.clone().unwrap_or_else(|| "image".to_string())),
            ..ToolRuns::default()
        },
    }
}

pub fn command_line(command: &str, args: &[String]) -> String {
    std::iter::once(command.to_string())
        .chain(args.iter().map(|arg| {
            if arg.contains('\n') {
                "<script>".to_string()
            } else {
                arg.clone()
            }
        }))
        .collect::<Vec<_>>()
        .join(" ")
}

fn source_text(doc: &UserToolDoc) -> Option<String> {
    if let Some(path) = &doc.path {
        return std::fs::read_to_string(path).ok();
    }
    dive_core::user_tools::builtin_tool_sources()
        .iter()
        .find(|raw| {
            serde_yaml::from_str::<serde_yaml::Value>(raw)
                .ok()
                .and_then(|value| {
                    value
                        .get("name")
                        .and_then(|n| n.as_str())
                        .map(str::to_string)
                })
                .as_deref()
                == Some(doc.name.as_str())
        })
        .map(|raw| raw.to_string())
}

pub fn shown(root: &Path, path: &Path) -> String {
    match path.strip_prefix(root) {
        Ok(rest) => format!("./{}", rest.display()),
        Err(_) => crate::workspace::abbreviate(path),
    }
}

pub fn project_config(root: &Path) -> PathBuf {
    dive_config::legacy::project_dir(root).join("config.toml")
}

pub fn global_config() -> PathBuf {
    dive_config::expand_tilde(&dive_config::global_config_path())
}

fn raw_pairs(layer: &Path, name: &str, key: &str) -> Vec<(String, String)> {
    std::fs::read_to_string(layer)
        .ok()
        .and_then(|text| text.parse::<toml::Table>().ok())
        .and_then(|table| {
            table
                .get("mcp")?
                .get(name)?
                .get(key)?
                .as_table()
                .map(|pairs| {
                    pairs
                        .iter()
                        .map(|(k, v)| {
                            (
                                k.clone(),
                                v.as_str()
                                    .map(str::to_string)
                                    .unwrap_or_else(|| v.to_string()),
                            )
                        })
                        .collect()
                })
        })
        .unwrap_or_default()
}

pub fn from_def(def: &ToolDef, server: &str, scope: Scope) -> ToolInfo {
    let short = def
        .name
        .strip_prefix(&format!("{server}__"))
        .unwrap_or(&def.name)
        .to_string();
    ToolInfo {
        scope,
        name: def.name.clone(),
        short,
        description: def.description.clone(),
        group: ToolGroup::Mcp,
        owner: server.to_string(),
        official: false,
        read_only: def.read_only,
        input_schema: def.input_schema.clone(),
        output_schema: def.output_schema.clone(),
        path: None,
        runs: None,
        yaml: None,
        secrets: Vec::new(),
    }
}

pub fn config_target(root: &Path) -> PathBuf {
    let project = project_config(root);
    if project.exists() {
        project
    } else {
        global_config()
    }
}

pub fn save_target(root: &Path, everywhere: bool) -> Result<PathBuf> {
    if everywhere {
        Workspace::new(root).refuse_global_write()?;
        Ok(global_config())
    } else {
        Ok(project_config(root))
    }
}

pub fn catalog(runtime: &Runtime, root: &Path) -> Result<ToolCatalog> {
    let docs = runtime.tool_docs()?;
    let context = runtime.list_context_or_default();
    let mut tools: Vec<ToolInfo> = Vec::new();
    tools.extend(docs.user.iter().map(|doc| {
        from_doc(
            doc,
            format!("user__{}", doc.name),
            ToolGroup::User,
            "User",
            false,
            doc.path.as_deref().map_or(Scope::Global, |path| {
                crate::catalog::scope(context.scope_of_path(path))
            }),
        )
    }));
    for (source, pack_docs) in &docs.packs {
        let official = crate::agents::official_pack(runtime, &source.name);
        tools.extend(pack_docs.iter().map(|doc| {
            from_doc(
                doc,
                format!("{}__tool__{}", source.name, doc.name),
                ToolGroup::Pack,
                &source.name,
                official,
                Scope::Pack,
            )
        }));
    }
    tools.extend(docs.builtins.iter().map(|doc| {
        from_doc(
            doc,
            format!("builtin__{}", doc.name),
            ToolGroup::Builtin,
            "Built-in",
            false,
            Scope::Builtin,
        )
    }));
    let sign_ins = runtime.registry.sign_ins();
    let servers = runtime
        .config
        .mcp
        .iter()
        .map(|(name, server)| {
            let layer = defining_layer(root, name);
            let sign_in = sign_ins
                .as_ref()
                .zip(server.url.as_deref())
                .and_then(|(sign_ins, url)| sign_ins.status(url).ok().flatten())
                .map(crate::sign_in::shown);
            McpServerInfo {
                name: name.clone(),
                transport: if server.url.is_some() {
                    "http"
                } else {
                    "stdio"
                }
                .to_string(),
                target: match (&server.url, &server.command) {
                    (Some(url), _) => url.clone(),
                    (None, Some(command)) => std::iter::once(command.clone())
                        .chain(server.args.iter().cloned())
                        .collect::<Vec<_>>()
                        .join(" "),
                    (None, None) => String::new(),
                },
                description: server.description.clone(),
                missing: server.missing_env.iter().map(|m| m.var.clone()).collect(),
                filtered: server.include_tools.is_some() || !server.exclude_tools.is_empty(),
                headers: layer
                    .as_deref()
                    .map(|layer| raw_pairs(layer, name, "headers"))
                    .unwrap_or_default(),
                env: layer
                    .as_deref()
                    .map(|layer| raw_pairs(layer, name, "env"))
                    .unwrap_or_default(),
                saved_in: layer.as_deref().map(|layer| shown(root, layer)),
                everywhere: layer.as_deref() == Some(global_config().as_path()),
                sign_in,
            }
        })
        .collect();
    Ok(ToolCatalog {
        tools,
        servers,
        config_path: crate::workspace::abbreviate(&config_target(root)),
        project_config: shown(root, &project_config(root)),
        global_config: crate::workspace::abbreviate(&global_config()),
        in_project: !dive_runtime::runtime::Workspace::new(root).is_global(),
        isolated: dive_runtime::runtime::Workspace::new(root).is_isolated(),
    })
}

pub async fn connect(runtime: &Runtime, server: &str) -> McpConnection {
    let started = std::time::Instant::now();
    let scope = crate::catalog::server_scope(&runtime.list_context_or_default(), server);
    let outcome = runtime.registry.connect(server).await;
    let millis = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    match outcome {
        Ok(defs) => McpConnection {
            server: server.to_string(),
            error: None,
            tools: defs
                .iter()
                .map(|def| from_def(def, server, scope))
                .collect(),
            millis,
            needs_sign_in: None,
        },
        Err(error) => McpConnection {
            server: server.to_string(),
            needs_sign_in: match &error {
                dive_core::ToolError::NeedsSignIn { expired: true, .. } => {
                    Some(NeedsSignIn::Expired)
                }
                dive_core::ToolError::NeedsSignIn { .. } => Some(NeedsSignIn::First),
                _ => None,
            },
            error: Some(error.to_string()),
            tools: Vec::new(),
            millis,
        },
    }
}

pub async fn try_tool(runtime: &Runtime, name: &str, input: Value) -> Result<TryResult> {
    let store = runtime.store()?;
    let toolbox = runtime.toolbox(&store, Arc::new(NullSink)).await?;
    let started = std::time::Instant::now();
    let outcome = toolbox.invoke(name, input).await;
    let millis = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    Ok(match outcome {
        Ok(outcome) => TryResult {
            output: serde_json::to_string_pretty(&outcome.result)?,
            is_error: outcome.is_error,
            millis,
        },
        Err(error) => TryResult {
            output: error.to_string(),
            is_error: true,
            millis,
        },
    })
}

pub fn valid_server_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
        && !name.contains("__")
}

pub fn add_server(path: &Path, server: &NewMcpServer) -> Result<()> {
    if !valid_server_name(&server.name) {
        bail!("server names use lowercase letters, digits, - and _ (no double underscore)");
    }
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let mut doc: toml_edit::DocumentMut = text
        .parse()
        .with_context(|| format!("parsing {}", path.display()))?;
    if !doc.contains_key("mcp") {
        let mut table = toml_edit::Table::new();
        table.set_implicit(true);
        doc.insert("mcp", toml_edit::Item::Table(table));
    }
    let mcp = doc["mcp"].as_table_mut().context("[mcp] is not a table")?;
    if mcp.contains_key(&server.name) {
        bail!("an MCP server named {} already exists", server.name);
    }
    let mut entry = toml_edit::Table::new();
    if let Some(description) = server
        .description
        .as_deref()
        .map(str::trim)
        .filter(|d| !d.is_empty())
    {
        entry.insert("description", toml_edit::value(description));
    }
    match (&server.url, &server.command) {
        (Some(url), _) if !url.trim().is_empty() => {
            entry.insert("url", toml_edit::value(url.trim()));
        }
        (_, Some(command)) if !command.trim().is_empty() => {
            entry.insert("command", toml_edit::value(command.trim()));
            let mut args = toml_edit::Array::new();
            for arg in &server.args {
                args.push(arg.as_str());
            }
            entry.insert("args", toml_edit::value(args));
        }
        _ => bail!("give a command for a stdio server or a URL for an HTTP server"),
    }
    let http = server
        .url
        .as_deref()
        .is_some_and(|url| !url.trim().is_empty());
    let (key, pairs) = if http {
        ("headers", &server.headers)
    } else {
        ("env", &server.env)
    };
    let pairs: Vec<&(String, String)> = pairs
        .iter()
        .filter(|(name, _)| !name.trim().is_empty())
        .collect();
    if !pairs.is_empty() {
        let mut table = toml_edit::Table::new();
        for (name, value) in pairs {
            table.insert(name.trim(), toml_edit::value(value.as_str()));
        }
        entry.insert(key, toml_edit::Item::Table(table));
    }
    mcp.insert(&server.name, toml_edit::Item::Table(entry));
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let staged = path.with_extension("toml.tmp");
    std::fs::write(&staged, doc.to_string())?;
    std::fs::rename(staged, path)?;
    Ok(())
}

pub fn app_secret_name(server: &str) -> String {
    let mut name: String = server
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect();
    if name.starts_with(|ch: char| ch.is_ascii_digit()) {
        name.insert(0, '_');
    }
    format!("{name}_OAUTH_SECRET")
}

pub fn set_app(root: &Path, server: &str, client_id: &str, client_secret: &str) -> Result<()> {
    let path = defining_layer(root, server)
        .with_context(|| format!("{server} isn't defined in this workspace's config files"))?;
    let client_id = client_id.trim();
    anyhow::ensure!(!client_id.is_empty(), "the client ID is empty");
    let secret = (!client_secret.trim().is_empty()).then(|| app_secret_name(server));
    if let Some(name) = &secret {
        let scope = if path == global_config() {
            loon_dive_ipc::SecretScope::Shared
        } else {
            loon_dive_ipc::SecretScope::Project
        };
        crate::secrets::set(root, name, client_secret.trim(), scope)?;
    }
    write_app(&path, server, client_id, secret.as_deref())
}

fn write_app(path: &Path, server: &str, client_id: &str, secret: Option<&str>) -> Result<()> {
    let raw =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut doc: toml_edit::DocumentMut = raw
        .parse()
        .with_context(|| format!("parsing {}", path.display()))?;
    let entry = doc
        .get_mut("mcp")
        .and_then(|mcp| mcp.get_mut(server))
        .and_then(toml_edit::Item::as_table_like_mut)
        .with_context(|| format!("[mcp.{server}] isn't a table in {}", path.display()))?;
    let mut app = toml_edit::Table::new();
    app.insert("client_id", toml_edit::value(client_id));
    if let Some(name) = secret {
        app.insert("client_secret", toml_edit::value(format!("${{{name}}}")));
    }
    entry.insert("oauth", toml_edit::Item::Table(app));
    std::fs::write(path, doc.to_string()).with_context(|| format!("writing {}", path.display()))
}

pub fn remove_server(path: &Path, name: &str) -> Result<()> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut doc: toml_edit::DocumentMut = text.parse()?;
    let removed = doc
        .get_mut("mcp")
        .and_then(toml_edit::Item::as_table_like_mut)
        .and_then(|mcp| mcp.remove(name));
    if removed.is_none() {
        bail!(
            "{name} is not defined in {}; it may come from another config layer",
            path.display()
        );
    }
    let staged = path.with_extension("toml.tmp");
    std::fs::write(&staged, doc.to_string())?;
    std::fs::rename(staged, path)?;
    Ok(())
}

pub fn defining_layer(root: &Path, name: &str) -> Option<PathBuf> {
    Workspace::new(root)
        .layers()
        .into_iter()
        .map(|path| {
            let full = dive_config::expand_tilde(&path);
            if full.is_relative() {
                root.join(full)
            } else {
                full
            }
        })
        .rev()
        .find(|path| {
            std::fs::read_to_string(path)
                .ok()
                .and_then(|text| text.parse::<toml::Table>().ok())
                .and_then(|table| table.get("mcp").and_then(|mcp| mcp.get(name)).map(|_| ()))
                .is_some()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_lines_hide_inline_scripts() {
        assert_eq!(
            command_line(
                "bash",
                &[
                    "-ceuo".to_string(),
                    "pipefail".to_string(),
                    "set -x\necho hi".to_string(),
                    "{{input.version}}".to_string()
                ]
            ),
            "bash -ceuo pipefail <script> {{input.version}}"
        );
    }

    #[test]
    fn project_paths_show_relative_to_the_workspace() {
        let root = Path::new("/work/graph");
        assert_eq!(
            shown(root, &root.join(".dive/config.toml")),
            "./.dive/config.toml"
        );
    }

    #[test]
    fn server_names_are_conservative() {
        assert!(valid_server_name("linear"));
        assert!(valid_server_name("my-server_2"));
        assert!(!valid_server_name("Linear"));
        assert!(!valid_server_name("a__b"));
        assert!(!valid_server_name(""));
    }

    #[test]
    fn an_app_goes_under_the_servers_oauth_table_with_its_secret_as_a_reference() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(
            &path,
            "# mine\n[mcp.github]\nurl = \"https://api.githubcopilot.com/mcp/\"\n",
        )
        .unwrap();
        write_app(&path, "github", "Ov23liApp", Some("GITHUB_OAUTH_SECRET")).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.starts_with("# mine\n"));
        let table: toml::Table = written.parse().unwrap();
        assert_eq!(
            table["mcp"]["github"]["oauth"]["client_id"].as_str(),
            Some("Ov23liApp")
        );
        assert_eq!(
            table["mcp"]["github"]["oauth"]["client_secret"].as_str(),
            Some("${GITHUB_OAUTH_SECRET}")
        );
        assert!(write_app(&path, "ghost", "x", None).is_err());
    }

    #[test]
    fn app_secrets_are_named_after_the_server() {
        assert_eq!(app_secret_name("github"), "GITHUB_OAUTH_SECRET");
        assert_eq!(app_secret_name("my-gh.2"), "MY_GH_2_OAUTH_SECRET");
        assert_eq!(app_secret_name("9x"), "_9X_OAUTH_SECRET");
    }

    #[test]
    fn adding_and_removing_servers_edits_only_the_mcp_table() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "version = 4\n\n[settings]\ndata_dir = \"/tmp/x\"\n").unwrap();
        add_server(
            &path,
            &NewMcpServer {
                name: "everything".to_string(),
                command: Some("npx".to_string()),
                args: vec![
                    "-y".to_string(),
                    "@modelcontextprotocol/server-everything".to_string(),
                ],
                env: vec![("TOKEN".to_string(), "${EVERYTHING_TOKEN}".to_string())],
                ..NewMcpServer::default()
            },
        )
        .unwrap();
        add_server(
            &path,
            &NewMcpServer {
                name: "linear".to_string(),
                url: Some("https://mcp.linear.app/mcp".to_string()),
                description: Some("Issues in Linear".to_string()),
                headers: vec![(
                    "Authorization".to_string(),
                    "Bearer ${LINEAR_API_KEY}".to_string(),
                )],
                ..NewMcpServer::default()
            },
        )
        .unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("version = 4\n"), "{text}");
        let table: toml::Table = text.parse().unwrap();
        assert_eq!(table["mcp"]["everything"]["command"].as_str(), Some("npx"));
        assert_eq!(
            table["mcp"]["linear"]["url"].as_str(),
            Some("https://mcp.linear.app/mcp")
        );
        assert_eq!(
            table["mcp"]["linear"]["description"].as_str(),
            Some("Issues in Linear")
        );
        assert_eq!(
            table["mcp"]["linear"]["headers"]["Authorization"].as_str(),
            Some("Bearer ${LINEAR_API_KEY}")
        );
        assert_eq!(
            table["mcp"]["everything"]["env"]["TOKEN"].as_str(),
            Some("${EVERYTHING_TOKEN}")
        );
        assert_eq!(
            raw_pairs(&path, "linear", "headers"),
            vec![(
                "Authorization".to_string(),
                "Bearer ${LINEAR_API_KEY}".to_string()
            )]
        );
        assert!(add_server(
            &path,
            &NewMcpServer {
                name: "linear".to_string(),
                command: Some("x".to_string()),
                ..NewMcpServer::default()
            }
        )
        .is_err());
        assert!(add_server(
            &path,
            &NewMcpServer {
                name: "empty".to_string(),
                ..NewMcpServer::default()
            }
        )
        .is_err());

        remove_server(&path, "everything").unwrap();
        let table: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
        assert!(table["mcp"].get("everything").is_none());
        assert_eq!(table["settings"]["data_dir"].as_str(), Some("/tmp/x"));
        assert!(remove_server(&path, "everything").is_err());
    }

    #[test]
    fn http_tools_list_the_secrets_in_their_url_and_headers() {
        let kind: ToolKind = serde_yaml::from_str(
            "kind: http\nmethod: GET\nurl: \"${APP_URL:-http://localhost:8080}/issues?key=${TRACKER_KEY}\"\nheaders:\n  X-Api-Key: \"${TRACKER_KEY}\"\n  X-Org: \"${ORG_TOKEN}\"\n",
        )
        .unwrap();
        let found: Vec<(String, String)> = secrets(&kind)
            .into_iter()
            .map(|secret| (secret.name, secret.field))
            .collect();
        assert_eq!(
            found,
            vec![
                ("APP_URL".to_string(), "url".to_string()),
                ("TRACKER_KEY".to_string(), "url".to_string()),
                ("ORG_TOKEN".to_string(), "headers.X-Org".to_string()),
            ]
        );
        assert_eq!(
            runs(&kind).command.as_deref(),
            Some("GET ${APP_URL:-http://localhost:8080}/issues?key=${TRACKER_KEY}")
        );
    }
}
