//! Reads the axes and the buttons of the Asetek devices plugged in, as games
//! see them. Never sends anything.
//!
//! Each device describes its own reports, so no model has to be known here.

use std::{
    collections::HashSet,
    ffi::{CStr, CString},
    time::{Duration, Instant},
};

use asetek_protocol::{Kind, VENDOR_ID, identify};
use hidapi::{HidApi, HidDevice};
use hidreport::{Field, FieldAttributes, Report, ReportDescriptor, VariableField};

use crate::Result;

const RESCAN: Duration = Duration::from_secs(2);
/// Reports read at once from a device: more than it can send between two calls.
const MAX_REPORTS: usize = 256;
const MAX_DESCRIPTOR: usize = 4096;

const GENERIC_DESKTOP: u32 = 0x01;
const SIMULATION: u32 = 0x02;
const BUTTON: u32 = 0x09;

#[derive(Debug, Clone, PartialEq)]
pub struct Axis {
    pub name: &'static str,
    /// From 0 to 1.
    pub value: f32,
}

/// One game controller. A device can be several.
#[derive(Debug, Clone, PartialEq)]
pub struct Controller {
    pub kind: Kind,
    pub name: &'static str,
    /// False until the device sends something: some only do when used.
    pub received: bool,
    pub axes: Vec<Axis>,
    pub buttons: Vec<bool>,
    /// Direction of each hat switch, in degrees clockwise from the top.
    pub hats: Vec<Option<f32>>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inputs {
    pub controllers: Vec<Controller>,
    /// Devices that could not be opened, and why.
    pub failed: Vec<(Kind, &'static str, String)>,
}

fn axis_name(field: &VariableField) -> Option<&'static str> {
    let usage = u32::from(&field.usage);
    Some(match (usage >> 16, usage & 0xffff) {
        (GENERIC_DESKTOP, 0x30) => "X",
        (GENERIC_DESKTOP, 0x31) => "Y",
        (GENERIC_DESKTOP, 0x32) => "Z",
        (GENERIC_DESKTOP, 0x33) => "Rx",
        (GENERIC_DESKTOP, 0x34) => "Ry",
        (GENERIC_DESKTOP, 0x35) => "Rz",
        (GENERIC_DESKTOP, 0x36) => "Slider",
        (GENERIC_DESKTOP, 0x37) => "Dial",
        (GENERIC_DESKTOP, 0x38) => "Wheel",
        (SIMULATION, 0xba) => "Rudder",
        (SIMULATION, 0xbb) => "Throttle",
        (SIMULATION, 0xc4) => "Accelerator",
        (SIMULATION, 0xc5) => "Brake",
        (SIMULATION, 0xc6) => "Clutch",
        (SIMULATION, 0xc7) => "Shifter",
        (SIMULATION, 0xc8) => "Steering",
        _ => return None,
    })
}

fn is_button(field: &VariableField) -> bool {
    u32::from(&field.usage) >> 16 == BUTTON
}

fn is_hat(field: &VariableField) -> bool {
    u32::from(&field.usage) == GENERIC_DESKTOP << 16 | 0x39
}

/// The value of a field and the bounds it declares.
fn read(field: &VariableField, report: &[u8]) -> Option<(f64, f64, f64)> {
    let value = field.extract(report).ok()?;
    let value = if value.is_signed() {
        f64::from(i32::from(&value))
    } else {
        f64::from(u32::from(&value))
    };
    let min = f64::from(i32::from(&field.logical_minimum));
    let max = f64::from(i32::from(&field.logical_maximum));
    Some((value, min, max))
}

fn axis(field: &VariableField, report: &[u8]) -> Option<f32> {
    let (value, min, max) = read(field, report)?;
    (max > min).then(|| ((value - min) / (max - min)).clamp(0.0, 1.0) as f32)
}

/// Out of bounds means released.
fn hat(field: &VariableField, report: &[u8]) -> Option<f32> {
    let (value, min, max) = read(field, report)?;
    (min..=max)
        .contains(&value)
        .then_some(((value - min) * 360.0 / (max - min + 1.0)) as f32)
}

fn variables(report: &impl Report) -> impl Iterator<Item = &VariableField> {
    report.fields().iter().filter_map(|field| match field {
        Field::Variable(field) if field.is_absolute() => Some(field),
        _ => None,
    })
}

/// The controllers of a device, one for each of its input reports that has any
/// axis or button, `None` for the others.
fn controllers(
    descriptor: &ReportDescriptor,
    kind: Kind,
    name: &'static str,
) -> Vec<Option<Controller>> {
    let controller = |report| {
        let axes = variables(report).filter_map(axis_name);
        let controller = Controller {
            kind,
            name,
            received: false,
            axes: axes.map(|name| Axis { name, value: 0.0 }).collect(),
            buttons: variables(report)
                .filter(|f| is_button(f))
                .map(|_| false)
                .collect(),
            hats: variables(report)
                .filter(|f| is_hat(f))
                .map(|_| None)
                .collect(),
        };
        let empty = controller.axes.is_empty()
            && controller.buttons.is_empty()
            && controller.hats.is_empty();
        (!empty).then_some(controller)
    };
    descriptor.input_reports().iter().map(controller).collect()
}

/// Updates the controller that `bytes` is about.
fn update(descriptor: &ReportDescriptor, controllers: &mut [Option<Controller>], bytes: &[u8]) {
    let Some(&first) = bytes.first() else {
        return;
    };
    for (report, controller) in descriptor.input_reports().iter().zip(controllers) {
        let Some(controller) = controller else {
            continue;
        };
        let same = report.report_id().is_none_or(|id| u8::from(id) == first);
        if !same || bytes.len() < report.size_in_bytes() {
            continue;
        }
        let fields = variables(report).filter(|f| axis_name(f).is_some());
        for (current, field) in controller.axes.iter_mut().zip(fields) {
            current.value = axis(field, bytes).unwrap_or(current.value);
        }
        let fields = variables(report).filter(|f| is_button(f));
        for (pressed, field) in controller.buttons.iter_mut().zip(fields) {
            *pressed = read(field, bytes).is_some_and(|(value, ..)| value != 0.0);
        }
        let fields = variables(report).filter(|f| is_hat(f));
        for (direction, field) in controller.hats.iter_mut().zip(fields) {
            *direction = hat(field, bytes);
        }
        controller.received = true;
    }
}

struct Source {
    path: CString,
    device: HidDevice,
    descriptor: ReportDescriptor,
    controllers: Vec<Option<Controller>>,
}

impl Source {
    /// `None` if the device has no axis and no button.
    fn open(api: &HidApi, path: &CStr, kind: Kind, name: &'static str) -> Result<Option<Self>> {
        let device = api.open_path(path)?;
        let mut bytes = [0; MAX_DESCRIPTOR];
        let length = device.get_report_descriptor(&mut bytes)?;
        let Ok(descriptor) = ReportDescriptor::try_from(&bytes[..length]) else {
            return Ok(None);
        };
        let controllers = controllers(&descriptor, kind, name);
        let source = Self {
            path: path.into(),
            device,
            descriptor,
            controllers,
        };
        Ok(source
            .controllers
            .iter()
            .any(Option::is_some)
            .then_some(source))
    }

    fn poll(&mut self) -> Result<()> {
        let mut buffer = [0; 256];
        for _ in 0..MAX_REPORTS {
            let length = self.device.read_timeout(&mut buffer, 0)?;
            if length == 0 {
                break;
            }
            update(&self.descriptor, &mut self.controllers, &buffer[..length]);
        }
        Ok(())
    }
}

/// Follows the devices plugged in and unplugged.
#[derive(Default)]
pub struct Monitor {
    sources: Vec<Source>,
    /// Interfaces without any axis or button.
    ignored: HashSet<CString>,
    failed: Vec<(Kind, &'static str, String)>,
    scanned: Option<Instant>,
}

impl Monitor {
    /// The current state of every device. To be called many times per second.
    pub fn poll(&mut self) -> Result<Inputs> {
        if self.scanned.is_none_or(|at| at.elapsed() >= RESCAN) {
            self.scan()?;
            self.scanned = Some(Instant::now());
        }
        // Unplugged: found again by a next scan.
        self.sources.retain_mut(|source| source.poll().is_ok());
        let controllers = self.sources.iter().flat_map(|s| &s.controllers);
        Ok(Inputs {
            controllers: controllers.flatten().cloned().collect(),
            failed: self.failed.clone(),
        })
    }

    fn scan(&mut self) -> Result<()> {
        let api = HidApi::new()?;
        let mut present = HashSet::new();
        self.failed.clear();
        for info in api.device_list().filter(|d| d.vendor_id() == VENDOR_ID) {
            let Some((kind, name)) = identify(info.product_id()) else {
                continue;
            };
            let path = info.path();
            // On Linux, listed once per HID collection.
            if !present.insert(path.to_owned())
                || self.ignored.contains(path)
                || self.sources.iter().any(|s| s.path.as_c_str() == path)
            {
                continue;
            }
            match Source::open(&api, path, kind, name) {
                Ok(Some(source)) => self.sources.push(source),
                Ok(None) => {
                    self.ignored.insert(path.into());
                }
                Err(e) => self.failed.push((kind, name, e.to_string())),
            }
        }
        self.ignored.retain(|path| present.contains(path));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The joystick of a La Prima, from the report descriptor published by
    /// moonrail/asetek_wheelbase_cli (MIT), then a vendor-defined report.
    const BASE: &[u8] = &[
        0x05, 0x01, 0x09, 0x04, 0xa1, 0x01, 0x85, 0x04, 0x09, 0x01, 0xa1, 0x00, // joystick
        0x15, 0x00, 0x27, 0xff, 0xff, 0x00, 0x00, 0x75, 0x10, 0x95, 0x08, // 8 × 16 bits
        0x09, 0x30, 0x09, 0x31, 0x09, 0x32, 0x09, 0x33, // X, Y, Z, Rx
        0x09, 0x34, 0x09, 0x35, 0x09, 0x36, 0x09, 0x37, // Ry, Rz, slider, dial
        0x81, 0x02, 0xc0, // input
        0x05, 0x09, 0x19, 0x01, 0x29, 0x80, 0x25, 0x01, 0x75, 0x01, 0x95, 0x80, 0x81,
        0x02, // 128 buttons
        0xc0, 0x06, 0x00, 0xff, 0x09, 0x01, 0xa1, 0x01, 0x85, 0x6c, 0x09, 0x01, // vendor
        0x26, 0xff, 0x00, 0x75, 0x08, 0x95, 0x3c, 0x81, 0x00, 0xc0,
    ];

    /// Without report id: a signed axis, an accelerator, a hat switch, 4 buttons.
    const PAD: &[u8] = &[
        0x05, 0x01, 0x09, 0x05, 0xa1, 0x01, // game pad
        0x09, 0x30, 0x15, 0x81, 0x25, 0x7f, 0x75, 0x08, 0x95, 0x01, 0x81, 0x02, // X, ±127
        0x05, 0x02, 0x09, 0xc4, 0x15, 0x00, 0x26, 0xff, 0x00, 0x81, 0x02, // accelerator
        0x05, 0x01, 0x09, 0x39, 0x25, 0x07, 0x75, 0x04, 0x81, 0x42, // hat switch
        0x05, 0x09, 0x19, 0x01, 0x29, 0x04, 0x25, 0x01, 0x75, 0x01, 0x95, 0x04, 0x81, 0x02, 0xc0,
    ];

    fn read_all(descriptor: &[u8], reports: &[&[u8]]) -> Vec<Controller> {
        let descriptor = ReportDescriptor::try_from(descriptor).unwrap();
        let mut found = controllers(&descriptor, Kind::Wheelbase, "Test");
        for report in reports {
            update(&descriptor, &mut found, report);
        }
        found.into_iter().flatten().collect()
    }

    #[test]
    fn reads_the_joystick_of_a_base() {
        let mut report = [0; 33];
        report[..3].copy_from_slice(&[4, 0xb6, 0x80]); // captured
        report[17] = 0b0000_0101;
        report[32] = 0b1000_0000;
        let [base] = &read_all(BASE, &[&report])[..] else {
            panic!("the vendor-defined report is not a controller");
        };
        assert!(base.received);
        let names: Vec<_> = base.axes.iter().map(|a| a.name).collect();
        assert_eq!(names, ["X", "Y", "Z", "Rx", "Ry", "Rz", "Slider", "Dial"]);
        assert!((base.axes[0].value - 0.5028).abs() < 0.0001);
        assert_eq!(base.buttons.len(), 128);
        let pressed: Vec<_> = (1..).zip(&base.buttons).filter(|b| *b.1).collect();
        assert_eq!(pressed, [(1, &true), (3, &true), (128, &true)]);
    }

    #[test]
    fn reads_signed_axes_and_hats() {
        let pad = |report| read_all(PAD, &[report]).remove(0);
        let left = pad(&[0x81, 0xff, 0x26]);
        let values: Vec<_> = left.axes.iter().map(|a| (a.name, a.value)).collect();
        assert_eq!(values, [("X", 0.0), ("Accelerator", 1.0)]);
        assert_eq!(left.hats, [Some(270.0)]);
        assert_eq!(left.buttons, [false, true, false, false]);
        assert_eq!(pad(&[0, 0, 0x08]).hats, [None]);
    }

    #[test]
    fn ignores_other_and_truncated_reports() {
        let base = read_all(BASE, &[&[], &[4, 0xb6], &[0x6c; 61]]).remove(0);
        assert!(!base.received);
        assert_eq!(base.axes[0].value, 0.0);
    }
}
