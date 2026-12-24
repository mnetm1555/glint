//! `glint --launch 26.4.1 --name Steve [--vanilla]` or `glint --launch --instance "My Pack"`.
use crate::core::{Result, config::*, install, launch, meta::Catalog, net::Progress, paths};
use std::time::{Duration, Instant};

pub fn run(args: &[String]) -> Result<()> {
    let value = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
    let cfg = Config::load();
    let loader = if args.iter().any(|a| a == "--vanilla") { Loader::None } else { Loader::Fabric };
    let account = Account::offline(&value("--name").unwrap_or("Player".into()))?;
    let t = Instant::now();
    let catalog = || Catalog::cached().map_or_else(Catalog::fetch, Ok);
    let saved = value("--instance").and_then(|n| cfg.instances.iter().find(|i| i.name == n || i.id == n).cloned());
    let version = match value("--launch").filter(|v| !v.starts_with("--")).or(saved.as_ref().map(|i| i.version.clone())) {
        Some(v) => v,
        None => catalog()?.manifest.latest.release,
    };
    let inst = saved.unwrap_or_else(|| Instance::first(&version, loader));
    let recipe = match install::ready(&inst) {
        Some(r) => r,
        None => {
            let c = catalog()?;
            let e = c.manifest.versions.iter().find(|e| e.id == version).ok_or("No such version")?;
            let p = Progress::default();
            std::thread::scope(|s| {
                let job = s.spawn(|| install::install(e, &inst, &p, &|_, _| true));
                while !job.is_finished() {
                    std::thread::sleep(Duration::from_millis(500));
                    eprint!("\r{:3.0}%", p.fraction() * 100.0);
                }
                eprintln!();
                job.join().unwrap()
            })?
        }
    };
    println!("ready after {:.3}s", t.elapsed().as_secs_f32());
    if args.iter().any(|a| a == "--install-only") { return Ok(()); }
    let mut child = launch::start(&recipe, &cfg, &account, None, None, &inst)?;
    println!("java pid {} after {:.3}s", child.id(), t.elapsed().as_secs_f32());
    let mut shown = false;
    loop {
        if !shown && launch::log_says_ready(&std::fs::read_to_string(paths::game_log()).unwrap_or_default()) {
            println!("title screen after {:.1}s", t.elapsed().as_secs_f32());
            shown = true;
        }
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            println!("game exited: {s}");
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
