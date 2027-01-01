# What has changed

Newest version first. How to update: from 2.4.0 on, click *Update Ready* at the bottom left of StatRacers. With 2.3.2 or older, close StatRacers, then start `StatRacers-Updater.exe`. Both keep your cards and settings, and the old program as `StatRacers.old.exe`.

## 2.4.0

**Updates with one click**
- When there is a newer version, a green light and *Version … - Update Ready* stand at the bottom left, beside your version. One click downloads it, checks it, puts it in place and restarts StatRacers with the same driver open. The sign says how far it is.
- The window about a new version has a *Quick Update* button that does the same, with a bar for the download. *Open the release page* is still there.
- You can go on with your card during the download. If it is not saved, StatRacers asks before it restarts. Choose *Cancel* to restart later.
- The download is compared with the size and SHA-256 on GitHub. If it is damaged or cut off, nothing is changed and you can try again. If the new version does not start, the old one goes back to its place.
- `StatRacers-Updater.exe` is no longer needed for this. It stays on the release page for 2.3.2 and older.

**Noticing a new version**
- Fixed: a new version could stay unnoticed for a day. StatRacers asked GitHub only once in 24 hours, so whoever had started it shortly before a release heard nothing at the next start. It now asks at every start.
- Without internet at the start, it asks again a little later. Before, it waited until the next day.
- The first time a new version is found, its window opens by itself, unless you are typing. After that a line tells you at each start, and the sign stays until you have updated.
- The orange dot at *Help* is gone; the sign takes its place.

## 2.3.2

- Fixed: Xbox could not be linked on Windows 10. StatRacers said "It could not be reached (0x80072F7D). Is this PC online?". OpenXBL only accepts a newer encryption that Windows 10 does not have. StatRacers now has a second way to connect that works there too.
- If a secure connection fails in both ways, the message says so instead of asking whether the PC is online.

## 2.3.1

**Linking Steam**
- Fixed: StatRacers could link a stranger's Steam account. Whoever typed their Steam name got the account that has this name in its web address, and that is often someone else. If that person hides their games, the import only said that Steam does not show them.
- StatRacers now shows the Steam accounts that are signed in on this PC. Choose yours, and only the key is left to paste.
- If it is not certain that the linked account is yours, StatRacers asks before it imports anything. One click changes to the right one. Your key stays.
- *Change account or key* on the Steam page changes to another Steam account at any time.

**Also**
- Import all racing games also asks about an account that has no driver yet, instead of leaving it out without a word.

## 2.3.0

**Linked accounts**
- Steam, Garage 61 and Xbox stand under the StatRacers name now, at the top left. A checkmark means: connected, and used for the driver on screen. Lit without a checkmark: connected, but used for another driver. Gray: not linked. Click a logo to manage the account.
- An account belongs to one driver. With a single driver StatRacers knows whose it is; with several it asks once. You can change the driver without connecting again. Nothing from an account ever goes to another driver.
- The accounts you connected before stay connected.

**Games**
- Import all racing games: brings every racing game an account knows something about, in one go. Do it again at any time: only what is new comes in, and nothing twice. It says what was added, what was left out and why.
- Before your first game, StatRacers offers once to link an account. You can always go on without one.
- A game you add comes with its values from your accounts. If they really have nothing, it is not added. If a service just does not answer, StatRacers says so and you can try again.
- A game that was just added and stays completely empty goes off the list again when you leave it. One click keeps it. Games you had before are never touched, and neither are games of your own.

**Also**
- The tutorial is no longer put off when a file takes long to open.

## 2.2.5

**Driver statistics**
- Nine new ones from 0 to 100, the same for every game: Pace, Qualifying, Consistency, Racecraft, Overtaking, Defending, Cleanliness, Adaptability and Endurance.
- Your games set those they say something about. A statistic that a game sets has no + and - any more, and you can take it over. A dash means that nothing is known yet.
- Older cards open as before. Consistency, Overtaking and Adaptability come along, the others start empty, and the old numbers stay in the file. Where your games were in charge, they set the new ones at once.

**Accounts and games**
- Linked Accounts: connect, refresh, sign out, and see which account is connected, all in one place. The account is remembered and not asked for with every game.
- Your games stand in the same categories as in the list for adding games.
- Each game says which screenshots help and how to take them, and which statistics it adds to.
- A game is only added when something was chosen.
- Remove All Game Connections, after a question. Your accounts stay connected.

**Cards**
- The glow can be placed on the card. Its place is saved and exported, and can be reset.
- New texts for the traits, and all chosen traits can be removed at once.

**Program**
- A short tutorial at the first start of each version, and under Help at any time.
- StatRacers tells you about new versions: at most once a day, or when you ask. It never replaces itself, and this can be switched off.
- Report a Bug: click the version at the bottom left. You see everything before it is shared.
- The footer: Credits in orange, the version beside it, Help on the right.
- Credits lead to the source code on GitHub, and to Ko-fi.

## 2.2.0

- One career out of all your games: races, wins, distance and more are added up, rates are worked out, records keep the best. Every number can be opened down to its game and its picture.
- Values from screenshots are checked by you before they count. Differing values are shown side by side.
- Xbox can be connected, through OpenXBL.
- The statistic Fitness became Drifting. (Since 2.2.5 there are nine others.)

## 2.1.0

- Games: statistics, records and vehicles of any racing game, typed, or read from screenshots, files of a game, tables, Garage 61 and Steam.
- Values from your games on both cards.
- Export both sides: one PDF for printing, 2.5 x 3.5 inches.

## 2.0.1

- Trait texts corrected.

## 2.0.0

- Completely rebuilt, with a new look. Cards from version 1 open as they were.
- Click the card or use the column beside it. Undo and redo.
- The Trading Card can be turned in 3D.
