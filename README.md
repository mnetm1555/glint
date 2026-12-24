<p align="center"><img src="assets/glint.png" width="96" alt=""></p>
<h1 align="center">Glint</h1>
<p align="center">A small Minecraft launcher for macOS, Windows and Fedora.<br>One player, one version number, one Play button.</p>
<p align="center"><a href="https://github.com/mnetm1555/glint/releases/latest"><b>Download 0.1.5</b></a> · <a href="https://github.com/mnetm1555/glint/releases/tag/v0.1.6">Try 0.1.6 early</a> · <a href="docs/guide.md">Guide</a> · <a href="docs/blueprint.md">Blueprint</a> · <a href="docs/research.md">Test notes</a> · <a href="https://github.com/mnetm1555/glint/discussions">Ideas</a></p>

![Glint's main screen](docs/images/home.jpg)

This started with a request for a launcher "like fast client but make it more minimalist", in the style of iOS 16 to 18. FastClient's sidebar, friends list, servers, store and news are all gone. What's left fits on one screen: your player in front of a valley, the Minecraft version behind them like the clock on an iPhone's lock screen, and four buttons along the bottom.

On an M1 Mac with 8 GB of memory, Glint opens in 0.25 to 0.4 seconds once it has been opened before. Installing Minecraft 26.4.1 with Fabric, 743 MB in all, took 40 seconds. Getting from Play to the title screen takes 9 to 10 seconds after that, and nearly all of it is Minecraft's own loading.

## Playing with it

You make an **instance** for each way you like to play. One might be plain 26.4.1 for a world with friends, another a NeoForge pack you're only trying out. They have separate worlds, mods and options, and deleting one puts its folder in the Trash, so a change of mind isn't fatal.

The puzzle button searches Modrinth, but only for mods that fit the instance you have selected. Press Get on Mod Menu and Fabric API comes with it, because Mod Menu needs it. Now and then a file can't be downloaded; Glint then shows the link to its page, and an Add File button for when you've fetched it yourself. Modpacks come from the same place, or from a `.mrpack` file you already have.

If your FPS is low, tick **Fast Mod** when you make an instance, or turn on **Boost FPS** in Settings for one you already play. Both offer Sodium, Lithium, FerriteCore, Entity Culling and ImmediatelyFast, and from 0.1.6 you can untick the ones you don't want. Settings asks before it downloads anything, and switching it off again leaves the mods you added yourself alone. How many frames this gains hasn't been measured yet.

![The Fast Mod box in New Instance, and the question Boost FPS asks first](docs/images/fast-mod.jpg)

Minecraft 1.21.1 needs a different Java from 26.4.1. Glint tells you which one it wants and how big it is, gets it from Mojang if you agree, and keeps it in its own folder, apart from any other Java you have.

From 0.1.6 there is an **Accessibility** page in Settings. One switch turns off flashing and movement in Glint, hides Minecraft's lightning flashes and stops its screen from warping. The other gives you brighter text on solid panels. Both follow your system's own settings as well. The [guide](docs/guide.md#accessibility) has the details, including what Glint can't switch off for you.

![The Accessibility page, and the list of speed mods in higher contrast](docs/images/accessibility.jpg)

There is also the matter of what happens when you spin the player too fast. That has [its own page](docs/easter-eggs.md).

![The player being sick, lying down, the death screen, and back again](docs/images/respawn.jpg)

## Download

These are the files of 0.1.5, the current release. **0.1.6, "The Big Update", is a [pre-release](https://github.com/mnetm1555/glint/releases/tag/v0.1.6)**: it has the Accessibility page and the mod list described above, but it's new and may have bugs.

| Your computer | File | Opening it the first time |
| --- | --- | --- |
| Mac with Apple silicon, macOS 14 or later | [Glint-macOS.zip](https://github.com/mnetm1555/glint/releases/download/v0.1.5/Glint-macOS.zip) | Unzip, drag Glint to Applications and open it. macOS will refuse. Go to System Settings, Privacy & Security, and press Open Anyway. |
| Windows 10 or 11, 64-bit | [Glint.exe](https://github.com/mnetm1555/glint/releases/download/v0.1.5/Glint.exe) | Nothing to install. If the blue "Windows protected your PC" screen appears, press More info, then Run anyway. |
| Fedora on a 64-bit Intel or AMD computer | [glint-launcher-0.1.5-1.x86_64.rpm](https://github.com/mnetm1555/glint/releases/download/v0.1.5/glint-launcher-0.1.5-1.x86_64.rpm) | `sudo dnf install ./glint-launcher-0.1.5-1.x86_64.rpm` |

On a Mac you can also do it in Terminal. Drag Glint to Applications first, then run:

```bash
xattr -dr com.apple.quarantine /Applications/Glint.app
```

macOS marks apps that come from the internet, and this removes the mark from Glint only. After that it opens with a normal double-click. You need to do it again when you download a new version.

macOS and Windows complain because Glint isn't signed with a paid developer certificate. Go past the warning only if the file came from this page. To be sure, compare it with `SHA256SUMS.txt` in the same release.

Then press Add account, type a player name, and press Install and Play. You need to own Minecraft. An offline account like this works in single-player and on servers that allow it. Microsoft sign-in is in the code but has never been tried with a real account, and it needs an app ID approved by Mojang; the [guide](docs/guide.md#accounts) explains how to get one.

## Blueprint

**Yes, this was made with Claude in a day.** A person had the idea, chose the look and tried it on real computers. [Claude Code](https://claude.com/claude-code) wrote the code, and these pages too.

![Blueprint: a Mac window and a Windows and Fedora window above one shared core](docs/images/blueprint.svg)

The Mac app is built from Apple's own controls. Windows and Fedora get a second window made to look the same. Everything below the windows exists once, so a bug fixed in the downloads is fixed on all three systems. The [blueprint page](docs/blueprint.md) follows one press of Play all the way down.

The day was 24 December 2026:

| | |
| --: | --- |
| 13:02 | First line of code |
| 14:47 | 0.1.0 "First Block" runs on the Mac and on Fedora, and a Windows build exists that nobody has started yet |
| 15:04 | 0.1.1 "Big Buttons". Tabs and switches can be clicked anywhere, not only on their text |
| 15:22 | 0.1.2 "Creeper". The player explodes, gets dizzy and dances |
| 15:31 | 0.1.3 "Respawn". The player can die of it, and respawn |
| 15:44 | Glint opens on a real Windows PC for the first time |
| 15:56 | 0.1.4 "Spyglass". Text on that PC looked soft, so it was redrawn |
| 16:08 | 0.1.5 "Sprint". Fast Mod and Boost FPS |

## Looks

iOS 16 to 18 means frosted panels, flat buttons and green switches that you can slide. The very first version used Apple's newer Liquid Glass. That was a misunderstanding, because Liquid Glass belongs to iOS 26, and it was replaced before 0.1.0.

No code or artwork comes from FastClient or Apple. The valley is rendered by a small program in this repository, and so is the icon. The default players take their colors from their names, and the creeper's hiss is filtered noise.

## What has been tried

| | Works | Nobody has tried |
| --- | --- | --- |
| Mac, M1, macOS 27 | Installing, Fabric, NeoForge, one modpack, mods, Java, easter eggs | Older versions of macOS |
| Windows 11 PC | Installing, Fabric 26.4.1, playing in a world, quitting | NeoForge, adding mods, Boost FPS |
| Fedora 45 in a virtual machine | The package, Fabric, NeoForge, mods, Boost FPS | A real graphics card, sound, the file chooser |

Minecraft before 1.19 is untested everywhere. If you have a Windows PC or a Fedora machine and half an hour, the [Windows list](docs/testing-windows.md) or the [Fedora list](docs/testing-fedora.md) says what to try, and there is a [form for what you found](https://github.com/mnetm1555/glint/issues/new?template=test-report.yml).

## Bugs, ideas and code

Bugs go in the Issues tab, under Bug report. If you'd like Glint to do something it doesn't, post it under Ideas in Discussions, where other people can vote for it. To change the code yourself, start with [Building Glint](docs/building.md).

---

[Changes](CHANGELOG.md) · [Terms of use](TERMS.md) · [Privacy](PRIVACY.md) · [Credits](CREDITS.md) · [MIT license](LICENSE) · [Licenses of the libraries inside](THIRD-PARTY-LICENSES.txt)

**Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.**
