# Research and test notes

What was measured, tried and found while making Glint, on 24 December 2026. The Mac is an M1 with 8 GB of memory.

## Speed

| Step | Time on the M1 |
| --- | --- |
| Glint opens | about 0.25 to 0.4 s, slower the first time |
| First install of 26.4.1 with Fabric, 743 MB | 40 s |
| Play to title screen, Fabric 26.4.1 | 9 to 10 s |
| NeoForge 1.21.1 with Just Enough Items | about 12 s |
| NeoForge 26.4.1 | 13 s |
| Rapid Optimization pack, NeoForge 1.21.1 | about 17 s |

Nearly all the time after pressing Play is Minecraft's own loading. Two ideas were tried to shorten it:

- **Java's class archive.** Mojang's Java leaves it out. Building it once took a start from 9.7 to 9.3 seconds, so Glint does this for Java 19 and later.
- **An archive of Minecraft's own classes** (`-XX:+AutoCreateSharedArchive`). Few classes were stored, nothing got faster, and the first start became much slower. It was dropped.

## Speed mods

Boost FPS uses five mods. In December 2026 all five had release builds for 26.4.1 and 1.21.1, on Fabric and NeoForge.

| Mod | What it does |
| --- | --- |
| Sodium | Draws the world faster |
| Lithium | Makes the game's own work lighter, such as mobs and physics |
| FerriteCore | Uses less memory |
| Entity Culling | Skips drawing mobs and chests nobody can see |
| ImmediatelyFast | Speeds up drawing text, menus and items |

ModernFix, Krypton and More Culling had nothing for 26.4.1. C2ME and ScalableLux only had alpha builds. Both games reach the title screen with the five mods loaded. **The gain in FPS hasn't been measured yet.**

## Bugs worth knowing about

- **Damaged downloads.** Several downloads at once could write into each other's files. Each one now has its own temporary file, and a test covers it.
- **Buttons that only worked on their text.** On macOS, a button of the radio or checkbox type takes mouse clicks on only part of its area. Accessibility presses skip that check, so automated tests passed while real clicks failed. Glint uses plain buttons and tells VoiceOver what they are.
- **Late creeper sound.** The first sound took 0.23 seconds to start, almost all of it the Mac waking its speakers. Once awake it took 0.04. Glint now plays silence a few clicks earlier.
- **Soft text at 1080p.** Letters could sit between pixels. Fitting them to the pixel grid helped a little, and drawing everything 25% larger in a maximized window helped more.

![Before and after at 1080p](images/text-1080p.png)

## Platform notes

- **Linux:** Mojang makes no Java for ARM Linux, so only Intel and AMD computers work.
- **Fedora 45:** the plain `rpm` command refuses unsigned packages, while `dnf install` accepts them.
- **macOS:** Minecraft before 1.19 has Intel-only parts and runs through Rosetta. It hasn't been tested.
- **Wine under Apple's Intel emulation for Linux** crashes while setting itself up, so the Windows version could only be tested on a real PC.
- **Microsoft sign-in** only works for apps that Mojang has approved.

## How it was tested

- 31 automatic tests cover version rules, downloads, packs, mods, accounts and the easter eggs.
- The Mac app was tried with real mouse input.
- The Fedora package was installed in a virtual machine with a virtual screen, and Minecraft was started from it.
- The Windows app was tried on a Windows 11 PC by hand and over VNC.

![Tabs, rows and blank spots clicked one by one](images/clicks.jpg)
