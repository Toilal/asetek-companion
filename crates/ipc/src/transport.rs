use std::{
    env, io,
    io::{BufRead, BufReader, Read, Write},
    process::{Command, Stdio},
    thread,
    time::Duration,
};

use interprocess::local_socket::{ListenerOptions, Name, Stream, prelude::*};

use crate::{Failure, Reply, Request};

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

fn exchange(stream: Stream, request: &Request) -> io::Result<Reply> {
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

/// Starts the daemon installed next to this program, and waits for it.
pub fn start_daemon(endpoint: &Endpoint) -> Result<(), Failure> {
    if endpoint.connect().is_ok() {
        return Ok(());
    }
    let program = env::current_exe()
        .map_err(Failure::other)?
        .with_file_name(format!("{DAEMON}{}", env::consts::EXE_SUFFIX));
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
