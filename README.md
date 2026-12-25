<p align="center"><img src="assets/glint.png" width="96" alt=""></p>
<h1 align="center">Glint</h1>
<p align="center">A small Minecraft: Java Edition launcher for macOS, Windows and Fedora.</p>
<p align="center"><a href="#install"><b>Install 0.1.10</b></a> · <a href="docs/guide.md">Guide</a> · <a href="docs/blueprint.md">Blueprint</a> · <a href="docs/research.md">Test notes</a> · <a href="CHANGELOG.md">Changelog</a></p>

![Glint's main screen](docs/images/home.jpg)

Glint does what you open a launcher for: pick a version, sort out the mods, press Play. Your player stands in front of the version number, four buttons sit along the bottom, and there is no news feed, store or friends list in between.

> [!NOTE]
> Glint is the first product I've made, so expect some bugs. Back up any world you care about, and if something breaks, [send me a bug report](https://github.com/mnetm1555/glint/issues/new?template=bug.yml) so I can fix it.

It's written in Rust, with no Electron or web view underneath. The Mac download is 4.4 MB.

## Features

- **Instances.** Each has its own version, loader, worlds, mods and options, so a broken modpack can't touch your main world. Deleting one moves it to the Trash or Recycle Bin.
- **Fabric and NeoForge.** Installed for you, on every version they support. NeoForge starts at Minecraft 1.20.2.
- **Modrinth.** Search mods and modpacks from the launcher. Results are already filtered to your version and loader, and required mods such as Fabric API come along.
- **`.mrpack` import.** Open a pack someone sent you, or one you exported yourself.
- **Java.** Minecraft 1.21.1 and 26.4.1 need different versions of Java. Glint gets the right one from Mojang, asks first, and leaves any Java you already have alone.
- **Speed mods.** One box adds Sodium, Lithium and three more, and you choose which.
- **Accessibility.** Less flashing and motion, higher contrast, and names on buttons and switches for screen readers.
- **Your player.** The ••• next to your name can change the skin other players see, if you have a Microsoft account that owns the game. The guide says [how to get a skin as a file](docs/guide.md#getting-a-skin-as-a-file). New in 0.1.9.
- **Your choice of drive.** Minecraft, worlds, mods and Java can live in any folder, and Glint moves them there for you.
- **Offline start.** Once an instance is installed, an offline account can start it without a connection.

There are also a few things it doesn't mention anywhere in the app. Try clicking your player, or [read the spoilers](docs/easter-eggs.md).

## Backgrounds and other extras

![The same valley at night, in snow, at sunset and in autumn](docs/images/looks.jpg)

New in 0.1.9: a supporter code opens four more backgrounds, one that follows the seasons, colors for the Play button, sparkles, and your own skin on the player in Glint. It's a thank-you for donating, and it only changes how the launcher looks. Donations aren't open yet.

## Performance

Measured on an M1 Mac with 8 GB of memory:

| | |
| --- | --- |
| Opening Glint | 0.25 to 0.4 s, slower the first time |
| Installing 26.4.1 with Fabric (743 MB) | 40 s |
| Play to title screen, Fabric 26.4.1 | 9 to 10 s |
| Play to title screen, NeoForge 26.4.1 | 13 s |

Installs are quick because up to 32 files download at once, biggest first, and each is checked against Mojang's SHA-1 before it's used. After you press Play, almost all of the time is Minecraft loading itself. Glint shaves a little off by building the class archive that Mojang's Java ships without; that took one start from 9.7 to 9.3 seconds.

### Speed mods

Tick **Fast Mod** when you make an instance, or turn on **Boost FPS** in Settings for one you already play. Untick whatever you don't want.

| Mod | What it does |
| --- | --- |
| [Sodium](https://modrinth.com/mod/sodium) | Draws the world faster |
| [Lithium](https://modrinth.com/mod/lithium) | Makes the game's own work lighter, such as mobs and physics |
| [FerriteCore](https://modrinth.com/mod/ferrite-core) | Uses less memory |
| [Entity Culling](https://modrinth.com/mod/entityculling) | Skips mobs and chests you can't see |
| [ImmediatelyFast](https://modrinth.com/mod/immediatelyfast) | Speeds up drawing text, menus and items |

![The Accessibility page, and choosing speed mods for a new instance](docs/images/accessibility.jpg)

Boost FPS only manages files it added. If you already run your own Sodium build, it stays exactly as it is, also when you turn the switch off. There are no FPS numbers here because nobody has benchmarked it properly yet. If you do, with F3 open in the same spot with and without the mods, [send them in](https://github.com/mnetm1555/glint/issues/new?template=test-report.yml).

## Install

| System | Download | First start |
| --- | --- | --- |
| macOS 14 or later, Apple silicon | [glint-launcher-0.1.10-arm64-macOS.dmg](https://github.com/mnetm1555/glint/releases/download/v0.1.10/glint-launcher-0.1.10-arm64-macOS.dmg) | Open it, drag Glint onto Applications, then see below |
| Windows 10 or 11, 64-bit | [glint-launcher-0.1.10-x64-Windows-Setup.exe](https://github.com/mnetm1555/glint/releases/download/v0.1.10/glint-launcher-0.1.10-x64-Windows-Setup.exe) | Run it and follow the steps. There's also a [plain `.exe`](https://github.com/mnetm1555/glint/releases/download/v0.1.10/glint-launcher-0.1.10-x64-Windows.exe) that needs no installing. If the blue "Windows protected your PC" screen appears, press More info, then Run anyway |
| Fedora, 64-bit Intel or AMD | [glint-launcher-0.1.10-x64-Fedora.rpm](https://github.com/mnetm1555/glint/releases/download/v0.1.10/glint-launcher-0.1.10-x64-Fedora.rpm) | `sudo dnf install ./glint-launcher-0.1.10-x64-Fedora.rpm` |

**Which Windows file do I need?** Both contain the same Glint.

| | Setup (`...-Windows-Setup.exe`) | Plain (`...-Windows.exe`) |
| --- | --- | --- |
| Best for | Most people | Trying Glint, or keeping it on a USB stick |
| Installing | Asks for administrator rights, then a few steps. For everyone on the PC or only for you | None, double-click and it opens |
| Start menu | Yes, and a desktop shortcut if you want one | No |
| Updating | Run the newer setup | Replace the file with the newer one |
| Removing | Settings, Apps, Installed apps | Delete the file |
| Download | 7 MB | 17 MB |

Worlds, mods and settings are in `%APPDATA%\Glint` with either one, unless you [choose another folder](docs/guide.md#another-folder-or-drive) in Glint. You can switch from one to the other and keep everything, and removing Glint leaves that folder alone.

### VirusTotal results

Scanned on 25 December 2026. The links show the current result, which can change.

| File | Scanners that flagged it |
| --- | --- |
| Windows, plain `.exe` | [0 of 69](https://www.virustotal.com/gui/file/9a1e491b8adf31297bbb7cc4548f9cc0fdbee0f62bb480f8a734b2004539adf2) |
| Windows, setup | [2 of 69](https://www.virustotal.com/gui/file/01e9f2d0b7d98c9596b35205339a4085eff895eb8fc91b461207cca06724c65d): SecureAge and Trapmine |
| Mac, `.dmg` | [0 of 62](https://www.virustotal.com/gui/file/c2ea1566e50a91b3985f32118f68cd794ce1e4442624602d03d0a84b140b12d9) |
| Fedora, `.rpm` | [0 of 62](https://www.virustotal.com/gui/file/1adc12bc2bfef1669d475dd9faae39fc52998d3ac66e02115ee9d28b05769b7f) |

**About the two warnings:** the setup installs exactly the same program as the plain `.exe`, which no scanner flagged. Microsoft's scanner flagged the setup at first too. Microsoft then checked the file, found that it isn't malware or an unwanted app, and removed the detection on 25 December. SecureAge and Trapmine still flag it. That's probably a false alarm about the installer, which is new and unsigned, but it isn't proof. If Microsoft Defender still blocks the setup, update its definitions in Windows Security and try again, or use the plain `.exe`. Leave your antivirus on. The installer's [source](https://github.com/mnetm1555/glint/blob/v0.1.10/windows/setup.nsi) is public.

### Getting past the warnings

The builds aren't signed with a paid developer certificate, so macOS blocks the first start. Either open System Settings, Privacy & Security and press Open Anyway, or clear the download mark in Terminal:

```bash
xattr -dr com.apple.quarantine /Applications/Glint.app
```

Go past these warnings only for files from this page, and compare them with `SHA256SUMS.txt` in the [same release](https://github.com/mnetm1555/glint/releases/tag/v0.1.10) if you want to be sure.

Then press **Add account**, type a player name, and press **Install and Play**. You need to own Minecraft.

## Accounts

**Offline** accounts need only a name. They work in single-player and on servers that allow them.

**Microsoft** accounts sign in through your browser or by scanning a QR code with your phone, and the password stays on Microsoft's page. Mojang only accepts registered apps, so for now you need a client ID of your own; the [guide](docs/guide.md#accounts) walks through it.

**Ely.by** accounts work in single-player and on servers that use Ely.by. Your password goes to Ely.by and isn't saved.

![Adding a Microsoft account and an Ely.by account](docs/images/login.jpg)

Both sign-ins are new and haven't been tested with a real account yet. Tokens go into the system's own store: the keychain on macOS, GNOME Keyring or KWallet on Linux, DPAPI on Windows. Whichever account you use, you need to own Minecraft.

## Accessibility

**Reduce flashing and motion** keeps the player still, turns off the easter eggs, and sets three of Minecraft's own options at every start: no lightning flashes, no screen warping, no darkness pulsing. Mods, shaders and servers can still flash, because Glint can't check those. **Higher contrast** makes panels solid and text brighter. Both follow the system's settings too, and Esc closes whatever is in front.

## Under the hood

![Architecture: a Mac window and a Windows and Fedora window above one shared core](docs/images/architecture.svg)

The core is shared by all three systems and never touches a window. On top of it sit two front ends: AppKit on macOS, through `objc2`, and `egui` with OpenGL on Windows and Linux. The player is rendered on the CPU, one pixel at a time from the 64×64 skin, so it looks the same everywhere and needs no 3D engine.

NeoForge was the awkward part. Its official installer is a Java program with a window of its own, so Glint reads the steps packed inside and runs them headless, then remembers the patched files by hash so a second instance skips the work.

A finished install is written down as a small recipe: which Java, which jars, which arguments. It's written last, so an install that was cut off never looks complete. The [blueprint](docs/blueprint.md) goes through all of this, including what each decision cost.

## Building from source

You need stable Rust. On a Mac, also Apple's command line tools:

```bash
git clone https://github.com/mnetm1555/glint
cd glint
./bundle.sh
```

`windows.sh` and `rpm.sh` cross-compile the other two with Zig. `cargo test` runs 44 tests in well under a second. [Building Glint](docs/building.md) has the details, a map of the source, and the command line options for starting an instance without the window.

## Status

Glint is new. 0.1.10 is the current release, and this is how far testing has got:

| | Tested | Still open |
| --- | --- | --- |
| macOS, on an M1 | Installing, Fabric, NeoForge, mods, a modpack, Java, accessibility, the extras in 0.1.9 | Older versions of macOS |
| Fedora 45, in a virtual machine | The package, Fabric, NeoForge, mods, accessibility, the extras in 0.1.9 | A real graphics card, sound, the file chooser |
| Windows 11 | The 0.1.10 setup works on a real PC, and so did 0.1.8. Installing, Fabric, playing in a world and quitting were checked one by one with 0.1.3 | Moving the game files, NeoForge, mods, and the rest of what's new since 0.1.9 |

Known limits:

- Minecraft before 1.19 is untested, and on Apple silicon it needs Rosetta.
- Forge and Quilt aren't supported, and neither are CurseForge packs.
- There is no build for Intel Macs or ARM Linux.
- On Wayland, Glint can't bring its own window back after the game closes.

Keep a copy of any world you'd be sad to lose.

### Testers wanted

Nobody has completed a Microsoft sign-in with a real account yet. If you own Minecraft: Java Edition, you can help by trying it.

Sign-in won't work until Glint has a client ID that Mojang has approved, and it doesn't have one yet. If you already have an approved ID of your own, paste it into the Microsoft window and you can test now.

Send the result through the [test report form](https://github.com/mnetm1555/glint/issues/new?template=test-report.yml). Under "Anything else?", say whether you used the browser button, the QR code or the short code, and copy any error message. Leave out your password, email address and sign-in codes.

## Contributing

Found a bug? Use the [bug form](https://github.com/mnetm1555/glint/issues/new?template=bug.yml), and attach `game.log` if Minecraft crashed. Once it's fixed, your report gets the label "solved: next version". Fixes are collected and released together. Ideas go in [Discussions](https://github.com/mnetm1555/glint/discussions), where others can vote on them. If you have a Windows PC or a Fedora machine, half an hour with the [Windows](docs/testing-windows.md) or [Fedora](docs/testing-fedora.md) test list helps more than anything else right now.

## Credits and license

The idea of a launcher that gets out of the way comes from FastClient, and the look from iOS 16 to 18. No code or artwork was taken from either. [Credits](CREDITS.md) lists the people and projects Glint depends on.

Glint is under the [MIT license](LICENSE); the libraries inside have [their own](THIRD-PARTY-LICENSES.txt). See also the [terms of use](TERMS.md) and [privacy page](PRIVACY.md).

**Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.**
