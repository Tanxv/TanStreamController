//! Minimal Unix socket protocol between the `tansc` CLI and the daemon.

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

/// Location of the daemon's control socket.
pub fn socket_path() -> io::Result<PathBuf> {
    let base = if let Some(dir) =
        std::env::var_os("XDG_RUNTIME_DIR").filter(|value| !value.is_empty())
    {
        PathBuf::from(dir)
    } else if let Some(dir) = std::env::var_os("XDG_CACHE_HOME").filter(|value| !value.is_empty()) {
        PathBuf::from(dir)
    } else if let Some(home) = std::env::var_os("HOME").filter(|value| !value.is_empty()) {
        PathBuf::from(home).join(".cache")
    } else {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "set XDG_RUNTIME_DIR or HOME",
        ));
    };

    std::fs::create_dir_all(&base)?;
    Ok(base.join("tansc.sock"))
}

/// Sends one command line to the daemon and returns its reply.
pub fn request(command: &str) -> io::Result<String> {
    let path = socket_path()?;
    let mut stream = UnixStream::connect(&path)?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;

    stream.write_all(command.as_bytes())?;
    stream.write_all(b"\n")?;

    let mut reply = String::new();
    stream.read_to_string(&mut reply)?;
    Ok(reply)
}
