# Kronos Installer

A small Windows app that downloads Call of Duty: Black Ops 7 from Steam in the version Kronos uses. Pick the modes and languages you want, sign in to Steam, and it installs, resumes or verifies the files.

You need to own Black Ops 7 on Steam. Battle.net and Xbox copies won't work. The depots won't download on an account that doesn't own it, and there is no support for copies obtained any other way. This app doesn't include any game files, and it doesn't include Kronos.

This project is not made, endorsed or supported by Valve, Steam or Activision. Use it at your own risk.

## Use it

You need 64-bit Windows 10 or 11.

1. Download `KronosInstaller.exe` from [Releases](https://github.com/TRESOP-Cloud/Kronos-Depots/releases/latest).
2. Open it. There is nothing else to unzip or install.
3. Pick your modes. Warzone is needed for Carry Forward. Pick a language only if you don't want English.
4. Type your Steam username and password and press Install. With the Steam app on your account, you can approve the sign-in there or type its code. Without it, Steam emails you a code.
5. Pick a folder on a drive with enough space. The game goes in `Kronos BO7\cod25` inside it.
6. When it's done, get `KronosLauncher.exe` from the Discord, put it in the folder you picked and open it to play. If it asks for the game folder, pick the `cod25` folder inside `Kronos BO7`.

The line at the top says if Black Ops 7 is installed. You can stop at any time and press Install later to carry on. It first checks everything that's already on the drive, which can take a while with a big mode. Picking something that's already installed, or pressing Verify files, checks every file and downloads the broken ones again.

Steam has regional versions of the game: one for most countries, one for the Middle East and one for Japan. Campaign, Multiplayer and Zombies each have one small depot that differs between them. The installer uses the one your account has, so a line in the output saying another one isn't available is normal. The standard Middle East and Japanese editions were also sold without depots 5092424, 5092425 and 5092426, so for those two the install carries on without them.

The eye on each mode shows the depots and manifests it downloads, with a button that opens each depot on SteamDB.

If something goes wrong, press Copy report above the output. It copies the error and the output without your username, folders, Windows name or email, so you can send it to someone who can help.

The app isn't signed, so Windows may show a warning the first time you open it.

## Check your download

Only download the installer from this project's GitHub page, https://github.com/TRESOP-Cloud/Kronos-Depots. A copy from anywhere else could be changed to steal your Steam password.

To check the file, open PowerShell in the folder it's in and run:

```
Get-FileHash .\KronosInstaller.exe
```

For version 1.1.1 the hash has to be exactly this:

```
D645CC9727BB81FE11589770D3B750F68DAE2E9F812FECDB0A7D60F1ADD74961
```

If it's different, delete the file and download it again from here.

## Coming from version 1.0

Version 1.0 put the game in `BO7\cod25\cod25`. When you open a newer version, it shows a Move button that moves everything to `Kronos BO7\cod25`, and Install and Verify files do the same first. The folder is only renamed, so nothing is downloaded again and a stopped download carries on. Close the game and the Kronos launcher before you move it.

If your launcher still points at the old folder, pick the new one there.

## When Steam limits sign-ins

Steam stops new sign-ins for a while after too many in a short time. The installer signs in once or twice for a whole install, however many modes you pick, to stay clear of that. If the limit still comes up, it shows a countdown, holds Install until it ends and then carries on by itself while the app is open. Steam doesn't say how long the limit lasts, so the countdown is an estimate, usually an hour or so.

## Where your password goes

The installer passes your password straight to DepotDownloader, the program that talks to Steam. It is never saved, never written to a log and never put on a command line. DepotDownloader keeps a sign-in token from Steam on your PC, so later downloads only need the username. You can remove its access under authorized devices in your Steam account.

## New versions

Each time it opens, the app asks GitHub once if this project has a newer release, and shows a link if there is one. It sends nothing about you or your PC beyond what any web request carries, like your IP address. It never downloads or installs an update by itself.

## Files it keeps

The app is one file. It keeps the rest in `%LOCALAPPDATA%\KronosInstaller`:

- its settings: the folder, username, sign-in method, language, picks and a Steam sign-in wait if there is one
- `DepotDownloader.exe`, unpacked the first time you press Install and checked before every run
- Microsoft's `WebView2Loader.dll` and the data for the app's window
- the licenses and source code, once you open them from the app

To remove the app, delete the exe and that folder. The game stays where you installed it.

## Build it

First add `DepotDownloader.exe` to the `DepotDownloader` folder, as described in `DepotDownloader/README.md`. The build packs it into the app.

On Windows, install Rust and the Visual Studio Build Tools with the C++ workload, then run:

```
cd src-tauri
cargo build --release
```

The app is `src-tauri\target\release\kronos-installer.exe`.

To build it on Linux, install Rust, the `x86_64-pc-windows-gnu` target and MinGW-w64, then run `sh cross/build.sh` in `src-tauri`.

`cargo test --no-default-features` runs the tests.

## Credits

- TRESOP - Call of Duty: Black Ops 7 Kronos Compatible Depot Installer
- Scrally - Depot Gathering & Original Scripts
- Conkeitime - Kronos Installer Icon
- Downloads run on [DepotDownloader](https://github.com/SteamRE/DepotDownloader) by SteamRE, a separate program under the GPL-2.0 license.
- The window is built with [Tauri](https://tauri.app).
- Licenses for everything included are in `licenses` and `DepotDownloader`, and "Licenses and source code" in the app opens them.
