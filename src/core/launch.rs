use super::{Context, Result, config::{Account, Config, Instance, Kind, Loader}, install::Recipe, paths, system};
use std::{collections::HashMap, process::{Child, Stdio}};

fn fill(arg: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = String::with_capacity(arg.len());
    let mut rest = arg;
    while let Some(i) = rest.find("${") {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let Some(end) = tail.find('}') else { rest = tail; break };
        match vars.get(&tail[2..end]) {
            Some(v) => out.push_str(v),
            None => out.push_str(&tail[..=end]),
        }
        rest = &tail[end + 1..];
    }
    out + rest
}

pub fn start(r: &Recipe, cfg: &Config, account: &Account, token: Option<&str>, agent: Option<&std::path::Path>, inst: &Instance) -> Result<Child> {
    let (game, mods, version) = (inst.dir(), inst.mods(), inst.version.as_str());
    let log = paths::game_log();
    for d in [game.as_path(), mods.as_path(), log.parent().unwrap()] {
        std::fs::create_dir_all(d).context(format!("Couldn't create {}", d.display()))?;
    }
    if cfg.calm {
        let file = game.join("options.txt");
        // A file that can't be read stays as it is.
        let old = if file.exists() { std::fs::read_to_string(&file).ok() } else { Some(String::new()) };
        if let Some(old) = old {
            let new = crate::access::calm_options(&old);
            if new != old { paths::write(&file, new.as_bytes())?; }
        }
    }
    let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let classpath = r.classpath.iter().map(|(p, _)| path(p)).collect::<Vec<_>>().join(system::SEPARATOR);
    // Versions before 1.6 look for sounds in the game folder itself.
    if r.assets_root.ends_with("resources") && !game.join("resources").exists() {
        let _ = system::link(&r.assets_root, &game.join("resources"));
    }
    let token = token.unwrap_or("0").to_string();
    let vars: HashMap<&str, String> = [
        ("auth_player_name", account.name.clone()),
        ("auth_uuid", account.uuid.clone()),
        ("auth_session", format!("token:{token}:{}", account.uuid)),
        ("auth_access_token", token),
        ("auth_xuid", String::new()),
        ("clientid", String::new()),
        ("user_type", match account.kind { Kind::Microsoft => "msa", Kind::Ely => "mojang", Kind::Offline => "legacy" }.into()),
        ("user_properties", "{}".into()),
        ("version_name", version.into()),
        ("version_type", r.kind.clone()),
        ("game_directory", path(&game)),
        ("assets_root", path(&r.assets_root)),
        ("game_assets", path(&r.assets_root)),
        ("assets_index_name", r.asset_index.clone()),
        ("natives_directory", path(&r.natives)),
        ("library_directory", path(&paths::libraries())),
        ("classpath_separator", system::SEPARATOR.into()),
        ("launcher_name", "Glint".into()),
        ("launcher_version", env!("CARGO_PKG_VERSION").into()),
        ("classpath", classpath),
    ].into();

    let mut cmd = system::command(&r.java);
    cmd.args(["-Xms512M", &format!("-Xmx{}M", cfg.memory_mb)]);
    if let Some(a) = agent { cmd.arg(format!("-javaagent:{}=ely.by", a.display())); }
    cmd.args(r.jvm_args.iter().map(|a| fill(a, &vars)));
    if inst.loader == Loader::Fabric { cmd.arg(format!("-Dfabric.modsFolder={}", mods.display())); }
    cmd.arg(&r.main_class);
    cmd.args(r.game_args.iter().map(|a| fill(a, &vars)));
    let out = std::fs::File::create(&log).context("Couldn't open the game log")?;
    let err = out.try_clone().context("Couldn't open the game log")?;
    cmd.current_dir(&game).stdin(Stdio::null()).stdout(out).stderr(err);
    cmd.spawn().context("Couldn't start Java")
}

/// Log lines printed once the window is up and the title screen is loading.
pub fn log_says_ready(log: &str) -> bool {
    ["Sound engine started", "SoundSystem", "Starting up SoundSystem"].iter().any(|m| log.contains(m))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fills_only_known_names() {
        let v = [("a", "1".to_string())].into();
        assert_eq!(fill("x${a}y${b}${a}", &v), "x1y${b}1");
        assert_eq!(fill("${broken", &v), "${broken");
    }
}
