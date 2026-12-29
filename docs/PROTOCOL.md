# Wheelbase protocol

Interoperability notes: facts observed in RaceHub 4.5.2, checked against the
La Prima captures of [asetek_wheelbase_cli](https://github.com/moonrail/asetek_wheelbase_cli).
Verified on a Forte: status (0), profile values (113) and names (114), with RaceHub running. Activation (38) is not yet verified.

USB vendor `2433`. Wheelbases: Invicta `f300`, Forte `f301`, La Prima `f303`,
Tony Kanaan `f306`. Other devices seen: Forte pedals `f101`, a wheel `f207`.
`b100`, `b200` and `b300` are bootloaders: never open them.

HID frames are 61 bytes, little-endian. Byte 0 is the report id: `6b` to the base,
`6c` from it, `04` for the joystick (same interface, to be skipped). Byte 1 is the command.

| Command | Id | Payload | Reply |
|---|---|---|---|
| Request status | 0 | | 1 |
| Activate profile | 38 | u16 index at 2 | none; read the status |
| Request profile values | 113 | u8 index at 2, 9 × u16 setting ids at 4 | 120: 9 × u16 ids at 2, 9 × i32 values at 20 (id 0 = unused slot) |
| Request profile name | 114 | u16 index at 2 | 121: 32 bytes at 6, NUL-terminated |

The name reply does not echo the index, so requests must be sequential.

Status reply: system state u32 at 8 (11 = operational), active profile u16 at 18,
default profile u16 at 20, profile count u16 at 22, motor faults u32 at 44,
flags u16 at 53 (bit 4 forces enabled, bit 10 high torque).
