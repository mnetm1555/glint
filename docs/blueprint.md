# Blueprint

![Blueprint: a Mac window and a Windows and Fedora window above one shared core](images/blueprint.svg)

Glint 0.1.10 is 8,710 lines of Rust, tests included. Half of that is shared by all three systems. The two windows draw things and pass on clicks, and the shared half decides what a click does.

| Part | Lines | Job |
| --- | --: | --- |
| `src/core` | 2,617 | Versions, downloads, Java, loaders, mods, packs, accounts, starting the game |
| `src/ui` | 2,249 | The Mac window, in AppKit |
| `src/desktop` | 1,548 | The Windows and Fedora window, in egui |
| `src/skin.rs`, `src/eggs.rs` | 790 | Drawing the player, easter eggs |
| `src/jobs.rs` | 333 | Work in the background |
| `src/access.rs` | 74 | Less motion, higher contrast |
| `src/main.rs`, `src/cli.rs` | 81 | Start and command line |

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

The recipe is a small file that says how to start one instance: which Java, which jars, which arguments. It's written last. If the power goes out halfway through an install there is no recipe, so the next press of Play goes through the files again and fetches what's missing.

Once a recipe exists, an offline account starts without asking a single server. Glint only compares file sizes at that point, because reading every file in full on each start would take time and rarely find anything. "Repair and update this instance" deletes the recipe, which forces the full check and also brings in the newest mod loader. Modpacks that ask for a particular NeoForge build keep it.

While the launcher is open and you haven't pressed anything yet, it reads the game's files once so that they're already in the computer's disk cache.

## Downloads

Mojang, Fabric and NeoForge each send a list of files. Glint merges them, and where two ask for the same library, the mod loader's version wins.

Eight threads then look at what's already on the disk. The missing files are sorted with the biggest first; otherwise the last few seconds are spent watching one large file arrive on its own. Up to 32 threads fetch them, and each file gets four tries.

A download is saved under a temporary name and only gets its real one once it matches the size and SHA-1 the server gave for it. Mojang gives both for every game file. On the M1 test Mac, 743 MB took 40 seconds this way.

File lists come from the internet, so one could contain a path like `../../something`. Any path that leads out of Glint's own folder is refused.

## Fabric and NeoForge

Fabric is easy. It's a list of extra libraries and a different class to start, so only the recipe changes.

NeoForge has to patch Minecraft itself, and its official installer is a Java program with a window. Glint reads the instructions packed inside that installer and runs the same steps in the background, using the Java it already has. The patched files are remembered by their hashes, so a second instance with the same version skips the work.

## Mods

Glint asks Modrinth only for files that fit both the Minecraft version and the loader, and it takes a release before a beta. If a mod needs another mod, that one is fetched too, and whatever it needs in turn. A note of which file came from which project is what puts the tick in the search results.

Boost FPS has a list of its own: the files it added, and the mods you unticked. When you turn it off, its files are renamed so the game skips them, except Fabric API, which other mods may be using. Untick a mod and turn it on again, and only the ticked ones come back. A copy you added yourself isn't on the list, so nothing happens to it.

## Drawing the player

There is no 3D engine. For every pixel, the processor works out which side of which box it lands on and looks up the color in a 64×64 skin. That is little enough work to do on the processor, and the player comes out the same on all three systems.

The light was matched to the valley behind: a low, warm sun over one shoulder, and blue from the sky on the other side.

Easter eggs change the pose, the paint or the number of boxes. For the creeper, the body is cut into blocks two skin pixels wide that fly, bounce and shrink separately.

## Accessibility

Two switches decide it, and the system can flip them too: Reduce Motion and Increase Contrast on a Mac, animation effects and contrast themes on Windows, and the matching GNOME settings on Fedora.

With less motion, the player stands still and the easter eggs never start. Before each start Glint also writes three lines into the instance's `options.txt`: `hideLightningFlashes:true`, `screenEffectScale:0.0` and `darknessEffectScale:0.0`. That happens only when the switch in Glint is on. A system setting alone doesn't change your game.

Higher contrast is done in one place per window, where colors are made. Every see-through white gets stronger there and every panel turns solid, so a new panel gets it for free.

## Sign-ins

Microsoft sign-in offers two ways in at once, and whichever finishes first counts. The button opens Microsoft's page in the browser, and Microsoft then sends the browser to a port on your own computer that only Glint is listening on. A secret made for that one attempt (PKCE) goes with it, so the answer is useless to any other program that might see it. The QR code and the short code use a second method, meant for signing in from another device: Glint asks Microsoft every few seconds whether someone has entered the code.

Ely.by speaks the protocol Mojang used before Microsoft accounts. Glint sends the name and password over an encrypted connection, keeps only the token that comes back, and starts Minecraft with `authlib-injector`, a helper that points the game at Ely.by's servers. Glint knows the SHA-256 of one version of that helper and checks it before every start.

Tokens are kept in the macOS keychain, in the Linux desktop's password store, or in a file only the same Windows account can decrypt. Neither kind of sign-in has been tried with a real account yet.

## Choices and what they cost

| Choice | Gained | Given up |
| --- | --- | --- |
| No web view | Small downloads, quick start | Two windows to maintain |
| AppKit on the Mac | Real macOS blur, controls and VoiceOver | About 2,000 lines that only the Mac uses |
| egui on Windows and Fedora | One window for both | Text had to be sharpened by hand for 1080p |
| Mojang's own Java | The version each Minecraft asks for | More disk space, and no ARM Linux |
| Modrinth only | One search for mods and packs | CurseForge packs can't be opened |

The measurements behind this are in the [test notes](research.md). Who made Glint, and how long it took, is in [How Glint was made](how-it-was-made.md).
