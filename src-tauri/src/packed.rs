use std::path::{Path, PathBuf};

use installer_core::tool;

pub static DEPOT_DOWNLOADER: &[u8] = include_bytes!("../../DepotDownloader/DepotDownloader.exe");

macro_rules! notices {
    ($($to:literal => $from:literal,)*) => {
        &[$(($to, include_bytes!(concat!("../../", $from)))),*]
    };
}

static NOTICES: &[(&str, &[u8])] = notices! {
    "README.txt" => "licenses/README.txt",
    "RUST-PACKAGES.txt" => "licenses/RUST-PACKAGES.txt",
    "MINGW-W64.txt" => "licenses/MINGW-W64.txt",
    "WEBVIEW2-LOADER.txt" => "licenses/WEBVIEW2-LOADER.txt",
    "DepotDownloader/LICENSE.txt" => "DepotDownloader/LICENSE",
    "DepotDownloader/SteamKit2.txt" => "DepotDownloader/licenses/SteamKit2.txt",
    "DepotDownloader/protobuf-net.txt" => "DepotDownloader/licenses/protobuf-net.txt",
    "DepotDownloader/QRCoder.txt" => "DepotDownloader/licenses/QRCoder.txt",
    "DepotDownloader/dotnet.txt" => "DepotDownloader/licenses/dotnet.txt",
    "DepotDownloader/dotnet-third-party.txt" => "DepotDownloader/licenses/dotnet-third-party.txt",
    "DepotDownloader/DepotDownloader-3.4.0-source.zip" => "DepotDownloader/source/DepotDownloader-3.4.0-source.zip",
    "DepotDownloader/SteamKit2-3.2.0-source.zip" => "DepotDownloader/source/SteamKit2-3.2.0-source.zip",
};

pub fn notices(home: &Path) -> std::io::Result<PathBuf> {
    let dir = home.join("licenses");
    for (name, data) in NOTICES {
        tool::place(&dir.join(name), data)?;
    }
    Ok(dir)
}

#[cfg(all(windows, target_env = "gnu"))]
pub fn loader(home: &Path) -> std::io::Result<()> {
    static DLL: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/target/cross/WebView2Loader.dll"));
    let p = home.join("WebView2Loader.dll");
    tool::place(&p, DLL)?;
    installer_core::sys::load(&p)
}
#[cfg(not(all(windows, target_env = "gnu")))]
pub fn loader(_: &Path) -> std::io::Result<()> {
    Ok(())
}
