//! Supported Stream Deck models and their per-model HID/image parameters.

/// HID vendor ID shared by all Elgato Stream Deck devices.
pub const ELGATO_VENDOR_ID: u16 = 0x0fd9;

/// A supported Stream Deck model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Original Stream Deck (first revision).
    Original,
    /// Original Stream Deck (second revision).
    OriginalV2,
    /// Stream Deck MK.2.
    Mk2,
    /// Stream Deck MK.2 with scissor keys.
    Mk2Scissor,
    /// Stream Deck Mini.
    Mini,
    /// Stream Deck Mini MK.2.
    MiniMk2,
    /// Stream Deck Mini Discord edition.
    MiniDiscord,
    /// Stream Deck XL.
    Xl,
    /// Stream Deck XL (second revision).
    XlV2,
}

/// Pixel encoding accepted by the deck's key LCDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Bmp,
    Jpeg,
}

/// Rotation applied to an icon before it is sent to the deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rotation {
    None,
    Cw90,
}

/// Everything needed to turn a source image into key-ready bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageSpec {
    pub size: (u32, u32),
    pub encoding: Encoding,
    pub rotation: Rotation,
    pub flip_horizontal: bool,
    pub flip_vertical: bool,
}

impl Kind {
    /// Maps a USB vendor/product pair to a supported model.
    pub fn from_vid_pid(vendor_id: u16, product_id: u16) -> Option<Self> {
        if vendor_id != ELGATO_VENDOR_ID {
            return None;
        }

        Some(match product_id {
            0x0060 => Kind::Original,
            0x006d => Kind::OriginalV2,
            0x0080 => Kind::Mk2,
            0x00a5 => Kind::Mk2Scissor,
            0x0063 => Kind::Mini,
            0x0090 => Kind::MiniMk2,
            0x00b3 => Kind::MiniDiscord,
            0x006c => Kind::Xl,
            0x008f => Kind::XlV2,
            _ => return None,
        })
    }

    pub fn vendor_id(&self) -> u16 {
        ELGATO_VENDOR_ID
    }

    pub fn product_id(&self) -> u16 {
        match self {
            Kind::Original => 0x0060,
            Kind::OriginalV2 => 0x006d,
            Kind::Mk2 => 0x0080,
            Kind::Mk2Scissor => 0x00a5,
            Kind::Mini => 0x0063,
            Kind::MiniMk2 => 0x0090,
            Kind::MiniDiscord => 0x00b3,
            Kind::Xl => 0x006c,
            Kind::XlV2 => 0x008f,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Kind::Original => "Stream Deck Original",
            Kind::OriginalV2 | Kind::Mk2 => "Stream Deck MK.2",
            Kind::Mk2Scissor => "Stream Deck MK.2 (scissor keys)",
            Kind::Mini => "Stream Deck Mini",
            Kind::MiniMk2 | Kind::MiniDiscord => "Stream Deck Mini MK.2",
            Kind::Xl | Kind::XlV2 => "Stream Deck XL",
        }
    }

    pub fn key_count(&self) -> u8 {
        match self {
            Kind::Original | Kind::OriginalV2 | Kind::Mk2 | Kind::Mk2Scissor => 15,
            Kind::Mini | Kind::MiniMk2 | Kind::MiniDiscord => 6,
            Kind::Xl | Kind::XlV2 => 32,
        }
    }

    pub fn columns(&self) -> u8 {
        match self {
            Kind::Original | Kind::OriginalV2 | Kind::Mk2 | Kind::Mk2Scissor => 5,
            Kind::Mini | Kind::MiniMk2 | Kind::MiniDiscord => 3,
            Kind::Xl | Kind::XlV2 => 8,
        }
    }

    pub fn rows(&self) -> u8 {
        self.key_count() / self.columns()
    }

    /// First-generation models that use the legacy feature-report commands.
    pub fn uses_legacy_commands(&self) -> bool {
        matches!(
            self,
            Kind::Original | Kind::Mini | Kind::MiniMk2 | Kind::MiniDiscord
        )
    }

    pub fn is_mini(&self) -> bool {
        matches!(self, Kind::Mini | Kind::MiniMk2 | Kind::MiniDiscord)
    }

    /// Encoding, size and orientation of key images for this model.
    pub fn image_spec(&self) -> ImageSpec {
        match self {
            Kind::Original => ImageSpec {
                size: (72, 72),
                encoding: Encoding::Bmp,
                rotation: Rotation::None,
                flip_horizontal: true,
                flip_vertical: true,
            },
            Kind::OriginalV2 | Kind::Mk2 | Kind::Mk2Scissor => ImageSpec {
                size: (72, 72),
                encoding: Encoding::Jpeg,
                rotation: Rotation::None,
                flip_horizontal: true,
                flip_vertical: true,
            },
            Kind::Mini | Kind::MiniMk2 | Kind::MiniDiscord => ImageSpec {
                size: (80, 80),
                encoding: Encoding::Bmp,
                rotation: Rotation::Cw90,
                flip_horizontal: true,
                flip_vertical: false,
            },
            Kind::Xl | Kind::XlV2 => ImageSpec {
                size: (96, 96),
                encoding: Encoding::Jpeg,
                rotation: Rotation::None,
                flip_horizontal: true,
                flip_vertical: true,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_known_product_ids() {
        assert_eq!(Kind::from_vid_pid(0x0fd9, 0x0060), Some(Kind::Original));
        assert_eq!(Kind::from_vid_pid(0x0fd9, 0x0080), Some(Kind::Mk2));
        assert_eq!(Kind::from_vid_pid(0x0fd9, 0x006c), Some(Kind::Xl));
    }

    #[test]
    fn rejects_unknown_devices() {
        assert_eq!(Kind::from_vid_pid(0x1234, 0x0060), None);
        assert_eq!(Kind::from_vid_pid(0x0fd9, 0xffff), None);
    }

    #[test]
    fn layouts_match_key_counts() {
        for kind in [
            Kind::Original,
            Kind::Mk2,
            Kind::Mini,
            Kind::MiniMk2,
            Kind::Xl,
        ] {
            let (cols, rows) = (kind.columns(), kind.rows());
            assert_eq!(
                u16::from(cols) * u16::from(rows),
                u16::from(kind.key_count())
            );
        }
    }
}
