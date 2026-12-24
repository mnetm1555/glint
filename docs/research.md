# Test notes

Everything here was measured or found on 24 and 25 December 2026. "The Mac" is an M1 with 8 GB of memory.

## Speed

| What | Time on the Mac |
| --- | --- |
| Opening Glint | about 0.25 to 0.4 s, slower the first time |
| First install of 26.4.1 with Fabric, 743 MB | 40 s |
| Play to title screen, Fabric 26.4.1 | 9 to 10 s |
| The same for NeoForge 1.21.1 with Just Enough Items | about 12 s |
| NeoForge 26.4.1 | 13 s |
| Rapid Optimization, a NeoForge 1.21.1 pack | about 17 s, including the end of its setup |

After you press Play, nearly all of that is Minecraft's own loading, which a launcher can't do much about. Two things were tried anyway.

Java can keep an archive of its own classes, so it doesn't have to prepare them on every start. Mojang's Java comes without one. Building it once during the install took a start from 9.7 to 9.3 seconds, and Glint now does this for Java 19 and later.

The second attempt was the same trick for Minecraft's classes, with `-XX:+AutoCreateSharedArchive`. Few of them ended up in the archive, later starts were no faster, and the first one became much slower. That was taken out again.

## Speed mods

Fast Mod and Boost FPS use Sodium, Lithium, FerriteCore, Entity Culling and ImmediatelyFast. The [guide](guide.md#fast-mod-and-boost-fps) says what each does. They were picked partly because all five had release builds for both 26.4.1 and 1.21.1, on Fabric and on NeoForge.

ModernFix, Krypton and More Culling had nothing for 26.4.1. C2ME and ScalableLux had only alpha builds, so they were left out too.

Both games reach the title screen with the five loaded. **The gain in FPS hasn't been measured yet.** It needs someone standing in the same spot of the same world with F3 open, once with the mods and once without.

## Bugs found on the way

### Downloads that damaged each other

Two downloads running at once could write into the same temporary file. It turned up while installing a modpack, where many files go into one folder. Each download now has a temporary file of its own, and one of the automatic tests downloads several files into one folder at the same time.

### Buttons that only worked on their text

In New Instance you could click the word "Modrinth" but not the tab around it. At first a near miss even closed the whole panel.

On macOS, a button of the radio or checkbox type accepts the mouse on only part of its area. The first check had pressed the buttons through the accessibility system, which skips that rule, so everything looked fine until a person used a mouse. Glint uses plain buttons now and tells VoiceOver separately what they are. The tabs, rows and blank spots were then clicked again one by one:

![Tabs, rows and blank spots clicked one by one](images/clicks.jpg)

### The late creeper

The hiss came too late. The first sound took 0.23 seconds to start, and almost all of that was the Mac waking its speakers; once they were awake it took 0.04. Glint plays a moment of silence on the fifth click, so they're ready by the tenth.

### Speed mods that never arrived

Making a second Fast Mod instance while the first was still downloading did nothing for the second one, without a word. Glint handled one instance at a time and dropped the other request. In 0.1.6 they run side by side. While testing that, another one turned up: the message "Speed mods are on" could open in the middle of New Instance and take a click meant for the sheet, or close the question about Java and leave the install waiting for an answer that never came. It now waits until nothing else is open.

### Escape on the Mac

With no text field in use, macOS didn't hand the Escape key to Glint's window, so it closed nothing. That went unnoticed until the keyboard was tested for 0.1.6.

### Soft text on a 1080p screen

On the Windows PC the text and buttons looked blurry, because letters could land between two pixels. Fitting them to the pixel grid helped a little. Drawing everything 25% larger in a maximized window helped more.

![Before and after at 1080p](images/text-1080p.png)

## Differences between systems

Mojang makes no Java for ARM Linux, so Glint for Fedora needs an Intel or AMD computer.

Fedora 45's plain `rpm` command refuses unsigned packages. `dnf install` accepts them, which is why the instructions use it.

Minecraft before 1.19 has parts that Mojang made only for Intel Macs. They go through Rosetta on Apple silicon, and nobody has tested that with Glint.

An attempt to run the Windows version in Wine, inside a Linux virtual machine on the Mac, ended with Wine crashing while it set itself up. The first real test had to wait for a real PC.

## What was tested how

There are 38 automatic tests, for version rules, downloads, packs, mods, accounts, accessibility and the easter eggs. The rest was done by using it:

- **Mac:** with real mouse input, and by starting the game.
- **Fedora 45:** in a virtual machine with a virtual screen. The package was installed there and Minecraft started from it.
- **Windows 11:** on a PC, by hand and over VNC.
