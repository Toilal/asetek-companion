//! How the command line and the interface talk to the daemon: one JSON request
//! per line, answered by one JSON [`Reply`] per line, on a socket private to the user.

mod transport;
mod types;

pub use transport::{Endpoint, request, serve, start_daemon};
pub use types::*;

pub type Reply = Result<View, Failure>;
