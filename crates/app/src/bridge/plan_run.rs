use super::interlocutor::{Asks, OnWait, UiInterlocutor};
use super::sink::ChannelSink;
use super::Emit;
use dive_core::Store;
use dive_runtime::cancel::CancelHandle;
use dive_runtime::runtime::{PipelineHooks, Runtime};
use loon_dive_ipc::PlanRunResult;
use std::sync::Arc;

#[allow(clippy::too_many_arguments)]
pub async fn run(
    runtime: &Runtime,
    store: Arc<dyn Store>,
    identifier: &str,
    input: serde_json::Value,
    emit: Emit,
    asks: Arc<Asks>,
    on_wait: OnWait,
    cancel: CancelHandle,
) -> Result<PlanRunResult, String> {
    let hooks = PipelineHooks {
        interlocutor: Some(Arc::new(UiInterlocutor::new(emit.clone(), asks, on_wait))),
        cancel: Some(cancel),
        ..Default::default()
    };
    let sink: Arc<dyn dive_core::EventSink> = Arc::new(ChannelSink::new(emit));
    let run = runtime.plan_run(sink.clone(), identifier);
    let pipeline = runtime
        .pipeline_with(&store, sink, hooks)
        .await
        .map_err(|error| format!("{error:#}"))?;
    let call = run.scope(pipeline.call_plan(identifier, input)).await;
    Ok(PlanRunResult {
        result: call.result,
        is_error: call.is_error,
        aborted: call.aborted,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use dive_runtime::runtime::{RuntimeOptions, Workspace};
    use std::io::{BufRead, BufReader, Write};
    use std::sync::Mutex;

    fn app() -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let headers = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    let line = line.trim_end().to_string();
                    if line.is_empty() {
                        break;
                    }
                    if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap();
                    }
                    headers.lock().unwrap().push(line);
                }
                let mut body = vec![0; length];
                std::io::Read::read_exact(&mut reader, &mut body).unwrap();
                let reply = "{\"ok\":true}";
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{reply}",
                    reply.len()
                )
                .unwrap();
            }
        });
        (base, seen)
    }

    fn project(dir: &std::path::Path, base: &str) -> Workspace {
        let dive = dir.join(".dive");
        std::fs::create_dir_all(dive.join("tools")).unwrap();
        std::fs::create_dir_all(dive.join("plans")).unwrap();
        std::fs::write(
            dive.join("config.toml"),
            format!(
                "version = {version}\n\
                 [project]\nisolate = true\n\
                 [settings]\ndata_dir = \"{data}\"\n\
                 [http]\ntoken_origins = [\"{base}\"]\n\
                 [identities.ada]\ntenant = \"acme\"\nuser = \"ada@example.com\"\n\
                 [dev]\nidentity = \"ada\"\n",
                version = dive_config::CONFIG_FORMAT,
                data = dir.join("data").display(),
            ),
        )
        .unwrap();
        std::fs::write(
            dive.join("tools/get_site.yaml"),
            format!(
                "name: get_site\ndescription: Returns a site.\nkind: http\nmethod: POST\nurl: {base}/get_site\n\
                 input_schema:\n  type: object\n  properties: {{}}\n"
            ),
        )
        .unwrap();
        std::fs::write(
            dive.join("plans/smoke.yaml"),
            "identifier: smoke\nname: Smoke\ndescription: Reads the site.\n\
             steps:\n  - id: E0\n    tool_name: user__get_site\n    input: {}\n    reasoning: Reads the site.\n\
             finish:\n  output:\n    site: \"{{E0}}\"\n",
        )
        .unwrap();
        Workspace::new(dir)
    }

    #[tokio::test]
    async fn a_plan_run_sends_the_dev_identity_run_token_to_http_tools() {
        let (base, seen) = app();
        let dir = tempfile::tempdir().unwrap();
        let options = RuntimeOptions {
            storage_backend: Some("memory".to_string()),
            ..Default::default()
        };
        let runtime = Runtime::open(&project(dir.path(), &base), options).unwrap();
        let store = runtime.store().unwrap();
        let result = run(
            &runtime,
            store,
            "smoke",
            serde_json::json!({}),
            Arc::new(|_| {}),
            Arc::new(Asks::default()),
            Arc::new(|_| {}),
            CancelHandle::new(),
        )
        .await
        .unwrap();
        assert!(!result.is_error, "{}", result.result);
        let headers = seen.lock().unwrap().clone();
        assert!(
            headers.iter().any(|line| line
                .to_ascii_lowercase()
                .starts_with("authorization: bearer ")),
            "{headers:?}"
        );
    }
}
