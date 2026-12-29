# StatRacers

Windows program for sim racers. Fill in a driver's details, watch the **Info Card** and the **Trading Card** change while you type, and export them as PNG pictures. It works without internet and without an account.

Created and Developed by Lily Yoshimi & Ekouh

## Start it

Double-click `StatRacers.exe`. You are running the new version when the bottom right corner says **v2.0.1** and there are **New / Open / Save** buttons along the top.

Windows may say "Windows protected your PC", because the program is not signed. Choose *More info*, then *Run anyway*.

Coming from version 1? Either use the new `StatRacers.exe` as it is, or put `StatRacers-Updater.exe` beside the old one and start it: it replaces the old program and keeps it as `StatRacers.old.exe`. Your profiles, chosen look and window size carry over.

Needs Windows 10 or 11 with Microsoft Edge WebView2. Windows 11 always has it; on a PC without it, StatRacers says so and offers Microsoft's download page.

## Where things are

| What | Where |
|---|---|
| Driver profiles | Wherever you save them: plain `.txt` files that open in Notepad and in version 1 |
| Chosen look, window size | `%APPDATA%\StatRacers` (`look.txt`, `window.txt`). Delete a file to go back to the default |
| Temporary web files | `%LOCALAPPDATA%\StatRacers`. Safe to delete while StatRacers is closed |

A profile remembers *where* its pictures are. If a picture was moved, StatRacers also looks beside the profile, and otherwise says which one is missing.

## Shortcuts

`Ctrl+N` new, `Ctrl+O` open, `Ctrl+S` save, `Ctrl+Shift+S` save as, `Ctrl+E` export, `Ctrl+Z` / `Ctrl+Y` undo and redo, `Ctrl+1` / `Ctrl+2` Info Card and Trading Card, `Ctrl+3` 2D/3D, `Ctrl+4` flip, `Ctrl+F` search traits, `F6` next part of the window, `Esc` close what is open.

## Is it safe? Check it yourself

This is the complete source of the program. What it does on a PC, and where to read it:

| What | Details | Where |
|---|---|---|
| Rights | Runs as a normal user, never asks for administrator rights, does not start with Windows | `assets/brand/StatRacers.manifest` |
| Internet | The code never goes online. The only links: Microsoft's download page if WebView2 is missing, and pictures that a profile keeps on another computer, after a question | `src/shell/mod.rs`, `src/storage/mod.rs` |
| Files | Writes only the profiles and pictures you save, and the two folders named above | `src/storage/mod.rs` (`write_safely`) |
| Registry | The program does not touch it. The updater reads it, to see whether WebView2 is installed | `updater/src/main.rs` |
| Other programs | Opens the Explorer for *Show in folder*. The updater starts the new StatRacers | `src/shell/desktop.rs`, `updater/src/main.rs` |
| Updater | Contains the finished `StatRacers.exe` and swaps it in; downloads nothing | `updater/src/update.rs` |

Everything the interface can ask the program to do is in one file: `src/api.rs`. WebView2, the part of Windows that draws the interface, is made and updated by Microsoft.

SHA-256 of the released version 2.0.1:

| File | SHA-256 |
|---|---|
| `StatRacers.exe` | `619b45189559da371aba55f608f21e4ed4c7eecf1af3d07fc5a7b5ef9bb8146a` |
| `StatRacers-Updater.exe` | `cda736c111ce904f20f279fa6a03875c9aca971c31451313f0a71c9159b4a9d3` |

To see it for a file, run `Get-FileHash StatRacers.exe` in PowerShell.

## Build it yourself

1. Install [Rust](https://rustup.rs), version 1.101 or newer (`rustup update` brings an older one up to date). It also offers Microsoft's C++ Build Tools, which are needed.
2. Get the source: *Code*, then *Download ZIP*, and unpack it.
3. Double-click `build.bat`. It downloads the open source parts listed in `Cargo.lock` from [crates.io](https://crates.io), runs the tests, builds, and puts `StatRacers.exe` and `StatRacers-Updater.exe` beside itself. This takes a few minutes.

Your file will not have the same SHA-256 as the released one, because every build stores its time and an ID. Two builds on the same PC, in different folders, differed in exactly those 24 bytes. Another version of Microsoft's tools can change more.

## Credits

Trait symbols by the contributors of [game-icons.net](https://game-icons.net), [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/); badges, shading and statistic icons made for StatRacers. Flags: [flag-icons](https://github.com/lipis/flag-icons), MIT. The same credits are in the program under *Credits*.

Card lettering: Pro Racing by Muhamad Yusron Billah, [Sronstudio](https://www.sronstudio.com). All rights reserved by the designer: please do not take the font from here for other work.
