<p align="center"><img src="assets/glint.png" width="96" alt=""></p>
<h1 align="center">Glint</h1>
<p align="center">A Minecraft launcher for macOS, Windows and Fedora that opens in under half a second on an M1 Mac<br>and keeps the screen for your player, one version number and one Play button.</p>
<p align="center"><a href="https://github.com/mnetm1555/glint/releases/latest"><b>Download</b></a> · <a href="docs/guide.md">Guide</a> · <a href="docs/blueprint.md">How it works inside</a> · <a href="docs/research.md">Test results</a> · <a href="https://github.com/mnetm1555/glint/discussions">Ideas</a></p>

![Glint's main screen](docs/images/home.jpg)

| 0.25 to 0.4 s | 40 s | 2.8 MB | 6,730 lines |
| :-: | :-: | :-: | :-: |
| to open on an M1 Mac, slower the first time | to install 743 MB of Minecraft 26.4.1 with Fabric | Mac download | of Rust, half of them shared by all three systems |

## What you get

**Instances that stay apart.** Each one has its own Minecraft version, worlds, mods and options, so a modpack never touches the world you play in another one. Fabric, NeoForge and plain Minecraft can sit side by side.

**Mods without the folder hunt.** Search Modrinth inside Glint and see only what fits the version and loader you picked. Mods that need other mods bring them along. If a file can't be downloaded, you get the link and an Add File button.

**More FPS with one tick.** Fast Mod adds Sodium, Lithium, FerriteCore, Entity Culling and ImmediatelyFast to a new instance. Boost FPS in Settings does the same for an old one, asks first, and leaves the mods you added yourself alone.

![Fast Mod in New Instance, and Boost FPS asking first](docs/images/fast-mod.jpg)

**Whole modpacks.** Pick one from Modrinth or open a `.mrpack` file. A pack gets the exact NeoForge build it asks for.

**Java, handled.** Minecraft needs different Java versions for different releases. Glint asks first, installs the right one from Mojang and keeps it apart from any other Java you have.

**A player with a personality.** They follow your mouse and turn when you drag them. Be nice to them, because [they can only take so much](docs/easter-eggs.md).

![The player being sick, falling over, the death screen and the respawn](docs/images/respawn.jpg)

## Download

| System | File | First start |
| --- | --- | --- |
| **macOS** 14 or later, Apple silicon | [`Glint-macOS.zip`](https://github.com/mnetm1555/glint/releases/latest) | Unzip it and drag Glint to Applications. macOS blocks the first start: open System Settings, Privacy & Security, and choose Open Anyway. |
| **Windows** 10 or 11, 64-bit | [`Glint.exe`](https://github.com/mnetm1555/glint/releases/latest) | Double-click it. On the blue screen, choose More info, then Run anyway. |
| **Fedora**, 64-bit Intel or AMD | [`glint-launcher-*.rpm`](https://github.com/mnetm1555/glint/releases/latest) | `sudo dnf install ./glint-launcher-*.rpm` |

The warnings appear because the files aren't signed with a paid certificate. Only skip them if the file came from this repository; `SHA256SUMS.txt` in each release lets you check it. Then add an account, press **Install and Play**, and Glint fetches the rest.

You need to own Minecraft. Offline accounts work in single-player and on servers that allow them. Microsoft sign-in is written but hasn't been tested all the way through, and needs an app ID that Mojang has approved.

## Blueprint

**Yes, this was made with Claude in a day.** The idea, the look and the testing came from a person, and [Claude Code](https://claude.com/claude-code) wrote the code.

![Blueprint: two windows on top of one shared core](docs/images/blueprint.svg)

The Mac app uses Apple's own controls. Windows and Fedora share a second window that looks the same. Everything under them exists once, so a fix to downloads or mods reaches all three systems. [How it works inside](docs/blueprint.md) follows a click on Play through every step.

| 24 December 2026, UTC | |
| --- | --- |
| 13:02 | First line of code |
| 14:47 | **0.1.0** runs on macOS and Fedora, with a Windows build |
| 15:04 | **0.1.1** fixes clicks and switches |
| 15:22 | **0.1.2** adds the easter eggs |
| 15:31 | **0.1.3** adds death and Respawn |
| 15:44 | First start on a real Windows PC |
| 15:56 | **0.1.4** sharpens the text on 1080p screens |
| 16:08 | **0.1.5** adds Fast Mod and Boost FPS |

## Where it comes from

The idea was a launcher like FastClient with fewer things on the screen, that opens fast and looks like iOS 16 to 18: frosted panels, flat buttons, green switches. The first version used Apple's newer Liquid Glass and was redone, because that wasn't the look it was meant to have. The big number behind the player comes from the iOS 17 lock screen.

Glint shares no code or artwork with FastClient or Apple. The valley, the icon, the default players and the sounds were made for it.

## Tested so far

| | Works | Not checked yet |
| --- | --- | --- |
| **macOS 27, M1** | Installing, Fabric, NeoForge, a modpack, mods, Java, easter eggs | Older macOS |
| **Windows 11 PC** | Installing, Fabric 26.4.1, a world, quitting | NeoForge, mods, Boost FPS |
| **Fedora 45, virtual machine** | Installing the package, Fabric, NeoForge, mods, Boost FPS | A real graphics card, sound, the file chooser |

Still open: how much FPS the speed mods add, Microsoft sign-in, and Minecraft before 1.19. [Testers can send their results here](https://github.com/mnetm1555/glint/issues/new?template=test-report.yml), using the list for [Windows](docs/testing-windows.md) or [Fedora](docs/testing-fedora.md).

## Take part

- **Found a bug?** Open the Issues tab and choose Bug report.
- **Tested it?** Issues, then Test report.
- **Want something added?** Post under Ideas in the Discussions tab, where others can vote for it.
- **Want to change the code?** [Building Glint](docs/building.md) has the commands and shows where things are.

## More to read

[Guide](docs/guide.md) · [How it works inside](docs/blueprint.md) · [Research and test notes](docs/research.md) · [Changes](CHANGELOG.md) · [Terms of use](TERMS.md) · [Privacy](PRIVACY.md) · [Credits](CREDITS.md) · [Library licenses](THIRD-PARTY-LICENSES.txt) · [MIT license](LICENSE), for Glint's own code

**Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.**
