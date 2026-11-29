//! Writes the app logo as PNG, used by the release workflow for the macOS and Linux packages.
//! Usage: cargo run -p kastrel --example export_icon -- <out.png> [size]

include!("../src/logo.rs");

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("usage: export_icon <out.png> [size]");
    let size: u32 = args.next().map(|s| s.parse().expect("size")).unwrap_or(1024);
    let img = image::RgbaImage::from_raw(size, size, logo_rgba(size, (92, 219, 92))).expect("logo pixels");
    img.save(&out).expect("write png");
}
