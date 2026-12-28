# Changelog

## 1.1.1 (2026-12-28)

- Fixes the download size beside Install after a stopped install. It counted files that were set up on the drive but still blank as downloaded, so it showed too little.
- Says "Up to" when part of a mode is already there, because only the check at the start can tell exactly how much is left.
- Waits a moment and tries again if Windows is still holding the empty `cod26` folder when a download ends.
- The size shown during the sign-in leaves out modes that are already installed.

## 1.1 (2026-12-28)

- The game now goes in `Kronos BO7\cod25`. Version 1.0 put it in `BO7\cod25\cod25`.
- Moves an install from version 1.0 to the new folder without downloading it again, finished or stopped partway. Press Move at the top, or Install or Verify files.
- Removes the empty `cod26` folder that Steam's file lists make, once a download ends.
- Shows Black Ops 7 as installed at the top once it is. Version 1.0 looked for the game's exe in the wrong folder.
- Asks you to close the game before installing or verifying if it's still running. Version 1.0 didn't notice, because of the double `cod25` folder.
- Shows which folder to pick if the Kronos launcher asks for the game folder.

## 1.0 (2026-12-27)

First release.

- One exe with nothing to unzip.
- Installs Campaign, Multiplayer, Zombies and Warzone from Steam, with 14 extra game languages.
- Shows at the top if Call of Duty: Black Ops 7 is installed.
- Works with the regional versions of the game, including the Middle East and Japan, and downloads the one your account has.
- Verifies every file when you install something again or press Verify files, and repairs what's broken.
- Downloads everything you picked in one go, with one or two Steam sign-ins however many modes you pick.
- Shows a countdown if Steam limits sign-ins, then carries on by itself.
- Shows the download size, speed and time left, and how far it is when it checks files that are already there.
- Carries on where it left off after a stop, a lost connection or a restart.
- Works with approval in the Steam app, codes from the app and codes Steam emails.
- Checks the free space and that the account owns the game before the download starts.
- Counts a mode as installed only when all of its files finished downloading.
- Has an eye button on each mode that lists its depots and manifests, with a link to each depot on SteamDB.
- Has a Copy report button for getting help, with your username, folders and email taken out.
- Flashes the taskbar when it finishes, stops or needs you.
- Shows a link when a newer version is on GitHub.
- Is available in English, Spanish, French, Chinese (Simplified), Portuguese (Brazil), Russian and Arabic.
- Uses DepotDownloader 3.4.0, and checks before every run that the file is the official one.
- Opens every license and DepotDownloader's source code from the bottom of the page.
