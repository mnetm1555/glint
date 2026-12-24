//! Draws a Minecraft player in perspective, straight from a 64×64 skin.
use std::path::Path;

pub struct Skin { px: Vec<[u8; 4]>, slim: bool, legacy: bool }

#[derive(Clone, Copy, Default)]
pub struct Pose { pub time: f32, pub yaw: f32, pub head_yaw: f32, pub head_pitch: f32 }

type V = [f32; 3];
fn dot(a: V, b: V) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: V, b: V) -> V { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn rot_x(p: V, a: f32) -> V { let (s, c) = a.sin_cos(); [p[0], p[1] * c - p[2] * s, p[1] * s + p[2] * c] }
fn rot_y(p: V, a: f32) -> V { let (s, c) = a.sin_cos(); [p[0] * c + p[2] * s, p[1], p[2] * c - p[0] * s] }
fn rot_z(p: V, a: f32) -> V { let (s, c) = a.sin_cos(); [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]] }

impl Skin {
    pub fn load(path: &Path) -> Option<Self> {
        let mut d = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).ok()?));
        d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
        let mut r = d.read_info().ok()?;
        let mut buf = vec![0; r.output_buffer_size()?];
        let info = r.next_frame(&mut buf).ok()?;
        if info.width != 64 || !(info.height == 64 || info.height == 32) || info.color_type != png::ColorType::Rgba { return None; }
        let mut px = vec![[0; 4]; 64 * 64];
        for (p, c) in px.iter_mut().zip(buf.chunks_exact(4)) { *p = [c[0], c[1], c[2], c[3]]; }
        let legacy = info.height == 32;
        Some(Self { slim: !legacy && px[20 * 64 + 54][3] == 0, px, legacy })
    }

    /// The outfit for accounts without a skin of their own; colours follow the name.
    pub fn generated(name: &str) -> Self {
        let seed = name.bytes().fold(2_166_136_261u32, |h, b| (h ^ b as u32).wrapping_mul(16_777_619));
        let pick = |list: &[[i32; 3]], shift: u32| list[(seed >> shift) as usize % list.len()];
        let tone = pick(&[[232, 184, 150], [198, 142, 104], [142, 94, 66], [96, 62, 46]], 3);
        let hair = pick(&[[58, 38, 28], [30, 26, 28], [150, 96, 48], [120, 52, 34]], 9);
        let top = pick(&[[214, 92, 62], [44, 110, 118], [232, 168, 62], [70, 92, 150], [92, 130, 78]], 15);
        let (jeans, shoe, sole) = ([46, 56, 82], [228, 224, 214], [150, 144, 134]);
        let mut px = vec![[0u8; 4]; 64 * 64];
        let mut put = |x: usize, y: usize, c: [i32; 3], k: i32| {
            let n = ((x * 73 + y * 151 + x * y * 7) % 11) as i32 - 5 + k;
            px[y * 64 + x] = [0, 1, 2].map(|i| (c[i] + n * c[i] / 90).clamp(0, 255) as u8).into_iter().chain([255]).collect::<Vec<_>>().try_into().unwrap();
        };
        let mut area = |x: usize, y: usize, w: usize, h: usize, c: [i32; 3], k: i32| {
            for j in y..y + h { for i in x..x + w { put(i, j, c, k); } }
        };
        area(8, 0, 8, 8, hair, 4);
        area(16, 0, 8, 8, tone, -14);
        area(0, 8, 32, 8, tone, 0);
        area(0, 8, 32, 2, hair, 0);
        area(24, 8, 8, 7, hair, -4);
        for (x, y, w, h) in [(0, 10, 5, 3), (19, 10, 5, 3), (8, 10, 2, 1), (13, 10, 3, 1), (15, 11, 1, 1)] { area(x, y, w, h, hair, 0); }
        area(9, 12, 1, 1, [245, 245, 245], 0);
        area(14, 12, 1, 1, [245, 245, 245], 0);
        area(10, 12, 1, 1, [48, 60, 84], 0);
        area(13, 12, 1, 1, [48, 60, 84], 0);
        area(11, 13, 2, 1, tone, -12);
        area(11, 14, 2, 1, tone, -30);
        area(16, 16, 24, 16, top, 0);
        area(16, 31, 24, 1, top, -20);
        area(21, 27, 6, 3, top, -14);
        area(22, 20, 1, 5, [240, 232, 216], 0);
        area(25, 20, 1, 4, [240, 232, 216], 0);
        area(22, 20, 4, 1, top, -26);
        for (x, y) in [(40, 16), (32, 48)] {
            area(x, y, 16, 14, top, 0);
            area(x, y + 13, 16, 1, top, -20);
            area(x, y + 14, 16, 2, tone, 0);
            area(x + 8, y, 4, 4, tone, -8);
        }
        for (x, y) in [(0, 16), (16, 48)] {
            area(x, y, 16, 13, jeans, 0);
            area(x, y + 13, 16, 2, shoe, 0);
            area(x, y + 15, 16, 1, sole, 0);
            area(x + 8, y, 4, 4, sole, -10);
        }
        Self { px, slim: false, legacy: false }
    }

    /// Front of the head with the hat layer on top, 8×8.
    pub fn face(&self) -> Vec<u8> {
        (0..64).flat_map(|i| {
            let (x, y) = (i % 8, i / 8);
            let hat = self.px[(8 + y) * 64 + 40 + x];
            let c = if hat[3] > 127 { hat } else { self.px[(8 + y) * 64 + 8 + x] };
            [c[0], c[1], c[2], 255]
        }).collect()
    }

    /// Premultiplied RGBA. Feet rest at `FEET` of the height, the crown near the top edge.
    pub fn render(&self, w: usize, h: usize, pose: Pose) -> Vec<u8> {
        let mut out = vec![0u8; w * h * 4];
        let mut depth = vec![f32::MAX; w * h];
        let cam = Camera::new(w, h);
        cam.shadow(&mut out, w, h);
        let sway = (pose.time * 1.25).sin();
        let breathe = (pose.time * 1.9).sin() * 0.12;
        let aw = if self.slim { 3.0 } else { 4.0 };
        // (skin origin, overlay origin, size, centre offset from pivot, pivot, swing, tilt)
        let limbs = [
            ([0, 16], [0, 32], [4., 12., 4.], [0., -6., 0.], [-2., 12., 0.], 0.03, 0.0),
            (if self.legacy { [0, 16] } else { [16, 48] }, [0, 48], [4., 12., 4.], [0., -6., 0.], [2., 12., 0.], -0.05, 0.0),
            ([16, 16], [16, 32], [8., 12., 4.], [0., 6., 0.], [0., 12., 0.], 0.0, 0.0),
            ([40, 16], [40, 32], [aw, 12., 4.], [0., -5., 0.], [-4. - aw / 2., 22. + breathe, 0.], 0.05 * sway + 0.06, -0.045 - 0.018 * sway),
            (if self.legacy { [40, 16] } else { [32, 48] }, [48, 48], [aw, 12., 4.], [0., -5., 0.], [4. + aw / 2., 22. + breathe, 0.], -0.05 * sway - 0.04, 0.045 + 0.018 * sway),
            ([0, 0], [32, 0], [8., 8., 8.], [0., 4., 0.], [0., 24. + breathe, 0.], 0.0, 0.0),
        ];
        for (i, (uv, over, size, off, pivot, swing, tilt)) in limbs.into_iter().enumerate() {
            let head = i == 5;
            let place = |p: V, direction: bool| {
                let mut p = if direction { p } else { [p[0] + off[0], p[1] + off[1], p[2] + off[2]] };
                p = if head { rot_y(rot_x(p, pose.head_pitch), pose.head_yaw) } else { rot_z(rot_x(p, swing), tilt) };
                if !direction { p = [p[0] + pivot[0], p[1] + pivot[1], p[2] + pivot[2]]; }
                rot_y(p, pose.yaw)
            };
            self.cuboid(&cam, &mut out, &mut depth, w, h, uv, size, 0.0, false, &place);
            if !self.legacy || head {
                self.cuboid(&cam, &mut out, &mut depth, w, h, over, size, if head { 0.5 } else { 0.25 }, true, &place);
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn cuboid(&self, cam: &Camera, out: &mut [u8], depth: &mut [f32], w: usize, h: usize,
              uv: [usize; 2], s: V, grow: f32, overlay: bool, place: &dyn Fn(V, bool) -> V) {
        let [sx, sy, sz] = s;
        let g = [sx / 2. + grow, sy / 2. + grow, sz / 2. + grow];
        let k = [2. * g[0] / sx, 2. * g[1] / sy, 2. * g[2] / sz];
        let (u, v) = (uv[0] as f32, uv[1] as f32);
        // corner, step per texel right, step per texel down, texel origin, texels wide and high
        let faces: [(V, V, V, [f32; 2], [f32; 2]); 6] = [
            ([-g[0], g[1], g[2]], [k[0], 0., 0.], [0., -k[1], 0.], [u + sz, v + sz], [sx, sy]),
            ([g[0], g[1], -g[2]], [-k[0], 0., 0.], [0., -k[1], 0.], [u + 2. * sz + sx, v + sz], [sx, sy]),
            ([-g[0], g[1], -g[2]], [0., 0., k[2]], [0., -k[1], 0.], [u, v + sz], [sz, sy]),
            ([g[0], g[1], g[2]], [0., 0., -k[2]], [0., -k[1], 0.], [u + sz + sx, v + sz], [sz, sy]),
            ([-g[0], g[1], -g[2]], [k[0], 0., 0.], [0., 0., k[2]], [u + sz, v], [sx, sz]),
            ([-g[0], -g[1], g[2]], [k[0], 0., 0.], [0., 0., -k[2]], [u + sz + sx, v], [sx, sz]),
        ];
        for (o, du, dv, tex, n) in faces {
            let o = cam.view(place(o, false));
            let (du, dv) = (cam.turn(place(du, true)), cam.turn(place(dv, true)));
            let normal = { let c = cross(dv, du); let l = dot(c, c).sqrt(); [c[0] / l, c[1] / l, c[2] / l] };
            let facing = dot(o, normal) < 0.0;
            if !facing && !overlay { continue; }
            let light = cam.light(if facing { normal } else { normal.map(|x| -x) });
            let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
            for (a, b) in [(0., 0.), (n[0], 0.), (0., n[1]), (n[0], n[1])] {
                let p = [0, 1, 2].map(|i| o[i] + du[i] * a + dv[i] * b);
                let (x, y) = cam.project(p);
                (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
            }
            let plane = dot(o, normal);
            let (uu, vv) = (dot(du, du), dot(dv, dv));
            for y in y0.floor().max(0.) as usize..(y1.ceil().max(0.) as usize).min(h) {
                for x in x0.floor().max(0.) as usize..(x1.ceil().max(0.) as usize).min(w) {
                    let ray = cam.ray(x, y);
                    let t = plane / dot(ray, normal);
                    let at = y * w + x;
                    if !(t > 0.0 && t < depth[at]) { continue; }
                    let p = [ray[0] * t - o[0], ray[1] * t - o[1], ray[2] * t - o[2]];
                    let (a, b) = (dot(p, du) / uu, dot(p, dv) / vv);
                    if a < 0. || b < 0. || a >= n[0] || b >= n[1] { continue; }
                    let c = self.px[((tex[1] + b) as usize).min(63) * 64 + ((tex[0] + a) as usize).min(63)];
                    if overlay && c[3] < 128 { continue; }
                    depth[at] = t;
                    for i in 0..3 { out[at * 4 + i] = (c[i] as f32 * light[i]).min(255.) as u8; }
                    out[at * 4 + 3] = 255;
                }
            }
        }
    }
}

pub const FEET: f32 = 0.90;
struct Camera { cx: f32, cy: f32, focal: f32, pitch: f32 }
impl Camera {
    const FAR: f32 = 92.0;
    fn new(w: usize, h: usize) -> Self {
        // 33 units of player between 4% from the top and the feet line.
        let scale = (FEET - 0.04) * h as f32 / 33.0;
        Self { cx: w as f32 / 2.0, cy: h as f32 * FEET - 16.0 * scale, focal: scale * Self::FAR, pitch: 0.09 }
    }
    fn turn(&self, p: V) -> V { rot_x(p, self.pitch) }
    fn view(&self, p: V) -> V { let q = self.turn([p[0], p[1] - 16.0, p[2]]); [q[0], q[1], q[2] - Self::FAR] }
    fn project(&self, p: V) -> (f32, f32) { (self.cx + p[0] / -p[2] * self.focal, self.cy - p[1] / -p[2] * self.focal) }
    fn ray(&self, x: usize, y: usize) -> V { [(x as f32 + 0.5 - self.cx) / self.focal, (self.cy - y as f32 - 0.5) / self.focal, -1.0] }
    /// Same light as the backdrop: a low warm sun behind the right shoulder, blue sky fill.
    fn light(&self, n: V) -> V {
        let sun = (n[0] * 0.80 + n[1] * 0.34 - n[2] * 0.50).max(0.0);
        let front = n[2].max(0.0) * 0.16;
        let up = 0.5 + 0.5 * n[1];
        [0.62 + front + 0.10 * up + 0.62 * sun, 0.62 + front + 0.14 * up + 0.42 * sun, 0.68 + front + 0.18 * up + 0.18 * sun]
    }
    fn shadow(&self, out: &mut [u8], w: usize, h: usize) {
        let unit = self.focal / Self::FAR;
        let y_feet = h as f32 * FEET;
        for y in (y_feet - 4.0 * unit) as usize..h {
            for x in 0..w {
                let blob = |ox: f32, oy: f32, rx: f32, ry: f32| {
                    let (dx, dy) = (((x as f32 - self.cx) / unit - ox) / rx, ((y as f32 - y_feet) / unit - oy) / ry);
                    (1.0 - (dx * dx + dy * dy)).max(0.0)
                };
                let a = (blob(0.0, 0.2, 7.0, 1.9) * 0.75 + blob(-3.5, 0.8, 11.0, 2.4) * 0.32).min(0.7);
                out[(y * w + x) * 4 + 3] = (a * 255.0) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn player_fills_the_frame_and_stays_inside() {
        let s = Skin::generated("Alex");
        for yaw in [0.0, 0.8, 1.6, 3.1, -2.0] {
            let img = s.render(300, 480, Pose { yaw, ..Default::default() });
            let solid = |x: usize, y: usize| img[(y * 300 + x) * 4 + 3] == 255;
            assert!(solid(150, 240), "body missing at yaw {yaw}");
            assert!((0..480).all(|y| !solid(0, y) && !solid(299, y)), "clipped at yaw {yaw}");
            assert!((0..300).all(|x| !solid(x, 0) && !solid(x, 479)), "clipped at yaw {yaw}");
        }
    }
}
