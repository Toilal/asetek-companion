# Documenting a device

Observe only: record what RaceHub sends, and never try commands to see what they do.
Read [the safety rules](../SAFETY.md) first, and do not record a firmware update.

## Inputs

The "Test" page of the interface shows the axes and the buttons of any device, from its own
report descriptor. Use it to tell which axis is which pedal, and which number is which button.

## Descriptors, on Linux

These commands do not send any configuration command.

```bash
lsusb -d 2433:                          # product ids
sudo usbhid-dump -d 2433 -e descriptor  # HID report descriptors
```

`hid-decode`, from [hid-tools](https://gitlab.freedesktop.org/libevdev/hid-tools), makes them readable.

## Traffic, on Windows

RaceHub runs on Windows only.

1. Install [Wireshark](https://www.wireshark.org) with USBPcap, and restart.
2. Close SimHub, games and other programs that use the device.
3. Start capturing on the USBPcap interface of the device.
4. Do **one** thing in RaceHub, wait 3 seconds, then do it again with another value.
   Note the time, the setting and each value.
5. Stop, and save one `.pcapng` file per action.

Comparing two captures that differ by one value shows which bytes hold it. In Wireshark,
`usbhid.data` or `usb.capdata` holds the reports. A capture holds the traffic of the whole USB bus: unplug
keyboards and other devices, or move them to another bus, before sharing it.

## Most useful

| Device | Action to record |
|---|---|
| Wheelbase | change one setting of a spare profile, then save it |
| Pedals | change one curve point, a dead zone, a calibration |
| Handbrake `f501` | switch the input mode, change the threshold |
| Shifter `f500` | switch the input mode, change a threshold |
| Wheels | descriptors; change the colour of one button |

## Writing it down

Give the model, product id, firmware and RaceHub versions, and an [evidence level](README.md#evidence)
for each fact. Include one complete frame. Say what was not checked. A new command is
added to `crates/protocol` separately, following the safety rules.
