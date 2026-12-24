# Glint

A small Minecraft launcher for macOS, Fedora and Windows, styled after iOS 16 to 18. It is written in Rust, with no web view inside: the Mac window uses AppKit, and the Linux and Windows window uses egui. The Mac version is built for macOS 14 and later but has only been run on macOS 27. The Linux version is for 64-bit Intel and AMD computers and has only been run in a virtual machine with Fedora 45.

## Build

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

## Instances

Each instance has its own name, Minecraft version, worlds, options and mods. The button left of Play lists them, and "Other Instance" at the bottom of that list adds one:

- **Custom:** pick a version and Fabric, NeoForge or no mod loader. Only versions the loader supports are listed.
- **Modrinth:** search Fabric and NeoForge modpacks and get one.
- **Import:** open a `.mrpack` file.

The ••• button on an instance opens a menu. "Import Mods" adds mod files you already have to that instance.

Deleting an instance moves its folder to the Trash.

## Mods

The puzzle-piece button searches Modrinth for mods that match the selected instance's version and mod loader. Getting a mod also gets the mods it requires. If a file can't be downloaded, Glint shows a link to its page instead; download it there and use "Add File". Files missing from a modpack are listed the same way under Installed.

## Java

Minecraft versions need different versions of Java. Glint keeps its own copies from Mojang and asks before installing one. "Don't ask again (install automatically)" installs them automatically from then on, and a switch in Settings turns that off. Java installed elsewhere on the computer isn't used.

## Accounts

**Offline.** Type a player name in the accounts panel. Offline accounts work in single-player and on servers that allow them. You still need to own Minecraft to play it.

**Microsoft.** Mojang only lets registered apps sign players in, so you need your own client ID:

1. In the [Azure portal](https://portal.azure.com), open App registrations and create one for personal Microsoft accounts.
2. Under Authentication, turn on "Allow public client flows".
3. Ask Mojang to approve the ID at <https://aka.ms/mce-reviewappid>. Sign-in fails with a message until they do.
4. Paste the ID into Settings, or build it in with `GLINT_CLIENT_ID=your-id ./bundle.sh`.

You type your password on Microsoft's page in the browser. The resulting token is stored in the macOS keychain, or on Linux in the desktop's password store (GNOME Keyring or KWallet). On Windows it is in a file encrypted for your Windows account.

## Files

Everything is in `~/Library/Application Support/Glint` on a Mac, `~/.local/share/glint` on Linux and `%APPDATA%\Glint` on Windows. Each instance has a folder in `instances`. The first instance, if it was made before Glint had instances, stays in `game`, with its mods in a folder such as `game/mods/26.4.1`. Settings opens the selected instance's folders.

The official launcher's folder is never read or changed.

## Startup speed

- After the first install, the launcher starts an offline account without using the network. File sizes are checked; "Repair and update this instance" checks every hash and installs the newest mod loader, except in modpacks that need a set NeoForge build.
- For Java 19 and later the installer builds the class archive that Mojang's Java leaves out, which took a 26.4.1 start on an M1 from 9.7 to 9.3 seconds.
- Game files are read into the disk cache while the launcher is open.

## Limits

- Minecraft versions before 1.19 run through Rosetta on Apple silicon.
- The mod loaders are Fabric and NeoForge. Packs that need Forge or Quilt are refused with a message.
- NeoForge works from Minecraft 1.20.2. New instances get its newest stable build, or the newest beta when there is no stable one. Modpacks get the build they ask for.
- On Wayland, a program can't bring its own window back, so Glint may stay minimized after the game closes.
- The Fedora package and `Glint.exe` aren't signed, so Windows may warn before opening it.
- `dist/Glint.app` is signed for local use. Sharing it with others needs an Apple Developer ID and notarization.

## Code

| Path | Contents |
| --- | --- |
| `src/core` | Version lists, downloads, Java, accounts, starting the game |
| `src/jobs.rs` | Background work and the state the window reads |
| `src/ui` | The Mac window and panels |
| `src/desktop` | The Linux and Windows window and panels |
| `src/skin.rs` | Draws the player |
| `src/eggs.rs` | Easter eggs |
| `fedora` | Package recipe, menu entry and app description |
| `examples/scene.rs` | Renders the backdrop, `assets/valley.jpg` |
| `examples/icon.rs` | Draws the app icon |

The command line works too: `glint --launch 26.4.1 --name Steve --vanilla`, or `glint --launch --instance "My Pack" --name Steve`.
