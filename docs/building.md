# Building Glint

You need a recent stable [Rust](https://rustup.rs). Every script puts its result in `dist`.

## On a Mac

Install Apple's command line tools, then:

```bash
./bundle.sh
```

You get `Glint.app`, signed only for your own computer. While you're changing things, `./bundle.sh --quick` compiles faster and gives a slightly larger app.

## For Windows

`Glint.exe` is built on a Mac or on Linux. That takes [Zig](https://ziglang.org), `cargo-zigbuild` and Rust's Windows files:

```bash
rustup target add x86_64-pc-windows-gnu
cargo install cargo-zigbuild
./windows.sh
```

Zig links the program and also puts in the icon. Without Zig there is no `.exe`.

### Installers

`dmg.sh` packs `dist/Glint.app` into `dist/Glint.dmg`, next to a shortcut to Applications. It needs a Mac.

`windows/setup.sh` turns `dist/Glint.exe` into `dist/Glint-Setup.exe` with [NSIS](https://nsis.sourceforge.io). On Fedora that is the package `mingw32-nsis`. The installer itself is described in `windows/setup.nsi`: with administrator rights it can install for everyone, into Program Files, and otherwise for one person, into `%LOCALAPPDATA%\Programs\Glint`.

## For Fedora

On Fedora, install `rpm-build` and Zig, add the target `x86_64-unknown-linux-gnu`, and run:

```bash
./rpm.sh
sudo dnf install ./dist/glint-launcher-*.rpm
```

From a Mac it works too, if you have a Fedora machine or container the script can send one command to. The comment at the top of `rpm.sh` names the two settings for that.

All three scripts replace your home folder's path with `/build` in the finished program. Rust otherwise leaves it in there for its error messages, user name included.

## Finding your way around

| Path | |
| --- | --- |
| `src/core` | Everything about Minecraft: versions, downloads, Java, loaders, mods, accounts, starting the game |
| `src/jobs.rs` | Runs that work in the background and holds what the windows show |
| `src/ui` | The Mac window |
| `src/desktop` | The Windows and Linux window |
| `src/access.rs` | Less motion and higher contrast |
| `src/skin.rs` | Draws the player |
| `src/eggs.rs` | The easter eggs and their sound |
| `examples/scene.rs`, `examples/icon.rs` | Render the valley and the app icon |
| `fedora` | Package recipe, menu entry, app description |

If a change should show on all three systems, it has to be made in both `src/ui` and `src/desktop`. Rules and decisions belong in `src/core`, so they're only written once.

## Trying things without the window

```bash
glint --launch 26.4.1 --name Steve --vanilla
glint --launch --instance "My Pack" --name Steve
glint --launch 26.4.1 --install-only
```

Without `--vanilla` the first one uses Fabric. Set `GLINT_HOME` to an empty folder and Glint keeps everything there, so your own worlds are out of reach while you experiment.

## Tests

`cargo test` runs 44 tests on a Mac in well under a second. Six more are skipped: two need a real mod or modpack file on your disk, one downloads speed mods into two instances at once, one talks to Ely.by, and two move game files between folders. The last two need `GLINT_HOME` set to a test folder; add `GLINT_OTHER` with a folder on another drive to test copying:

```bash
GLINT_HOME=$(mktemp -d) cargo test two_at_once -- --ignored
GLINT_HOME=$(mktemp -d) cargo test ely_for_real -- --ignored
```

They won't catch a button that ignores the mouse. One did slip through that way, and the [test notes](research.md) tell how.
