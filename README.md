# TanStreamController (TanSC)

Unofficial, lightweight open-source Linux driver and controller for Stream Deck devices, written in Rust[cite: 2].

> **Status:** Early development / Work in Progress (WIP).

---

## Why TanSC?

Official software is not available on Linux, and existing alternatives written in interpreted languages often consume noticeable CPU and memory in the background. **TanStreamController (TanSC)** aims to solve this with:

* **Minimal resource usage:** Built in Rust with event-driven HID communication—no idle polling loops eating CPU.
* **Native Linux focus:** Designed around standard Linux subsystems (`udev`, `hidraw` / `libusb`) without heavy runtime dependencies.
* **Clean & modular architecture:** Built to scale across multiple Stream Deck models and Linux distributions.

---

## Planned Features

- [x] Low-level USB/HID device detection and initialization
- [x] Key press/release event handling
- [x] Per-key image/icon rendering (on-demand updates only)
- [x] Brightness control
- [x] Simple configuration file (TOML/JSON) for actions and profiles
- [x] `udev` rules for rootless execution

---

## Supported Devices (Target)

* *Currently in initial prototyping — hardware support list will be updated as models are tested.*

---

## Building from Source

```bash
git clone https://github.com/Tanxv/TanStreamController.git
cd TanStreamController
cargo build --release
```

Grant your user access to the deck's `hidraw` node (once):

```bash
sudo install -m 644 packaging/60-tansc.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules
sudo udevadm trigger
```

Unplug and reconnect the Stream Deck afterwards.

## Usage

```bash
tansc daemon                 # foreground daemon (use systemd --user to keep it running)
tansc status                 # device, firmware, brightness and active profile
tansc brightness 70          # set and persist brightness
tansc profile gaming         # switch and persist the active profile
tansc profile list           # list profiles (* marks the active one; alias: profile ls)
tansc reload                 # reload config.toml from disk
```

To keep it running, install the binary and the systemd user service:

```bash
cargo install --path crates/tansc
mkdir -p ~/.config/systemd/user
cp packaging/tansc.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now tansc
```

The daemon blocks on HID interrupts, so it idles with near-zero CPU. Configuration
lives in `$XDG_CONFIG_HOME/tansc/config.toml` (usually `~/.config/tansc/config.toml`):

```toml
brightness = 70
profile = "gaming"

[profiles.gaming]
keys = [
  { index = 0, command = "playerctl play-pause", title = "Play", icon = "icons/play.png" },
  { index = 1, command = "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle", title = "Mute" },
]
```

`index` is zero-based (`1-1` is `0`). `icon` accepts PNG, JPEG or BMP and is resized
to the key. `title` is reserved; text rendering is not implemented yet.

## Disclaimer & License

Disclaimer: TanStreamController (TanSC) is an independent, unofficial open-source project. It is not affiliated with, endorsed by, or sponsored by Elgato or Corsair. "Stream Deck" and all related product names or trademarks belong to their respective owners and are used strictly for descriptive compatibility purposes.

License: No explicit open-source license has been chosen yet. All rights are reserved by the author until a license file is added.
