// App logo, drawn procedurally: rounded square in the accent colour with a "K" cut-out.
// Shared by the build script (exe icon, via include!) and the app (tray icon), so plain
// functions only and no inner doc comments.

fn logo_segment_distance(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let t = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
    let (cx, cy) = (ax + t * dx - px, ay + t * dy - py);
    (cx * cx + cy * cy).sqrt()
}

/// RGBA pixels (`size` x `size`) of the logo in `accent` with a dark glyph.
pub fn logo_rgba(size: u32, accent: (u8, u8, u8)) -> Vec<u8> {
    const GLYPH: (f32, f32, f32) = (18., 22., 18.);
    let mut v = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    let r = s * 0.22;
    let half_stroke = 0.068;
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            // rounded square coverage
            let dx = (fx - s / 2.).abs() - (s / 2. - r);
            let dy = (fy - s / 2.).abs() - (s / 2. - r);
            let d = (dx.max(0.).powi(2) + dy.max(0.).powi(2)).sqrt() - r + dx.max(dy).min(0.);
            let a = (0.5 - d).clamp(0., 1.);
            // "K": stem + upper and lower arm, anti-aliased by distance
            let (u, w) = (fx / s, fy / s);
            let stem = logo_segment_distance(u, w, 0.34, 0.25, 0.34, 0.75);
            let upper = logo_segment_distance(u, w, 0.39, 0.53, 0.67, 0.25);
            let lower = logo_segment_distance(u, w, 0.46, 0.46, 0.69, 0.75);
            let k = ((half_stroke - stem.min(upper).min(lower)) * s + 0.5).clamp(0., 1.);
            let mix = |c: u8, g: f32| (c as f32 * (1. - k) + g * k).round() as u8;
            let i = ((y * size + x) * 4) as usize;
            v[i..i + 4].copy_from_slice(&[mix(accent.0, GLYPH.0), mix(accent.1, GLYPH.1), mix(accent.2, GLYPH.2), (a * 255.) as u8]);
        }
    }
    v
}
