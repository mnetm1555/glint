//! Renders the launcher backdrop: a voxel valley at first light, ray traced on the CPU.
//! cargo run --release --example scene -- 2400 1500 24 out.png
//! A fifth argument draws the same valley at another time: night, snow, sunset or autumn.
use std::{fs::File, io::BufWriter, sync::{OnceLock, atomic::{AtomicUsize, Ordering::Relaxed}}};

type V = [f32; 3];
fn add(a: V, b: V) -> V { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn mul(a: V, k: f32) -> V { [a[0] * k, a[1] * k, a[2] * k] }
fn had(a: V, b: V) -> V { [a[0] * b[0], a[1] * b[1], a[2] * b[2]] }
fn dot(a: V, b: V) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn norm(a: V) -> V { mul(a, 1.0 / dot(a, a).sqrt()) }
fn mix(a: V, b: V, t: f32) -> V { add(mul(a, 1.0 - t), mul(b, t)) }
fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }

fn hash(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ (z as u32).wrapping_mul(0xcb1a_b31f);
    h = (h ^ (h >> 13)).wrapping_mul(0x5bd1_e995);
    ((h ^ (h >> 15)) & 0xff_ffff) as f32 / 16_777_216.0
}
fn noise(x: f32, z: f32, seed: i32) -> f32 {
    let (ix, iz) = (x.floor(), z.floor());
    let (fx, fz) = (smooth(0.0, 1.0, x - ix), smooth(0.0, 1.0, z - iz));
    let h = |dx: i32, dz: i32| hash(ix as i32 + dx, seed, iz as i32 + dz);
    let (a, b) = (h(0, 0) + (h(1, 0) - h(0, 0)) * fx, h(0, 1) + (h(1, 1) - h(0, 1)) * fx);
    a + (b - a) * fz
}

const NX: i32 = 320;
const NY: i32 = 110;
const NZ: i32 = 420;
const WATER: i32 = 12;
#[derive(Clone, Copy, PartialEq)]
#[repr(u8)]
enum B { Air, Grass, Dirt, Stone, Sand, Water, Log, Leaf, Blossom, Snow, Flower }

struct World(Vec<B>);
impl World {
    fn get(&self, x: i32, y: i32, z: i32) -> B {
        if x < 0 || y < 0 || z < 0 || x >= NX || y >= NY || z >= NZ { return B::Air; }
        self.0[((y * NZ + z) * NX + x) as usize]
    }
    fn set(&mut self, x: i32, y: i32, z: i32, b: B) {
        if x >= 0 && y >= 0 && z >= 0 && x < NX && y < NY && z < NZ { self.0[((y * NZ + z) * NX + x) as usize] = b; }
    }
    fn height(x: i32, z: i32) -> i32 {
        let (fx, fz) = (x as f32, z as f32);
        let cx = NX as f32 / 2.0;
        // The river winds away from the viewer; hills climb on both sides of it.
        let river = cx + 16.0 * (fz * 0.028).sin() + 10.0 * (fz * 0.011 + 1.0).cos();
        let d = (fx - river).abs();
        let bank = smooth(4.0, 30.0, d);
        let far = smooth(40.0, 330.0, fz);
        let rough = noise(fx * 0.05, fz * 0.05, 1) * 10.0 + noise(fx * 0.12, fz * 0.12, 2) * 4.0;
        let hills = smooth(14.0, 120.0, d) * (16.0 + 44.0 * far) * (0.45 + 0.9 * noise(fx * 0.022, fz * 0.022, 3));
        let mut h = 8.0 + bank * 6.0 + rough * bank * 0.8 + hills;
        // A flat ledge in front, where the player stands.
        let ledge = 1.0 - smooth(8.0, 19.0, ((fx - cx).powi(2) * 0.40 + (fz - 8.0).powi(2)).sqrt());
        h = h * (1.0 - ledge) + 21.0 * ledge;
        h as i32
    }
    fn build() -> Self {
        let mut w = World(vec![B::Air; (NX * NY * NZ) as usize]);
        for z in 0..NZ { for x in 0..NX {
            let h = Self::height(x, z).min(NY - 14);
            for y in 0..=h {
                let top = y == h;
                let b = if h <= WATER + 1 { B::Sand }
                    else if h > 62 + (hash(x, 5, z) * 5.0) as i32 { if top { B::Snow } else { B::Stone } }
                    else if h > 50 + (noise(x as f32 * 0.1, z as f32 * 0.1, 9) * 12.0) as i32 { B::Stone }
                    else if top { B::Grass } else if y > h - 3 { B::Dirt } else { B::Stone };
                w.set(x, y, z, b);
            }
            for y in h + 1..=WATER { w.set(x, y, z, B::Water); }
        }}
        for z in 14..NZ - 4 { for x in 4..NX - 4 {
            let h = Self::height(x, z);
            if w.get(x, h, z) != B::Grass { continue; }
            let grove = noise(x as f32 * 0.04, z as f32 * 0.04, 7);
            let near = z < 46 && (x - NX / 2).abs() < 14;
            if near && hash(x, 40, z) < 0.10 { w.set(x, h + 1, z, B::Flower); continue; }
            if hash(x, 77, z) < 0.004 + 0.035 * smooth(0.45, 0.8, grove) && !near {
                let tall = 4 + (hash(x, 78, z) * 3.0) as i32;
                let leaf = if noise(x as f32 * 0.02, z as f32 * 0.02, 12) > 0.56 { B::Blossom } else { B::Leaf };
                for dy in -2i32..=2 { for dx in -3i32..=3 { for dz in -3i32..=3 {
                    let r = if dy >= 1 { 1.6 } else { 2.7 };
                    if ((dx * dx + dz * dz) as f32).sqrt() <= r + hash(x + dx, dy, z + dz) * 0.5 { w.set(x + dx, h + tall + dy, z + dz, leaf); }
                }}}
                for y in 1..=tall { w.set(x, h + y, z, B::Log); }
            }
        }}
        w
    }
}

struct Hit { t: f32, p: V, n: V, b: B, cell: [i32; 3] }

fn trace(w: &World, o: V, d: V, max: f32, water: bool) -> Option<Hit> {
    let mut c = [o[0].floor() as i32, o[1].floor() as i32, o[2].floor() as i32];
    let (mut step, mut next, mut delta) = ([0i32; 3], [f32::MAX; 3], [f32::MAX; 3]);
    for i in 0..3 {
        if d[i].abs() > 1e-6 {
            step[i] = if d[i] > 0.0 { 1 } else { -1 };
            delta[i] = 1.0 / d[i].abs();
            next[i] = (if d[i] > 0.0 { c[i] as f32 + 1.0 - o[i] } else { o[i] - c[i] as f32 }) * delta[i];
        }
    }
    loop {
        let a = if next[0] < next[1] && next[0] < next[2] { 0 } else if next[1] < next[2] { 1 } else { 2 };
        let t = next[a];
        if t > max { return None; }
        c[a] += step[a];
        next[a] += delta[a];
        if (c[1] >= NY && step[1] >= 0) || c[1] < 0 || (c[2] >= NZ && step[2] >= 0) || (c[2] < 0 && step[2] <= 0) { return None; }
        let b = w.get(c[0], c[1], c[2]);
        if b == B::Air || (b == B::Water && !water) { continue; }
        if b == B::Flower {
            // Two crossed cut-out sheets, the way the game draws small plants.
            let f = [c[0] as f32, c[1] as f32, c[2] as f32];
            let mut best: Option<Hit> = None;
            for s in [1.0f32, -1.0] {
                let n = [std::f32::consts::FRAC_1_SQRT_2, 0.0, -s * std::f32::consts::FRAC_1_SQRT_2];
                let mid = add(f, [0.5, 0.5, 0.5]);
                let k = dot(d, n);
                if k.abs() < 1e-5 { continue; }
                let t = dot(add(mid, mul(o, -1.0)), n) / k;
                let p = add(o, mul(d, t));
                let (u, v) = (((p[0] - f[0]) * 16.0).floor() as i32, ((p[1] - f[1]) * 16.0).floor() as i32);
                let stem = (7..9).contains(&u) && (0..7).contains(&v) || v == 3 && (5..11).contains(&u);
                let petal = (5..11).contains(&u) && (6..11).contains(&v) && !((u == 5 || u == 10) && (v == 6 || v == 10));
                if t > 0.0 && t < max && (stem || petal) && best.as_ref().is_none_or(|b| t < b.t) {
                    best = Some(Hit { t, p, n: [0.0, 1.0, 0.0], b: if petal { B::Flower } else { B::Leaf }, cell: c });
                }
            }
            if best.is_some() { return best; }
            continue;
        }
        let mut n = [0.0; 3];
        n[a] = -step[a] as f32;
        return Some(Hit { t, p: add(o, mul(d, t)), n, b, cell: c });
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind { Dawn, Night, Snow, Sunset, Autumn }
struct Theme { kind: Kind, sun: V, horizon: V, middle: V, top: V, glow: V, light: V, low: V, high: V, mist: V }
static THEME: OnceLock<Theme> = OnceLock::new();
fn theme() -> &'static Theme { THEME.get().unwrap() }
impl Theme {
    fn named(name: Option<&str>) -> Self {
        let dawn = Theme { kind: Kind::Dawn, sun: [0.62, 0.26, 0.42], horizon: [0.98, 0.56, 0.34], middle: [0.46, 0.50, 0.64], top: [0.055, 0.15, 0.36],
            glow: [1.0, 0.58, 0.30], light: [2.1, 1.25, 0.66], low: [0.26, 0.24, 0.26], high: [0.26, 0.35, 0.54], mist: [0.62, 0.48, 0.48] };
        match name {
            None => dawn,
            Some("night") => Theme { kind: Kind::Night, sun: [0.55, 0.50, -0.30], horizon: [0.050, 0.085, 0.17], middle: [0.022, 0.045, 0.11], top: [0.006, 0.014, 0.045],
                glow: [0.0; 3], light: [0.20, 0.29, 0.46], low: [0.030, 0.040, 0.065], high: [0.040, 0.060, 0.115], mist: [0.045, 0.075, 0.14] },
            Some("snow") => Theme { kind: Kind::Snow, sun: [0.62, 0.34, 0.30], horizon: [0.60, 0.46, 0.46], middle: [0.27, 0.35, 0.50], top: [0.07, 0.14, 0.30],
                glow: [0.5, 0.32, 0.22], light: [0.90, 0.64, 0.48], low: [0.17, 0.20, 0.27], high: [0.19, 0.27, 0.42], mist: [0.38, 0.42, 0.52] },
            Some("sunset") => Theme { kind: Kind::Sunset, sun: [-0.60, 0.17, 0.55], horizon: [1.15, 0.36, 0.16], middle: [0.40, 0.13, 0.26], top: [0.055, 0.035, 0.16],
                glow: [0.6, 0.20, 0.06], light: [2.3, 0.86, 0.36], low: [0.22, 0.14, 0.18], high: [0.27, 0.19, 0.38], mist: [0.70, 0.30, 0.32] },
            Some("autumn") => Theme { kind: Kind::Autumn, sun: [0.50, 0.42, 0.10], horizon: [0.72, 0.52, 0.34], middle: [0.30, 0.40, 0.54], top: [0.06, 0.16, 0.34],
                glow: [0.5, 0.33, 0.16], light: [1.50, 1.04, 0.62], low: [0.26, 0.24, 0.24], high: [0.28, 0.36, 0.50], mist: [0.68, 0.58, 0.48] },
            Some(n) => panic!("there is no {n} valley"),
        }
    }
}
fn sky(d: V) -> V {
    let t = theme();
    let y = d[1].max(0.0);
    let glow = dot(d, norm(t.sun)).max(0.0);
    let base = mix(t.horizon, t.middle, smooth(0.0, 0.17, y));
    let base = mix(base, t.top, smooth(0.08, 0.50, y));
    add(base, mul(t.glow, glow.powi(6) * 0.45))
}
/// The sky itself, with square stars and a square moon at night. Fog uses `sky`, which has neither.
fn heavens(d: V) -> V {
    let base = sky(d);
    if theme().kind != Kind::Night || d[1] <= 0.0 || d[2] <= 0.0 { return base; }
    let (x, y) = (d[0] / d[2], d[1] / d[2]);
    let (mx, my) = ((x - 0.70) / 0.052, (y - 0.33) / 0.052);
    if mx.abs() < 1.0 && my.abs() < 1.0 {
        let (u, v) = ((mx * 4.0).floor() as i32, (my * 4.0).floor() as i32);
        return mul([0.92, 0.95, 1.0], if hash(u, 50, v) < 0.24 { 0.72 } else { 1.05 });
    }
    let halo = (-(mx * mx + my * my) * 0.10).exp();
    let cell = [(x * 105.0).floor(), (y * 105.0).floor()];
    let (fx, fy) = (x * 105.0 - cell[0], y * 105.0 - cell[1]);
    let seed = hash(cell[0] as i32, 60, cell[1] as i32);
    let size = 0.13 + 0.16 * hash(cell[0] as i32, 61, cell[1] as i32);
    let star = if seed < 0.035 && (fx - 0.5).abs() < size && (fy - 0.5).abs() < size { 0.25 + 18.0 * seed } else { 0.0 };
    add(add(base, mul([0.10, 0.15, 0.26], halo * 0.55)), mul([0.85, 0.92, 1.0], star * smooth(0.04, 0.2, y)))
}

fn texture(h: &Hit) -> V {
    // 16×16 texels per block, like the game, with the pattern keyed to world position.
    let q = |v: f32| ((v * 16.0) + 1e-3).floor() as i32;
    let (u, v) = if h.n[1] != 0.0 { (q(h.p[0]), q(h.p[2])) } else if h.n[0] != 0.0 { (q(h.p[2]), q(h.p[1])) } else { (q(h.p[0]), q(h.p[1])) };
    let grain = 0.82 + 0.36 * hash(u, (h.n[1] * 3.0) as i32 + h.cell[1], v);
    let tint = 0.93 + 0.14 * hash(h.cell[0], h.cell[1], h.cell[2]);
    let k = theme().kind;
    let c: V = match h.b {
        // Snow lies on whatever faces up, and hangs over the edges.
        B::Grass | B::Leaf | B::Blossom if k == Kind::Snow => {
            let edge = v.rem_euclid(16) >= 11 - (hash(u, 3, h.cell[1]) * 4.0) as i32;
            if h.n[1] > 0.0 || h.n[1] == 0.0 && edge { [0.80, 0.86, 0.95] } else if h.b == B::Grass { [0.36, 0.23, 0.14] } else { [0.10, 0.20, 0.14] }
        }
        B::Flower if k == Kind::Snow => [0.72, 0.16, 0.16],
        B::Leaf | B::Blossom if k == Kind::Autumn => {
            // One color per few blocks, so each tree has its own.
            let n = noise(h.p[0] * 0.11, h.p[2] * 0.11, 23) + 0.12 * hash(h.cell[0], h.cell[1], h.cell[2]);
            if h.b == B::Blossom { [0.62, 0.13, 0.07] } else if n < 0.42 { [0.80, 0.52, 0.10] } else if n < 0.72 { [0.78, 0.31, 0.06] } else { [0.58, 0.16, 0.06] }
        }
        B::Grass => {
            let (a, b) = if k == Kind::Autumn { ([0.25, 0.29, 0.09], [0.38, 0.31, 0.11]) } else { ([0.15, 0.31, 0.10], [0.26, 0.36, 0.12]) };
            let green = mix(a, b, noise(h.p[0] * 0.05, h.p[2] * 0.05, 20));
            let edge = v.rem_euclid(16) >= 13 - (hash(u, 3, h.cell[1]) * 2.0) as i32;
            if h.n[1] > 0.0 || edge { green } else { [0.36, 0.23, 0.14] }
        }
        B::Dirt => [0.36, 0.23, 0.14],
        B::Stone => [0.36, 0.36, 0.39],
        B::Sand => [0.70, 0.60, 0.42],
        B::Log => [0.25, 0.17, 0.10],
        B::Leaf => [0.15, 0.32, 0.11],
        B::Blossom => [0.84, 0.46, 0.52],
        B::Flower => if hash(h.cell[0], 8, h.cell[2]) > 0.5 { [0.88, 0.74, 0.70] } else { [0.86, 0.50, 0.16] },
        B::Snow => [0.86, 0.90, 0.97],
        _ => [0.5; 3],
    };
    mul(c, grain * tint)
}

fn shade(w: &World, o: V, d: V, rng: &mut u32, depth: u32) -> V {
    let mut r = || { *rng ^= *rng << 13; *rng ^= *rng >> 17; *rng ^= *rng << 5; (*rng >> 8) as f32 / 16_777_216.0 };
    let Some(h) = trace(w, o, d, 600.0, true) else { return heavens(d) };
    let t = theme();
    let p = add(h.p, mul(h.n, 0.002));
    let colour = if h.b == B::Water && depth == 0 {
        let ripple = [(noise(h.p[0] * 1.5, h.p[2] * 4.0, 31) - 0.5) * 0.05, 0.0, (noise(h.p[0] * 1.5, h.p[2] * 4.0, 32) - 0.5) * 0.05];
        let m = norm(add([d[0], -d[1], d[2]], ripple));
        let f = 0.25 + 0.75 * (1.0 - d[1].abs()).powi(4);
        mix(if t.kind == Kind::Night { [0.010, 0.030, 0.055] } else { [0.07, 0.20, 0.26] }, shade(w, p, m, rng, 1), f)
    } else {
        let sun = norm(add(norm(t.sun), mul([r() - 0.5, r() - 0.5, r() - 0.5], 0.035)));
        let lit = dot(h.n, sun).max(0.0);
        let direct = if lit > 0.0 && trace(w, p, sun, 300.0, false).is_none() { lit } else { 0.0 };
        let mut s = norm([r() * 2.0 - 1.0, r() * 2.0 - 1.0, r() * 2.0 - 1.0]);
        s = norm(add(h.n, mul(s, 0.98)));
        let open = trace(w, p, s, 14.0, false).map_or(1.0, |a| 0.25 * a.t / 14.0);
        let ambient = mul(mix(t.low, t.high, s[1].max(0.0)), open);
        had(texture(&h), add(mul(t.light, direct), ambient))
    };
    let fog = 1.0 - (-(h.t / 260.0).powf(1.5)).exp();
    let low = 0.22 * smooth(40.0, 160.0, h.t) * (1.0 - smooth(14.0, 34.0, h.p[1]));
    mix(colour, mix(sky(norm([d[0], 0.05, d[2]])), t.mist, 0.35), (fog * 0.85 + low).min(0.94))
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (wd, ht, spp): (usize, usize, u32) = (a[1].parse().unwrap(), a[2].parse().unwrap(), a[3].parse().unwrap());
    THEME.set(Theme::named(a.get(5).map(String::as_str))).ok();
    let w = World::build();
    let eye = [NX as f32 / 2.0, 26.2, -3.5];
    let fwd = norm([0.0, -0.10, 1.0]);
    let right = [1.0, 0.0, 0.0];
    let up = norm([0.0, fwd[2], -fwd[1]]);
    let zoom = 0.62;
    let mut img = vec![0u8; wd * ht * 3];
    let next = AtomicUsize::new(0);
    let rows: Vec<_> = img.chunks_mut(wd * 3).map(std::sync::Mutex::new).collect();
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().unwrap().get().saturating_sub(2).max(1) {
        s.spawn(|| loop {
            let y = next.fetch_add(1, Relaxed);
            let Some(row) = rows.get(y) else { break };
            let mut row = row.lock().unwrap();
            for x in 0..wd {
                let mut rng = (y * wd + x) as u32 * 2_654_435 + 12_345;
                let mut c = [0.0; 3];
                for i in 0..spp {
                    let (jx, jy) = ((i as f32 + 0.5) / spp as f32, (i as f32 * 0.618_034).fract());
                    let u = ((x as f32 + jx) / wd as f32 * 2.0 - 1.0) * wd as f32 / ht as f32 * zoom;
                    let v = (1.0 - (y as f32 + jy) / ht as f32 * 2.0) * zoom;
                    c = add(c, shade(&w, eye, norm(add(fwd, add(mul(right, u), mul(up, v)))), &mut rng, 0));
                }
                for k in 0..3 {
                    let v = c[k] / spp as f32;
                    let v = (v * (2.51 * v + 0.03) / (v * (2.43 * v + 0.59) + 0.14)).clamp(0.0, 1.0);
                    row[x * 3 + k] = (v.powf(1.0 / 2.2) * 255.0) as u8;
                }
            }
        });
    });
    drop(rows);
    let mut e = png::Encoder::new(BufWriter::new(File::create(&a[4]).unwrap()), wd as u32, ht as u32);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(&img).unwrap();
}
