# Roadmap

Goal: cover RaceHub's features on Windows and Linux, plus automation.
Firmware updates are out of scope ([SAFETY.md](SAFETY.md)).

1. **Profile switching** (written; activation still to be verified on hardware).
2. **Service, interface and command line** (first version). To do: notifications, Linux packages, published
   releases. The Windows installer is written, still to be tried.
3. **Wheelbase profiles**: settings are readable. To do: install recommended presets, edit,
   import and export RaceHub XML presets, backups.
4. **Pedals**: curves, dead zones, calibration.
5. **Steering wheel**: LEDs, buttons, display.
6. **Handbrake** (`f501`): detected. To do: input mode, button threshold, curve.
   **Shifter** (`f500`): detected. To do: input mode, calibration thresholds.
   Both need a tester who owns them.
7. **More automation**: a profile per car (telemetry), in-game rotation and
   force feedback settings, launching companion apps.
