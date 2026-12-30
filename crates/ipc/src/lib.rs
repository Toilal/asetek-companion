//! How the command line and the interface talk to the daemon: one JSON request
//! per line, answered by one JSON [`Reply`] per line, on a socket private to the user.

mod transport;
mod types;

pub use transport::{Endpoint, build_of, request, serve, start_daemon, stop_daemon};
pub use types::*;

/// Version of these programs, with the commit for a development build: `0.1.0+1a2b3c4`.
pub const VERSION: &str = env!("COMPANION_VERSION");

pub type Reply = Result<View, Failure>;
