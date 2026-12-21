# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-21

### Changed
- Restyled the Gyro Aim page with a violet backdrop, flat pink selection, and slightly rounded controls.
- Added a DualSense help card with an L2 tilt illustration and a hint for the selected setting.
- Draws the illustration as an embedded texture on VISE hosts with HUD canvas support and as a controller outline on older hosts.

## [0.1.0] - 2026-12-21

### Added
- DualSense / DualSense Edge gyro aiming while holding L2 on foot, from first-person and third-person cameras.
- Shared HID reader for USB report `0x01` and Bluetooth report `0x31`.
- Pause Menu page **Gyro Aim** with live settings, plus `GyroAim.ini` hot reload.
- Rebindable `menu_hotkey` opens the Gyro Aim settings page. Unbound by default.
- `F4` toggles gyro aiming.
- Settings page follows the game language, with `language = auto` in `GyroAim.ini`.
- Logo and README banner in `assets/`.

### Changed
- Pause-page labels say what each setting does, with a hint for the selected row.
- Default left/right gyro look matches pad rotation: rotate right to look right.
- Pause-page layout scales with the HUD viewport.
- Left/right and up/down speed are whole numbers from 0 to 100. Defaults: left/right 20, up/down 10.
- Numeric pause-page rows show a slider.
- Pause Menu entry uses the stock Settings icon.
- Closing the Gyro Aim page waits for Circle / Esc release, so the game pause menu stays open.
