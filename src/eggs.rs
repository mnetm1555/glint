//! Easter eggs. Ten quick clicks on the player and they go off like a creeper, spinning them fast
//! makes them dizzy until they throw up, too much of that kills them, and the Konami code starts a party.
use crate::skin::{Look, SICK};
use std::time::Instant;

const CLICKS: u32 = 10;
/// Seconds allowed between two clicks.
const GAP: f32 = 0.7;
const FUSE: f32 = 1.5;
const GONE: f32 = 3.3;
const BACK: f32 = 3.9;
const DIZZY: f32 = 6.4;
const PARTY: f32 = 9.0;
/// Being sick this often, each within this many seconds of the last, is deadly.
pub const DEADLY: u32 = 3;
const RECOVERY: f32 = 60.0;
/// The last time, they go down before the puddle has dried.
const LAST: f32 = SICK + 2.0;
/// They topple over, lie there, and turn to smoke, as mobs do in Minecraft.
const FALL: f32 = 0.6;
const POOF: f32 = 1.3;
/// Radians of fast turning before the player gets dizzy: about two full turns.
const TURNS: f32 = 12.0;
/// Shaking the mouse does it too: this many changes of direction, each soon after the last
/// and after crossing part of the window.
const SHAKES: u32 = 8;
const SHAKE_GAP: f32 = 0.35;
const SHAKE_WIDTH: f32 = 0.12;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key { Up, Down, Left, Right, B, A }
const CODE: [Key; 10] = { use Key::*; [Up, Up, Down, Down, Left, Right, Left, Right, B, A] };

#[derive(Clone, Copy, PartialEq, Debug)]
enum Egg { Creeper, Dizzy, Party, Dead, Back }

#[derive(Default, Clone, Copy)]
pub struct Eggs { on: Option<(Egg, Instant)>, clicks: u32, clicked: Option<Instant>, turned: f32, turned_at: Option<Instant>, again: bool, typed: usize, shake: Shake, sick: u32, sick_at: Option<Instant>, counted: bool }

/// The furthest point of the current sweep, which way it goes, and the quick turns so far.
#[derive(Default, Clone, Copy)]
struct Shake { far: Option<f32>, right: bool, turns: u32, at: Option<Instant> }

impl Eggs {
    fn start(&mut self, egg: Egg, now: Instant) { *self = Self { on: Some((egg, now)), sick: self.sick, sick_at: self.sick_at, ..Self::default() }; }

    /// Call for each click on the player.
    pub fn click(&mut self, now: Instant) {
        if self.on.is_some() { return; }
        let quick = self.clicked.is_some_and(|l| (now - l).as_secs_f32() < GAP);
        self.clicks = if quick { self.clicks + 1 } else { 1 };
        self.clicked = Some(now);
        // A sleeping speaker takes about a quarter of a second to start, so wake it early.
        #[cfg(not(test))]
        if self.clicks == CLICKS / 2 { std::thread::spawn(|| play(wav(vec![0; RATE * 2 / 5 * 2]), "wake")); }
        if self.clicks >= CLICKS {
            self.start(Egg::Creeper, now);
            #[cfg(not(test))]
            std::thread::spawn(|| play(sound(), "creeper"));
        }
    }
    /// Call with every turn of the player, in radians.
    pub fn turn(&mut self, by: f32, now: Instant) {
        if by == 0. { return; }
        let since = self.turned_at.map_or(f32::MAX, |t| (now - t).as_secs_f32());
        if self.dizzy() {
            // Turning them again cleans up and ends it. The spin that made them dizzy may still
            // be going on, so only movement after a pause counts.
            if since > 0.25 { (self.again, self.turned) = (true, 0.); }
            self.turned += by.abs();
            self.turned_at = Some(now);
            let doomed = self.counted && self.sick >= DEADLY;
            if self.again && self.turned > 0.15 && !doomed { *self = Self { turned: self.turned, turned_at: Some(now), sick: self.sick, sick_at: self.sick_at, ..Self::default() }; }
            return;
        }
        if self.on.is_some() { return; }
        // Slow turning fades away before it adds up.
        self.turned = self.turned * (-since / 1.5).exp() + by.abs();
        self.turned_at = Some(now);
        if self.turned > TURNS {
            self.start(Egg::Dizzy, now);
            self.turned_at = Some(now);
        }
    }
    /// Call as the mouse moves without a button held. `x` is 0 at the left of the window, 1 at the right.
    pub fn shake(&mut self, x: f32, now: Instant) {
        if self.on.is_some() { return; }
        let s = &mut self.shake;
        let back = if s.right { s.far.unwrap_or(x) - x } else { x - s.far.unwrap_or(x) };
        if back < SHAKE_WIDTH {
            if back <= 0. { s.far = Some(x); }
            return;
        }
        let quick = s.at.is_some_and(|t| (now - t).as_secs_f32() < SHAKE_GAP);
        *s = Shake { far: Some(x), right: !s.right, turns: if quick { s.turns + 1 } else { 1 }, at: Some(now) };
        if s.turns >= SHAKES { self.start(Egg::Dizzy, now); }
    }
    /// Call for each key press. Gives whether it belongs to the code. Keys outside it, such as
    /// Shift for a capital B, change nothing.
    pub fn key(&mut self, key: Option<Key>, now: Instant) -> bool {
        let Some(key) = key.filter(|_| self.on.is_none()) else { return false };
        let hit = key == CODE[self.typed];
        // A third Up still leaves two of them typed.
        self.typed = if hit { self.typed + 1 } else if key == Key::Up { self.typed.min(2) / 2 + 1 } else { 0 };
        if self.typed == CODE.len() { self.start(Egg::Party, now); }
        hit || key == Key::Up
    }
    /// Seconds since the smoke cleared, once the player has died.
    pub fn died(&self, now: Instant) -> Option<f32> {
        self.on.filter(|o| o.0 == Egg::Dead).map(|o| (now - o.1).as_secs_f32() - POOF).filter(|t| *t > 0.)
    }
    pub fn respawn(&mut self, now: Instant) { if self.died(now).is_some() { self.start(Egg::Back, now); } }
    pub fn dizzy(&self) -> bool { self.on.is_some_and(|o| o.0 == Egg::Dizzy) }
    /// How the player looks right now, or nothing when they look as usual.
    pub fn look(&mut self, now: Instant) -> Option<Look> {
        let (egg, since) = self.on?;
        let t = (now - since).as_secs_f32();
        if egg == Egg::Dizzy && t >= SICK && !self.counted {
            let soon = self.sick_at.is_some_and(|l| (now - l).as_secs_f32() < RECOVERY);
            (self.sick, self.sick_at, self.counted) = (if soon { self.sick + 1 } else { 1 }, Some(now), true);
        }
        if egg == Egg::Dizzy && t >= LAST && self.sick >= DEADLY {
            (self.sick, self.sick_at) = (0, None);
            self.start(Egg::Dead, now);
            return look_at(Egg::Dead, 0.);
        }
        let look = look_at(egg, t);
        if look.is_none() { self.on = None; }
        look
    }
}

fn look_at(egg: Egg, t: f32) -> Option<Look> {
    let usual = Look::default();
    // Fades a movement in and out.
    let ease = |end: f32| (t * 3.).min((end - t) * 2.).clamp(0., 1.);
    match egg {
        Egg::Creeper if t < FUSE => {
            let k = t / FUSE;
            // Under three flashes a second, which is the limit for people with photosensitive epilepsy.
            let flash = (0.5 - 0.5 * (t * std::f32::consts::TAU * 2.6).cos()) * (0.35 + 0.4 * k);
            let throb = 1.0 + 0.03 * k * (t * 40.0).sin();
            Some(Look { white: flash, wide: (1.0 + 0.22 * k * k) * throb, tall: 1.0 + 0.05 * k * k, ..usual })
        }
        Egg::Creeper if t < GONE => Some(Look { burst: Some(t - FUSE), ..usual }),
        Egg::Creeper if t < BACK => Some(grow((t - GONE) / (BACK - GONE))),
        Egg::Back if t < 0.6 => Some(grow(t / 0.6)),
        Egg::Dead if t < POOF => { let k = (t / FALL).min(1.); Some(Look { fallen: Some(k * k), ..usual }) }
        // Stays until they respawn.
        Egg::Dead => Some(Look { smoke: Some(t - POOF), ..usual }),
        Egg::Dizzy if t < DIZZY => Some(Look { dizzy: Some((t, ease(DIZZY))), ..usual }),
        Egg::Party if t < PARTY => Some(Look { dance: Some((t, ease(PARTY))), ..usual }),
        _ => None,
    }
}

/// Grows back a little too far, then settles.
fn grow(done: f32) -> Look {
    let k = done - 1.0;
    let s = (1.0 + 2.7 * k * k * k + 1.7 * k * k).max(0.01);
    Look { wide: s, tall: s, ..Look::default() }
}

const RATE: usize = 22_050;
/// A hiss and a boom made from noise, as a WAV file.
fn sound() -> Vec<u8> {
    let n = (RATE as f32 * (FUSE + 1.5)) as usize;
    let (mut seed, mut before, mut low, mut sweep) = (0x9E37_79B9u32, 0.0f32, 0.0f32, 0.0f32);
    let samples = (0..n).flat_map(|i| {
        let t = i as f32 / RATE as f32;
        seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5;
        let noise = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
        let v = if t < FUSE {
            let hiss = (noise - before) * 0.5;
            hiss * (0.17 + 0.13 * t / FUSE) * (t * 250.0).min(1.0)
        } else {
            let t = t - FUSE;
            low += (noise - low) * (0.05 + 0.25 * (-t * 9.0).exp());
            sweep += (34.0 + 60.0 * (-t * 7.0).exp()) / RATE as f32;
            let fade = (-t * 3.6).exp() * ((1.5 - t) * 8.0).clamp(0.0, 1.0);
            (low * 1.1 + (sweep * std::f32::consts::TAU).sin() * 0.35) * fade
        };
        before = noise;
        ((v.clamp(-0.6, 0.6) * 32_767.0) as i16).to_le_bytes()
    });
    wav(samples.collect())
}
/// Wraps 16-bit mono samples as a WAV file.
fn wav(data: Vec<u8>) -> Vec<u8> {
    let mut wav = Vec::with_capacity(44 + data.len());
    wav.extend(b"RIFF");
    wav.extend((36 + data.len() as u32).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    for v in [1u16, 1] { wav.extend(v.to_le_bytes()); }
    for v in [RATE as u32, RATE as u32 * 2] { wav.extend(v.to_le_bytes()); }
    for v in [2u16, 16] { wav.extend(v.to_le_bytes()); }
    wav.extend(b"data");
    wav.extend((data.len() as u32).to_le_bytes());
    wav.extend(data);
    wav
}

#[cfg_attr(test, allow(dead_code))]
/// Returns once the sound has ended. No sound is fine: the player still goes off.
#[cfg(target_os = "macos")]
fn play(wav: Vec<u8>, _: &str) {
    use objc2::AnyThread;
    let data = objc2_foundation::NSData::with_bytes(&wav);
    if let Some(s) = objc2_app_kit::NSSound::initWithData(objc2_app_kit::NSSound::alloc(), &data) {
        s.play();
        std::thread::sleep(std::time::Duration::from_secs_f32(FUSE + 1.8));
    }
}
#[cfg(windows)]
#[cfg_attr(test, allow(dead_code))]
fn play(wav: Vec<u8>, _: &str) {
    use windows_sys::Win32::Media::Audio::*;
    // SAFETY: without SND_ASYNC the call returns after playing, so `wav` outlives it.
    unsafe { PlaySoundW(wav.as_ptr().cast(), std::ptr::null_mut(), SND_MEMORY | SND_NODEFAULT); }
}
#[cfg(target_os = "linux")]
#[cfg_attr(test, allow(dead_code))]
fn play(wav: Vec<u8>, name: &str) {
    use std::process::{Command, Stdio};
    let file = crate::core::paths::root().join(format!("meta/{name}.wav"));
    if crate::core::paths::write(&file, &wav).is_err() { return; }
    for player in ["pw-play", "paplay", "aplay"] {
        if Command::new(player).arg(&file).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) { return; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    fn after(ms: u64, start: Instant) -> Instant { start + Duration::from_millis(ms) }
    fn on(e: &Eggs) -> Option<Egg> { e.on.map(|o| o.0) }
    #[test]
    fn ten_quick_clicks_light_the_creeper_and_slow_ones_do_not() {
        let start = Instant::now();
        for (gap, want) in [(150, Some(Egg::Creeper)), (900, None)] {
            let mut e = Eggs::default();
            for i in 0..9 { e.click(after(gap * i, start)); }
            assert_eq!(on(&e), None);
            e.click(after(gap * 9, start));
            assert_eq!(on(&e), want);
        }
    }
    #[test]
    fn only_fast_spinning_makes_dizzy() {
        let start = Instant::now();
        for (gap, want) in [(16, Some(Egg::Dizzy)), (400, None)] {
            let mut e = Eggs::default();
            for i in 0..60 { if on(&e).is_none() { e.turn(0.3, after(gap * i, start)); } }
            assert_eq!(on(&e), want);
        }
    }
    #[test]
    fn turning_again_ends_dizzy() {
        let start = Instant::now();
        let mut e = Eggs::default();
        // One long spin that goes on after they are dizzy.
        for i in 0..100 { e.turn(0.3, after(16 * i, start)); }
        assert_eq!(on(&e), Some(Egg::Dizzy));
        // A twitch as the mouse is let go changes nothing, but a new turn does.
        e.turn(0.02, after(3000, start));
        assert_eq!(on(&e), Some(Egg::Dizzy));
        for i in 0..10 { e.turn(0.03, after(4000 + 16 * i, start)); }
        assert_eq!(on(&e), None);
    }
    /// Makes them dizzy at `ms` and watches until `until`.
    fn puke(e: &mut Eggs, ms: u64, until: u64, start: Instant) {
        for i in 0..100 { if on(e).is_none() { e.turn(0.3, after(ms + 16 * i, start)); } }
        assert_eq!(on(e), Some(Egg::Dizzy));
        for t in (ms..until).step_by(33) { e.look(after(t, start)); }
    }
    #[test]
    fn too_much_puke_kills_until_respawn() {
        let start = Instant::now();
        let mut e = Eggs::default();
        puke(&mut e, 0, 8_000, start);
        puke(&mut e, 10_000, 18_000, start);
        assert_eq!(on(&e), None);
        puke(&mut e, 20_000, 40_000, start);
        assert_eq!(on(&e), Some(Egg::Dead));
        // Nothing else wakes them.
        for i in 0..20 { e.click(after(40_000 + 100 * i, start)); e.turn(0.3, after(40_000 + 100 * i, start)); }
        assert_eq!(on(&e), Some(Egg::Dead));
        e.respawn(after(43_000, start));
        assert!(e.died(after(43_100, start)).is_none());
        assert!(e.look(after(44_000, start)).is_none());
        // They start over with a clean slate.
        puke(&mut e, 45_000, 53_000, start);
        assert_eq!(on(&e), None);
    }
    #[test]
    fn puking_now_and_then_is_safe() {
        let start = Instant::now();
        let mut e = Eggs::default();
        for i in 0..5 { puke(&mut e, 70_000 * i, 70_000 * i + 9_000, start); }
        assert_eq!(on(&e), None);
    }
    #[test]
    fn only_fast_shaking_makes_dizzy() {
        let start = Instant::now();
        // Milliseconds for one sweep, and how much of the window it crosses.
        for (sweep, width, want) in [(150, 0.4, Some(Egg::Dizzy)), (600, 0.4, None), (150, 0.05, None)] {
            let mut e = Eggs::default();
            for i in 0..12u64 { for step in 0..5u64 {
                let k = step as f32 / 4.;
                e.shake(0.3 + width * if i % 2 == 0 { k } else { 1. - k }, after(sweep * i + sweep * step / 5, start));
            } }
            assert_eq!(on(&e), want, "{sweep} ms over {width}");
            if want.is_some() {
                // A drag cleans up after this kind too.
                for i in 0..10 { e.turn(0.03, after(5000 + 16 * i, start)); }
                assert_eq!(on(&e), None);
            }
        }
    }
    #[test]
    fn the_code_starts_the_party_and_a_slip_does_not() {
        let now = Instant::now();
        let run = |keys: &[Key]| { let mut e = Eggs::default(); for k in keys { e.key(Some(*k), now); } on(&e) };
        assert_eq!(run(&CODE), Some(Egg::Party));
        let mut extra = vec![Key::Up];
        extra.extend(CODE);
        assert_eq!(run(&extra), Some(Egg::Party));
        let mut e = Eggs::default();
        for k in CODE { e.key(None, now); e.key(Some(k), now); }
        assert_eq!(on(&e), Some(Egg::Party));
        let mut slip = CODE;
        slip[8] = Key::A;
        assert_eq!(run(&slip), None);
    }
    #[test]
    fn every_egg_ends() {
        for (egg, end) in [(Egg::Creeper, BACK), (Egg::Dizzy, DIZZY), (Egg::Party, PARTY)] {
            assert!(look_at(egg, end - 0.01).is_some());
            assert!(look_at(egg, end).is_none());
        }
        assert!((look_at(Egg::Creeper, BACK - 0.001).unwrap().wide - 1.0).abs() < 0.02);
    }
    #[test]
    fn sound_is_a_whole_wav() {
        let w = sound();
        assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize + 8, w.len());
        assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()) as usize + 44, w.len());
    }
}
