fn main() {
    #[cfg(feature = "app")]
    {
        println!("cargo:rerun-if-changed=../DepotDownloader");
        println!("cargo:rerun-if-changed=../licenses");
        if !std::path::Path::new("../DepotDownloader/DepotDownloader.exe").is_file() {
            panic!("DepotDownloader.exe is missing. DepotDownloader/README.md says where to get it.");
        }
        let windows = tauri_build::WindowsAttributes::new().app_manifest(include_str!("app.manifest"));
        tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows)).expect("build");
    }
}
