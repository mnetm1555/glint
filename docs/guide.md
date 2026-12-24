# Guide

How to use Glint, what it does with your files, and where its limits are.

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

![Fast Mod in New Instance, and Boost FPS asking first](images/fast-mod.jpg)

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

## When something goes wrong

| What you see | What to try |
| --- | --- |
| Minecraft closes right after starting | Click the message above the buttons to open the log. Turn off the mod you added last under Mods, Installed. |
| A file is damaged or missing | Settings, then "Repair and update this instance". It checks every file again and keeps your worlds. |
| A mod can't be downloaded | Open the link Glint shows, download the file there, and use Add File. |
| The game stutters or runs out of memory | Raise Memory in Settings. 2 GB is little for a modpack. |
| Your system blocks Glint | The files aren't signed with a paid certificate. The [front page](../README.md#download) says how to open them. |

If that doesn't help, open the Issues tab and fill in the bug form.
