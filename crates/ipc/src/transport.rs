use std::{
    env, io,
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, UNIX_EPOCH},
};

use interprocess::local_socket::{ListenerOptions, Name, Stream, prelude::*};

use serde::{Deserialize, de::DeserializeOwned};

use crate::{Failure, Reply, Request, VERSION};

const DAEMON: &str = "asetek-companiond";
const MAX_REQUEST: u64 = 64 * 1024;

/// Address of the daemon, one per user.
#[derive(Clone)]
pub struct Endpoint(String);

impl Endpoint {
    pub fn user() -> io::Result<Self> {
        #[cfg(windows)]
        let address = {
            let user = env::var("USERNAME").unwrap_or_default();
            format!("asetek-companion-{}", user.replace(['\\', '/'], "_"))
        };
        #[cfg(unix)]
        let address = {
            let dirs = directories::BaseDirs::new().ok_or(io::ErrorKind::NotFound)?;
            // Private to the user, unlike /tmp.
            let dir = dirs.runtime_dir().unwrap_or(dirs.cache_dir());
            dir.join("asetek-companion.sock")
                .to_string_lossy()
                .into_owned()
        };
        Ok(Self(address))
    }

    #[cfg(windows)]
    fn name(&self) -> io::Result<Name<'_>> {
        use interprocess::local_socket::GenericNamespaced;
        self.0.as_str().to_ns_name::<GenericNamespaced>()
    }

    #[cfg(unix)]
    fn name(&self) -> io::Result<Name<'_>> {
        use interprocess::local_socket::GenericFilePath;
        self.0.as_str().to_fs_name::<GenericFilePath>()
    }

    fn connect(&self) -> io::Result<Stream> {
        Stream::connect(self.name()?)
    }
}

/// Sends one request to the daemon.
pub fn request(endpoint: &Endpoint, request: &Request) -> Reply {
    let stream = endpoint.connect().map_err(|_| Failure::NoDaemon)?;
    exchange(stream, request).map_err(Failure::other)?
}

fn exchange<T: DeserializeOwned>(stream: Stream, request: &Request) -> io::Result<T> {
    let mut stream = BufReader::new(stream);
    send(stream.get_mut(), request)?;
    let mut line = String::new();
    stream.read_line(&mut line)?;
    Ok(serde_json::from_str(&line)?)
}

fn send(stream: &mut Stream, value: &impl serde::Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(value)?;
    line.push(b'\n');
    stream.write_all(&line)
}

/// Starts answering requests in the background. Fails with `AddrInUse` if a
/// daemon is already there.
pub fn serve(
    endpoint: &Endpoint,
    handler: impl Fn(Request) -> Reply + Clone + Send + 'static,
) -> io::Result<()> {
    if endpoint.connect().is_ok() {
        return Err(io::ErrorKind::AddrInUse.into());
    }
    // Left behind by a daemon that was killed.
    #[cfg(unix)]
    let _ = std::fs::remove_file(&endpoint.0);

    let listener = ListenerOptions::new()
        .name(endpoint.name()?)
        .create_sync()?;
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let handler = handler.clone();
            thread::spawn(move || answer(stream, handler));
        }
    });
    Ok(())
}

fn answer(stream: Stream, handler: impl Fn(Request) -> Reply) -> io::Result<()> {
    let mut stream = BufReader::new(stream);
    loop {
        let mut line = String::new();
        if stream.by_ref().take(MAX_REQUEST).read_line(&mut line)? == 0 {
            return Ok(());
        }
        let reply = serde_json::from_str(&line)
            .map_err(Failure::other)
            .and_then(&handler);
        send(stream.get_mut(), &reply)?;
    }
}

/// Tells two builds of the same version apart: when `program` was written, in
/// milliseconds. 0 if unknown.
pub fn build_of(program: &Path) -> u64 {
    let modified = program.metadata().and_then(|m| m.modified());
    let age = modified
        .ok()
        .and_then(|at| at.duration_since(UNIX_EPOCH).ok());
    age.and_then(|age| age.as_millis().try_into().ok())
        .unwrap_or(0)
}

/// The part of a [`View`](crate::View) that daemons of every version send.
#[derive(Default, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(default)]
struct Release {
    #[serde(deserialize_with = "numbers")]
    version: Vec<u64>,
    build: u64,
}

fn numbers<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<u64>, D::Error> {
    Ok(parse_version(&String::deserialize(from)?))
}

/// Without the commit, which has no order.
fn parse_version(version: &str) -> Vec<u64> {
    let version = version.split('+').next().unwrap_or_default();
    version.split('.').map_while(|n| n.parse().ok()).collect()
}

/// Whether the daemon that answers is older than `program`.
fn is_outdated(stream: Stream, program: &Path) -> bool {
    let build = build_of(program);
    if build == 0 {
        return false;
    }
    let ours = Release {
        version: parse_version(VERSION),
        build,
    };
    let running: io::Result<Result<Release, Failure>> = exchange(stream, &Request::State);
    match running {
        Ok(running) => running.unwrap_or_default() < ours,
        Err(_) => true,
    }
}

/// Stops the daemon and waits for its end.
pub fn stop_daemon(endpoint: &Endpoint) -> Result<(), Failure> {
    let stream = endpoint.connect().map_err(|_| Failure::NoDaemon)?;
    // It may already be stopping, and end before it answers.
    let _ = exchange::<serde_json::Value>(stream, &Request::Quit);
    for _ in 0..100 {
        if endpoint.connect().is_err() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }
    Err(Failure::other("the companion service does not stop"))
}

/// Starts the daemon installed next to this program, and waits for it. If an
/// older one is running, replaces it.
pub fn start_daemon(endpoint: &Endpoint) -> Result<(), Failure> {
    let program = env::current_exe()
        .map_err(Failure::other)?
        .with_file_name(format!("{DAEMON}{}", env::consts::EXE_SUFFIX));
    if let Ok(stream) = endpoint.connect() {
        if !is_outdated(stream, &program) {
            return Ok(());
        }
        match stop_daemon(endpoint) {
            Ok(()) | Err(Failure::NoDaemon) => {}
            Err(e) => return Err(e),
        }
    }
    let mut command = Command::new(&program);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // It must outlive the terminal it was started from.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x8;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;
        command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
        // Otherwise it keeps our output open: a script reading it would wait forever.
        command.inherit_handles(false);
    }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    command.spawn().map_err(|e| Failure::Other {
        detail: format!("cannot start {}: {e}", program.display()),
    })?;
    for _ in 0..100 {
        if endpoint.connect().is_ok() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }
    Err(Failure::NoDaemon)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Message, Setting, Source, Switched, View};

    fn endpoint(test: &str) -> Endpoint {
        let id = format!("asetek-companion-test-{test}-{}", std::process::id());
        #[cfg(unix)]
        let id = env::temp_dir().join(id).to_string_lossy().into_owned();
        Endpoint(id)
    }

    #[test]
    fn orders_releases() {
        let release = |json| serde_json::from_str::<Release>(json).unwrap();
        let current = release(r#"{"version":"0.9.0","build":5,"other":[]}"#);
        assert!(release(r#"{"version":"0.9.0"}"#) < current);
        assert!(release(r#"{"version":"0.9.0","build":4}"#) < current);
        assert!(release(r#"{"version":"0.9.0+1a2b3c4","build":4}"#) < current);
        assert!(release(r#"{"version":"0.9.0+1a2b3c4","build":5}"#) == current);
        assert!(release(r#"{"version":"0.8.9","build":6}"#) < current);
        assert!(release(r#"{"version":"0.10.0","build":4}"#) > current);
        assert!(release(r#"{"version":"0.9.0","build":5}"#) == current);
    }

    #[test]
    fn requests_reach_the_daemon_and_come_back() {
        let endpoint = endpoint("round-trip");
        assert_eq!(request(&endpoint, &Request::State), Err(Failure::NoDaemon));

        let view = View {
            message: Some(Message::Switched(Switched {
                profile: "Été".into(),
                changed: true,
                source: Source::Modified,
            })),
            error: Some(Failure::NoBase),
            ..View::default()
        };
        let expected = view.clone();
        serve(&endpoint, move |request| match request {
            Request::State => Ok(view.clone()),
            Request::Activate { name, .. } => Err(Failure::NoProfile { name }),
            Request::Set {
                option: Setting::Language(None),
            } => Err(Failure::ProfilesChanged),
            _ => panic!("unexpected"),
        })
        .unwrap();

        assert_eq!(request(&endpoint, &Request::State), Ok(expected));
        let name = "a\nb".to_owned();
        assert_eq!(
            request(
                &endpoint,
                &Request::Activate {
                    name: name.clone(),
                    slot: None
                }
            ),
            Err(Failure::NoProfile { name })
        );
        assert_eq!(
            request(
                &endpoint,
                &Request::Set {
                    option: Setting::Language(None)
                }
            ),
            Err(Failure::ProfilesChanged)
        );
        // Only one daemon.
        let second = serve(&endpoint, |_| Err(Failure::NoBase));
        assert_eq!(second.unwrap_err().kind(), io::ErrorKind::AddrInUse);
    }
}
