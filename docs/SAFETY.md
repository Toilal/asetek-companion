# Safety rules

**Nothing in this project may put a device at risk of being bricked.**
Firmware updates belong to the official RaceHub.

1. No firmware, bootloader or DFU command, and no matching of bootloader devices.
2. No motor drive, hardware, commutation or factory calibration parameters, and no test modes.
3. `Command` (`crates/protocol`) lists everything that can be sent. It has no raw
   variant, and `Transport::send` accepts nothing else.
4. High Torque mode is a safety feature: this project does not switch it.
5. Values are checked before they are sent, and the result is read back.

Commands that must never be added (wheelbase ids): 6 fresh start, 23 factory
center, 28 and 30 drive init/restart, 33 drive connection, 99 bootloader,
107 test mode, 122 hardware data, 150 drive parameters, 175 to 177 test commands.
Any id missing from the "Commands this project sends" table of
[wheelbase.md](hardware/wheelbase.md) counts as forbidden.

Writing profiles (planned) will need the "save to flash" command. That stores
settings, not firmware, but flash wears out: only on an explicit user action,
never from automation, and with a backup of the profile first.
