//! The app started again (a data folder changed): the new process waits for the old one to end, so it
//! does not find it still running (single instance) and leave. rust-common's `common-system`.

pub use common_system::process_wait;
