/// Errors produced by TanSC core.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("HID error: {0}")]
    Hid(#[from] hidapi::HidError),

    #[error("image error: {0}")]
    Image(#[from] image::ImageError),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("invalid configuration: {0}")]
    Config(String),

    #[error("could not parse configuration: {0}")]
    TomlDeserialize(#[from] toml::de::Error),

    #[error("could not encode configuration: {0}")]
    TomlSerialize(#[from] toml::ser::Error),

    #[error("device returned invalid UTF-8: {0}")]
    Utf8(#[from] std::str::Utf8Error),

    #[error("key index {0} is out of range for this device")]
    InvalidKey(u8),

    #[error("could not determine the configuration directory (set XDG_CONFIG_HOME or HOME)")]
    NoConfigDir,
}

pub type Result<T> = std::result::Result<T, Error>;
