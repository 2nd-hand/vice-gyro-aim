![GyroAim](assets/banner.png)

# GyroAim

VISE plugin that adds DualSense gyro aiming.

Hold **L2** on foot and tilt the controller to fine-aim. The right stick still turns the camera. Gyro stays off in vehicles, pause, shops, and the weapon wheel.

---

## Disclaimer

MIT licensed. Not affiliated with the game's rights holder. This repo ships no game files, assets, saves, or proprietary SDK binaries. You supply your own copy.

`.asi` plugins run native code inside the host. Only use mods from sources you trust.

## Compatibility and requirements

- Windows 10 or 11 x64
- DualSense or DualSense Edge (USB, or Bluetooth with full reports)
- Game build **1.0.2.1**
- VISE loader `v0.9.1+` with a working `plugins/` folder
- A host that already provides look input for the title

Xbox pads have no gyro. DualShock 4 is not supported in this release.

## Quick start

### Install

1. Download `GyroAim-vX.Y.Z.zip` from [Releases](https://github.com/2nd-hand/vice-gyro-aim/releases) when a release is published, or build from source.
2. Copy `GyroAim.asi` and `GyroAim.ini` into the host `plugins/` directory.
3. Restart the game.

No Rust or `cargo` is needed for a prebuilt install.

### Build from source

Needs the MSVC Rust toolchain (`rustup` + Visual Studio Build Tools).

```powershell
git clone https://github.com/2nd-hand/vice-gyro-aim.git
cd vice-gyro-aim
cargo test --locked
cargo build --release --locked
```

Rename `target\release\GyroAim.dll` to `GyroAim.asi`, copy `GyroAim.ini.example` to `GyroAim.ini`, and put both files in `plugins/`.

## How to use

- On foot, hold **L2** and move the DualSense. Gyro aim follows the tilt; the right stick still handles large turns.
- Open the game **Pause Menu** and select **Gyro Aim** to change left/right speed, up/down speed, L2 press, shake filter, smoothing, invert, and the menu key. Gamepad: D-Pad, L1/R1, Cross, Circle. Keyboard: arrows, Enter, Esc.
- The settings page follows the game language when `language = auto`. Set a code such as `ru` or `en` to force one language.
- On the **Menu key** row, press Cross / Enter, then press the new key. Esc cancels.
- `GyroAim.ini` lives beside `GyroAim.asi` and reloads while you play.

Gyro does not run while you are in a vehicle (L2 is the brake), in pause or shop menus, or while the weapon wheel is open.

## Config

| Key | Default | Meaning |
| --- | --- | --- |
| `enabled` | `1` | Master switch |
| `yaw_sensitivity` | `20` | Left/right speed, whole number `0`–`100` |
| `pitch_sensitivity` | `10` | Up/down speed, whole number `0`–`100` |
| `ads_threshold` | `0.25` | L2 travel that enables gyro (`0.05`–`0.95`) |
| `deadzone` | `0.04` | Ignore gyro noise below this rate, in deg/s |
| `smoothing` | `0.35` | `0` is off, higher is heavier |
| `invert_x` / `invert_y` | `0` | Invert that axis |
| `pause_menu` | `1` | Show the **Gyro Aim** pause page |
| `toggle_hotkey` | `F4` | Keyboard toggle; ignored when it matches `menu_hotkey` |
| `menu_hotkey` | `None` | Opens the Gyro Aim settings page; unbound by default |
| `toggle_chord` | empty | Optional pad chord, for example `dpad_up+triangle` |
| `language` | `auto` | `auto` follows the game language; or a code such as `ru`, `en`, `ja` |

Invalid values fall back to the defaults and are written to `GyroAim.log`.

## How it works

The host reads DualSense sticks, triggers, buttons, and the touchpad. The gyroscope samples sit in the same HID reports and are not passed to the Xbox title.

GyroAim opens the pad a second time, shared, so the host keeps adaptive triggers, rumble, and the light bar. While L2 is held on foot, the plugin adds yaw and pitch to the same look block that mouse aim already uses. That keeps stick, mouse, and gyro on one camera path.

USB reports are id `0x01` (64 bytes). Bluetooth full reports are id `0x31`. A short Bluetooth `0x01` report has no gyro data, so the plugin stays idle until the host requests full reports.

## Diagnostics

`GyroAim.log` is written next to the plugin. Look there if the pad is not found, the title build does not match, or the look hook could not chain onto the host.

If camera motion is reversed, turn on **Invert left / right** or **Invert up / down** in the pause page.

If another program takes exclusive control of the DualSense, this plugin cannot read the gyro.

## Changelog

See [CHANGELOG.md](CHANGELOG.md).

## License

[MIT](LICENSE). Contains no game files or game code.
