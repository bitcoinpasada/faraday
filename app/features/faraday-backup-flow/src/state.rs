use faraday_kernel::Flow;

use crate::BackupFlow;

/// The state of the flow: the kernel's part and the flow's own.
pub type State = Flow<BackupFlow>;
