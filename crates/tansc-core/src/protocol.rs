//! Device discovery plus HID packet framing and I/O.

use std::collections::HashSet;
use std::time::Duration;

use hidapi::{HidApi, HidDevice};

use crate::error::{Error, Result};
use crate::icon;
use crate::kind::Kind;

/// Lists every connected device supported by TanSC as `(model, serial)`.
pub fn list_devices(hid: &HidApi) -> Vec<(Kind, String)> {
    let mut seen = HashSet::new();
    let mut devices = Vec::new();

    for info in hid.device_list() {
        let Some(kind) = Kind::from_vid_pid(info.vendor_id(), info.product_id()) else {
            continue;
        };
        let Some(serial) = info.serial_number() else {
            continue;
        };
        if seen.insert((kind, serial.to_string())) {
            devices.push((kind, serial.to_string()));
        }
    }

    devices.sort_by(|a, b| {
        a.0.product_id()
            .cmp(&b.0.product_id())
            .then_with(|| a.1.cmp(&b.1))
    });
    devices
}

/// An open Stream Deck.
pub struct Device {
    kind: Kind,
    hid: HidDevice,
}

impl Device {
    /// Opens a specific connected deck.
    pub fn open(hid: &HidApi, kind: Kind, serial: &str) -> Result<Self> {
        let device = hid.open_serial(kind.vendor_id(), kind.product_id(), serial)?;
        Ok(Self { kind, hid: device })
    }

    /// Opens the first connected deck, if any.
    pub fn open_first(hid: &HidApi) -> Result<Option<Self>> {
        match list_devices(hid).first() {
            Some((kind, serial)) => Self::open(hid, *kind, serial).map(Some),
            None => Ok(None),
        }
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    pub fn serial_number(&self) -> Result<String> {
        let bytes = if self.kind.is_mini() {
            match self.kind {
                Kind::Mini => self.read_feature(0x03, 17)?,
                _ => self.read_feature(0x03, 32)?,
            }
        } else if self.kind.uses_legacy_commands() {
            self.read_feature(0x03, 17)?
        } else {
            self.read_feature(0x06, 32)?
        };

        let offset = if self.kind.uses_legacy_commands() {
            5
        } else {
            2
        };
        extract_string(&bytes[offset..])
    }

    pub fn firmware_version(&self) -> Result<String> {
        let legacy = self.kind.uses_legacy_commands();
        let bytes = if legacy {
            self.read_feature(0x04, 17)?
        } else {
            self.read_feature(0x05, 32)?
        };

        extract_string(&bytes[if legacy { 5 } else { 6 }..])
    }

    /// Sets the deck brightness, clamped to `0..=100`.
    pub fn set_brightness(&self, percent: u8) -> Result<()> {
        let percent = percent.min(100);
        let mut report = if self.kind.uses_legacy_commands() {
            vec![0x05, 0x55, 0xaa, 0xd1, 0x01, percent]
        } else {
            vec![0x03, 0x08, percent]
        };
        report.resize(
            if self.kind.uses_legacy_commands() {
                17
            } else {
                32
            },
            0,
        );

        self.send_feature(&report)
    }

    /// Resets the deck (re-shows its boot logo).
    pub fn reset(&self) -> Result<()> {
        let mut report = if self.kind.uses_legacy_commands() {
            vec![0x0b, 0x63]
        } else {
            vec![0x03, 0x02]
        };
        report.resize(
            if self.kind.uses_legacy_commands() {
                17
            } else {
                32
            },
            0,
        );

        self.send_feature(&report)
    }

    /// Resizes, encodes and sends an image to one key.
    pub fn set_key_image(&self, key: u8, image: image::DynamicImage) -> Result<()> {
        let data = icon::render(self.kind, image)?;
        self.write_key_image(key, &data)
    }

    /// Sends already-encoded key image bytes (see [`icon::render`]).
    pub fn write_key_image(&self, key: u8, image_data: &[u8]) -> Result<()> {
        if key >= self.kind.key_count() {
            return Err(Error::InvalidKey(key));
        }

        for report in image_reports(self.kind, key, image_data) {
            self.hid.write(&report)?;
        }
        Ok(())
    }

    /// Fills a key with solid black.
    pub fn clear_key(&self, key: u8) -> Result<()> {
        let (width, height) = self.kind.image_spec().size;
        self.set_key_image(key, image::DynamicImage::new_rgb8(width, height))
    }

    /// Reads the current button state.
    ///
    /// `None` waits indefinitely for the next HID interrupt, so the caller
    /// blocks without polling. Returns `None` when the wait timed out.
    pub fn read_buttons(&self, timeout: Option<Duration>) -> Result<Option<Vec<bool>>> {
        let length = match family(self.kind) {
            Family::V2 => 4 + usize::from(self.kind.key_count()),
            Family::Original | Family::Mini => 1 + usize::from(self.kind.key_count()),
        };
        let mut buffer = vec![0u8; length];

        self.hid.set_blocking_mode(true)?;
        let read = match timeout {
            Some(timeout) => {
                let millis = timeout.as_millis().min(i32::MAX as u128) as i32;
                self.hid.read_timeout(&mut buffer, millis)?
            }
            None => self.hid.read(&mut buffer)?,
        };

        if read == 0 || buffer[0] == 0 {
            return Ok(None);
        }

        Ok(Some(button_states(self.kind, &buffer)))
    }

    /// Turns the deck into an event-driven button reader.
    pub fn button_reader(self) -> ButtonReader {
        ButtonReader::new(self)
    }

    fn read_feature(&self, report_id: u8, payload_length: usize) -> Result<Vec<u8>> {
        let mut buffer = vec![0u8; payload_length + 1];
        buffer[0] = report_id;
        self.hid.get_feature_report(&mut buffer)?;
        Ok(buffer)
    }

    fn send_feature(&self, report: &[u8]) -> Result<()> {
        self.hid.send_feature_report(report)?;
        Ok(())
    }
}

/// A press or release on a physical key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyEvent {
    Down(u8),
    Up(u8),
}

/// Blocks on HID interrupts and reports only the keys that changed.
pub struct ButtonReader {
    device: Device,
    state: Vec<bool>,
}

impl ButtonReader {
    pub fn new(device: Device) -> Self {
        let state = vec![false; usize::from(device.kind().key_count())];
        Self { device, state }
    }

    pub fn device(&self) -> &Device {
        &self.device
    }

    pub fn next_events(&mut self, timeout: Option<Duration>) -> Result<Vec<KeyEvent>> {
        let Some(states) = self.device.read_buttons(timeout)? else {
            return Ok(Vec::new());
        };

        let mut events = Vec::new();
        for (index, (pressed, was_pressed)) in states.iter().zip(&self.state).enumerate() {
            if pressed != was_pressed {
                let index = index as u8;
                events.push(if *pressed {
                    KeyEvent::Down(index)
                } else {
                    KeyEvent::Up(index)
                });
            }
        }
        self.state = states;

        Ok(events)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    Original,
    Mini,
    V2,
}

fn family(kind: Kind) -> Family {
    if kind == Kind::Original {
        Family::Original
    } else if kind.is_mini() {
        Family::Mini
    } else {
        Family::V2
    }
}

/// Horizontal mirror used by the original deck's hardware key order.
fn flip_key(kind: Kind, key: u8) -> u8 {
    let column = key % kind.columns();
    (key - column) + ((kind.columns() - 1) - column)
}

fn button_states(kind: Kind, buffer: &[u8]) -> Vec<bool> {
    let count = usize::from(kind.key_count());

    match family(kind) {
        Family::Original => (0..count)
            .map(|index| buffer[usize::from(flip_key(kind, index as u8)) + 1] != 0)
            .collect(),
        Family::Mini => (0..count).map(|index| buffer[index + 1] != 0).collect(),
        Family::V2 => (0..count).map(|index| buffer[index + 4] != 0).collect(),
    }
}

/// Splits encoded image data into zero-padded HID output reports.
fn image_reports(kind: Kind, key: u8, image_data: &[u8]) -> Vec<Vec<u8>> {
    let family = family(kind);
    let (report_length, header_length) = match family {
        Family::Original => (8191, 16),
        Family::Mini => (1024, 16),
        Family::V2 => (1024, 8),
    };
    let payload_length = if family == Family::Original {
        (image_data.len() / 2).max(1)
    } else {
        report_length - header_length
    };
    let key = if family == Family::Original {
        flip_key(kind, key)
    } else {
        key
    };

    let mut reports = Vec::new();
    let mut page = 0usize;
    let mut remaining = image_data.len();

    while remaining > 0 {
        let chunk_length = remaining.min(payload_length);
        let sent = page * payload_length;
        let last = chunk_length == remaining;

        let mut report = match family {
            Family::Original => vec![0x02, 0x01, (page + 1) as u8, 0, u8::from(last), key + 1],
            Family::Mini => vec![0x02, 0x01, page as u8, 0, u8::from(last), key + 1],
            Family::V2 => vec![
                0x02,
                0x07,
                key,
                u8::from(last),
                (chunk_length & 0xff) as u8,
                (chunk_length >> 8) as u8,
                (page & 0xff) as u8,
                (page >> 8) as u8,
            ],
        };
        report.resize(header_length, 0);
        report.extend_from_slice(&image_data[sent..sent + chunk_length]);
        report.resize(report_length, 0);
        reports.push(report);

        remaining -= chunk_length;
        page += 1;
    }

    reports
}

fn extract_string(bytes: &[u8]) -> Result<String> {
    Ok(std::str::from_utf8(bytes)?.replace(['\0', '\u{1}'], ""))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kind::Encoding;

    #[test]
    fn strips_device_padding_from_strings() {
        assert_eq!(
            extract_string(b"ABC123\0\0\x01").unwrap(),
            "ABC123".to_string()
        );
    }

    #[test]
    fn flips_original_key_order_per_row() {
        assert_eq!(flip_key(Kind::Original, 0), 4);
        assert_eq!(flip_key(Kind::Original, 4), 0);
        assert_eq!(flip_key(Kind::Original, 5), 9);
        assert_eq!(flip_key(Kind::Original, 6), 8);
        assert_eq!(flip_key(Kind::Original, 7), 7);
    }

    #[test]
    fn v2_reports_chunk_and_pad() {
        let reports = image_reports(Kind::Mk2, 5, &[0xab; 2000]);

        assert_eq!(reports.len(), 2);
        assert!(reports.iter().all(|report| report.len() == 1024));
        assert_eq!(&reports[0][..8], &[0x02, 0x07, 5, 0, 0xf8, 0x03, 0, 0]);
        assert_eq!(&reports[1][..8], &[0x02, 0x07, 5, 1, 0xd8, 0x03, 1, 0]);
    }

    #[test]
    fn mini_reports_use_legacy_header() {
        let reports = image_reports(Kind::Mini, 2, &[0xcd; 2000]);

        assert_eq!(reports.len(), 2);
        assert!(reports.iter().all(|report| report.len() == 1024));
        assert_eq!(&reports[0][..6], &[0x02, 0x01, 0, 0, 0, 3]);
        assert_eq!(&reports[1][..6], &[0x02, 0x01, 1, 0, 1, 3]);
    }

    #[test]
    fn original_reports_split_in_half_and_flip_key() {
        let reports = image_reports(Kind::Original, 0, &[0xee; 100]);

        assert_eq!(reports.len(), 2);
        assert!(reports.iter().all(|report| report.len() == 8191));
        assert_eq!(&reports[0][..6], &[0x02, 0x01, 1, 0, 0, 5]);
        assert_eq!(&reports[1][..6], &[0x02, 0x01, 2, 0, 1, 5]);
    }

    #[test]
    fn reads_v2_button_states_after_header() {
        let mut buffer = [0u8; 19];
        buffer[0] = 0x01;
        buffer[4] = 1;
        buffer[6] = 1;

        let states = button_states(Kind::Mk2, &buffer);

        assert!(states[0]);
        assert!(!states[1]);
        assert!(states[2]);
    }

    #[test]
    fn reads_original_button_states_with_flipped_order() {
        let mut buffer = [0u8; 16];
        buffer[0] = 0x01;
        buffer[5] = 1;

        let states = button_states(Kind::Original, &buffer);

        assert!(states[0]);
        assert!(!states[4]);
    }

    #[test]
    fn reads_mini_button_states_after_report_id() {
        let mut buffer = [0u8; 7];
        buffer[0] = 0x01;
        buffer[3] = 1;

        let states = button_states(Kind::Mini, &buffer);

        assert!(!states[1]);
        assert!(states[2]);
    }

    #[test]
    fn every_model_accepts_the_largest_icon() {
        for kind in [Kind::Original, Kind::Mk2, Kind::Mini, Kind::Xl] {
            let image = image::DynamicImage::new_rgb8(512, 512);
            let data = icon::render(kind, image).unwrap();
            let expected = match kind.image_spec().encoding {
                Encoding::Bmp => b"BM".as_slice(),
                Encoding::Jpeg => &[0xff, 0xd8],
            };
            assert_eq!(&data[..2], expected);
        }
    }
}
