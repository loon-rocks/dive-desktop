use crate::draft;
use crate::edit;
use dive_runtime::attachment::AttachmentHost;
use dive_runtime::evidence::EvidenceAttachment;
use dive_runtime::workbench::attachment::{NetworkAttachment, NetworkState};
use loon_dive_ipc::{AttachmentState, AttachmentView, NetworkAttachmentView};
use std::sync::{Arc, OnceLock};

pub fn network_view(network: &NetworkAttachment) -> AttachmentView {
    let current = network.attachment_view();
    let converted = draft::network(&current.network);
    let dirty = current.plan.as_ref().is_some_and(|plan| plan.dirty);
    AttachmentView::Network(NetworkAttachmentView {
        state: match current.state {
            NetworkState::Open => AttachmentState::Open,
            NetworkState::Saved => AttachmentState::Saved,
            NetworkState::Discarded => AttachmentState::Discarded,
        },
        saved: current.saved,
        network: converted,
        item: network.plan().map(|doc| draft::plan_item(&doc, dirty)),
    })
}

pub fn view(host: &Arc<dyn AttachmentHost>) -> Option<AttachmentView> {
    if !host.loaded() {
        return None;
    }
    let any = host.as_any();
    any.downcast_ref::<NetworkAttachment>()
        .map(network_view)
        .or_else(|| {
            any.downcast_ref::<EvidenceAttachment>()
                .and_then(EvidenceAttachment::evidence)
                .map(|evidence| AttachmentView::Evidence(edit::evidence_view(&evidence)))
        })
}

pub fn views(hosts: &[Arc<dyn AttachmentHost>]) -> Vec<AttachmentView> {
    hosts.iter().filter_map(view).collect()
}

#[derive(Default)]
pub struct Attached {
    hosts: OnceLock<Vec<Arc<dyn AttachmentHost>>>,
}

impl Attached {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn hold(&self, hosts: &[Arc<dyn AttachmentHost>]) {
        let _ = self.hosts.set(hosts.to_vec());
    }

    pub fn view(&self, kind: &str) -> Option<AttachmentView> {
        self.hosts
            .get()?
            .iter()
            .find(|host| host.kind() == kind)
            .and_then(view)
    }
}
