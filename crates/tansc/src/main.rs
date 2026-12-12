mod daemon;
mod ipc;

use std::error::Error;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "tansc", version, about = "Lightweight Stream Deck controller")]
struct Cli {
    #[command(subcommand)]
    command: CliCommand,
}

#[derive(Subcommand)]
enum CliCommand {
    /// Run the controller daemon in the foreground
    Daemon,
    /// Show daemon, device and configuration status
    Status,
    /// Set deck brightness (0-100)
    Brightness {
        #[arg(value_parser = clap::value_parser!(u8).range(0..=100))]
        percent: u8,
    },
    /// Switch the active profile, or list profiles with `profile list` / `profile ls`
    Profile {
        /// Profile name, or `list` / `ls`
        name: String,
    },
    /// Reload the configuration file from disk
    Reload,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("tansc: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    match Cli::parse().command {
        CliCommand::Daemon => daemon::run().map_err(|error| error.to_string())?,
        CliCommand::Status => print!("{}", request("status")?),
        CliCommand::Brightness { percent } => {
            print!("{}", request(&format!("brightness {percent}"))?)
        }
        CliCommand::Profile { name } => {
            let command = if matches!(name.as_str(), "list" | "ls") {
                "profiles".to_string()
            } else {
                format!("profile {name}")
            };
            print!("{}", request(&command)?)
        }
        CliCommand::Reload => print!("{}", request("reload")?),
    }

    Ok(())
}

fn request(command: &str) -> Result<String, Box<dyn Error>> {
    let reply = ipc::request(command).map_err(|error| {
        format!(
            "cannot reach the daemon ({}): {error}",
            ipc::socket_path()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|_| "unknown socket".to_string())
        )
    })?;

    if let Some(message) = reply.strip_prefix("error: ") {
        return Err(message.trim().to_string().into());
    }

    Ok(reply)
}
