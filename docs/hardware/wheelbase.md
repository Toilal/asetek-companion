# Wheelbase protocol

Applies to Invicta `f300`, Forte `f301`, La Prima `f303` and Tony Kanaan `f306`.
Evidence levels and conventions: [README.md](README.md).

Status, profile values and profile names were verified on a Forte, with RaceHub
running. The frames below were captured on a La Prima. Nothing was checked on an
Invicta or a Tony Kanaan.

## USB interface

One HID interface carries everything, in several collections (captured, La Prima):

| Report | Direction | Bytes, id included | Use |
|---|---|---|---|
| `6b` | to the base | 61 | configuration commands |
| `6c` | from the base | 61 | replies to these commands |
| `4d` | to the base | 61 | vendor-defined, purpose unknown: do not use |
| `04` | from the base | 33 | joystick, sent continuously |
| `01` to `0e` | both | varies | [force feedback](force-feedback.md) |

Input reports share one stream: a reader must skip everything that is not `6c`.

## Framing

| Offset | Size | Content |
|---|---|---|
| 0 | 1 | report id: `6b` or `6c` |
| 1 | 1 | command id |
| 2 | 59 | payload, padded with zeros |

There is no sequence number, and no checksum is needed in the commands below. Replies can
contain leftover bytes from earlier ones after the documented fields.

## Commands this project sends

This table is the complete list. It must match `Command` in `crates/protocol`.

| Command | Id | Payload | Reply | Evidence |
|---|---|---|---|---|
| Request status | 0 (`00`) | none | 1 (`01`) | verified |
| Activate profile | 38 (`26`) | u16 index at 2 | none: read the status | reported |
| Request profile values | 113 (`71`) | u8 index at 2, 9 × u16 setting ids at 4 | 120 (`78`) | verified |
| Request profile name | 114 (`72`) | u16 index at 2 | 121 (`79`) | verified |

Profile indexes start at 0. Slots from 91 up are reserved by the firmware for Xbox
profiles (reported).

### Status reply, 1

| Offset | Type | Field | Evidence |
|---|---|---|---|
| 8 | u32 | system state: 11 = operational, 8 = uploading drive firmware | 11 captured, 8 reported |
| 14 | u16 | steering position, same scale as the joystick X axis | inferred |
| 18 | u16 | active profile | verified |
| 20 | u16 | default profile | captured |
| 22 | u16 | number of stored profiles | verified |
| 44 | u32 | motor faults, 0 = none | reported |
| 53 | u16 | flags | see below |

| Flag bit | Meaning | Evidence |
|---|---|---|
| 0 | set for a while after creating a profile; perhaps "not saved" | inferred |
| 4 | forces enabled | reported |
| 10 | High Torque mode | captured |

All other bytes are unknown. Example, profile 1 of 4 active:

```
6c 01 01 00 00 00 18 31  0b 00 00 00 00 00 b6 80
01 00 01 00 01 00 04 00  01 02 00 00 00 00 00 00
00 00 00 00 00 00 00 00  00 00 00 00 00 00 00 00
00 00 00 00 00 14 00 00  00 a5 a5 a5 00
```

The position is inferred from bytes 14-15: `b6 80` is also the X axis of the joystick report
received just before.

### Profile values reply, 120

| Offset | Type | Field |
|---|---|---|
| 2 | 9 × u16 | setting ids, 0 = unused slot |
| 20 | 9 × i32 | values, in the same order |

Setting ids are listed in [profiles.md](profiles.md). All 26 take three requests. The profile
index is not checked in the reply: see [Exchanges](#exchanges).

### Profile name reply, 121

| Offset | Type | Field |
|---|---|---|
| 6 | 32 bytes | name, NUL-terminated |

Example, "GT3" followed by the end of a longer, older name:

```
6c 79 00 00 00 00 47 54  33 00 44 69 73 61 62 6c
69 6e 00 00 00 00 00 00  00 00 00 00 00 00 00 00
00 00 00 00 00 00 a5 a5  00 00 00 00 00 00 00 00
00 00 00 00 00 00 00 00  00 00 00 00 00
```

## Exchanges

- **One request at a time.** The name reply does not say which profile it is for. Drop queued
  reports, send, then wait for the expected reply id.
- **Other programs.** RaceHub can use the base at the same time, and its replies may be
  received too. For values, check that the setting ids are those requested.
- **Timing.** This project waits 500 ms for a reply and tries read-only requests 3 times.
  These are its own choices, not limits of the base.
- **Activation.** Read the status; require state 11 and an index below the profile count.
  Send 38 once, then read the status until the active profile matches. Never repeat it blindly.
  This project does not send any "save to flash" command with it.

## Other commands seen

For reference only: **not sent by this project**, and meaning unknown unless stated.

| Id | Evidence | Notes |
|---|---|---|
| 11 (`0b`), 115 (`73`), 117 (`75`), 211 (`d3`) | captured | sent by RaceHub when it starts; 115 follows each profile's name request |
| 110 (`6e`) | captured | sent by RaceHub when it starts, with a list of u16 ids at 4, like 113 but numbered differently |
| 150 to 153 (`96` to `99`) | captured | exchange that switches High Torque mode; values change each time |

The [safety rules](../SAFETY.md) list the ids that must never be sent. They name 150
"drive parameters", while captures show it in the High Torque exchange: this is
unresolved, and it stays forbidden either way.

## Unknown

- Command that writes profile values, and the one that saves them to flash.
- Limits the base applies to each setting.
- Meaning of motor fault bits, other system states and remaining status bytes.
- Purpose of report `4d`.
- Differences between models and firmware versions.
