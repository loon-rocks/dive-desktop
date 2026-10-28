use dive_runtime::runtime::{Runtime, Workspace};
use loon_dive_ipc::{McpSignIn, SignInScope, SignInStart};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{oneshot, Mutex};
use tokio::task::JoinHandle;

#[derive(Default)]
pub struct SignIns {
    waiting: Mutex<HashMap<String, JoinHandle<anyhow::Result<()>>>>,
    cancels: Mutex<HashMap<String, oneshot::Sender<()>>>,
}

pub fn shown(sign_in: dive_mcp::SignIn) -> McpSignIn {
    McpSignIn {
        scope: match sign_in.scope {
            dive_mcp::SignInScope::Project => SignInScope::Project,
            dive_mcp::SignInScope::Global => SignInScope::Global,
        },
        signed_in_at: sign_in.signed_in_at,
        access: sign_in.access,
    }
}

pub fn engine(scope: SignInScope) -> dive_mcp::SignInScope {
    match scope {
        SignInScope::Project => dive_mcp::SignInScope::Project,
        SignInScope::Global => dive_mcp::SignInScope::Global,
    }
}

impl SignIns {
    pub async fn start(
        &self,
        runtime: Arc<Runtime>,
        root: PathBuf,
        server: String,
        scope: Option<SignInScope>,
    ) -> Result<SignInStart, String> {
        self.cancel(&server).await;
        let (address_tx, address_rx) = oneshot::channel::<String>();
        let (cancel_tx, cancel_rx) = oneshot::channel::<()>();
        let name = server.clone();
        let task = tokio::spawn(async move {
            let workspace = Workspace::new(root);
            let open = move |address: &str| {
                if let Err(error) = std::process::Command::new("open").arg(address).spawn() {
                    eprintln!("couldn't open the browser for sign-in: {error}");
                }
                let _ = address_tx.send(address.to_string());
            };
            let cancelled = async move {
                let _ = cancel_rx.await;
            };
            dive_runtime::ops::mcp::sign_in(
                &runtime.registry,
                &workspace,
                &name,
                scope.map(engine),
                open,
                cancelled,
            )
            .await
            .map(|_| ())
        });
        match address_rx.await {
            Ok(address) => {
                self.waiting.lock().await.insert(server.clone(), task);
                self.cancels.lock().await.insert(server, cancel_tx);
                Ok(SignInStart::Opened { address })
            }
            Err(_) => match task.await {
                Ok(Err(error)) if error.downcast_ref::<dive_mcp::NeedsApp>().is_some() => {
                    Ok(SignInStart::NeedsApp {
                        callback: dive_mcp::APP_CALLBACK.to_string(),
                    })
                }
                Ok(Err(error)) => Err(format!("{error:#}")),
                Ok(Ok(())) => Err("the sign-in ended before opening the browser".to_string()),
                Err(error) => Err(error.to_string()),
            },
        }
    }

    pub async fn finish(&self, server: &str) -> Result<(), String> {
        let task = self
            .waiting
            .lock()
            .await
            .remove(server)
            .ok_or_else(|| format!("no sign-in to {server} is waiting"))?;
        let result = task.await.map_err(|error| error.to_string());
        self.cancels.lock().await.remove(server);
        result?.map_err(|error| format!("{error:#}"))
    }

    pub async fn cancel(&self, server: &str) {
        if let Some(cancel) = self.cancels.lock().await.remove(server) {
            let _ = cancel.send(());
        }
    }
}
