# Asetek SimSports hardware

Unofficial specifications of how these devices talk over USB, written for
interoperability. Asetek publishes none and may change anything in a firmware update.

| Document | Content |
|---|---|
| [wheelbase.md](wheelbase.md) | USB interface, configuration commands, status |
| [profiles.md](profiles.md) | Profile settings, RaceHub preset files |
| [force-feedback.md](force-feedback.md) | Joystick and force feedback reports |
| [wheels.md](wheels.md) | Steering wheel LEDs |
| [capturing.md](capturing.md) | How to record and document what is missing |

Describing a command here does not allow sending it: [the safety rules](../SAFETY.md) decide.

## Evidence

Each fact carries the strongest level reached:

| Level | Meaning |
|---|---|
| **verified** | this project exchanged it with a real device |
| **captured** | seen in frames or descriptors published from a real device |
| **reported** | from RaceHub 4.5.2 or another project, not checked here |
| **inferred** | our reading of the data; may be wrong |

## Conventions

Offsets are in bytes from the start of the report, and byte 0 is the report id.
Integers are little-endian. Command ids are decimal, with hexadecimal in brackets.
Report ids, USB ids and frame dumps are hexadecimal.

## Devices

USB vendor `2433`. Names are those used by `identify` in `crates/protocol`. Wheels with
their own USB connection appear as a separate device, not through the wheelbase.

| Product | Kind | Name | Documented |
|---|---|---|---|
| `f300` | Wheelbase | Invicta (27 Nm) | [wheelbase](wheelbase.md) |
| `f301` | Wheelbase | Forte (18 Nm) | [wheelbase](wheelbase.md) |
| `f303` | Wheelbase | La Prima (12 Nm) | [wheelbase](wheelbase.md) |
| `f306` | Wheelbase | Tony Kanaan | [wheelbase](wheelbase.md) |
| `f304` | Wheelbase | Initium | id only |
| `f305` | Wheelbase | DD10 | id only |
| `f200`, `f201` | Wheel | Forte Formula | LED count (`f201`) |
| `f203` | Wheel | La Prima Formula | id only |
| `f206` | Wheel | Tony Kanaan Formula | id only |
| `f207` | Wheel | Forte GT | LED count |
| `f208` | Wheel | La Prima GT | id only |
| `f209`, `f20a` | Wheel | Initium GT | id only |
| `f20b`, `f20c` | Wheel | GT Nova | id only |
| `f400` | Wheel | Invicta Formula | id only |
| `f402` | Wheel | Forte Formula Pro | [LEDs](wheels.md) |
| `f100`, `f104`, `f109`, `f10a` | Pedals | Invicta | id only |
| `f101`, `f105` | Pedals | Forte | id only |
| `f102` | Pedals | Pagani Invicta | id only |
| `f103` | Pedals | La Prima | id only |
| `f106` | Pedals | Tony Kanaan | id only |
| `f108`, `1001` | Pedals | Initium | id only |
| `f500` | Shifter | Forte | id only |
| `f501` | Handbrake | Forte | id only |

`b100`, `b200` and `b300` are bootloaders: **never open them**. This project ignores
the whole `bxxx` range.

## Access

On Linux, `hidraw` nodes need the udev rule in `packaging/linux/60-asetek.rules`. Force feedback goes through
the kernel; see [force-feedback.md](force-feedback.md).
On Windows, no driver is needed.

## Sources

- [asetek_wheelbase_cli](https://github.com/moonrail/asetek_wheelbase_cli) (MIT): La Prima
  frames and HID report descriptor, firmware from around March 2024.
- [asetek-button-leds](https://github.com/Haarie/asetek-button-leds): LED commands of the
  Forte Formula Pro.
- [ALB](https://github.com/oshry058/ALB): LED counts and firmware versions of two wheels.
- [universal-pidff](https://github.com/JacKeTUs/universal-pidff) and the Linux kernel: force feedback.
- RaceHub 4.5.2 and Asetek's public preset files.
