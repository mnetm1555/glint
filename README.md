# Glint

A small Minecraft launcher for macOS, Windows and Fedora, written in Rust.

![Glint's main screen](docs/images/home.jpg)

**Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.** You need to own Minecraft to play it.

## What it does

- Installs and starts Minecraft with Fabric, NeoForge or no mod loader. Each instance keeps its own worlds, mods and options.
- Gets mods and modpacks from Modrinth, along with the mods they need. If a file can't be downloaded, you get the link.
- Adds a set of speed mods when you tick Fast Mod or turn on Boost FPS.
- Asks before it installs Java, then keeps its own copy for each Minecraft version that needs one.
- Works with offline accounts. Microsoft sign-in is written but hasn't been tested all the way through, and needs an app ID (see Accounts).
- Has a few [easter eggs](docs/easter-eggs.md).

## Inspiration

The idea was a launcher like FastClient with fewer things on the screen, that opens fast and looks like iOS 16 to 18: frosted panels, flat buttons, green switches. The first version used Apple's newer Liquid Glass and was redone, because that wasn't the look it was meant to have. The big version number behind the player comes from the iOS 17 lock screen.

Glint shares no code or artwork with FastClient or Apple. The valley, the icon, the default players and the sounds were made for it.

## Blueprint

**Yes, this was made with Claude in a day.** The idea, the look and the testing came from a person, and [Claude Code](https://claude.com/claude-code) wrote the code.

```mermaid
flowchart TD
    you(["You"]) --> mac["Mac window<br>AppKit"]
    you --> desk["Windows and Fedora window<br>egui"]
    mac --> skin["The player and easter eggs"]
    desk --> skin
    mac --> jobs["Background jobs<br>so the window never freezes"]
    desk --> jobs
    jobs --> core["Core<br>instances, accounts, downloads"]
    core --> mojang[("Mojang<br>Minecraft and Java")]
    core --> loaders[("Fabric and NeoForge")]
    core --> modrinth[("Modrinth<br>mods and packs")]
    core --> game(["Minecraft starts"])
```

Everything below the windows is shared, so a fix there reaches all three systems at once.

How 24 December 2026 went, in UTC:

| Time | What was done |
| --- | --- |
| 13:02 | First line of code |
| 14:47 | 0.1.0, running on macOS and Fedora, with a Windows build |
| 15:04 | 0.1.1, clicks and switches fixed |
| 15:22 | 0.1.2, easter eggs |
| 15:31 | 0.1.3, death and Respawn |
| 15:44 | First start on a real Windows PC |
| 15:56 | 0.1.4, sharper text |
| 16:08 | 0.1.5, Fast Mod and Boost FPS |

## Download

Get the newest files from this repository's Releases page. None of them are signed with a paid certificate, so your system may warn you.

| System | File | How to open it |
| --- | --- | --- |
| macOS 14 or later, Apple silicon | `Glint-macOS.zip` | Unzip it and drag Glint to Applications. macOS will block the first start: open System Settings, Privacy & Security, and choose Open Anyway. |
| Windows 10 or 11, 64-bit | `Glint.exe` | Double-click it. On the blue screen, choose More info, then Run anyway. |
| Fedora, 64-bit Intel or AMD | `glint-launcher-*.rpm` | `sudo dnf install ./glint-launcher-*.rpm` |

Only do this if you got the file from this repository. `SHA256SUMS.txt` in each release lets you check it.

## Tested so far

| | Checked | Not checked yet |
| --- | --- | --- |
| macOS 27, M1 | Installing, Fabric, NeoForge, a modpack, mods, Java, easter eggs | Older macOS, Intel Macs |
| Windows 11 PC | Installing, Fabric 26.4.1, a world, quitting | NeoForge, mods, Boost FPS |
| Fedora 45, virtual machine | Installing the package, Fabric, NeoForge, mods, Boost FPS | A real graphics card, sound, the file chooser |

How each part was tested, and what went wrong on the way, is in [docs/research.md](docs/research.md).

## Instances

Each instance has its own name, Minecraft version, worlds, options and mods. The button left of Play lists them, and "Other Instance" at the bottom of that list adds one:

- **Custom:** pick a version and Fabric, NeoForge or no mod loader. Only versions the loader supports are listed.
- **Modrinth:** search Fabric and NeoForge modpacks and get one.
- **Import:** open a `.mrpack` file.

The ••• button on an instance opens a menu. "Import Mods" adds mod files you already have to that instance.

Deleting an instance moves its folder to the Trash.

## Mods

The puzzle-piece button searches Modrinth for mods that match the selected instance's version and mod loader. Getting a mod also gets the mods it requires. If a file can't be downloaded, Glint shows a link to its page instead; download it there and use "Add File". Files missing from a modpack are listed the same way under Installed.

**Fast Mod** in New Instance, or **Boost FPS** in Settings, adds five speed mods: Sodium, Lithium, FerriteCore, Entity Culling and ImmediatelyFast, plus Fabric API on Fabric. Settings asks before downloading. Mods that are already there are left alone, and turning Boost FPS off disables only the files it added itself. Fabric API stays, because other mods may need it.

![Fast Mod in New Instance, and Boost FPS asking first](docs/images/fast-mod.jpg)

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

## Limits

- Minecraft versions before 1.19 run through Rosetta on Apple silicon.
- The mod loaders are Fabric and NeoForge. Packs that need Forge or Quilt are refused with a message.
- NeoForge works from Minecraft 1.20.2. New instances get its newest stable build, or the newest beta when there is no stable one. Modpacks get the build they ask for.
- On Wayland, a program can't bring its own window back, so Glint may stay minimized after the game closes.
- The Fedora package and `Glint.exe` aren't signed, so Windows may warn before opening it.

## Build it yourself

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

## Startup speed

- After the first install, the launcher starts an offline account without using the network. File sizes are checked; "Repair and update this instance" checks every hash and installs the newest mod loader, except in modpacks that need a set NeoForge build.
- For Java 19 and later the installer builds the class archive that Mojang's Java leaves out, which took a 26.4.1 start on an M1 from 9.7 to 9.3 seconds.
- Game files are read into the disk cache while the launcher is open.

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

## Contributing

- **Bugs:** open the Issues tab and fill in the form.
- **Test results:** open the Issues tab and choose Test report.
- **Feature requests:** open the Discussions tab and post under Ideas. Others can vote for the ones they want.

The [Windows](docs/testing-windows.md) and [Fedora](docs/testing-fedora.md) test lists show what is worth trying and what to send. `game.log` can contain your player name and folder names, so read it before posting it.

## Terms, privacy and credits

- [License](LICENSE): MIT, for Glint's own code
- [Terms of use](TERMS.md)
- [Privacy](PRIVACY.md): which servers Glint contacts and what it stores
- [Credits](CREDITS.md) and [the licenses of the libraries inside](THIRD-PARTY-LICENSES.txt)
- [Changes](CHANGELOG.md)
