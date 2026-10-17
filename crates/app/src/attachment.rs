use crate::draft;
use graph_runtime::attachment::AttachmentHost;
use graph_runtime::workbench::attachment::{NetworkAttachment, NetworkState};
use loon_dive_ipc::{AttachmentState, AttachmentView, NetworkAttachmentView};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub fn network_view(network: &NetworkAttachment, root: &Path) -> AttachmentView {
    let current = network.attachment_view();
    let mut converted = draft::network(&current.network);
    draft::mark_secrets(&mut converted, root);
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

pub fn view(host: &Arc<dyn AttachmentHost>, root: &Path) -> Option<AttachmentView> {
    host.as_any()
        .downcast_ref::<NetworkAttachment>()
        .map(|network| network_view(network, root))
}

pub fn views(hosts: &[Arc<dyn AttachmentHost>], root: &Path) -> Vec<AttachmentView> {
    hosts.iter().filter_map(|host| view(host, root)).collect()
}

pub struct Attached {
    hosts: OnceLock<Vec<Arc<dyn AttachmentHost>>>,
    root: PathBuf,
}

impl Attached {
    pub fn new(root: PathBuf) -> Arc<Self> {
        Arc::new(Self {
            hosts: OnceLock::new(),
            root,
        })
    }

    pub fn hold(&self, hosts: &[Arc<dyn AttachmentHost>]) {
        let _ = self.hosts.set(hosts.to_vec());
    }

    pub fn view(&self, kind: &str) -> Option<AttachmentView> {
        self.hosts
            .get()?
            .iter()
            .find(|host| host.kind() == kind)
            .and_then(|host| view(host, &self.root))
    }
}
