#[cfg(all(test, target_os = "macos"))]
#[test]
#[ignore]
fn how_long_until_sound() {
    use objc2::AnyThread;
    use objc2_app_kit::NSSound;
    for n in 0..4 {
        let a = Instant::now();
        let data = objc2_foundation::NSData::with_bytes(&sound());
        let made = a.elapsed();
        let s = NSSound::initWithData(NSSound::alloc(), &data).unwrap();
        s.setVolume(0.0);
        let ready = a.elapsed();
        s.play();
        let asked = a.elapsed();
        while s.currentTime() <= 0.0 && a.elapsed().as_secs() < 3 { std::thread::sleep(std::time::Duration::from_millis(1)); }
        println!("{n}: wav {made:?}, loaded {ready:?}, play returned {asked:?}, running {:?}", a.elapsed());
        std::thread::sleep(std::time::Duration::from_millis(300));
        s.stop();
        if n == 1 { std::thread::sleep(std::time::Duration::from_secs(6)); }
    }
}
