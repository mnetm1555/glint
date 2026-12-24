# Building Glint

**macOS.** You need Rust and Apple's command line tools.

```bash
./bundle.sh
```

This creates `dist/Glint.app`. Drag it to Applications.

**Fedora.** `rpm.sh` builds `dist/glint-launcher-<version>-<release>.x86_64.rpm`. The comment at its top lists what it needs and how to run it from a Mac. To install the package:

```bash
sudo dnf install ./glint-launcher-*.rpm
```

**Windows.** `windows.sh` builds `dist/Glint.exe` on a Mac or Linux computer. The comment at its top lists what it needs. The program runs without installing.

## Where things are

| Path | Contents |
| --- | --- |
| `src/core` | Version lists, downloads, Java, loaders, mods, accounts, starting the game |
| `src/jobs.rs` | Background work and the state the window reads |
| `src/ui` | The Mac window and panels |
| `src/desktop` | The Linux and Windows window and panels |
| `src/skin.rs` | Draws the player |
| `src/eggs.rs` | Easter eggs |
| `fedora` | Package recipe, menu entry and app description |
| `examples/scene.rs` | Renders the backdrop, `assets/valley.jpg` |
| `examples/icon.rs` | Draws the app icon |

The command line works too: `glint --launch 26.4.1 --name Steve --vanilla`, or `glint --launch --instance "My Pack" --name Steve`.

## Tests

```bash
cargo test
```

This runs 31 tests on a Mac. Two more are skipped by default, because they need a real mod or modpack file.
