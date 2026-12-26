//! Embeds Windows application icon, Per-Monitor V2 DPI manifest, and version metadata into `Wisp.exe`.

#[cfg(windows)]
const DPI_MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2, PerMonitor</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>
"#;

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
        res.set_manifest(DPI_MANIFEST);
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
