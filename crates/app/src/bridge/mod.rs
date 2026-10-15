pub mod interlocutor;
pub mod runs;
pub mod sink;
pub mod turn;

use loon_dive_ipc::RunEvent;
use std::sync::Arc;

pub type Emit = Arc<dyn Fn(RunEvent) + Send + Sync>;
