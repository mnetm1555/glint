# Glint test list for Windows

You need 64-bit Windows 10 or 11 and about 2 GB of free space.

## Start it

Copy `glint-launcher-0.1.10-x64-Windows-Setup.exe` to the PC, double-click it and follow the steps.

Windows may show a blue "Windows protected your PC" screen, because the file isn't signed. If the copy came straight from your own Mac, "More info" and then "Run anyway" opens it. If your antivirus blocks it, don't turn the antivirus off. Add a screenshot of what it says to your report instead.

## Check these first

These five matter most. If one of them fails, stop and report it.

1. **Window:** Glint opens, the text is sharp, the icon shows in the taskbar, and the player turns when you drag it.
2. **Account:** click "Add account" and add an offline name.
3. **Play:** press "Install and Play" and say yes to Java. No black console window should appear, and Minecraft should reach the title screen.
4. **In a world:** make a single-player world and play for five minutes. Check the sound, the mouse, full screen, and whether it runs smoothly.
5. **After quitting:** Glint should come back and say "Play" again.

## Then these, if you have time

Pick any you like, in any order.

6. **Mods:** click the puzzle button, get Sodium and Mod Menu, and start the game. Mod Menu adds a Mods button to the title screen, and Sodium should be in its list.
7. **Add File:** in the same panel, "Add File" should open the Windows file chooser. Pick a Fabric mod you downloaded.
8. **NeoForge:** open the button left of Play, choose "Other Instance", pick 1.21.1 and NeoForge, press Create, then play.
9. **Modpack:** "Other Instance", then Modrinth. Get a small pack and play it.
10. **Settings:** move the memory slider, and check that "Open mods folder" opens File Explorer in the right folder.
11. **Delete:** delete an instance you made for testing. Its folder should be in the Recycle Bin.
12. **Easter eggs:** on the main screen, click the player 10 times quickly. You should hear a hiss and a boom. Then shake the mouse fast from side to side until the player pukes. Do that three times in a row and press Respawn on the death screen. Last, press ↑ ↑ ↓ ↓ ← → ← → B A.
13. **More FPS:** in a world, press F3 and note the FPS. Quit, turn on Boost FPS in Settings, press Add, and compare in the same spot. New instances have a Fast Mod box for the same mods.
14. **Mod choice (0.1.6):** make an instance, press Choose next to Fast Mod, untick two mods and press Create. Under Mods, Installed, those two should be missing.
15. **Accessibility (0.1.6):** open Settings, Accessibility, and turn both switches on. Panels should turn solid, and clicking the player 10 times should do nothing. If you play a world, check that Hide Lightning Flashes is on in Minecraft's accessibility settings.
16. **Player and heart (0.1.9):** press the ••• next to your name and choose Customize Player. Then press the heart and unlock a made-up code; it should say the code isn't right. If you were given a real code, try every background, and check that the version number stays easy to read.
17. **Installer (0.1.10):** run `glint-launcher-0.1.10-x64-Windows-Setup.exe`. Windows should ask for administrator rights. Glint should open at the end and be in the Start menu. Install it a second time while Glint is open; it should ask you to close it. Then remove it under Settings, Apps, Installed apps, and check that `%APPDATA%\Glint` is still there.
18. **Game files (0.1.10):** in Settings, press Game files and move them to another drive, such as D:. Start the game, then move them back with Use the Usual Folder.

Skip Microsoft sign-in, because the app ID it needs isn't set up yet.

## Send back

Fill in the [test report form](https://github.com/mnetm1555/glint/issues/new?template=test-report.yml). It asks for:

- Which numbers worked and which didn't, with a screenshot of anything that looks wrong.
- Your Windows version and graphics card.
- If Minecraft crashes, the file `game.log`. Press Windows+R and enter `%APPDATA%\Glint\logs` to find it. It can contain your player name and folder names.

## Remove

Remove Glint under Settings, Apps, Installed apps, or delete the plain `.exe` if you used that one. Worlds and downloads are in `%APPDATA%\Glint`. Delete that folder too if you don't want them.
