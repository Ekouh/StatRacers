# StatRacers

Windows program for everyone who plays racing games. Fill in a driver's details, watch the **Info Card** and the **Trading Card** change while you type, and export them as PNG pictures or as a PDF for printing. Under **Games** you keep your statistics, records and vehicles of any racing game. It works without internet and without an account.

Created by Ekouh & Lily Yoshimi

## Start it

Double-click `StatRacers.exe`. You are running the new version when the **bottom left** corner says **v2.4.0**, beside *Credits* in orange. The first start of each version shows a short tutorial; *Skip* or `Esc` closes it.

Windows may say "Windows protected your PC", because the program is not signed. Choose *More info*, then *Run anyway*.

**Updates.** From 2.4.0 on, StatRacers updates itself: when a green light and *Version … - Update Ready* stand at the bottom left, click there. Your profiles, chosen look and window size carry over.

Coming from 2.3.2 or older? That version cannot do it yet. Either use the new `StatRacers.exe` as it is, or, one last time, close StatRacers, put `StatRacers-Updater.exe` beside the old one and start it: it replaces the old program and keeps it as `StatRacers.old.exe`.

Needs Windows 10 or 11 with Microsoft Edge WebView2. Windows 11 always has it; on a PC without it, StatRacers says so and offers Microsoft's download page.

## What is new in 2.4.0

- **Updates with one click:** *Update Ready* at the bottom left, or *Quick Update* in the window about the new version. StatRacers downloads it, checks it, and restarts with the same driver open.
- **A new version is noticed at every start.** Before, it was looked for only once a day.

New in 2.3.2:

- **Xbox on Windows 10:** linking failed there with the code 0x80072F7D. It works in a second way now.

New in 2.3.1:

- **The right Steam account:** StatRacers shows the Steam accounts of this PC to choose from. Before, a typed name could link a stranger with the same name. If one is linked already, it asks and changes it with one click.

New in 2.3.0:

- **Your accounts at the top left:** the logos of Steam, Garage 61 and Xbox under the StatRacers name. Click one to connect or manage it.
- **Each account belongs to one driver**, so nothing lands on the wrong card.
- **Import all racing games** brings everything an account has in one go. Later it brings only what is new.
- **A new game comes with its values.** One without any does not stay on the list.

Everything, also of older versions, is in [CHANGELOG.md](CHANGELOG.md).

## The nine driver statistics

Each goes from 0 to 100. Your games set those they say something about; you set the others, and you can take over any of them. A dash means that nothing is known yet. It never counts as 0.

| Statistic | What it says |
|---|---|
| Pace | How fast you are over clean race laps, compared with the others in the same cars and on the same track |
| Qualifying | How fast you are over a single lap, compared with the best of qualifying |
| Consistency | How alike your clean lap times are |
| Racecraft | What you make of a race: from where you start to where you finish |
| Overtaking | How often passing works when you try it |
| Defending | How often you keep your place when someone attacks |
| Cleanliness | How far you drive without contact, penalties and other incidents |
| Adaptability | How well you do across different tracks, cars, kinds of racing and weather |
| Endurance | How well your pace holds over long races and stints |

90 and more is Exceptional, 80 Excellent, 70 Very Good, 60 Good, 50 Average, 40 Below Average, 25 Poor, less is Very Poor.

## Updates and bug reports

**Updates.** At every start, never before the window is there, StatRacers asks GitHub whether there is a newer version. It sends nothing about you or your cards; GitHub sees the internet address of your PC, as with every web page. The switch is under *Credits* and in the window of *Help*, *Check for updates*. Without internet nothing is said, and StatRacers asks again a little later.

When there is one, *Version … - Update Ready* stands beside the version at the bottom left. Nothing is installed before you click it, or *Quick Update* in the window about the new version. Then StatRacers downloads `StatRacers.exe` from this repository, compares its size and SHA-256 with what GitHub says about it, puts it in the place of the old one and starts it with the same driver open. If your card is not saved, it asks first. The old program stays beside the new one as `StatRacers.old.exe`; only the last one is kept. If the download is damaged or cut off, nothing is changed, and if the new version does not start, the old one goes back to its place. No administrator rights are needed. In a folder that Windows protects, StatRacers says so, and one click opens the release page.

**Bug reports.** Click the version at the bottom left. Information about your PC is added only if you switch it on, and you see and can change every word of it. *Open on GitHub* opens your browser with the text filled in; nothing is sent before you press the button there. GitHub needs an account, and everyone can read the reports. *Copy report* works without one.

## Where things are

| What | Where |
|---|---|
| Driver profiles | Wherever you save them: plain `.txt` files that open in Notepad. Cards from every older version open too. Consistency, Overtaking and Adaptability come along on the new scale, the other statistics start empty, and the old numbers stay in the file. Where your games already set the statistics, they set the new ones at once. An older StatRacers opens new cards as well, shows those old numbers, and says that it skips the new ones |
| Your games | `Name.games.json` beside `Name.txt`. **Move, copy and send both together** |
| Names you explained to StatRacers | `%APPDATA%\StatRacers\learned.json`. Each game's page lists its own and can forget them |
| Chosen look, window size, print options, connections, tutorial and updates | `%APPDATA%\StatRacers` (`look.txt`, `window.txt`, `print.json`, `connections.json`, `program.json`, `drivers.json` with the names you drive under, `profiles.json` with where your drivers' files are, so that an account can belong to one of them). Delete a file to go back to the default |
| Keys of services you connect | In Windows' own Credential Manager, never in a file. *Sign out* on the page of the account deletes them |
| Temporary web files | `%LOCALAPPDATA%\StatRacers`. Safe to delete while StatRacers is closed |

A profile remembers *where* its pictures are. If a picture was moved, StatRacers also looks beside the profile, and otherwise says which one is missing.

## Linked accounts

Under the StatRacers name, at the top left, are the logos of Steam, Garage 61 and Xbox. Click one to connect it or to manage it.

| It looks like this | It means |
|---|---|
| Lit, with a green checkmark | Connected, and used for the driver on screen |
| Lit, with an empty ring | Connected, but used for another driver, or nobody has chosen one yet |
| With a red exclamation mark | Needs a new key, may be the account of someone else, or something else is wrong. Its page says what |
| With a gray dot | Connected, but the service could not be reached at the last try |
| Gray | Not linked |

For Steam, choose the account that is signed in on this PC. For another one, use the whole address or the number of its profile: a name alone can belong to someone else.

StatRacers never asks for a password. Each service gives you a key of your own, which Windows keeps. *Import all racing games* is on the page of each account and in the section *Games*.

| Account | What it gives | What it does not give |
|---|---|---|
| Steam | Your games, time played, achievements | Races, wins, lap times |
| Xbox, through OpenXBL | Your games, time played, achievements | Races, wins, lap times |
| Garage 61 | iRacing: iRating, Safety Rating, laps, time on track | Any other game, results of races |

PlayStation cannot be connected, because Sony offers no official way. For what no account gives there are screenshots, files and typing.

## Your games

1. *Driver* column, section **Games**, *Add a game*. 100 games are in the list, sorted into series such as Forza Horizon; any other can be added by name. A game that you have is marked and cannot be added twice.
2. Type what you know, or choose *Import values…*. Only the ways that work for that game are shown: screenshots, files of the game, a data file (CSV, JSON, XML), a linked account.
3. Check the values. Nothing is taken over before you say so. Uncertain ones are marked. If two sources disagree, both are shown side by side with their pictures, and you choose. If a name was not known, say what it means: StatRacers remembers it for this game.
4. **All games together** follows by itself: races, wins, distance and the like are added up, rates are worked out from the totals, records keep the best. Click a line to see which game and which picture each part comes from. From these totals StatRacers also sets those of the nine driver statistics that games say something about; *Use my numbers* gives you back your own.
5. *Show on the cards* puts up to nine of them on the Info Card, the Trading Card, or both. Each card has its own choice.

Screenshots are read on your PC. An AI is optional and off; it needs your own key, and StatRacers asks before every picture it sends.

**Printing:** *Export both sides* makes one PDF, front on page 1 and back on page 2, exactly 2.5 x 3.5 inches. Print it at 100% or "Actual size". Bleed, crop marks, Letter or A4 and both sides on one page are under *Print options…*.

## How the games are counted together

| Kind of statistic | What happens | Examples |
|---|---|---|
| Counts and distances | Added up, once per game. Of several pictures of one game only the newest state counts | Races, wins, podiums, laps, distance, time played, cars, drift distance |
| Rates | Worked out from the totals of the games that show both parts, never averaged | Win rate, podium rate |
| Records | The best one, with its game | Top speed, longest drift, longest jump |
| Everything each game counts its own way | Side by side, never added | Drift points, level, money, favorite car |

A value that was not found is a dash and counts nowhere; it is never 0. Uncertain values are left out until you have looked at them, and the page says so.

## Shortcuts

`Ctrl+N` new, `Ctrl+O` open, `Ctrl+S` save, `Ctrl+Shift+S` save as, `Ctrl+E` export, `Ctrl+Z` / `Ctrl+Y` undo and redo, `Ctrl+1` / `Ctrl+2` Info Card and Trading Card, `Ctrl+3` 2D/3D, `Ctrl+4` flip, `Ctrl+F` search traits, `F6` next part of the window, `Esc` close what is open.

## Is it safe? Check it yourself

This is the complete source of the program. What it does on a PC, and where to read it:

| What | Details | Where |
|---|---|---|
| Rights | Runs as a normal user, never asks for administrator rights, does not start with Windows | `assets/brand/StatRacers.manifest` |
| Internet | By itself only one thing: at every start it asks `api.github.com` for the list of StatRacers versions. It sends nothing but the name and version of the program, and you can switch it off. When you click *Update Ready* or *Quick Update*, it downloads the new `StatRacers.exe` from `github.com`, which leads to `githubusercontent.com`; every other address is refused. Everything else only after you connect it yourself: Garage 61, Steam, Xbox (through OpenXBL, a private company), or an AI for reading screenshots. Then it contacts just that service, when you click. Besides: links to web pages, opened in your browser when you click them, Microsoft's download page if WebView2 is missing, and pictures that a profile keeps on another computer, after a question | `src/online/`, `src/update.rs`, `src/shell/mod.rs`, `src/storage/mod.rs` |
| A second way | OpenXBL only accepts an encryption that Windows 10 does not have. Then a WebView2 that nobody sees asks in its place: the same address and the same key, no scripts, nothing else loaded, no redirects followed, neither key nor answer kept on the disk, only WebView2's own working files in `%LOCALAPPDATA%\StatRacers\WebView2-Services` | `src/online/second.rs` |
| Keys | Kept by Windows' Credential Manager, sent only to the service they belong to | `src/online/keys.rs`, `src/online/http.rs` |
| Files of games | Read only, only in the places the page names, only when you click. Never changed | `src/import/readers.rs` |
| Steam on this PC | The number and the shown name of the accounts that are signed in there, so that you can choose yours. The name used for signing in is not looked at | `src/storage/folders.rs` (`steam_users`) |
| Files | Writes only the profiles, pictures and PDFs you save, and the two folders named above. An update writes beside `StatRacers.exe`: the new program, and the old one as `StatRacers.old.exe` | `src/storage/mod.rs` (`write_safely`), `src/update.rs` |
| Registry | Never written. The program reads where Steam is installed, and for a bug report, if you switch that on, the version of Windows. The updater reads whether WebView2 is there | `src/storage/folders.rs`, `src/storage/pc.rs`, `updater/src/main.rs` |
| Other programs | Opens the Explorer for *Show in folder*, and your browser for a web page: only addresses that are written down in the program. After an update the new StatRacers is started | `src/shell/desktop.rs`, `src/update.rs`, `updater/src/main.rs` |
| Updates | The downloaded program has to have the size and the SHA-256 that GitHub names, and has to say that it is StatRacers in that version. This finds damaged and wrong files. It is no proof against somebody who could put files into this repository, because the program is not signed | `src/update.rs` (`check`), `src/online/github.rs` |
| `StatRacers-Updater.exe` | For StatRacers 2.3.2 and older, or for repairing by hand. Contains the finished `StatRacers.exe` and swaps it in; downloads nothing | `updater/src/update.rs` |

Everything the interface can ask the program to do is in one folder: `src/api`. WebView2, the part of Windows that draws the interface, is made and updated by Microsoft.

SHA-256 of the released version 2.4.0:

| File | SHA-256 |
|---|---|
| `StatRacers.exe` | `a1cdfef5b8fdc0ebee14bbdd288097c6d59825633247a4cf43e37b9edeb6a19a` |
| `StatRacers-Updater.exe` | `a3d55c24318326e60a1bbc086fe7e7f5eccb0bb8129cea17d05bb1036fabfc59` |

To see it for a file, run `Get-FileHash StatRacers.exe` in PowerShell.

## Build it yourself

1. Install [Rust](https://rustup.rs), version 1.101 or newer (`rustup update` brings an older one up to date). It also offers Microsoft's C++ Build Tools, which are needed.
2. Get the source: *Code*, then *Download ZIP*, and unpack it.
3. Double-click `build.bat`. It downloads the open source parts listed in `Cargo.lock` from [crates.io](https://crates.io), runs the tests, builds, and puts `StatRacers.exe` and `StatRacers-Updater.exe` beside itself. This takes a few minutes.

Your file will not have the same SHA-256 as the released one, because every build stores its time and an ID. Two builds on the same PC, in different folders, differed in exactly those 24 bytes. Another version of Microsoft's tools can change more.

## Credits

Trait symbols: icons made by Lorc, Delapouite, Caro Asercion, Skoll, Sbed and Andy Meneely, from [game-icons.net](https://game-icons.net), [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/), recolored and set on badges with shading ([which is whose](tools/licences/symbols.tsv)). Badges, statistic symbols and button icons were drawn for StatRacers. The trait names follow Motorsport Manager; their texts were written for StatRacers. Flags: [flag-icons](https://github.com/lipis/flag-icons) by Panayiotis Lipiridis, MIT. Built with Rust, Microsoft Edge WebView2 and the parts listed in [licences.txt](assets/licences/licences.txt). The same credits, with all licence texts, are in the program under *Credits*.

The names of games and companies belong to their owners. StatRacers is not connected with any of them. Valve, Steam, the Valve logo and the Steam logo are registered trademarks of Valve Corporation. Xbox is a trademark of Microsoft, PlayStation one of Sony Interactive Entertainment. The logos of Steam, Xbox and Garage 61 belong to their owners and only show which account is meant. OpenXBL is a private company and belongs to neither.

Card lettering: Pro Racing by Muhamad Yusron Billah, [Sronstudio](https://www.sronstudio.com). All rights reserved by the designer: please do not take the font from here for other work.
