//! The `tansc daemon`: owns the deck and executes configured key actions.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use tansc_core::{
    config_path, new_hidapi, ButtonReader, Config, Device, Error, KeyEvent, Kind, Result,
};

use crate::ipc;

enum WorkerCommand {
    SetBrightness(u8),
    Apply,
}

struct DeviceStatus {
    kind: Kind,
    serial: String,
    firmware: Option<String>,
}

struct Inner {
    config: Config,
    device: Option<DeviceStatus>,
}

struct Shared {
    inner: Mutex<Inner>,
    commands: Mutex<Vec<WorkerCommand>>,
}

/// Runs the daemon in the foreground until the process is stopped.
pub fn run() -> Result<()> {
    let config = Config::load()?;
    let shared = Arc::new(Shared {
        inner: Mutex::new(Inner {
            config,
            device: None,
        }),
        commands: Mutex::new(Vec::new()),
    });

    let path = ipc::socket_path()?;
    if path.exists() {
        if UnixStream::connect(&path).is_ok() {
            return Err(Error::Config(format!(
                "another tansc daemon is already listening on {}",
                path.display()
            )));
        }
        std::fs::remove_file(&path)?;
    }

    let listener = UnixListener::bind(&path)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    println!("tansc daemon listening on {}", path.display());

    let worker = Arc::clone(&shared);
    thread::spawn(move || deck_worker(worker));

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => handle_client(stream, &shared),
            Err(error) => eprintln!("tansc daemon: accept failed: {error}"),
        }
    }

    Ok(())
}

fn handle_client(mut stream: UnixStream, shared: &Shared) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));

    let mut line = String::new();
    {
        let mut reader = BufReader::new(&stream);
        if reader.read_line(&mut line).is_err() {
            return;
        }
    }

    let reply = match handle_command(line.trim(), shared) {
        Ok(reply) => reply,
        Err(error) => format!("error: {error}\n"),
    };

    let _ = stream.write_all(reply.as_bytes());
}

fn handle_command(line: &str, shared: &Shared) -> Result<String> {
    let mut parts = line.split_whitespace();
    let command = parts.next().unwrap_or("");

    match command {
        "status" => Ok(status(shared)),

        "brightness" => {
            let value = parts
                .next()
                .and_then(|value| value.parse::<u8>().ok())
                .filter(|value| *value <= 100)
                .ok_or_else(|| Error::Config("usage: brightness <0-100>".to_string()))?;

            let mut inner = shared.inner.lock().unwrap();
            let mut config = inner.config.clone();
            config.brightness = value;
            config.save()?;
            inner.config = config;
            drop(inner);

            shared
                .commands
                .lock()
                .unwrap()
                .push(WorkerCommand::SetBrightness(value));
            Ok(format!("brightness: {value}\n"))
        }

        "profile" => {
            let name = parts
                .next()
                .ok_or_else(|| Error::Config("usage: profile <name>".to_string()))?;

            let mut inner = shared.inner.lock().unwrap();
            if !inner.config.profiles.contains_key(name) {
                let available: Vec<&str> =
                    inner.config.profiles.keys().map(String::as_str).collect();
                return Err(Error::Config(format!(
                    "unknown profile `{name}` (available: {})",
                    available.join(", ")
                )));
            }

            let mut config = inner.config.clone();
            config.profile = name.to_string();
            config.save()?;
            inner.config = config;
            drop(inner);

            shared.commands.lock().unwrap().push(WorkerCommand::Apply);
            Ok(format!("profile: {name}\n"))
        }

        "profiles" => {
            let inner = shared.inner.lock().unwrap();
            let active = &inner.config.profile;
            let mut out = String::new();

            for name in inner.config.profiles.keys() {
                let marker = if name == active { "*" } else { " " };
                out.push_str(&format!("{marker} {name}\n"));
            }

            if out.is_empty() {
                out.push_str("no profiles defined\n");
            }

            Ok(out)
        }

        "reload" => {
            let config = Config::load()?;
            shared.inner.lock().unwrap().config = config;
            shared.commands.lock().unwrap().push(WorkerCommand::Apply);
            Ok("reloaded\n".to_string())
        }

        "" => Err(Error::Config("empty command".to_string())),

        other => Err(Error::Config(format!("unknown command `{other}`"))),
    }
}

fn status(shared: &Shared) -> String {
    let inner = shared.inner.lock().unwrap();
    let mut out = String::from("daemon: running\n");

    match &inner.device {
        Some(device) => {
            out.push_str(&format!(
                "device: {} ({})\n",
                device.kind.name(),
                device.serial
            ));
            out.push_str(&format!(
                "firmware: {}\n",
                device.firmware.as_deref().unwrap_or("unknown")
            ));
        }
        None => out.push_str("device: none\n"),
    }

    out.push_str(&format!("brightness: {}\n", inner.config.brightness));
    out.push_str(&format!("profile: {}\n", inner.config.profile));
    out.push_str(&format!(
        "keys: {}\n",
        inner
            .config
            .active_profile()
            .map_or(0, |profile| profile.keys.len())
    ));

    if let Ok(path) = config_path() {
        out.push_str(&format!("config: {}\n", path.display()));
    }

    out
}

fn deck_worker(shared: Arc<Shared>) {
    let mut reader: Option<ButtonReader> = None;

    loop {
        let commands: Vec<WorkerCommand> = std::mem::take(&mut *shared.commands.lock().unwrap());

        if reader.is_none() {
            reader = open_device(&shared);
            if reader.is_none() {
                thread::sleep(Duration::from_secs(2));
                continue;
            }
        }

        let current = reader.as_mut().unwrap();

        for command in commands {
            let result = match command {
                WorkerCommand::SetBrightness(percent) => current.device().set_brightness(percent),
                WorkerCommand::Apply => {
                    let config = shared.inner.lock().unwrap().config.clone();
                    apply(current.device(), &config)
                }
            };
            if let Err(error) = result {
                eprintln!("tansc daemon: command failed: {error}");
            }
        }

        // Timeout keeps CLI commands responsive while idling near-zero CPU.
        match current.next_events(Some(Duration::from_millis(250))) {
            Ok(events) => {
                for event in events {
                    if let KeyEvent::Down(index) = event {
                        let config = shared.inner.lock().unwrap().config.clone();
                        run_action(&config, index);
                    }
                }
            }
            Err(error) => {
                eprintln!("tansc daemon: device lost: {error}");
                reader = None;
                shared.inner.lock().unwrap().device = None;
            }
        }
    }
}

fn open_device(shared: &Shared) -> Option<ButtonReader> {
    let hid = match new_hidapi() {
        Ok(hid) => hid,
        Err(error) => {
            eprintln!("tansc daemon: HID init failed: {error}");
            return None;
        }
    };

    let device = match Device::open_first(&hid) {
        Ok(Some(device)) => device,
        Ok(None) => return None,
        Err(error) => {
            eprintln!("tansc daemon: cannot open device: {error}");
            return None;
        }
    };

    let status = DeviceStatus {
        kind: device.kind(),
        serial: device.serial_number().unwrap_or_default(),
        firmware: device.firmware_version().ok(),
    };

    let config = shared.inner.lock().unwrap().config.clone();
    if let Err(error) = apply(&device, &config) {
        eprintln!("tansc daemon: failed to apply configuration: {error}");
    }

    {
        let mut inner = shared.inner.lock().unwrap();
        println!(
            "tansc daemon: connected to {} ({})",
            status.kind.name(),
            status.serial
        );
        inner.device = Some(status);
    }

    Some(ButtonReader::new(device))
}

fn apply(device: &Device, config: &Config) -> Result<()> {
    device.set_brightness(config.brightness)?;

    let profile = config.active_profile().ok_or_else(|| {
        Error::Config(format!(
            "active profile `{}` does not exist",
            config.profile
        ))
    })?;

    for key in 0..device.kind().key_count() {
        device.clear_key(key)?;
    }

    // shortcut: titles are not rendered yet (needs a font renderer); only icons are drawn.
    for action in &profile.keys {
        if let Some(icon) = &action.icon {
            match tansc_core::icon::load(icon) {
                Ok(image) => {
                    if let Err(error) = device.set_key_image(action.index, image) {
                        eprintln!("tansc daemon: key {}: {error}", action.index);
                    }
                }
                Err(error) => {
                    eprintln!("tansc daemon: cannot load icon {}: {error}", icon.display())
                }
            }
        }
    }

    Ok(())
}

fn run_action(config: &Config, index: u8) {
    let Some(action) = config
        .active_profile()
        .and_then(|profile| profile.keys.iter().find(|action| action.index == index))
    else {
        return;
    };

    match Command::new("sh").arg("-c").arg(&action.command).spawn() {
        Ok(mut child) => {
            thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(error) => eprintln!("tansc daemon: cannot run `{}`: {error}", action.command),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tansc_core::Profile;

    fn shared(config: Config) -> Shared {
        Shared {
            inner: Mutex::new(Inner {
                config,
                device: None,
            }),
            commands: Mutex::new(Vec::new()),
        }
    }

    #[test]
    fn profile_list_marks_the_active_profile() {
        let mut config = Config::default();
        config
            .profiles
            .insert("gaming".to_string(), Profile::default());
        config.profile = "gaming".to_string();

        let reply = handle_command("profiles", &shared(config)).unwrap();

        assert_eq!(reply, "  default\n* gaming\n");
    }
}
