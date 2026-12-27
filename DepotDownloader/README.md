# DepotDownloader

Kronos Installer runs DepotDownloader 3.4.0 by SteamRE to sign in to Steam and download the game. It is a separate program, used unmodified, and it is licensed under the GNU General Public License, version 2. The full text is in `LICENSE`.

- Project: https://github.com/SteamRE/DepotDownloader
- Release: https://github.com/SteamRE/DepotDownloader/releases/tag/DepotDownloader_3.4.0
- Source for this version: https://github.com/SteamRE/DepotDownloader/archive/refs/tags/DepotDownloader_3.4.0.zip

The program itself is not kept in this repository. To build the installer, download `DepotDownloader-windows-x64.zip` from the release page above and put `DepotDownloader.exe` in this folder. The installer only runs a file with this SHA-256:

`6281279efce8f1e20db9532a58e42382f81afb9e3827a8b965ffcb43fbe4531f`

`DepotDownloader.exe` contains these parts, with their licenses in the `licenses` folder:

- SteamKit2 3.2.0, LGPL-2.1: https://github.com/SteamRE/SteamKit
- protobuf-net 3.2.52, Apache-2.0: https://github.com/protobuf-net/protobuf-net
- QRCoder 1.6.0, MIT: https://github.com/Shane32/QRCoder
- .NET runtime, MIT: https://github.com/dotnet/runtime

The build packs `DepotDownloader.exe` into the installer together with `LICENSE`, the `licenses` folder and the source code for DepotDownloader 3.4.0 and SteamKit2 3.2.0 from the `source` folder. "Licenses and source code" in the app opens them. Keep them in any build you share, because the license asks for it.
