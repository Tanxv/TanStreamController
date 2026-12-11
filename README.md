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

- [ ] Low-level USB/HID device detection and initialization
- [ ] Key press/release event handling
- [ ] Per-key image/icon rendering (on-demand updates only)
- [ ] Brightness control
- [ ] Simple configuration file (TOML/JSON) for actions and profiles
- [ ] `udev` rules for rootless execution

---

## Supported Devices (Target)

* *Currently in initial prototyping — hardware support list will be updated as models are tested.*

---

## Building from Source

*(Instructions will be added once the initial Cargo crate structure is pushed.)*

```bash
git clone [https://github.com/Tanxv/TanStreamController.git](https://github.com/Tanxv/TanStreamController.git)
cd TanStreamController
cargo build --release
```

## Disclaimer & License

Disclaimer: TanStreamController (TanSC) is an independent, unofficial open-source project. It is not affiliated with, endorsed by, or sponsored by Elgato or Corsair. "Stream Deck" and all related product names or trademarks belong to their respective owners and are used strictly for descriptive compatibility purposes.

License: No explicit open-source license has been chosen yet. All rights are reserved by the author until a license file is added.
