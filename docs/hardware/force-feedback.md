# Joystick and force feedback

The base is a standard USB HID joystick with force feedback: it follows the
[USB PID class](https://www.usb.org/document-library/device-class-definition-pid-10-0).
The operating system handles these reports. This project sends none of them: its test page
only reads the joystick.

The layouts below are captured: they come from the
[report descriptor of a La Prima](https://github.com/moonrail/asetek_wheelbase_cli/blob/main/hid_reports/la_prima_wheelbase_hid_report.txt).
Other models were not compared. Offsets include the report id.

## Joystick, input report `04`

33 bytes.

| Offset | Type | Field |
|---|---|---|
| 1 | u16 | X: steering |
| 3 | u16 | Y |
| 5 | u16 | Z |
| 7 | u16 | Rx |
| 9 | u16 | Ry |
| 11 | u16 | Rz |
| 13 | u16 | slider |
| 15 | u16 | dial |
| 17 | 128 bits | buttons 1 to 128 |

Axes go from 0 to 65535. That X is the steering is inferred: it reads `80b6`, near the centre,
at rest. What feeds the other axes and the buttons is unknown.

## Output reports

Effect block indexes go from 1 to 40.

| Report | Bytes | Use | Fields after the id |
|---|---|---|---|
| `01` | 13 | set effect | block u8, type u8, duration u16, trigger repeat u16, sample period u16, gain u8, trigger button u8, axis and direction bits u8, direction u8 |
| `02` | 8 | set envelope | block u8, attack level u8, fade level u8, attack time u16, fade time u16 |
| `03` | 7 | set condition | block u8, parameter block offset u8, centre offset i8, positive coefficient i8, positive saturation u8, negative saturation u8 |
| `04` | 12 | set periodic | block u8, magnitude u16, offset i16, phase u16, period u32 |
| `05` | 4 | set constant force | block u8, magnitude i16 (±10000) |
| `06` | 4 | set ramp force | block u8, start i8, end i8 |
| `07` | 16 | custom force data | block u8, offset u16, 12 × i8 |
| `08` | 3 | download force sample | X i8, Y i8 |
| `0a` | 4 | effect operation | block u8, operation u8 (1 start, 2 start solo, 3 stop), loop count u8 |
| `0b` | 2 | block free | block u8 |
| `0c` | 2 | device control | 1 enable actuators, 2 disable, 3 stop all, 4 reset, 5 pause, 6 continue |
| `0d` | 2 | device gain | gain u8 |
| `0e` | 5 | set custom force | block u8, sample count u8, sample period u16 |

Times are in milliseconds. Report ids are per direction: output `04` is not the joystick.

Effect types: 1 constant, 2 ramp, 3 square, 4 sine, 5 triangle, 6 sawtooth up,
7 sawtooth down, 8 spring, 9 damper, 10 inertia, 11 friction, 12 custom.

## State and feature reports

| Report | Direction | Bytes | Fields after the id |
|---|---|---|---|
| `02` | input | 3 | bits: paused, actuators enabled, safety switch, override switch, actuator power, 3 unused; then effect playing (1 bit) and block (7 bits) |
| `05` | feature | 4 | create effect: type u8, byte count (10 bits) |
| `06` | feature | 5 | block load: block u8, status u8 (1 success, 2 full, 3 error), memory left u16 |
| `07` | feature | 5 | pool: memory size u16, simultaneous effects u8, device managed (1 bit), shared parameters (1 bit) |

## Differences from the usual descriptors

The set condition report has **no negative coefficient and no dead band**. Drivers that
require them refuse spring, damper, inertia and friction effects.

On Linux, `hid-universal-pidff` lists `f300`, `f301`, `f303` and `f306`, and
the PID driver has quirks for these missing fields. Initium `f304` and DD10 `f305` are not listed.

With Proton, a game can reach the base directly with
`PROTON_ENABLE_HIDRAW=0x2433/0xf303` and the right product id (reported, La Prima).
