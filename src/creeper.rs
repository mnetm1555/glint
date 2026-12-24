//! Easter egg: ten quick clicks on the player and they go off like a creeper, then come back.
use crate::skin::Look;
use std::time::Instant;

const CLICKS: u32 = 10;
/// Seconds allowed between two clicks.
const GAP: f32 = 0.7;
const FUSE: f32 = 1.5;
const GONE: f32 = 3.3;
const END: f32 = 3.9;

#[derive(Default, Clone, Copy)]
pub struct Creeper { clicks: u32, last: Option<Instant>, lit: Option<Instant> }

impl Creeper {
    /// Call for each click on the player.
    pub fn click(&mut self, now: Instant) {
        if self.lit.is_some() { return; }
        let quick = self.last.is_some_and(|l| (now - l).as_secs_f32() < GAP);
        self.clicks = if quick { self.clicks + 1 } else { 1 };
        self.last = Some(now);
        if self.clicks >= CLICKS {
            *self = Self { lit: Some(now), ..Self::default() };
            std::thread::spawn(|| play(sound()));
        }
    }
    /// How the player looks right now, or nothing when they look as usual.
    pub fn look(&mut self, now: Instant) -> Option<Look> {
        let t = (now - self.lit?).as_secs_f32();
        if t >= END { self.lit = None; }
        look_at(t)
    }
}

fn look_at(t: f32) -> Option<Look> {
    let usual = Look::default();
    if t < FUSE {
        let k = t / FUSE;
        // Under three flashes a second, which is the limit for people with photosensitive epilepsy.
        let flash = (0.5 - 0.5 * (t * std::f32::consts::TAU * 2.6).cos()) * (0.35 + 0.4 * k);
        let throb = 1.0 + 0.03 * k * (t * 40.0).sin();
        return Some(Look { white: flash, wide: (1.0 + 0.22 * k * k) * throb, tall: 1.0 + 0.05 * k * k, ..usual });
    }
    if t < GONE { return Some(Look { burst: Some(t - FUSE), ..usual }); }
    if t < END {
        // Grows back a little too far, then settles.
        let k = (t - GONE) / (END - GONE) - 1.0;
        let s = 1.0 + 2.7 * k * k * k + 1.7 * k * k;
        return Some(Look { wide: s.max(0.01), tall: s.max(0.01), ..usual });
    }
    None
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
            hiss * (0.05 + 0.2 * t / FUSE) * (t * 30.0).min(1.0)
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
    let data: Vec<u8> = samples.collect();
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

/// Returns once the sound has ended. No sound is fine: the player still goes off.
#[cfg(target_os = "macos")]
fn play(wav: Vec<u8>) {
    use objc2::AnyThread;
    let data = objc2_foundation::NSData::with_bytes(&wav);
    if let Some(s) = objc2_app_kit::NSSound::initWithData(objc2_app_kit::NSSound::alloc(), &data) {
        s.play();
        std::thread::sleep(std::time::Duration::from_secs_f32(FUSE + 1.8));
    }
}
#[cfg(windows)]
fn play(wav: Vec<u8>) {
    use windows_sys::Win32::Media::Audio::*;
    // SAFETY: without SND_ASYNC the call returns after playing, so `wav` outlives it.
    unsafe { PlaySoundW(wav.as_ptr().cast(), std::ptr::null_mut(), SND_MEMORY | SND_NODEFAULT); }
}
#[cfg(target_os = "linux")]
fn play(wav: Vec<u8>) {
    use std::process::{Command, Stdio};
    let file = crate::core::paths::root().join("meta/creeper.wav");
    if crate::core::paths::write(&file, &wav).is_err() { return; }
    for player in ["pw-play", "paplay", "aplay"] {
        if Command::new(player).arg(&file).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) { return; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn ten_quick_clicks_light_it_and_slow_ones_do_not() {
        let start = Instant::now();
        let lit = |ms: u64| {
            let mut c = Creeper { clicks: 0, last: None, lit: None };
            // One short of the last click, which would also play the sound.
            for i in 0..CLICKS as u64 - 1 { c.click(start + Duration::from_millis(ms * i)); }
            c.clicks == CLICKS - 1
        };
        assert!(lit(150));
        assert!(!lit(900));
    }
    #[test]
    fn ends_as_it_began() {
        assert!(look_at(0.5).is_some_and(|l| l.burst.is_none()));
        assert!(look_at(2.0).is_some_and(|l| l.burst.is_some()));
        let last = look_at(END - 0.001).unwrap();
        assert!((last.wide - 1.0).abs() < 0.02);
        assert!(look_at(END).is_none());
    }
    #[test]
    fn sound_is_a_whole_wav() {
        let w = sound();
        assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize + 8, w.len());
        assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()) as usize + 44, w.len());
    }
}
