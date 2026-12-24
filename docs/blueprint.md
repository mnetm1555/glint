# Blueprint

![Blueprint: two windows on top of one shared core](images/blueprint.svg)

Glint 0.1.5 has 6,730 lines of Rust, tests included. The two windows only draw and pass on clicks. What a click does is decided in the shared half.

| Part | Lines | Job |
| --- | --: | --- |
| `src/core` | 2,254 | Versions, downloads, Java, loaders, mods, packs, accounts, starting the game |
| `src/ui` | 2,007 | The Mac window, in AppKit |
| `src/desktop` | 1,355 | The Windows and Fedora window, in egui |
| `src/skin.rs`, `src/eggs.rs` | 790 | Drawing the player, easter eggs |
| `src/jobs.rs` | 244 | Work in the background |
| `src/main.rs`, `src/cli.rs` | 80 | Start and command line |

## From Play to the title screen

```mermaid
sequenceDiagram
    participant W as Window
    participant J as Background job
    participant C as Core
    participant N as Servers
    participant G as Minecraft
    W->>J: Play
    J->>C: Is there a finished recipe?
    alt First start
        C->>N: Version, loader and Java lists
        C-->>W: Install Java?
        W-->>C: Yes
        C->>N: Up to 32 downloads at once
        C->>C: Check every file, then write the recipe
    else Later starts
        C->>C: Compare file sizes
    end
    C->>G: Start Java with the recipe
    G-->>J: Log says the title screen is loading
    J-->>W: Playing
```

The **recipe** is a small file with everything needed to start an instance: which Java, which jars, which arguments. Glint writes it last, so a recipe that exists means the install finished. An offline account can then start without asking a single server.

"Repair and update this instance" deletes the recipe. The next start checks the hash of every file, downloads what is damaged and picks up the newest mod loader.

## Downloads

1. The lists from Mojang, Fabric and NeoForge are merged. When two ask for the same library, the mod loader's version wins.
2. Eight threads check which files are already there and undamaged.
3. The missing ones are sorted by size, biggest first, so the last seconds aren't spent waiting for one large file.
4. Up to 32 threads download them, with up to four tries for each file.
5. Every file goes to a temporary name first. It gets its real name only when it matches the size and SHA-1 the server gave for it. Mojang gives both for every game file.

On the test Mac this installed 743 MB in 40 seconds.

A file list from the internet could also name a path like `../../something`. Glint refuses any path that would leave its own folder.

## Mod loaders

**Fabric** is a list of extra libraries and a different main class, so it only changes the recipe.

**NeoForge** has to patch Minecraft itself. Its official installer is a Java program with a window. Glint reads the installer's instructions and runs the same steps in the background, with the Java it already has. It remembers the patched files by hash, so this happens once per version.

## Mods

Modrinth is asked only for files that match both the Minecraft version and the loader. Release builds win over betas. Mods that need others are followed until nothing is missing, and Glint notes which file came from which project, so search results can show a tick.

Boost FPS keeps its own list of the files it added. Turning it off renames only those, and Fabric API stays because other mods may need it.

## The player

They are drawn on the processor, pixel by pixel, straight from a 64×64 skin. For each pixel the renderer works out which side of which box it hits and looks up the color there, so the same code gives the same player on all three systems, without a 3D engine.

The light matches the picture behind them: a low, warm sun over one shoulder and blue light from the sky. The easter eggs only change the pose, the paint or the number of boxes. When the creeper goes off, the body is cut into blocks two skin pixels wide, and each one flies, bounces and shrinks on its own.

## Sign-ins

A Microsoft sign-in would be stored in the macOS keychain, in the password store of the Linux desktop, or in a file that only the same Windows account can decrypt. The password is typed on Microsoft's page and never reaches Glint. This part hasn't been tested with a real account yet.

## Choices and their price

| Choice | Gained | Given up |
| --- | --- | --- |
| No web view | Small downloads, quick start | Two windows to maintain |
| AppKit on the Mac | Real macOS blur, controls and VoiceOver | About 2,000 lines that only the Mac uses |
| egui on Windows and Fedora | One window for both | Text had to be sharpened by hand for 1080p |
| Mojang's own Java | The right version every time | More disk space, and no ARM Linux |
| Modrinth only | One search that covers mods and packs | CurseForge packs can't be opened |

The measurements and the bugs found on the way are in the [research notes](research.md).
