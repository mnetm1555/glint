# Guide

## First start

Press **Add account** at the top right and type a player name. Minecraft allows 3 to 16 letters, numbers and underscores. Then press **Install and Play**.

Glint asks before it installs Java, and it says how large the download is. After that the button counts up to 100% while Minecraft arrives. Press it again to stop; what has already been downloaded stays, so the next try picks up from there. When the game opens, Glint gets out of the way, and it comes back when you quit. If you'd rather keep it on screen, turn off "Hide while playing" in Settings. On Windows and Fedora the switch is called "Minimize while playing".

## Instances

The button left of Play shows your instances. The one with the tick is the one Play starts. **Other Instance**, at the bottom of that list, makes a new one in one of three ways.

**Custom** lets you pick a Minecraft version and a mod loader. Choosing a loader shortens the list to the versions it works with, which for NeoForge means 1.20.2 and later. Snapshots, betas and alphas are hidden until you tick them under Show. Leave the name empty and the instance is called after its version.

**Modrinth** searches modpacks. Only Fabric and NeoForge packs appear.

**Import** opens a `.mrpack` file. A pack built for Forge or Quilt is refused with a message, and packs from CurseForge use another format that Glint can't read.

Each instance in the list has a ••• button. It has one entry so far, Import Mods, which copies mod files into that instance even if another one is selected. The trash icon next to it asks first, then moves the whole instance, worlds included, to the Trash or Recycle Bin.

An instance can't change its Minecraft version or switch from Fabric to NeoForge. Make a second one instead.

## Mods

The puzzle button opens Mods. **Browse** starts with the most downloaded mods for your version and loader, up to 40 at a time, and narrows down as you type. A tick marks the ones you have.

Under **Installed**, the switch turns a mod off without deleting it. This is the quickest way to find out which mod is crashing the game: turn off half of them, start it, and halve again.

**Add File** is for mods you downloaded in the browser. Glint looks inside the file and refuses it if it was made for the other loader. It doesn't check the Minecraft version, though, so a mod for 1.20 will be accepted by a 26.4.1 instance and may stop the game from starting.

### Fast Mod and Boost FPS

These are the same five mods with two ways to get them: a box in New Instance, and a switch in Settings for the selected instance.

You don't have to take all five. In New Instance, press **Choose** next to the box; in Settings, the list opens when you turn the switch on. Untick what you don't want. Glint remembers the choice for each instance, so to change it later, turn Boost FPS off and on again.

![The Fast Mod box in New Instance, and the question Boost FPS asks first](images/fast-mod.jpg)

| Mod | What it does |
| --- | --- |
| Sodium | Draws the world faster |
| Lithium | Makes the game's own work lighter, such as mobs and physics |
| FerriteCore | Uses less memory |
| Entity Culling | Skips mobs and chests you can't see |
| ImmediatelyFast | Speeds up drawing text, menus and items |

Fabric instances also get Fabric API, because Entity Culling needs it. If you already have one of the five, Glint keeps your copy. Turning Boost FPS off disables only the files it added, and Fabric API stays, since your other mods may depend on it.

## Accessibility

Open Settings, then Accessibility.

**Reduce flashing and motion** turns off the easter eggs, which include a flashing creeper, and the player stands still. Minecraft gets three of its own settings changed each time you start it: lightning flashes are hidden, and the screen no longer warps from nausea, portals or darkness. While the switch is on, changing those three in the game lasts only until the next start. When you turn the switch off, they stay as they are, and you can set them in Minecraft under Options, Accessibility Settings.

Glint can't check mods, shaders or servers. Any of them can still flash.

**Higher contrast** makes text brighter and panels solid, with a line around them.

If your system already asks for less motion or more contrast, Glint follows it, and the page says so. On Windows and Fedora it looks once, when it opens.

On Windows and Fedora the Tab key moves between buttons, Enter presses them and Escape closes what's in front. On a Mac, Escape works too. For Tab, turn on Full Keyboard Access in the system settings. Buttons, tabs and switches have names for VoiceOver and other screen readers. Nobody who uses a screen reader every day has tried Glint yet, so if something is read out wrong, please report it.

## Memory

A new installation gives Minecraft a quarter of your computer's memory, but at least 2 GB and at most 4. The slider in Settings goes up to all the memory your computer has, but no further than 32 GB. Leave a few GB for the system and your other programs, or everything gets slow, Minecraft too. (Up to 0.1.9, the slider stopped at three quarters.) For a large modpack, 2 GB is not much.

## Java

Glint only uses Java from Mojang and ignores whatever else is installed. Every version of Minecraft says which Java it wants, so after a while you may have two or three in Glint's folder.

The question before a new one has three answers. "Don't ask again (install automatically)" can be taken back with a switch in Settings.

## Accounts

**Offline** needs only a name. It works in single-player and on servers that allow it, and you still have to own the game.

**Microsoft** needs a client ID, because Mojang lets only registered apps sign players in. For now that ID has to be your own:

1. In the [Azure portal](https://portal.azure.com), open App registrations and create one for personal Microsoft accounts.
2. Under Authentication, add the platform "Mobile and desktop applications" with the address `http://localhost`, and turn on "Allow public client flows".
3. Ask Mojang to approve the ID at <https://aka.ms/mce-reviewappid>. Until they do, signing in ends with an error message.
4. Press Add Microsoft Account in the accounts panel and paste the ID there. If you build Glint yourself, `GLINT_CLIENT_ID=your-id ./bundle.sh` puts it in for good.

![Adding a Microsoft account and an Ely.by account](images/login.jpg)

From then on, Add Microsoft Account shows two ways to sign in. The button opens your browser, and Glint notices by itself when you're done. Or scan the QR code with your phone, which is handy if you're already signed in there. You type your password on Microsoft's page, never in Glint. Nobody has tried this with a real account yet.

**Ely.by** is a separate account system with its own skins, run by neither Mojang nor Microsoft. Its accounts work in single-player and on servers that use Ely.by, and not on ordinary online servers such as Hypixel. You still need to own Minecraft. Sign in with your Ely.by email or name and password; if the account has two-factor sign-in, Glint asks for the code next. The password goes only to Ely.by and isn't saved. Glint also downloads a small helper, [authlib-injector](https://github.com/yushijinhun/authlib-injector), which lets Minecraft talk to Ely.by. Signing in with a real Ely.by account is untested too.

What Glint keeps from either sign-in is a token, stored in the macOS keychain, in GNOME Keyring or KWallet on Linux, or on Windows in a file that only your Windows account can decrypt.

## Your player

*New in 0.1.9.* The ••• button next to your name opens a menu, and Customize Player is in it.

**Skin in Minecraft** changes the skin other players see. It takes a Microsoft account that owns the game. Press Change Minecraft Skin and pick a PNG of 64 by 64 or 64 by 32 pixels. Glint sees from the file whether the arms are slim, and asks before it uploads the skin to Mojang. If the game is running, restart it to see the change. Nobody has tried this with a real account yet. Ely.by skins are changed on the Ely.by website.

**Skin in Glint**, **Sparkles** and, from 0.1.10, **Snow** only change the player on Glint's main screen, and need a supporter code.

### Getting a skin as a file

A skin is a small PNG picture that looks like a player folded flat. Both buttons, Choose and Change Minecraft Skin, ask for that file.

**The skin you wear now**

If you've signed in to Glint with a Microsoft or Ely.by account that has its own skin, Glint already has the file:

1. Open Glint's folder. [Your files](#your-files) says where it is on your system.
2. Go into `skins`. Each account's skin is a PNG named after the account's ID, a long row of letters and numbers.
3. Copy the file somewhere else and give the copy a name you'll recognize.

`own.png` in the same place is the skin you chose for Glint. Offline accounts have no file there, because Glint draws their outfit itself.

Without signing in, a "Minecraft skin downloader" website can find the skin of any Java Edition player by name. It only needs the player name. Never give such a site your password.

**A skin you make**

1. Open a skin editor, such as the one on The Skindex, and draw your skin. Pick wide arms (4 pixels) or slim arms (3 pixels) before you start.
2. Use the editor's own Download or Export button and save the skin as a PNG.
3. In Glint, open •••, Customize Player, and pick that file.

**If Glint says it isn't a skin**

- You may have saved the 3D preview instead of the skin. Right-clicking the preview often does that; use the Download button.
- The picture must be exactly 64 by 64 pixels, or 64 by 32 for old skins. Don't enlarge it, and don't take a screenshot of it.
- It has to be a PNG. Renaming a JPG to `.png` doesn't turn it into one.

If someone else made the skin, ask them before you share it as your own.

## Supporter code

![Backgrounds and Play button colors](images/supporter.jpg)

*New in 0.1.9.* The code is a thank-you for a donation. Donations aren't open yet; once they are, the code will be in the thank-you message and in the receipt email.

Press the heart, type or paste the code, and press Unlock. Capital letters, spaces and dashes don't matter. After that, the same window lets you pick a background and a color for the Play button. Seasonal changes its picture in December, March, June and September.

Glint checks the code on your own computer and saves it with your settings, so it also works offline. On another computer, type it in again.

## Your files

| System | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/Glint` |
| Windows | `%APPDATA%\Glint` |
| Linux | `~/.local/share/glint` |

Your first instance lives in `game` inside that folder, with its mods in a folder named after the version, such as `game/mods/26.4.1`. All later ones are in `instances`, each with a `saves` folder for its worlds once you've made one. Skins are in `skins`. The rest (`libraries`, `assets`, `java`, `versions`) is downloaded and can be downloaded again. "Open game folder" in Settings takes you to the selected instance.

To back up a world, copy its folder out of `saves` while Minecraft is closed.

### Another folder or drive

*New in 0.1.10.* Under Game files in Settings you can choose where Minecraft, worlds, mods and Java live. Settings, accounts and skins stay in the folder from the table.

1. Close Minecraft, open Settings and press Game files, then Choose Another Folder.
2. Pick an empty folder. If there are other files in it, Glint makes a folder called `Glint` inside.
3. Choose Move Files to take everything along. Start Empty There leaves your files where they are and begins with none in the new folder.

On another drive, Glint copies first and deletes the old files at the end, so the new drive needs enough space for all of them. The Play button shows how far it is. Pressing it stops the move, and everything stays in the old folder.

Use the Usual Folder brings the files back. If the folder is on a drive you've unplugged, Glint tells you and won't start the game until the drive is back or you pick another folder. If you picked a folder that already has Glint's files, for example after reinstalling Windows, Glint offers to use those.

Glint never reads or changes the official launcher's folder. Worlds you made there won't show up until you copy them over.

## Problems

| | |
| --- | --- |
| Minecraft closes right after starting | A message appears above the buttons. Click it to open the log. If you added a mod last, turn that one off first. |
| Something is damaged or missing | "Repair and update this instance" in Settings, then Play. Every file is checked, and your worlds aren't touched. |
| Glint stays minimized after the game, on Fedora | Wayland doesn't let a program bring back its own window. Click Glint in the dock. |
| macOS won't open Glint, or says it's damaged | Check that the file came from the [download list](../README.md#install). Then press Open Anyway in System Settings, Privacy & Security, or run `xattr -dr com.apple.quarantine /Applications/Glint.app` in Terminal. |
| Old Minecraft on a Mac | Versions before 1.19 need Rosetta, because Mojang only made them for Intel. They're untested. |
| NeoForge on the newest Minecraft | There may only be a beta. Glint takes it when there's no stable build, and Repair switches to the stable one later. |

Anything else belongs in the Issues tab.
