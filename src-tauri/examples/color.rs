//! Usage: color RRGGBB [RRGGBB] [seconds]  - streams a static color (upper, lower) to the QuadCast S.
use std::{env, thread, time::{Duration, Instant}};

fn rgb(s: &str) -> [u8; 3] {
    let v = u32::from_str_radix(s, 16).expect("hex color");
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

fn main() -> hidapi::HidResult<()> {
    let a: Vec<String> = env::args().skip(1).collect();
    let up = rgb(&a[0]);
    let low = a.get(1).map(|s| rgb(s)).unwrap_or(up);
    let secs: u64 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(5);

    let api = hidapi::HidApi::new()?;
    let dev = api
        .device_list()
        .find(|d| d.vendor_id() == 0x03F0 && d.product_id() == 0x0F8B && d.interface_number() == 0)
        .expect("QuadCast S RGB interface not found")
        .open_device(&api)?;

    // Report ID 0 + 64 bytes.
    let mut header = [0u8; 65];
    header[1..3].copy_from_slice(&[0x04, 0xF2]);
    header[9] = 0x01;
    let mut colors = [0u8; 65];
    colors[1] = 0x81;
    colors[2..5].copy_from_slice(&up);
    colors[5] = 0x81;
    colors[6..9].copy_from_slice(&low);

    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        dev.send_feature_report(&header)?;
        dev.send_feature_report(&colors)?;
        thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}
