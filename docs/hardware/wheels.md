# Steering wheels

Only the LED commands of the Forte Formula Pro `f402` and the controls of the Forte GT `f207` are known.
Everything about LEDs is **reported** by
[asetek-button-leds](https://github.com/Haarie/asetek-button-leds) (RaceHub 4.5.2, wheel firmware
1.22.135): this project has not tried it and sends nothing to wheels.

## Connection

The wheel has its own USB connection. It exposes several HID collections; the
command channel is the one that takes 64-byte output reports with report id `02`
(on Windows, interface `MI_01`, collection `col02`).

Some wheels are instead reached through the wheelbase, over CAN. RaceHub then wraps the LED commands
in a wheelbase command. That format is unknown.

## LED commands

64 bytes, report id included. Byte 1 is `52` (set LED) and byte 2 the subcommand.

### Set the overall state, `00`

| Offset | Content |
|---|---|
| 0 | `02` |
| 1 | `52` |
| 2 | `00` |
| 3 | 8 = external control, 2 = standalone (colours stored in the wheel) |

The wheel ignores colours sent over USB until it is in external control.

### Set LEDs by index, `12`

| Offset | Content |
|---|---|
| 0 | `02` |
| 1 | `52` |
| 2 | `12` |
| 3 | 1 on the last packet of a frame, otherwise 0 |
| 4 | 15 × u8 LED number from 1, 0 = unused slot |
| 19 | 15 × (red, green, blue), in the same order |

A frame for 47 LEDs takes 4 packets. Example, LED 1 in red, alone in its frame:

```
02 52 12 01  01 00 00 00 00 00 00 00 00 00 00 00 00 00 00  ff 00 00  (zeros up to 64 bytes)
```

RaceHub repaints every LED continuously, so two programs writing the same LED make it flicker.

## LED numbers

| Wheel | Product | LEDs | Numbers |
|---|---|---|---|
| Forte Formula Pro | `f402` | 47 | below |
| Forte Formula | `f201` | 49 | unknown |
| Forte GT | `f207` | 45 | unknown |

The last two counts come from [ALB](https://github.com/oshry058/ALB), for firmware 1.15.20;
their command format is not confirmed.

Forte Formula Pro:

| Numbers | LEDs |
|---|---|
| 43 to 47, then 1 to 10 | rev lights 1 to 15, left to right |
| 37, 36, 35 | left flags, top to bottom |
| 16, 17, 18 | right flags, top to bottom |
| 41, 42 | left arrows: outer, inner |
| 11, 12 | right arrows: inner, outer |
| 40, 39, 38 | buttons FLSH, WIPR, LC |
| 13, 14, 15 | buttons PIT, VSR, LGHT |
| 34, 33 | buttons IGN, STRT |
| 20, 19 | buttons OK, RAD |
| 29 to 32 | TC ring |
| 21 to 24 | TC2 ring |
| 25 to 28 | ENGINE ring |

## Controls of the Forte GT

**Reported** by a [review](https://simracing-pc.de/en/2023/11/20/asetek-forte-button-box-and-wheel-rims-review/):
8 push buttons, 2 two-way toggle switches, 2 seven-way joysticks (4 directions, press, turn left and right),
3 rotary switches (12 positions or pulses), 4 thumb encoders and 2 shifter paddles. Paddles can be added:
2 magnetic and 2 analogue ones.

RaceHub has a "legacy input mode" for this wheel, for games that accept fewer inputs.

Which button number each control sends is unknown. The Test page lets the user link them.

## Unknown

Reading the wheel's state, its input reports, stored colours, the display, clutch settings,
and every other wheel.
