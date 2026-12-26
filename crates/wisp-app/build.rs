//! Embeds Windows application icon and file version metadata into `Wisp.exe`.

fn main() {
    println!("cargo:rerun-if-changed=../../assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        let icon_path = std::path::Path::new("../../assets/icon.ico");
        if icon_path.exists() {
            res.set_icon(icon_path.to_str().unwrap_or("../../assets/icon.ico"));
        }
        res.set("ProductName", "Wisp");
        res.set(
            "FileDescription",
            "Wisp — Featherlight Windows Hardware Monitor",
        );
        res.set("LegalCopyright", "Copyright (c) 2026 1gcat (MITNC-1.1)");
        res.set("OriginalFilename", "Wisp.exe");
        if let Err(err) = res.compile() {
            println!("cargo:warning=winresource metadata skipped: {err}");
        }
    }
}
