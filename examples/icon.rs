//! Draws the app icon: the player against the valley. Arguments: backdrop.png out.png
#[allow(dead_code)]
#[path = "../src/skin.rs"]
mod skin;
use std::{fs::File, io::{BufReader, BufWriter}};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut r = png::Decoder::new(BufReader::new(File::open(&a[1]).unwrap())).read_info().unwrap();
    let mut bg = vec![0; r.output_buffer_size().unwrap()];
    let info = r.next_frame(&mut bg).unwrap();
    let (bw, n) = (info.width as usize, 1024usize);
    let (w, h) = (1500usize, 2300usize);
    let player = skin::Skin::generated("Glint").render(w, h, skin::Pose { yaw: -0.5, head_yaw: 0.12, head_pitch: 0.04, time: 0.0, ..Default::default() });
    let mut out = vec![0u8; n * n * 4];
    // Apple's icon grid: an 824-point rounded square centred on 1024.
    let (half, radius) = (412.0f32, 186.0f32);
    for y in 0..n { for x in 0..n {
        let d = [x, y].map(|v| ((v as f32 + 0.5 - 512.0).abs() - (half - radius)).max(0.0));
        let cover = (radius - (d[0].powf(2.4) + d[1].powf(2.4)).powf(1.0 / 2.4) + 0.5).clamp(0.0, 1.0);
        let b = ((y * 11 / 10 + 40) * bw + 640 + x * 11 / 10) * 3;
        let (px, py) = (x + w / 2 - 500, y - y.min(250));
        let p = if y >= 250 { (py * w + px) * 4 } else { usize::MAX };
        for c in 0..3 {
            let v = if p != usize::MAX && player[p + 3] == 255 { player[p + c] } else { bg[b + c] };
            out[(y * n + x) * 4 + c] = v;
        }
        out[(y * n + x) * 4 + 3] = (cover * 255.0) as u8;
    }}
    let mut e = png::Encoder::new(BufWriter::new(File::create(&a[2]).unwrap()), n as u32, n as u32);
    e.set_color(png::ColorType::Rgba);
    e.write_header().unwrap().write_image_data(&out).unwrap();
}
