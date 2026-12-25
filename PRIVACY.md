# Privacy

Glint has no account of its own, no ads and no tracking. It sends nothing to its author, crash reports included. If something breaks, the author only hears about it when you write.

## Servers it contacts

It does have to download the game from somewhere. These are the servers, and what they're for:

| Server | Why |
| --- | --- |
| `piston-meta.mojang.com`, `launchermeta.mojang.com`, `libraries.minecraft.net`, `resources.download.minecraft.net` and the addresses they give | Minecraft and Java |
| `meta.fabricmc.net` and the addresses it gives | Fabric |
| `maven.neoforged.net` | NeoForge |
| `api.modrinth.com`, `cdn.modrinth.com` | Mods, modpacks and their pictures. Modrinth receives what you type in the search box. |
| `login.microsoftonline.com`, `user.auth.xboxlive.com`, `xsts.auth.xboxlive.com`, `api.minecraftservices.com` | Microsoft sign-in, only if you use it. If you change your Minecraft skin, the picture goes to `api.minecraftservices.com` too. |
| `authserver.ely.by`, `skinsystem.ely.by`, `account.ely.by`, `authlib-injector.yushi.moe` | Ely.by sign-in, skins and the helper it needs, only if you use it |

Each of them sees your IP address, as any website does. A modpack can also have files on `github.com`, `raw.githubusercontent.com` or `gitlab.com`; Glint refuses any other address in a pack. Once Minecraft is running, the game and your mods contact servers of their own, and Glint has no say in that.

## What stays on your computer

Player names, settings, worlds, mods and downloads are in Glint's folder. The big files can also be in a folder you chose under Game files. The [guide](docs/guide.md#your-files) says where that is on each system.

A supporter code is checked on your computer and saved with your settings. Glint doesn't send it anywhere. A skin you choose for Glint is copied into its folder and stays there.

A Microsoft sign-in is kept in the macOS keychain, in the password store of your Linux desktop, or in a file encrypted for your Windows account. You type your password on Microsoft's page, so Glint never sees it. During a browser sign-in, Glint listens on a port that only your own computer can reach.

An Ely.by password is different: you type it into Glint. Glint sends it to Ely.by, forgets it, and keeps only the token in the same place as above.

`game.log` holds what Minecraft printed the last time it ran. It can contain your player name and the names of your folders, so read through it before you attach it to a bug report. Reports on GitHub can be read by anyone who can see the repository.

## Removing everything

Remove your accounts in Glint first, so a saved sign-in goes too. Then delete the app and its folder. Your worlds are in that folder; copy out the ones you want to keep.
