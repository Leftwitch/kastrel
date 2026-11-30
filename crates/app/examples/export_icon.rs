//! Writes the app logo for the release packages: a PNG for macOS and Linux, or a multi-size ICO
//! (for the Windows installer) when the file name ends in `.ico`.
//! Usage: cargo run -p kastrel --example export_icon -- <out.png|out.ico> [size]

include!("../src/logo.rs");

const ACCENT: (u8, u8, u8) = (92, 219, 92);

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("usage: export_icon <out.png|out.ico> [size]");
    if out.to_lowercase().ends_with(".ico") {
        let frames: Vec<_> = [16u32, 24, 32, 48, 64, 128, 256]
            .iter()
            .map(|&s| image::codecs::ico::IcoFrame::as_png(&logo_rgba(s, ACCENT), s, s, image::ExtendedColorType::Rgba8).expect("ico frame"))
            .collect();
        let file = std::fs::File::create(&out).expect("create ico");
        image::codecs::ico::IcoEncoder::new(file).encode_images(&frames).expect("write ico");
        return;
    }
    let size: u32 = args.next().map(|s| s.parse().expect("size")).unwrap_or(1024);
    let img = image::RgbaImage::from_raw(size, size, logo_rgba(size, ACCENT)).expect("logo pixels");
    img.save(&out).expect("write png");
}
