use super::interlocutor::{Asks, OnWait, UiInterlocutor};
use super::sink::ChannelSink;
use super::Emit;
use graph_core::Store;
use graph_runtime::cancel::CancelHandle;
use graph_runtime::runtime::{PipelineHooks, Runtime};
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
    let sink = Arc::new(ChannelSink::new(emit));
    let pipeline = runtime
        .pipeline_with(&store, sink, hooks)
        .await
        .map_err(|error| format!("{error:#}"))?;
    let call = pipeline.call_plan(identifier, input).await;
    Ok(PlanRunResult {
        result: call.result,
        is_error: call.is_error,
        aborted: call.aborted,
    })
}
