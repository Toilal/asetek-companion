//! Talks to a wheelbase over HID. Only [`Command`] values can be sent.

pub mod inputs;

use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

use asetek_protocol::{
    Command, Kind, MAX_USER_PROFILES, Model, Reply, SETTINGS, SETTINGS_PER_FRAME, Settings, Status,
    VENDOR_ID, decode, identify,
};
use hidapi::{HidApi, HidDevice};
use thiserror::Error;

const REPLY_TIMEOUT: Duration = Duration::from_millis(500);
const ATTEMPTS: usize = 3;

#[derive(Debug, Error)]
pub enum Error {
    #[error("no Asetek wheelbase found (is it powered on?)")]
    NotFound,
    #[error("HID error: {0}")]
    Hid(#[from] hidapi::HidError),
    #[error("the wheelbase did not answer")]
    NoReply,
    #[error("profile {index} does not exist ({count} stored)")]
    NoSuchProfile { index: u16, count: u16 },
    #[error("the wheelbase is not ready (state {0})")]
    NotReady(u32),
    #[error("the wheelbase stayed on profile {actual} instead of {expected}")]
    NotApplied { expected: u16, actual: u16 },
}

pub type Result<T> = std::result::Result<T, Error>;

/// The Asetek devices plugged in. Only lists them, without opening any.
pub fn connected() -> Result<Vec<(Kind, &'static str)>> {
    let api = HidApi::new()?;
    // A device shows up once per HID collection.
    let ids: BTreeSet<_> = api
        .device_list()
        .filter(|d| d.vendor_id() == VENDOR_ID)
        .map(|d| d.product_id())
        .collect();
    Ok(ids.into_iter().filter_map(identify).collect())
}

pub trait Transport {
    fn send(&mut self, command: Command) -> Result<()>;
    /// Returns an empty buffer on timeout.
    fn receive(&mut self, timeout: Duration) -> Result<Vec<u8>>;
}

pub struct HidTransport(HidDevice);

impl Transport for HidTransport {
    fn send(&mut self, command: Command) -> Result<()> {
        self.0.write(&command.encode())?;
        Ok(())
    }

    fn receive(&mut self, timeout: Duration) -> Result<Vec<u8>> {
        let mut buffer = [0; 256];
        let n = self
            .0
            .read_timeout(&mut buffer, timeout.as_millis() as i32)?;
        Ok(buffer[..n].to_vec())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub index: u16,
    pub name: String,
}

pub struct Wheelbase<T = HidTransport> {
    model: Model,
    transport: T,
}

impl Wheelbase {
    /// Opens the first supported wheelbase. Bootloader (DFU) devices use other
    /// product ids and are never matched.
    pub fn open() -> Result<Self> {
        let api = HidApi::new()?;
        let (model, info) = api
            .device_list()
            .filter(|d| d.vendor_id() == VENDOR_ID)
            .find_map(|d| Some((Model::from_product_id(d.product_id())?, d)))
            .ok_or(Error::NotFound)?;
        Ok(Self::new(model, HidTransport(info.open_device(&api)?)))
    }
}

impl<T: Transport> Wheelbase<T> {
    pub fn new(model: Model, transport: T) -> Self {
        Self { model, transport }
    }

    pub fn model(&self) -> Model {
        self.model
    }

    pub fn status(&mut self) -> Result<Status> {
        self.request(Command::RequestStatus, |reply| match reply {
            Reply::Status(status) => Some(status),
            _ => None,
        })
    }

    pub fn profiles(&mut self) -> Result<Vec<Profile>> {
        let count = self.status()?.profile_count.min(MAX_USER_PROFILES);
        (0..count)
            .map(|index| {
                let name =
                    self.request(Command::RequestProfileName(index), |reply| match reply {
                        Reply::ProfileName(name) => Some(name),
                        _ => None,
                    })?;
                Ok(Profile { index, name })
            })
            .collect()
    }

    pub fn settings(&mut self, profile: &Profile) -> Result<Settings> {
        let index = profile.index.min(MAX_USER_PROFILES) as u8;
        let mut settings = Settings::new();
        for chunk in SETTINGS.chunks(SETTINGS_PER_FRAME) {
            let mut ids = [0; SETTINGS_PER_FRAME];
            for (slot, (id, _)) in ids.iter_mut().zip(chunk) {
                *slot = *id;
            }
            let command = Command::RequestProfileSettings(index, ids);
            settings.extend(self.request(command, |reply| match reply {
                // Another program may be reading other settings at the same time.
                Reply::ProfileSettings(s) if s.keys().all(|id| ids.contains(id)) => Some(s),
                _ => None,
            })?);
        }
        Ok(settings)
    }

    /// Activates a stored profile and checks that the base applied it.
    /// Returns `false`, without sending anything, if it was already active.
    pub fn activate(&mut self, index: u16) -> Result<bool> {
        let status = self.status()?;
        let count = status.profile_count.min(MAX_USER_PROFILES);
        if index >= count {
            return Err(Error::NoSuchProfile { index, count });
        }
        if !status.operational() {
            return Err(Error::NotReady(status.system_state));
        }
        if status.active_profile == index {
            return Ok(false);
        }
        self.transport.send(Command::ActivateProfile(index))?;
        let mut actual = status.active_profile;
        for _ in 0..ATTEMPTS {
            actual = self.status()?.active_profile;
            if actual == index {
                return Ok(true);
            }
        }
        Err(Error::NotApplied {
            expected: index,
            actual,
        })
    }

    /// For read-only commands: they are retried.
    fn request<R>(&mut self, command: Command, pick: impl Fn(Reply) -> Option<R>) -> Result<R> {
        for _ in 0..ATTEMPTS {
            self.drain()?;
            self.transport.send(command)?;
            let deadline = Instant::now() + REPLY_TIMEOUT;
            while let Some(left) = deadline.checked_duration_since(Instant::now()) {
                let report = self.transport.receive(left)?;
                // Joystick reports and malformed replies are skipped.
                if let Ok(Some(reply)) = decode(&report)
                    && let Some(value) = pick(reply)
                {
                    return Ok(value);
                }
            }
        }
        Err(Error::NoReply)
    }

    /// Drops queued reports, so that an old reply is not taken for a new one.
    fn drain(&mut self) -> Result<()> {
        for _ in 0..512 {
            if self.transport.receive(Duration::ZERO)?.is_empty() {
                break;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct FakeBase {
        names: Vec<&'static str>,
        active: u16,
        state: u8,
        obeys: bool,
        queue: VecDeque<Vec<u8>>,
        activations: Vec<u16>,
    }

    impl Transport for &mut FakeBase {
        fn send(&mut self, command: Command) -> Result<()> {
            self.queue.push_back(vec![4, 0, 0]); // joystick noise
            let mut r = vec![0; 61];
            r[0] = 0x6c;
            match command {
                Command::RequestStatus => {
                    r[1] = 1;
                    r[8] = self.state;
                    r[18] = self.active as u8;
                    r[22] = self.names.len() as u8;
                }
                Command::RequestProfileName(i) => {
                    r[1] = 121;
                    let name = self.names[i as usize].as_bytes();
                    r[6..6 + name.len()].copy_from_slice(name);
                }
                Command::RequestProfileSettings(_, ids) => {
                    r[1] = 120;
                    for (i, id) in ids.into_iter().enumerate() {
                        r[2 + 2 * i] = id as u8;
                        r[20 + 4 * i] = id as u8 * 2;
                    }
                }
                Command::ActivateProfile(i) => {
                    self.activations.push(i);
                    if self.obeys {
                        self.active = i;
                    }
                    return Ok(());
                }
            }
            self.queue.push_back(r);
            Ok(())
        }
        fn receive(&mut self, _: Duration) -> Result<Vec<u8>> {
            Ok(self.queue.pop_front().unwrap_or_default())
        }
    }

    fn fake() -> FakeBase {
        FakeBase {
            names: vec!["ACC", "AMS2"],
            active: 0,
            state: 11,
            obeys: true,
            queue: VecDeque::new(),
            activations: vec![],
        }
    }

    #[test]
    fn lists_and_activates() {
        let mut fake = fake();
        let mut base = Wheelbase::new(Model::Forte, &mut fake);
        let names: Vec<_> = base
            .profiles()
            .unwrap()
            .into_iter()
            .map(|p| p.name)
            .collect();
        assert_eq!(names, ["ACC", "AMS2"]);
        assert!(base.activate(1).unwrap());
        assert!(!base.activate(1).unwrap());
        assert_eq!(fake.activations, [1]);
    }

    #[test]
    fn reads_every_setting() {
        let mut fake = fake();
        let mut base = Wheelbase::new(Model::Forte, &mut fake);
        let profile = Profile {
            index: 1,
            name: "AMS2".into(),
        };
        let settings = base.settings(&profile).unwrap();
        assert_eq!(settings.len(), SETTINGS.len());
        assert!(settings.iter().all(|(&id, &v)| v == i32::from(id) * 2));
    }

    #[test]
    fn never_sends_an_invalid_activation() {
        let mut fake = fake();
        assert!(matches!(
            Wheelbase::new(Model::Forte, &mut fake).activate(2),
            Err(Error::NoSuchProfile { index: 2, count: 2 })
        ));
        fake.state = 8; // uploading drive firmware
        assert!(matches!(
            Wheelbase::new(Model::Forte, &mut fake).activate(1),
            Err(Error::NotReady(8))
        ));
        assert!(fake.activations.is_empty());
    }

    #[test]
    fn reports_an_ignored_activation() {
        let mut fake = fake();
        fake.obeys = false;
        assert!(matches!(
            Wheelbase::new(Model::Forte, &mut fake).activate(1),
            Err(Error::NotApplied {
                expected: 1,
                actual: 0
            })
        ));
        assert_eq!(fake.activations, [1]);
    }
}
