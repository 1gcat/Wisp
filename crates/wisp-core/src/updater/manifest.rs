//! Static `latest.json` update manifest schema, validation, and HTTPS fetching.

use std::collections::HashMap;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tracing::warn;
use url::Url;

use crate::paths::InstallKind;

use super::{InstallerAsset, ReleaseInfo};

/// Default static manifest endpoint hosted on GitHub Releases CDN (zero API rate-limit cost).
pub const DEFAULT_MANIFEST_URL: &str =
    "https://github.com/1gcat/Wisp/releases/latest/download/latest.json";

/// Supported update manifest schema version.
pub const MANIFEST_SCHEMA_VERSION: u32 = 1;

const MANIFEST_REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_RELEASE_NOTES_CHARS: usize = 1600;

/// Single release artifact entry inside `latest.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ManifestAsset {
    pub name: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

/// Static `latest.json` release manifest produced by `.github/workflows/release.yml` or `xtask`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpdateManifest {
    pub schema_version: u32,
    pub version: String,
    pub tag_name: String,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub published_at: Option<String>,
    pub release_url: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub assets: HashMap<String, ManifestAsset>,
}

/// Result of comparing a validated manifest against the running binary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestCheckOutcome {
    UpToDate,
    Available(Box<ReleaseInfo>),
}

/// Canonical Windows installer filename for a version + arch (`x64` / `arm64`).
#[must_use]
pub fn expected_windows_installer_name(version: &str, arch: &str) -> String {
    format!("Wisp-{version}-windows-{arch}-setup.exe")
}

/// Canonical Windows portable ZIP filename for a version + arch (`x64` / `arm64`).
#[must_use]
pub fn expected_windows_portable_name(version: &str, arch: &str) -> String {
    format!("Wisp-{version}-windows-{arch}-portable.zip")
}

pub(crate) fn is_allowed_url(raw: &str, allow_loopback_http: bool) -> bool {
    let Ok(parsed) = Url::parse(raw.trim()) else {
        return false;
    };
    match parsed.scheme() {
        "https" => parsed.host_str().is_some_and(|host| !host.is_empty()),
        "http" if allow_loopback_http => {
            matches!(parsed.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
        }
        _ => false,
    }
}

/// Validates and normalizes a 64-char hex SHA-256 string to lowercase.
#[must_use]
pub fn normalize_sha256_hex(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.len() == 64 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(trimmed.to_ascii_lowercase())
    } else {
        None
    }
}

/// Strips trailing artifact boilerplate sections and caps display length for the Settings panel.
#[must_use]
pub fn trim_release_notes(raw: &str) -> String {
    let cutoff = raw
        .find("## Artifacts")
        .or_else(|| raw.find("## 产物说明"))
        .unwrap_or(raw.len());
    let body = &raw[..cutoff];
    let mut cleaned_lines = Vec::new();
    let mut prev_blank = false;
    for line in body.lines() {
        let trimmed = line.trim_end();
        let is_blank = trimmed.trim().is_empty();
        if is_blank {
            if !prev_blank && !cleaned_lines.is_empty() {
                cleaned_lines.push("");
            }
        } else {
            cleaned_lines.push(trimmed);
        }
        prev_blank = is_blank;
    }
    let joined = cleaned_lines.join("\n").trim().to_string();
    if joined.chars().count() <= MAX_RELEASE_NOTES_CHARS {
        return joined;
    }
    let truncated: String = joined.chars().take(MAX_RELEASE_NOTES_CHARS).collect();
    format!("{}…", truncated.trim_end())
}

fn parse_semver(raw: &str) -> Result<semver::Version, String> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    semver::Version::parse(stripped).map_err(|err| format!("invalid semver `{raw}`: {err}"))
}

/// Evaluates a manifest using strict production HTTPS policy.
pub fn evaluate_manifest(
    manifest: &UpdateManifest,
    current_version: &str,
    install_kind: InstallKind,
    arch_label: Option<&str>,
) -> Result<ManifestCheckOutcome, String> {
    evaluate_manifest_with_url_policy(manifest, current_version, install_kind, arch_label, false)
}

pub(crate) fn evaluate_manifest_with_url_policy(
    manifest: &UpdateManifest,
    current_version: &str,
    install_kind: InstallKind,
    arch_label: Option<&str>,
    allow_loopback_http: bool,
) -> Result<ManifestCheckOutcome, String> {
    if manifest.schema_version != MANIFEST_SCHEMA_VERSION {
        return Err(format!(
            "unsupported manifest schema_version: {} (expected {})",
            manifest.schema_version, MANIFEST_SCHEMA_VERSION
        ));
    }

    let current = parse_semver(current_version)?;
    let latest = parse_semver(&manifest.version)?;
    if manifest.prerelease || !latest.pre.is_empty() || latest <= current {
        return Ok(ManifestCheckOutcome::UpToDate);
    }

    if !is_allowed_url(&manifest.release_url, allow_loopback_http) {
        return Err(format!(
            "manifest contains disallowed release_url: {}",
            manifest.release_url
        ));
    }

    let normalized_version = latest.to_string();
    let tag_name = if manifest.tag_name.trim().is_empty() {
        format!("v{normalized_version}")
    } else {
        manifest.tag_name.trim().to_string()
    };

    let installer_asset = if install_kind.supports_auto_install() {
        resolve_windows_installer_asset(
            manifest,
            &normalized_version,
            install_kind,
            arch_label,
            allow_loopback_http,
        )
    } else {
        None
    };

    let portable_download_url = if install_kind.is_portable() {
        resolve_portable_download_url(
            manifest,
            &normalized_version,
            install_kind,
            arch_label,
            allow_loopback_http,
        )
    } else {
        None
    };

    Ok(ManifestCheckOutcome::Available(Box::new(ReleaseInfo {
        version: normalized_version,
        tag_name,
        release_url: manifest.release_url.trim().to_string(),
        published_at: manifest
            .published_at
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        notes: trim_release_notes(&manifest.notes),
        installer_asset,
        portable_download_url,
    })))
}

fn resolve_windows_installer_asset(
    manifest: &UpdateManifest,
    normalized_version: &str,
    install_kind: InstallKind,
    arch_label: Option<&str>,
    allow_loopback_http: bool,
) -> Option<InstallerAsset> {
    let arch = arch_label?;
    let key = install_kind.asset_key(arch);
    let asset = manifest.assets.get(&key)?;
    let expected_name = expected_windows_installer_name(normalized_version, arch);
    if asset.name != expected_name {
        warn!(
            asset_key = %key,
            actual = %asset.name,
            expected = %expected_name,
            "installer asset filename mismatch; degrading to manual release link"
        );
        return None;
    }
    if asset.size == 0 {
        warn!(asset_key = %key, "installer asset size is zero; degrading");
        return None;
    }
    let sha256 = normalize_sha256_hex(&asset.sha256)?;
    if !is_allowed_url(&asset.url, allow_loopback_http) {
        warn!(asset_key = %key, url = %asset.url, "installer URL disallowed; degrading");
        return None;
    }
    Some(InstallerAsset {
        name: asset.name.clone(),
        download_url: asset.url.trim().to_string(),
        size: asset.size,
        sha256,
    })
}

fn resolve_portable_download_url(
    manifest: &UpdateManifest,
    normalized_version: &str,
    install_kind: InstallKind,
    arch_label: Option<&str>,
    allow_loopback_http: bool,
) -> Option<String> {
    let arch = arch_label?;
    let key = install_kind.asset_key(arch);
    let asset = manifest.assets.get(&key)?;
    let expected_name = expected_windows_portable_name(normalized_version, arch);
    if asset.name != expected_name || !is_allowed_url(&asset.url, allow_loopback_http) {
        return None;
    }
    Some(asset.url.trim().to_string())
}

/// Fetches and deserializes `UpdateManifest` from candidate endpoints in order.
pub async fn fetch_latest_manifest(
    client: &reqwest::Client,
    endpoints: &[String],
    current_version: &str,
) -> Result<UpdateManifest, String> {
    if endpoints.is_empty() {
        return Err("no update manifest endpoints configured".to_string());
    }
    let user_agent = format!("Wisp/{current_version}");
    let mut last_error = String::new();

    for endpoint in endpoints {
        let response = match client
            .get(endpoint)
            .header(reqwest::header::USER_AGENT, &user_agent)
            .header(reqwest::header::ACCEPT, "application/json")
            .timeout(MANIFEST_REQUEST_TIMEOUT)
            .send()
            .await
        {
            Ok(resp) => resp,
            Err(err) => {
                warn!(endpoint = %endpoint, error = %err, "manifest request failed");
                last_error = format!("network error: {err}");
                continue;
            }
        };

        let status = response.status();
        if !status.is_success() {
            warn!(endpoint = %endpoint, status = %status, "manifest HTTP error");
            last_error = format!("HTTP {}", status.as_u16());
            continue;
        }

        match response.json::<UpdateManifest>().await {
            Ok(manifest) => return Ok(manifest),
            Err(err) => {
                warn!(endpoint = %endpoint, error = %err, "manifest JSON parse failed");
                last_error = format!("invalid manifest JSON: {err}");
            }
        }
    }

    Err(last_error)
}
