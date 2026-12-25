//! Draws a Minecraft player in perspective, straight from a 64×64 skin.
use std::path::Path;

pub struct Skin { px: Vec<[u8; 4]>, slim: bool, legacy: bool }

#[derive(Clone, Copy, Default)]
pub struct Pose { pub time: f32, pub yaw: f32, pub head_yaw: f32, pub head_pitch: f32, pub look: Look, pub sparkles: bool, pub snow: bool }

/// What an easter egg does to the player. The default changes nothing.
#[derive(Clone, Copy)]
pub struct Look {
    /// How far towards white, 0 to 1.
    pub white: f32,
    pub wide: f32,
    pub tall: f32,
    /// Seconds since the player burst into blocks.
    pub burst: Option<f32>,
    /// Seconds into it, and how strongly it shows, 0 to 1.
    pub dizzy: Option<(f32, f32)>,
    pub dance: Option<(f32, f32)>,
    /// How far they have toppled over, 0 to 1. They turn red, as anything hurt in Minecraft does.
    pub fallen: Option<f32>,
    /// Seconds since they turned to smoke, with nothing left of them.
    pub smoke: Option<f32>,
}
impl Look {
    /// Nothing is left to draw.
    pub fn empty(&self) -> bool { self.smoke.is_some_and(|t| t > 1.5) }
}
impl Default for Look { fn default() -> Self { Self { white: 0., wide: 1., tall: 1., burst: None, dizzy: None, dance: None, fallen: None, smoke: None } } }

/// Where the player stands in the picture: the middle, the feet, and the height of the usual frame.
#[derive(Clone, Copy)]
pub struct Stand { pub x: f32, pub feet: f32, pub height: f32 }

/// What a surface is covered with.
#[derive(Clone, Copy)]
enum Paint {
    /// Skin, faded towards white.
    Skin(f32),
    /// Skin in another colour, given as a hue. Sleeves stop at the hands.
    Dyed { hue: f32, sleeve: bool },
    /// Skin with a red cast.
    Hurt,
    Flat(V),
}

/// One flat side of a box: corner, step per texel right, step per texel down, texel origin, texels wide and high.
type Face = (V, V, V, [f32; 2], [f32; 2]);
fn faces(uv: [usize; 2], [sx, sy, sz]: V, grow: f32) -> [Face; 6] {
    let g = [sx / 2. + grow, sy / 2. + grow, sz / 2. + grow];
    let k = [2. * g[0] / sx, 2. * g[1] / sy, 2. * g[2] / sz];
    let (u, v) = (uv[0] as f32, uv[1] as f32);
    [
        ([-g[0], g[1], g[2]], [k[0], 0., 0.], [0., -k[1], 0.], [u + sz, v + sz], [sx, sy]),
        ([g[0], g[1], -g[2]], [-k[0], 0., 0.], [0., -k[1], 0.], [u + 2. * sz + sx, v + sz], [sx, sy]),
        ([-g[0], g[1], -g[2]], [0., 0., k[2]], [0., -k[1], 0.], [u, v + sz], [sz, sy]),
        ([g[0], g[1], g[2]], [0., 0., -k[2]], [0., -k[1], 0.], [u + sz + sx, v + sz], [sz, sy]),
        ([-g[0], g[1], -g[2]], [k[0], 0., 0.], [0., 0., k[2]], [u + sz, v], [sx, sz]),
        ([-g[0], -g[1], g[2]], [k[0], 0., 0.], [0., 0., -k[2]], [u + sz + sx, v], [sx, sz]),
    ]
}
/// Repeatable noise from 0 to 1.
fn scatter(n: u32) -> f32 {
    let h = (n ^ 0x5bd1_e995).wrapping_mul(0x9E37_79B1);
    let h = (h ^ (h >> 15)).wrapping_mul(0x85EB_CA77);
    ((h ^ (h >> 13)) & 0xffff) as f32 / 65_535.
}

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

    /// Whether the arms are three pixels wide instead of four.
    pub fn slim(&self) -> bool { self.slim }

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
    #[allow(dead_code)] // The windows use `render_at`; the icon and the tests use this.
    pub fn render(&self, w: usize, h: usize, pose: Pose) -> Vec<u8> {
        self.render_at(w, h, Stand { x: w as f32 / 2., feet: h as f32 * FEET, height: h as f32 }, pose)
    }
    /// The same in a picture of any size, which leaves room for flying blocks.
    pub fn render_at(&self, w: usize, h: usize, stand: Stand, pose: Pose) -> Vec<u8> {
        let mut out = vec![0u8; w * h * 4];
        let mut depth = vec![f32::MAX; w * h];
        let look = pose.look;
        let cam = Camera::new(stand);
        // With nobody standing there the shadow goes, over a third of a second.
        cam.shadow(&mut out, w, h, look.burst.or(look.smoke).map_or(look.wide.min(1.) * (1. - 0.6 * look.fallen.unwrap_or(0.)), |t| (1. - t * 3.).max(0.)));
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
        if let Some(t) = look.burst {
            self.blocks(&cam, &mut out, &mut depth, (w, h), pose.yaw, t, &limbs.map(|l| (l.0, l.2, [l.4[0] + l.3[0], l.4[1] + l.3[1], l.4[2] + l.3[2]])));
            return out;
        }
        if let Some(t) = look.smoke {
            self.blocks(&cam, &mut out, &mut depth, (w, h), pose.yaw, t, &[]);
            return out;
        }
        let fallen = look.fallen.unwrap_or(0.);
        let (step, sure) = look.dance.unwrap_or_default();
        let beat = step * std::f32::consts::TAU * 1.05;
        let (dazed, dazing) = look.dizzy.unwrap_or_default();
        // Being sick: they bend over and hold still.
        let sick = if look.dizzy.is_some() { ((dazed - SICK) * 4. + 1.).min((SICK + 2. - dazed) * 3.).clamp(0., 1.) } else { 0. };
        let dazing_still = dazing * (1. - sick);
        let lean = dazing_still * 0.10 * (dazed * 4.6).sin();
        let yaw = pose.yaw + sure * 0.38 * beat.sin();
        let hop = sure * 1.5 * (beat * 2.).sin().abs();
        let head_yaw = pose.head_yaw * (1. - sick) + dazing_still * 0.45 * (dazed * 5.3).sin();
        let head_pitch = pose.head_pitch * (1. - sick) + sick * (0.38 + 0.05 * (dazed * 26.).sin()) + dazing_still * 0.22 * (dazed * 5.3).cos() + sure * 0.16 * (beat * 2.).cos();
        for (i, (uv, over, size, off, pivot, swing, tilt)) in limbs.into_iter().enumerate() {
            let head = i == 5;
            // Legs kick in turn, and the arms wave up at the sides.
            let (swing, tilt) = match i {
                0 | 1 => (swing + sure * 0.55 * (beat * 2.).sin() * if i == 0 { 1. } else { -1. }, tilt),
                3 => (swing, tilt - sure * (1.7 + 0.75 * (beat * 2.).sin())),
                4 => (swing, tilt + sure * (1.7 - 0.75 * (beat * 2.).sin())),
                _ => (swing, tilt),
            };
            let paint = if look.dance.is_some() && (2..5).contains(&i) { Paint::Dyed { hue: step * 0.45, sleeve: i != 2 } } else if look.fallen.is_some() { Paint::Hurt } else { Paint::Skin(look.white) };
            let place = |p: V, direction: bool| {
                let mut p = if direction { p } else { [p[0] + off[0], p[1] + off[1], p[2] + off[2]] };
                p = if head { rot_y(rot_x(p, head_pitch), head_yaw) } else { rot_z(rot_x(p, swing), tilt) };
                if !direction { p = [p[0] + pivot[0], p[1] + pivot[1], p[2] + pivot[2]]; }
                if !direction { p[1] += hop; }
                let mut p = rot_z(rot_y(p, yaw), lean - fallen * std::f32::consts::FRAC_PI_2);
                // Falls so that the middle of the body stays in the middle.
                if !direction { p = [p[0] - 15. * fallen, p[1] + 7. * fallen, p[2]]; }
                [p[0] * look.wide, p[1] * look.tall, p[2] * look.wide]
            };
            self.draw(&cam, &mut out, &mut depth, (w, h), faces(uv, size, 0.0), false, paint, &place);
            if !self.legacy || head {
                self.draw(&cam, &mut out, &mut depth, (w, h), faces(over, size, if head { 0.5 } else { 0.25 }), true, paint, &place);
            }
        }
        if look.dizzy.is_some() {
            self.sick(&cam, &mut out, &mut depth, (w, h), pose.yaw, dazed, dazing);
            for n in 0..5 {
                let a = dazed * 3.4 + n as f32 * std::f32::consts::TAU / 5.;
                let at = rot_z([a.cos() * 7.4, 35. + 0.5 * (a * 2.).sin(), a.sin() * 7.4], lean);
                // A star is three bars, crossed.
                for bar in [[3.0, 0.7, 0.7], [0.7, 3.0, 0.7], [1.5, 1.5, 0.6]] {
                    let place = |p: V, direction: bool| {
                        let p = rot_y(p.map(|x| x * dazing.max(0.02)), a * 0.7);
                        if direction { p } else { [p[0] + at[0], p[1] + at[1], p[2] + at[2]] }
                    };
                    self.draw(&cam, &mut out, &mut depth, (w, h), faces([0, 0], bar, 0.), false, Paint::Flat([255., 212., 74.]), &place);
                }
            }
        }
        if pose.snow && look.fallen.is_none() {
            for n in 0..34 {
                let k = n as f32;
                let fall = pose.time * (0.10 + 0.05 * (k * 0.37).fract()) + k * 0.618;
                let (t, round) = (fall.fract(), fall.floor() + k * 5.);
                let a = round * 2.4;
                let far = 4. + 8. * (round * 0.53).fract();
                let sway = (pose.time * 0.9 + k * 1.7).sin() * 0.9;
                let at = [a.cos() * far + sway, 36. * (1. - t), a.sin() * far];
                // Grows out of nothing at the top and melts on the ground.
                let size = (t * 12.).min((1. - t) * 14.).clamp(0.02, 1.) * (0.30 + 0.28 * (k * 0.71).fract());
                let place = |p: V, direction: bool| {
                    let p = rot_y(p.map(|x| x * size), pose.time * 0.6 + k);
                    if direction { p } else { [p[0] + at[0], p[1] + at[1], p[2] + at[2]] }
                };
                self.draw(&cam, &mut out, &mut depth, (w, h), faces([0, 0], [1., 1., 1.], 0.), false, Paint::Flat([255., 255., 255.]), &place);
            }
        }
        if pose.sparkles && look.fallen.is_none() {
            // Each one rises beside the player, growing and shrinking on the way, then starts again somewhere else.
            for n in 0..16 {
                let clock = pose.time * 0.22 + n as f32 * 0.618;
                let (t, round) = (clock.fract(), clock.floor() + n as f32 * 7.);
                let a = round * 2.4 + pose.time * 0.15;
                let far = 6.5 + 3.5 * (round * 1.7).sin().abs();
                let at = [a.cos() * far, 2. + 32. * ((round * 0.37).fract() * 0.55 + t * 0.45), a.sin() * far];
                let size = (t * std::f32::consts::PI).sin().max(0.02) * (0.55 + 0.45 * (round * 0.71).fract());
                for bar in [[1.7, 0.42, 0.42], [0.42, 1.7, 0.42]] {
                    let place = |p: V, direction: bool| {
                        let p = p.map(|x| x * size);
                        if direction { p } else { [p[0] + at[0], p[1] + at[1], p[2] + at[2]] }
                    };
                    self.draw(&cam, &mut out, &mut depth, (w, h), faces([0, 0], bar, 0.), false, Paint::Flat([255., 226., 130.]), &place);
                }
            }
        }
        out
    }

    /// Green blocks from the mouth that fall into a puddle, which dries up at the end.
    #[allow(clippy::too_many_arguments)]
    fn sick(&self, cam: &Camera, out: &mut [u8], depth: &mut [f32], wh: (usize, usize), yaw: f32, t: f32, dry: f32) {
        const GREENS: [V; 3] = [[126., 176., 58.], [156., 198., 74.], [98., 146., 48.]];
        for n in 0..90u32 {
            let age = t - SICK - n as f32 * 0.018;
            if age <= 0. { break; }
            let r = |k: u32| scatter(n * 8 + k + 5_000);
            let half = 0.45 + 0.5 * r(0);
            // From just in front of the mouth of a bent head.
            let (from, v, pull) = ([(r(1) - 0.5) * 1.6, 23.6, 5.], [(r(2) - 0.5) * 5., -1. + 3. * r(3), 1. + 4. * r(4)], 64.);
            let ground = half * 0.35;
            let fall = (v[1] + (v[1] * v[1] + 2. * pull * (from[1] - ground)).sqrt()) / pull;
            let f = age.min(fall);
            let p = rot_y([from[0] + v[0] * f, (from[1] + v[1] * f - pull * f * f / 2.).max(ground), from[2] + v[2] * f], yaw);
            // Landed blocks go flat and spread.
            let flat = ((age - fall) * 9.).clamp(0., 1.);
            let size = [half * 2. * (1. + 0.9 * flat), half * 2. * (1. - 0.65 * flat), half * 2. * (1. + 0.9 * flat)].map(|x| x * dry.max(0.02));
            let spin = r(5) * 6.;
            let place = |q: V, direction: bool| {
                let q = rot_y(q, spin);
                if direction { q } else { [q[0] + p[0], q[1] + p[1], q[2] + p[2]] }
            };
            self.draw(cam, out, depth, wh, faces([0, 0], size, 0.), false, Paint::Flat(GREENS[n as usize % 3]), &place);
        }
    }

    /// The player as 2-texel blocks, `t` seconds after going off, with some smoke.
    #[allow(clippy::too_many_arguments)]
    fn blocks(&self, cam: &Camera, out: &mut [u8], depth: &mut [f32], wh: (usize, usize), yaw: f32, t: f32, limbs: &[([usize; 2], V, V)]) {
        const LIFE: f32 = 1.7;
        let mut n = 0;
        let mut fly = |from: V, half: f32, uv: [f32; 2], texels: f32, paint: Paint, smoke: bool| {
            n += 1;
            let r = |k: u32| scatter(n * 8 + k);
            let out_of = [from[0], from[1] - 13., from[2]];
            let far = dot(out_of, out_of).sqrt().max(1.);
            let speed = 16. + 26. * r(0);
            let mut v = [out_of[0] / far * speed + (r(1) - 0.5) * 22., out_of[1] / far * speed + 14. + 20. * r(2), out_of[2] / far * speed * 0.6 + (r(3) - 0.5) * 14.];
            let mut p = from;
            let mut left = t;
            while left > 0. {
                let dt = left.min(1. / 60.);
                left -= dt;
                if smoke { v = v.map(|x| x * (1. - 2.6 * dt)); v[1] += 10. * dt; } else { v[1] -= 78. * dt; }
                p = [p[0] + v[0] * dt, p[1] + v[1] * dt, p[2] + v[2] * dt];
                if !smoke && p[1] < half { p[1] = half; v = [v[0] * 0.6, -v[1] * 0.38, v[2] * 0.6]; }
            }
            let life = if smoke { 0.5 + 0.7 * r(4) } else { LIFE - 0.5 * r(4) };
            let size = half * ((life - t) / 0.4).clamp(0., 1.) * if smoke { (t * 9.).min(1.) } else { 1. };
            if size <= 0.02 { return; }
            // Blocks stop tumbling as they come to rest.
            let turn = if smoke { t } else { t.min(0.9) };
            let (ax, ay) = ((r(5) - 0.5) * 11. * turn, (r(6) - 0.5) * 11. * turn);
            let place = |q: V, direction: bool| {
                let q = rot_y(rot_x(q, ax), ay);
                if direction { q } else { [q[0] + p[0], q[1] + p[1], q[2] + p[2]] }
            };
            let sides = faces([0, 0], [2. * size; 3], 0.).map(|(o, du, dv, _, _)| {
                let k = 2. * size / texels;
                (o, du.map(|x| x * k), dv.map(|x| x * k), uv, [texels; 2])
            });
            self.draw(cam, out, depth, wh, sides, false, paint, &place);
        };
        for &(uv, size, centre) in limbs {
            let [sx, sy, sz] = size;
            let (mx, my, mz) = ((sx / 2.).ceil() as i32, (sy / 2.) as i32, (sz / 2.) as i32);
            for (x, y, z) in (0..mx * my * mz).map(|i| ((i % mx) as f32 * 2., (i / mx % my) as f32 * 2., (i / mx / my) as f32 * 2.)) {
                // Each block wears the bit of skin nearest to it, from the front or the back.
                let (u, v) = (uv[0] as f32, uv[1] as f32);
                let across = if z + 2. >= sz || z > sz / 2. - 1. { u + sz + x } else { u + 2. * sz + sx + (sx - 2. - x).max(0.) };
                let from = [centre[0] - sx / 2. + x + 1., centre[1] + sy / 2. - y - 1., centre[2] - sz / 2. + z + 1.];
                fly(rot_y(from, yaw), 1., [across, v + sz + y], 2., Paint::Skin((1. - t * 5.).max(0.) * 0.8), false);
            }
        }
        for i in 0..46 {
            let a = i as f32 * 2.4;
            // Without blocks the smoke comes from someone lying down.
            let high = scatter(900 + i);
            let from = if limbs.is_empty() { [high * 32. - 16., 3. + 8. * scatter(870 + i), a.sin() * 4.] } else { [a.cos() * 5., 4. + high * 24., a.sin() * 4.] };
            fly(from, 1.2 + 1.6 * scatter(950 + i), [0., 0.], 1., Paint::Flat([205.; 3]), true);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw(&self, cam: &Camera, out: &mut [u8], depth: &mut [f32], (w, h): (usize, usize), faces: [Face; 6], overlay: bool, paint: Paint, place: &dyn Fn(V, bool) -> V) {
        for (side, (o, du, dv, tex, n)) in faces.into_iter().enumerate() {
            // The last side is the underside, which on an arm is the palm.
            let palm = side == 5;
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
                    let shine = c[0].max(c[1]).max(c[2]) as f32;
                    for i in 0..3 {
                        let lit = |v: f32| (v * light[i]).min(255.);
                        out[at * 4 + i] = match paint {
                            Paint::Skin(white) => { let v = lit(c[i] as f32); v + (255. - v) * white }
                            Paint::Dyed { sleeve: true, .. } if palm || (tex[1] + b) as usize % 16 >= 14 => lit(c[i] as f32),
                            Paint::Hurt => lit(c[i] as f32) * 0.55 + [255., 30., 30.][i] * 0.45,
                            Paint::Dyed { hue, .. } => lit(shine * (0.62 + 0.42 * ((hue + i as f32 / 3.) * std::f32::consts::TAU).cos())),
                            Paint::Flat(v) => (v[i] * (0.55 + 0.45 * light[i])).min(255.),
                        } as u8;
                    }
                    out[at * 4 + 3] = 255;
                }
            }
        }
    }
}

/// How far the player is turned when Glint opens.
pub const FRONT: f32 = -0.38;
/// One step of turning back to the front, the short way round.
pub fn towards_front(yaw: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let off = (yaw - FRONT + PI).rem_euclid(TAU) - PI;
    FRONT + off * 0.9
}
/// Seconds of dizziness before being sick.
pub const SICK: f32 = 2.6;
pub const FEET: f32 = 0.90;
struct Camera { cx: f32, cy: f32, feet: f32, focal: f32, pitch: f32 }
impl Camera {
    const FAR: f32 = 92.0;
    fn new(s: Stand) -> Self {
        // 33 units of player between 4% from the top and the feet line.
        let scale = (FEET - 0.04) * s.height / 33.0;
        Self { cx: s.x, cy: s.feet - 16.0 * scale, feet: s.feet, focal: scale * Self::FAR, pitch: 0.09 }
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
    fn shadow(&self, out: &mut [u8], w: usize, h: usize, strength: f32) {
        if strength <= 0. { return; }
        let unit = self.focal / Self::FAR;
        let y_feet = self.feet;
        for y in (y_feet - 4.0 * unit) as usize..((y_feet + 4.0 * unit) as usize).min(h) {
            for x in 0..w {
                let blob = |ox: f32, oy: f32, rx: f32, ry: f32| {
                    let (dx, dy) = (((x as f32 - self.cx) / unit - ox) / rx, ((y as f32 - y_feet) / unit - oy) / ry);
                    (1.0 - (dx * dx + dy * dy)).max(0.0)
                };
                let a = (blob(0.0, 0.2, 7.0, 1.9) * 0.75 + blob(-3.5, 0.8, 11.0, 2.4) * 0.32).min(0.7) * strength;
                out[(y * w + x) * 4 + 3] = (a * 255.0) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn turns_back_to_the_front() {
        for start in [-9.0, -0.38, 2.0, 14.0] {
            let end = (0..90).fold(start, |y, _| towards_front(y));
            assert!((end - FRONT).abs() < 0.01, "from {start} to {end}");
        }
    }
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
