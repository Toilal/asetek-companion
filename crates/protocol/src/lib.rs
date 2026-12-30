//! Asetek SimSports wheelbase protocol: pure encoding and decoding, no I/O.
//!
//! [`Command`] is the safety boundary of the project. It is the only thing the
//! device layer can send, and it has no raw or "custom" variant. See
//! `docs/SAFETY.md` before adding one.

use std::collections::BTreeMap;

use thiserror::Error;

pub const VENDOR_ID: u16 = 0x2433;
/// Report id + 60 bytes of payload.
pub const FRAME_LEN: usize = 61;
/// Profile slots from 91 up are reserved by the firmware (Xbox profiles).
pub const MAX_USER_PROFILES: u16 = 91;

const REPORT_OUT: u8 = 0x6b;
const REPORT_IN: u8 = 0x6c;
const NAME_OFFSET: usize = 6;
const NAME_LEN: usize = 32;

/// Profile settings: firmware id, and name used in RaceHub's XML presets.
pub const SETTINGS: &[(u16, &str)] = &[
    (1, "addr_sine_gain"),
    (2, "addr_square_gain"),
    (3, "addr_main_gain"),
    (4, "addr_spring_gain"),
    (5, "addr_friction_gain"),
    (6, "addr_damper_gain"),
    (7, "addr_inertia_gain"),
    (8, "addr_endstop_offset"),
    (9, "addr_ioni_lpf"),
    (10, "addr_ioni_notch"),
    (11, "addr_ioni_damping"),
    (12, "addr_ioni_friction"),
    (13, "addr_ioni_inertia"),
    (14, "addr_ioni_filter_1"),
    (15, "addr_filtering_modes"),
    (16, "addr_sawtooth_gain"),
    (17, "addr_triangle_gain"),
    (18, "addr_max_angle"),
    (19, "addr_static_force_reduction"),
    (24, "addr_slew_rate_limit"),
    (25, "addr_latency_comp_factor"),
    (26, "addr_reserved_ui_simple_1"),
    (27, "addr_reserved_ui_simple_2"),
    (28, "addr_profile_settings_bits_1"),
    (29, "addr_bumpstop_setting"),
    (50, "addr_reserved_ui_bits"),
];
pub const SETTINGS_PER_FRAME: usize = 9;

/// Setting id -> value.
pub type Settings = BTreeMap<u16, i32>;

/// RaceHub's own interface state, stored with the settings but without effect
/// on force feedback.
pub fn is_ui_state(setting: u16) -> bool {
    matches!(setting, 26 | 27 | 28 | 50)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    Invicta,
    Forte,
    LaPrima,
    TonyKanaan,
}

impl Model {
    pub const ALL: [Self; 4] = [Self::Invicta, Self::Forte, Self::LaPrima, Self::TonyKanaan];

    pub fn from_product_id(pid: u16) -> Option<Self> {
        match pid {
            0xf300 => Some(Self::Invicta),
            0xf301 => Some(Self::Forte),
            0xf303 => Some(Self::LaPrima),
            0xf306 => Some(Self::TonyKanaan),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Invicta => "Invicta",
            Self::Forte => "Forte",
            Self::LaPrima => "La Prima",
            Self::TonyKanaan => "Tony Kanaan",
        }
    }

    /// Name used in Asetek's preset files and download folders.
    pub fn preset_key(self) -> &'static str {
        match self {
            Self::Invicta => "Invicta",
            Self::Forte => "Forte",
            Self::LaPrima => "LaPrima",
            Self::TonyKanaan => "TonyKanaan",
        }
    }

    pub fn from_preset_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.preset_key() == key)
    }

    pub fn max_torque_nm(self) -> Option<u16> {
        match self {
            Self::Invicta => Some(27),
            Self::Forte => Some(18),
            Self::LaPrima => Some(12),
            Self::TonyKanaan => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Wheelbase,
    Wheel,
    Pedals,
    Handbrake,
    Shifter,
}

/// Recognizes any Asetek SimSports device. Bootloaders (`bxxx`) are left out on
/// purpose: nothing here may talk to them.
pub fn identify(product_id: u16) -> Option<(Kind, &'static str)> {
    use Kind::*;
    Some(match product_id {
        0xf300 => (Wheelbase, "Invicta"),
        0xf301 => (Wheelbase, "Forte"),
        0xf303 => (Wheelbase, "La Prima"),
        0xf304 => (Wheelbase, "Initium"),
        0xf305 => (Wheelbase, "DD10"),
        0xf306 => (Wheelbase, "Tony Kanaan"),
        0xf200 | 0xf201 => (Wheel, "Forte Formula"),
        0xf203 => (Wheel, "La Prima Formula"),
        0xf206 => (Wheel, "Tony Kanaan Formula"),
        0xf207 => (Wheel, "Forte GT"),
        0xf208 => (Wheel, "La Prima GT"),
        0xf209 | 0xf20a => (Wheel, "Initium GT"),
        0xf20b | 0xf20c => (Wheel, "GT Nova"),
        0xf400 => (Wheel, "Invicta Formula"),
        0xf402 => (Wheel, "Forte Formula Pro"),
        0xf100 | 0xf104 | 0xf109 | 0xf10a => (Pedals, "Invicta"),
        0xf101 | 0xf105 => (Pedals, "Forte"),
        0xf102 => (Pedals, "Pagani Invicta"),
        0xf103 => (Pedals, "La Prima"),
        0xf106 => (Pedals, "Tony Kanaan"),
        0xf108 | 0x1001 => (Pedals, "Initium"),
        0xf500 => (Shifter, "Forte"),
        0xf501 => (Handbrake, "Forte"),
        _ => return None,
    })
}

/// Every command this project is able to send to a wheelbase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// Read only.
    RequestStatus,
    /// Read only.
    RequestProfileName(u16),
    /// Read only. Setting ids, padded with 0.
    RequestProfileSettings(u8, [u16; SETTINGS_PER_FRAME]),
    /// Selects a profile already stored in the base. Does not send
    /// the separate "save to flash" command.
    ActivateProfile(u16),
}

impl Command {
    pub fn encode(self) -> [u8; FRAME_LEN] {
        let (id, value) = match self {
            Self::RequestStatus => (0, 0),
            Self::RequestProfileName(index) => (114, index),
            Self::RequestProfileSettings(index, _) => (113, index.into()),
            Self::ActivateProfile(index) => (38, index),
        };
        let mut frame = [0; FRAME_LEN];
        frame[0] = REPORT_OUT;
        frame[1] = id;
        frame[2..4].copy_from_slice(&value.to_le_bytes());
        if let Self::RequestProfileSettings(_, ids) = self {
            for (slot, id) in frame[4..].as_chunks_mut::<2>().0.iter_mut().zip(ids) {
                *slot = id.to_le_bytes();
            }
        }
        frame
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Status(Status),
    ProfileName(String),
    ProfileSettings(Settings),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub system_state: u32,
    pub active_profile: u16,
    pub default_profile: u16,
    pub profile_count: u16,
    pub motor_faults: u32,
    pub flags: u16,
}

impl Status {
    pub fn operational(&self) -> bool {
        self.system_state == 11
    }
    pub fn forces_enabled(&self) -> bool {
        self.flags & (1 << 4) != 0
    }
    pub fn high_torque(&self) -> bool {
        self.flags & (1 << 10) != 0
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DecodeError {
    #[error("truncated reply: {0} bytes")]
    Truncated(usize),
}

/// Decodes an input report. `Ok(None)` means it is not a reply we handle: the
/// base also streams joystick reports on the same interface.
pub fn decode(report: &[u8]) -> Result<Option<Reply>, DecodeError> {
    let [REPORT_IN, id @ (1 | 120 | 121), ..] = *report else {
        return Ok(None);
    };
    if report.len() < FRAME_LEN {
        return Err(DecodeError::Truncated(report.len()));
    }
    let u16_at = |i: usize| u16::from_le_bytes([report[i], report[i + 1]]);
    let u32_at = |i: usize| u32::from(u16_at(i)) | u32::from(u16_at(i + 2)) << 16;

    Ok(Some(match id {
        1 => Reply::Status(Status {
            system_state: u32_at(8),
            active_profile: u16_at(18),
            default_profile: u16_at(20),
            profile_count: u16_at(22),
            motor_faults: u32_at(44),
            flags: u16_at(53),
        }),
        120 => Reply::ProfileSettings(
            (0..SETTINGS_PER_FRAME)
                .map(|i| (u16_at(2 + 2 * i), u32_at(20 + 4 * i) as i32))
                .filter(|&(id, _)| id != 0)
                .collect(),
        ),
        _ => {
            let raw = &report[NAME_OFFSET..NAME_OFFSET + NAME_LEN];
            let end = raw.iter().position(|&b| b == 0).unwrap_or(NAME_LEN);
            Reply::ProfileName(String::from_utf8_lossy(&raw[..end]).trim().to_owned())
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Frames captured on a La Prima, published by moonrail/asetek_wheelbase_cli (MIT).
    const STATUS: &str = "6c010100000018310b0000000000b6800100010001000400010200000000000000000000000000000000000000000000000000000014000000a5a5a500";
    const NAME: &str = "6c79000000004754330044697361626c696e0000000000000000000000000000000000000000a5a5000000000000000000000000000000000000000000";

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn decodes_captured_status() {
        let Ok(Some(Reply::Status(s))) = decode(&hex(STATUS)) else {
            panic!("not a status");
        };
        assert_eq!(
            (s.active_profile, s.default_profile, s.profile_count),
            (1, 1, 4)
        );
        assert_eq!(s.motor_faults, 0);
        assert!(s.operational() && s.forces_enabled() && !s.high_torque());
    }

    #[test]
    fn decodes_captured_name_and_ignores_leftover_bytes() {
        assert_eq!(
            decode(&hex(NAME)),
            Ok(Some(Reply::ProfileName("GT3".into())))
        );
    }

    #[test]
    fn ignores_joystick_and_rejects_truncated() {
        assert_eq!(decode(&[4, 0xb6, 0x80]), Ok(None));
        assert_eq!(decode(&[]), Ok(None));
        assert_eq!(decode(&[0x6c, 1, 0]), Err(DecodeError::Truncated(3)));
    }

    #[test]
    fn encodes_and_decodes_settings() {
        let frame = Command::RequestProfileSettings(5, [3, 18, 0, 0, 0, 0, 0, 0, 0]).encode();
        assert_eq!(frame[..8], [0x6b, 113, 5, 0, 3, 0, 18, 0]);
        assert!(frame[8..].iter().all(|&b| b == 0));

        let mut reply = [0; FRAME_LEN];
        reply[..6].copy_from_slice(&[0x6c, 120, 8, 0, 18, 0]);
        reply[20..24].copy_from_slice(&(-5i32).to_le_bytes());
        reply[24..28].copy_from_slice(&900i32.to_le_bytes());
        let expected = Settings::from([(8, -5), (18, 900)]);
        assert_eq!(decode(&reply), Ok(Some(Reply::ProfileSettings(expected))));
    }

    #[test]
    fn never_recognizes_a_bootloader() {
        assert_eq!(identify(0xf501), Some((Kind::Handbrake, "Forte")));
        for pid in 0xb000..=0xbfff {
            assert_eq!(identify(pid), None);
            assert_eq!(Model::from_product_id(pid), None);
        }
    }

    #[test]
    fn encodes_exact_frames() {
        for (command, head) in [
            (Command::RequestStatus, [0x6b, 0, 0, 0]),
            (Command::RequestProfileName(1), [0x6b, 0x72, 1, 0]),
            (Command::ActivateProfile(3), [0x6b, 0x26, 3, 0]),
        ] {
            let frame = command.encode();
            assert_eq!(frame[..4], head);
            assert!(frame[4..].iter().all(|&b| b == 0));
        }
    }
}
