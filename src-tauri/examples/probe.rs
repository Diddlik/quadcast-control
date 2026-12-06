//! Lists QuadCast HID interfaces and dumps input reports from all of them.
use std::time::{Duration, Instant};

const VID: u16 = 0x03F0;

fn main() -> hidapi::HidResult<()> {
    let api = hidapi::HidApi::new()?;
    let devs: Vec<_> = api.device_list().filter(|d| d.vendor_id() == VID).collect();
    for d in &devs {
        println!(
            "PID {:04X} if {} usage {:04X}:{:04X} {:?}",
            d.product_id(), d.interface_number(), d.usage_page(), d.usage(), d.path()
        );
    }
    let opened: Vec<_> = devs
        .iter()
        .filter_map(|d| match d.open_device(&api) {
            Ok(h) => Some((format!("{:04X}/{}/{:04X}", d.product_id(), d.interface_number(), d.usage_page()), h)),
            Err(e) => { eprintln!("open {:04X}/{} failed: {e}", d.product_id(), d.interface_number()); None }
        })
        .collect();
    println!("listening 20s, press mute now...");
    let end = Instant::now() + Duration::from_secs(20);
    let mut buf = [0u8; 64];
    while Instant::now() < end {
        for (name, h) in &opened {
            if let Ok(n) = h.read_timeout(&mut buf, 10) {
                if n > 0 { println!("{name}: {:02X?}", &buf[..n]); }
            }
        }
    }
    Ok(())
}
