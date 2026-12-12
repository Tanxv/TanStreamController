//! Hardware smoke test: paints key 1-1 (index 0) solid white.

use image::{DynamicImage, Rgb, RgbImage};
use tansc_core::{new_hidapi, Device};

fn main() -> tansc_core::Result<()> {
    let hid = new_hidapi()?;
    let Some(device) = Device::open_first(&hid)? else {
        eprintln!("no supported Stream Deck found");
        std::process::exit(1);
    };

    println!(
        "connected to {} ({})",
        device.kind().name(),
        device.serial_number()?
    );

    device.set_brightness(100)?;

    let (width, height) = device.kind().image_spec().size;
    let white = DynamicImage::ImageRgb8(RgbImage::from_pixel(width, height, Rgb([255, 255, 255])));
    device.set_key_image(0, white)?;

    println!("white icon written to key 1-1 (index 0)");
    Ok(())
}
