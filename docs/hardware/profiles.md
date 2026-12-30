# Wheelbase profiles

A profile is a name (31 bytes at most, plus NUL) and 26 signed 32-bit settings. How to read them:
[wheelbase.md](wheelbase.md). Evidence levels: [README.md](README.md).

## Settings

Ids and names were reported from RaceHub; reading them was verified on a Forte.
"Seen" is the range found in Asetek's 42 public presets for Invicta and Forte
(firmware 1.21.233). **It is not the range the base accepts**, which is unknown.
Units and meanings are inferred from names and RaceHub's interface.

| Id | Name | Seen | Meaning |
|---|---|---|---|
| 1 | `addr_sine_gain` | 100 | sine effect, % |
| 2 | `addr_square_gain` | 100 | square effect, % |
| 3 | `addr_main_gain` | 44 to 100 | overall force, % of the maximum torque |
| 4 | `addr_spring_gain` | 100 | spring effect, % |
| 5 | `addr_friction_gain` | 15 | friction effect, % |
| 6 | `addr_damper_gain` | 15 | damper effect, % |
| 7 | `addr_inertia_gain` | 0 | inertia effect, % |
| 8 | `addr_endstop_offset` | -5 to 90 | bumpstop position |
| 9 | `addr_ioni_lpf` | 6 to 11 | low-pass filter, scale unknown |
| 10 | `addr_ioni_notch` | 0 | notch filter |
| 11 | `addr_ioni_damping` | 0 to 60 | base's own damping |
| 12 | `addr_ioni_friction` | 0 to 38 | base's own friction |
| 13 | `addr_ioni_inertia` | 0 to 30 | base's own inertia |
| 14 | `addr_ioni_filter_1` | 0 to 3 | unknown |
| 15 | `addr_filtering_modes` | 0 | unknown |
| 16 | `addr_sawtooth_gain` | 100 | sawtooth effect, % |
| 17 | `addr_triangle_gain` | 100 | triangle effect, % |
| 18 | `addr_max_angle` | 360 to 1800 | steering range, degrees |
| 19 | `addr_static_force_reduction` | 0, 400 | force reduction when static, scale unknown |
| 24 | `addr_slew_rate_limit` | 2962 to 9400 | torque slew rate limit, unit unknown |
| 25 | `addr_latency_comp_factor` | 0 to 5 | latency compensation, scale unknown |
| 26 | `addr_reserved_ui_simple_1` | 0 | RaceHub interface state |
| 27 | `addr_reserved_ui_simple_2` | 0 | RaceHub interface state |
| 28 | `addr_profile_settings_bits_1` | 0, 2 | RaceHub interface state |
| 29 | `addr_bumpstop_setting` | 0, 1 | bumpstop mode |
| 50 | `addr_reserved_ui_bits` | 0 | RaceHub interface state |

This project treats 26, 27, 28 and 50 as having no effect on force feedback, and ignores
them when comparing profiles. Ids 20 to 23 and 30 to 49 are not requested by RaceHub.

## RaceHub preset files

UTF-8 XML, sometimes with a byte order mark. All 42 files have the same elements:

```xml
<RaceHubWheelbasePreset>
  <Name>Example</Name>
  <ProfileSettings>
    <Setting><Key>addr_main_gain</Key><Value>75</Value></Setting>
    <!-- the 26 settings -->
  </ProfileSettings>
  <ExtraData><Data>0</Data><!-- 32 values --></ExtraData>
  <DeviceClass>Forte</DeviceClass>
  <DeviceManufacturer>Asetek</DeviceManufacturer>
  <guid>00000000-0000-4000-8000-000000000000</guid>
  <RaceHubVersion>4.5.0.20260626-104617</RaceHubVersion>
  <FirmwareVersion>1.21.233</FirmwareVersion>
</RaceHubWheelbasePreset>
```

- `DeviceClass` is `Invicta`, `Forte`, `LaPrima` or `TonyKanaan`. One official Forte file
  says `Invicta`: trust the file name first.
- `ExtraData` holds 32 bytes of unknown meaning: keep them unchanged.
- `guid` identifies the preset: give a new one to a copy.

Asetek serves its presets publicly at
`https://download.aseteksimsports.com/racehub/AsetekWheelbasePresets/SimSportsWheelbase<model>/`,
as `Wheelbase Preset - <model>_<game>.xml` or `Wheelbase-Preset-<model>_<game>.xml`.
They belong to Asetek: do not redistribute them.
