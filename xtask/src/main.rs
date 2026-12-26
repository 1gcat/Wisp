//! Wisp build, packaging, manifest, and studio visual asset automation CLI (`cargo xtask`).

mod assets;

use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use sha2::{Digest as _, Sha256};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Architecture {
    X64,
    Arm64,
    All,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TargetArch {
    X64,
    Arm64,
}

impl TargetArch {
    fn triple(self) -> &'static str {
        match self {
            Self::X64 => "x86_64-pc-windows-msvc",
            Self::Arm64 => "aarch64-pc-windows-msvc",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::X64 => "x64",
            Self::Arm64 => "arm64",
        }
    }
}

fn expand_arches(arch: Architecture) -> Vec<TargetArch> {
    match arch {
        Architecture::X64 => vec![TargetArch::X64],
        Architecture::Arm64 => vec![TargetArch::Arm64],
        Architecture::All => vec![TargetArch::X64, TargetArch::Arm64],
    }
}

#[derive(Parser)]
#[command(name = "xtask", about = "Wisp build, packaging, and asset automation")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Generate brand PNG/ICO icons and Dark/Light studio promo images
    GenAssets,
    /// Build Windows Inno Setup installer(s)
    BuildInstaller {
        #[arg(short, long, value_enum, default_value_t = Architecture::X64)]
        arch: Architecture,
    },
    /// Build Windows portable ZIP archive(s)
    BuildPortable {
        #[arg(short, long, value_enum, default_value_t = Architecture::X64)]
        arch: Architecture,
    },
    /// Build both Installer and Portable packages
    BuildAll {
        #[arg(short, long, value_enum, default_value_t = Architecture::X64)]
        arch: Architecture,
    },
    /// Generate static latest.json update manifest from built release artifacts
    GenManifest {
        #[arg(long, default_value = ".")]
        dist: PathBuf,
        #[arg(long, default_value = "1gcat/Wisp")]
        repo: String,
    },
}

fn main() -> Result<()> {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .context("resolve repository root")?
        .to_path_buf();
    env::set_current_dir(&repo_root)?;

    let cli = Cli::parse();
    match cli.command {
        Commands::GenAssets => {
            println!("Generating Wisp brand assets and studio promo visuals...");
            assets::generate_all(&repo_root)?;
            println!("Done.");
        }
        Commands::BuildInstaller { arch } => {
            let version = read_workspace_version(&repo_root)?;
            for target in expand_arches(arch) {
                build_installer(&repo_root, &version, target)?;
            }
        }
        Commands::BuildPortable { arch } => {
            let version = read_workspace_version(&repo_root)?;
            for target in expand_arches(arch) {
                build_portable(&repo_root, &version, target)?;
            }
        }
        Commands::BuildAll { arch } => {
            let version = read_workspace_version(&repo_root)?;
            for target in expand_arches(arch) {
                build_installer(&repo_root, &version, target)?;
                build_portable(&repo_root, &version, target)?;
            }
        }
        Commands::GenManifest { dist, repo } => {
            let version = read_workspace_version(&repo_root)?;
            generate_manifest(&dist, &version, &repo)?;
        }
    }
    Ok(())
}

fn read_workspace_version(repo_root: &Path) -> Result<String> {
    let raw = fs::read_to_string(repo_root.join("Cargo.toml"))?;
    let doc: toml::Value = toml::from_str(&raw)?;
    doc.get("workspace")
        .and_then(|w| w.get("package"))
        .and_then(|p| p.get("version"))
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .context("read [workspace.package].version from Cargo.toml")
}

fn compile_wisp(target: TargetArch, portable: bool) -> Result<()> {
    let mut cmd = Command::new("cargo");
    cmd.args([
        "build",
        "--release",
        "-p",
        "wisp-app",
        "--target",
        target.triple(),
    ]);
    if portable {
        cmd.args(["--features", "portable"]);
    }
    let status = cmd.status().context("invoke cargo build")?;
    if !status.success() {
        bail!(
            "cargo build failed for {} (portable={portable})",
            target.triple()
        );
    }
    Ok(())
}

fn build_installer(repo_root: &Path, version: &str, target: TargetArch) -> Result<()> {
    println!(
        "Building Windows Installer ({}, v{version})...",
        target.label()
    );
    compile_wisp(target, false)?;

    let status = Command::new("iscc")
        .arg(format!("/DAppVersion={version}"))
        .arg(format!("/DTargetTriple={}", target.triple()))
        .arg(format!("/DArchLabel={}", target.label()))
        .arg(format!("/DRepoRoot={}", repo_root.display()))
        .arg(repo_root.join("installer").join("wisp.iss"))
        .status()
        .context("invoke Inno Setup compiler `iscc` (ensure Inno Setup 6 is on PATH)")?;

    if !status.success() {
        bail!("Inno Setup compilation failed");
    }
    Ok(())
}

fn build_portable(repo_root: &Path, version: &str, target: TargetArch) -> Result<()> {
    println!(
        "Building Windows Portable ZIP ({}, v{version})...",
        target.label()
    );
    compile_wisp(target, true)?;

    let exe_path = repo_root
        .join("target")
        .join(target.triple())
        .join("release")
        .join("Wisp.exe");
    let zip_name = format!("Wisp-{version}-windows-{}-portable.zip", target.label());
    let zip_path = repo_root.join(&zip_name);

    let file = File::create(&zip_path)?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let entries: &[(&Path, &str)] = &[
        (&exe_path, "Wisp.exe"),
        (&repo_root.join("LICENSE"), "LICENSE"),
        (&repo_root.join("README.md"), "README.md"),
        (&repo_root.join("README.zh-CN.md"), "README.zh-CN.md"),
    ];

    for (src, name) in entries {
        if !src.exists() {
            continue;
        }
        zip.start_file(*name, opts)?;
        let mut f = File::open(src)?;
        io::copy(&mut f, &mut zip)?;
    }
    zip.finish()?;
    println!("  ✓ Packed {}", zip_path.display());
    Ok(())
}

fn generate_manifest(dist_dir: &Path, version: &str, repo: &str) -> Result<()> {
    let tag = format!("v{version}");
    let candidates = [
        (
            "windows-x64-installer",
            format!("Wisp-{version}-windows-x64-setup.exe"),
        ),
        (
            "windows-arm64-installer",
            format!("Wisp-{version}-windows-arm64-setup.exe"),
        ),
        (
            "windows-x64-portable",
            format!("Wisp-{version}-windows-x64-portable.zip"),
        ),
        (
            "windows-arm64-portable",
            format!("Wisp-{version}-windows-arm64-portable.zip"),
        ),
    ];

    let mut assets_map = BTreeMap::new();
    for (key, name) in candidates {
        let path = dist_dir.join(&name);
        if !path.is_file() {
            continue;
        }
        let size = fs::metadata(&path)?.len();
        let sha256 = sha256_file(&path)?;
        assets_map.insert(
            key.to_string(),
            serde_json::json!({
                "name": name,
                "url": format!("https://github.com/{repo}/releases/download/{tag}/{name}"),
                "size": size,
                "sha256": sha256,
            }),
        );
    }

    let manifest = serde_json::json!({
        "schema_version": 1,
        "version": version,
        "tag_name": tag,
        "prerelease": version.contains('-'),
        "release_url": format!("https://github.com/{repo}/releases/tag/{tag}"),
        "notes": format!("## Wisp {tag}"),
        "assets": assets_map,
    });
    let out = dist_dir.join("latest.json");
    fs::write(&out, serde_json::to_string_pretty(&manifest)? + "\n")?;
    println!("  ✓ Wrote {}", out.display());
    Ok(())
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut f = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0_u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_architectures_accurately() {
        assert_eq!(expand_arches(Architecture::X64), vec![TargetArch::X64]);
        assert_eq!(expand_arches(Architecture::Arm64), vec![TargetArch::Arm64]);
        assert_eq!(
            expand_arches(Architecture::All),
            vec![TargetArch::X64, TargetArch::Arm64]
        );
    }
}
