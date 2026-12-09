use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const CURRENT_APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/anshcodes22/just-crack-it.io/releases/latest";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_name: String,
    pub release_notes: String,
    pub release_url: String,
    pub published_at: Option<String>,
    pub asset_name: Option<String>,
    pub asset_size_bytes: Option<u64>,
    pub download_url: Option<String>,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDownloadProgress {
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub percent: u8,
    pub stage: &'static str,
    pub message: String,
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Clone, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedSemver {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Option<String>,
}

fn parse_semver(raw: &str) -> Option<ParsedSemver> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    if trimmed.is_empty() {
        return None;
    }
    let without_build = trimmed.split('+').next().unwrap_or(trimmed);
    let (core, pre) = match without_build.split_once('-') {
        Some((c, p)) => (c, Some(p.trim().to_string()).filter(|s| !s.is_empty())),
        None => (without_build, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(ParsedSemver {
        major,
        minor,
        patch,
        pre,
    })
}

pub fn compare_semver(a: &str, b: &str) -> Option<Ordering> {
    let pa = parse_semver(a)?;
    let pb = parse_semver(b)?;
    let core_ord = (pa.major, pa.minor, pa.patch).cmp(&(pb.major, pb.minor, pb.patch));
    if core_ord != Ordering::Equal {
        return Some(core_ord);
    }
    match (&pa.pre, &pb.pre) {
        (None, None) => Some(Ordering::Equal),
        (None, Some(_)) => Some(Ordering::Greater),
        (Some(_), None) => Some(Ordering::Less),
        (Some(xa), Some(xb)) => Some(xa.cmp(xb)),
    }
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    compare_semver(candidate, current) == Some(Ordering::Greater)
}

pub fn is_trusted_github_url(url: &str) -> bool {
    let trimmed = url.trim();
    trimmed.starts_with("https://github.com/")
        || trimmed.starts_with("https://objects.githubusercontent.com/")
        || trimmed.starts_with("https://release-assets.githubusercontent.com/")
        || trimmed.starts_with("https://api.github.com/")
}

pub fn sanitize_asset_filename(name: &str) -> Option<String> {
    let file = Path::new(name.trim()).file_name()?.to_str()?.trim();
    if file.is_empty() || file == "." || file == ".." || file.contains(['/', '\\']) {
        return None;
    }
    Some(file.to_string())
}

pub fn parse_sha256_for_asset(sums_text: &str, asset_name: &str) -> Option<String> {
    let target = asset_name.trim();
    for raw_line in sums_text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(file_part) = parts.next() else {
            continue;
        };
        let normalized_file = file_part.trim_start_matches('*');
        if normalized_file.eq_ignore_ascii_case(target)
            && hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn select_platform_asset<'a>(
    assets: &'a [GitHubAsset],
    target_os: &str,
) -> Option<&'a GitHubAsset> {
    match target_os {
        "windows" => assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case("CrackIt-setup.exe"))
            .or_else(|| {
                assets.iter().find(|a| {
                    let lower = a.name.to_ascii_lowercase();
                    lower.ends_with(".exe") && !lower.contains("blockmap")
                })
            }),
        "linux" => assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case("CrackIt-amd64.deb"))
            .or_else(|| {
                assets.iter().find(|a| {
                    let lower = a.name.to_ascii_lowercase();
                    lower.ends_with(".deb") && lower.contains("amd64")
                })
            })
            .or_else(|| {
                assets
                    .iter()
                    .find(|a| a.name.to_ascii_lowercase().ends_with(".deb"))
            }),
        _ => None,
    }
}

pub async fn check_latest_release(
    client: &reqwest::Client,
    timeout: Duration,
) -> Result<UpdateInfo, String> {
    let resp = client
        .get(GITHUB_LATEST_RELEASE_API)
        .header("User-Agent", "CrackIt-App")
        .header("Accept", "application/vnd.github+json")
        .timeout(timeout)
        .send()
        .await
        .map_err(|e| format!("GitHub update check failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub update check HTTP {}", resp.status()));
    }

    let release: GitHubRelease = resp
        .json()
        .await
        .map_err(|e| format!("Invalid GitHub release JSON: {e}"))?;

    if release.draft || release.prerelease {
        return Ok(UpdateInfo {
            current_version: CURRENT_APP_VERSION.to_string(),
            latest_version: CURRENT_APP_VERSION.to_string(),
            update_available: false,
            release_name: release.name.unwrap_or_else(|| release.tag_name.clone()),
            release_notes: release.body.unwrap_or_default(),
            release_url: release.html_url,
            published_at: release.published_at,
            asset_name: None,
            asset_size_bytes: None,
            download_url: None,
            sha256: None,
        });
    }

    let latest_version = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    let update_available = is_newer_version(CURRENT_APP_VERSION, &latest_version);

    let chosen_asset = select_platform_asset(&release.assets, std::env::consts::OS);
    let mut expected_sha256 = None;
    if let Some(asset) = chosen_asset
        && let Some(sums_asset) = release
            .assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
        && is_trusted_github_url(&sums_asset.browser_download_url)
        && let Ok(sums_resp) = client
            .get(&sums_asset.browser_download_url)
            .header("User-Agent", "CrackIt-App")
            .timeout(timeout)
            .send()
            .await
        && sums_resp.status().is_success()
        && let Ok(sums_text) = sums_resp.text().await
    {
        expected_sha256 = parse_sha256_for_asset(&sums_text, &asset.name);
    }

    Ok(UpdateInfo {
        current_version: CURRENT_APP_VERSION.to_string(),
        latest_version: latest_version.clone(),
        update_available,
        release_name: release
            .name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("v{latest_version}")),
        release_notes: release.body.unwrap_or_default(),
        release_url: release.html_url,
        published_at: release.published_at,
        asset_name: chosen_asset.map(|a| a.name.clone()),
        asset_size_bytes: chosen_asset.map(|a| a.size),
        download_url: chosen_asset
            .map(|a| a.browser_download_url.clone())
            .filter(|u| is_trusted_github_url(u)),
        sha256: expected_sha256,
    })
}

pub async fn download_and_verify_update<F>(
    client: &reqwest::Client,
    info: &UpdateInfo,
    mut on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(UpdateDownloadProgress),
{
    let raw_url = info
        .download_url
        .as_deref()
        .ok_or_else(|| "No compatible installer asset found for this OS.".to_string())?;
    if !is_trusted_github_url(raw_url) {
        return Err("Untrusted update download URL blocked.".to_string());
    }
    let raw_name = info
        .asset_name
        .as_deref()
        .ok_or_else(|| "Missing update asset filename.".to_string())?;
    let safe_name = sanitize_asset_filename(raw_name)
        .ok_or_else(|| "Invalid update asset filename.".to_string())?;

    let updates_dir = std::env::temp_dir().join("crackit-updates");
    fs::create_dir_all(&updates_dir)
        .map_err(|e| format!("Failed creating update cache directory: {e}"))?;
    let dest_path = updates_dir.join(&safe_name);
    let part_path = updates_dir.join(format!("{safe_name}.part"));
    let _ = fs::remove_file(&part_path);

    on_progress(UpdateDownloadProgress {
        downloaded_bytes: 0,
        total_bytes: info.asset_size_bytes,
        percent: 0,
        stage: "downloading",
        message: format!("Downloading {safe_name}..."),
    });

    let resp = client
        .get(raw_url)
        .header("User-Agent", "CrackIt-App")
        .timeout(Duration::from_secs(300))
        .send()
        .await
        .map_err(|e| format!("Failed downloading update: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Update download returned HTTP {}", resp.status()));
    }

    let total_bytes = resp.content_length().or(info.asset_size_bytes);
    let mut file = File::create(&part_path)
        .map_err(|e| format!("Failed creating update file {}: {e}", part_path.display()))?;
    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut last_pct: u8 = 0;
    let mut stream = resp.bytes_stream();

    while let Some(chunk_res) = stream.next().await {
        let chunk = chunk_res.map_err(|e| {
            let _ = fs::remove_file(&part_path);
            format!("Update stream error: {e}")
        })?;
        file.write_all(&chunk).map_err(|e| {
            let _ = fs::remove_file(&part_path);
            format!("Failed writing update file: {e}")
        })?;
        hasher.update(&chunk);
        downloaded = downloaded.saturating_add(chunk.len() as u64);

        let pct = total_bytes
            .filter(|&t| t > 0)
            .map(|t| ((downloaded.saturating_mul(100)) / t).min(100) as u8)
            .unwrap_or(0);
        if pct >= last_pct.saturating_add(2) || Some(downloaded) == total_bytes {
            last_pct = pct;
            on_progress(UpdateDownloadProgress {
                downloaded_bytes: downloaded,
                total_bytes,
                percent: pct,
                stage: "downloading",
                message: format!("Downloading {safe_name} ({pct}%)..."),
            });
        }
    }
    file.flush()
        .map_err(|e| format!("Failed flushing update file: {e}"))?;
    drop(file);

    on_progress(UpdateDownloadProgress {
        downloaded_bytes: downloaded,
        total_bytes,
        percent: 100,
        stage: "verifying",
        message: "Verifying package integrity...".to_string(),
    });

    if let Some(expected) = info.sha256.as_deref() {
        let actual = format!("{:x}", hasher.finalize());
        if !actual.eq_ignore_ascii_case(expected) {
            let _ = fs::remove_file(&part_path);
            return Err(format!(
                "SHA-256 checksum mismatch for {safe_name} (expected {expected}, got {actual})."
            ));
        }
    }

    if dest_path.exists() {
        let _ = fs::remove_file(&dest_path);
    }
    fs::rename(&part_path, &dest_path)
        .map_err(|e| format!("Failed finalizing update file: {e}"))?;

    Ok(dest_path)
}

#[cfg(target_os = "windows")]
pub fn launch_installer(path: &Path) -> Result<(), String> {
    std::process::Command::new(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed starting installer {}: {e}", path.display()))
}

#[cfg(target_os = "linux")]
pub fn install_linux_deb(path: &Path) -> Result<bool, String> {
    // Prefer pkexec for in-place .deb upgrade; fall back to xdg-open if pkexec is unavailable.
    match std::process::Command::new("pkexec")
        .arg("dpkg")
        .arg("-i")
        .arg(path)
        .status()
    {
        Ok(status) if status.success() => {
            let _ = fs::remove_file(path);
            let _ = std::process::Command::new("terminal-host").spawn();
            Ok(true)
        }
        Ok(status) if status.code() == Some(126) || status.code() == Some(127) => Err(format!(
            "Update downloaded to {} — authorization cancelled. Install manually with: sudo dpkg -i \"{}\"",
            path.display(),
            path.display()
        )),
        Ok(status) => Err(format!(
            "Package install exited with status {status}. Install manually with: sudo dpkg -i \"{}\"",
            path.display()
        )),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            std::process::Command::new("xdg-open")
                .arg(path)
                .spawn()
                .map(|_| false)
                .map_err(|e| {
                    format!(
                        "Update downloaded to {}. Install with: sudo dpkg -i \"{}\" ({e})",
                        path.display(),
                        path.display()
                    )
                })
        }
        Err(err) => Err(format!("Failed launching pkexec installer: {err}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_tags_and_prereleases() {
        assert!(is_newer_version("2.0.2", "v2.0.3"));
        assert!(is_newer_version("2.0.2", "2.1.0"));
        assert!(is_newer_version("2.2.0", "v2.10.0"));
        assert!(is_newer_version("2.0.2-rc.1", "v2.0.2"));
        assert!(is_newer_version("2.0.2", "v2.0.3-beta.1"));

        assert!(!is_newer_version("2.0.2", "v2.0.2"));
        assert!(!is_newer_version("2.0.2", "v1.0.1"));
        assert!(!is_newer_version("2.0.2", "v2.0.2-rc.1"));
    }

    #[test]
    fn parses_sha256sums_lines_for_both_windows_and_linux() {
        let sums = concat!(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  CrackIt-setup.exe\r\n",
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb *CrackIt-amd64.deb\n"
        );
        assert_eq!(
            parse_sha256_for_asset(sums, "CrackIt-setup.exe").as_deref(),
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        );
        assert_eq!(
            parse_sha256_for_asset(sums, "CrackIt-amd64.deb").as_deref(),
            Some("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb")
        );
        assert_eq!(parse_sha256_for_asset(sums, "missing.exe"), None);
    }

    #[test]
    fn selects_expected_platform_assets_and_blocks_traversal() {
        let assets = vec![
            GitHubAsset {
                name: "CrackIt_2.0.3_x64-setup.exe.blockmap".into(),
                browser_download_url: "https://github.com/a/b/releases/download/v2.0.3/x.blockmap"
                    .into(),
                size: 100,
            },
            GitHubAsset {
                name: "CrackIt-setup.exe".into(),
                browser_download_url:
                    "https://github.com/a/b/releases/download/v2.0.3/CrackIt-setup.exe".into(),
                size: 2000,
            },
            GitHubAsset {
                name: "CrackIt-amd64.deb".into(),
                browser_download_url:
                    "https://github.com/a/b/releases/download/v2.0.3/CrackIt-amd64.deb".into(),
                size: 3000,
            },
        ];

        assert_eq!(
            select_platform_asset(&assets, "windows").map(|a| a.name.as_str()),
            Some("CrackIt-setup.exe")
        );
        assert_eq!(
            select_platform_asset(&assets, "linux").map(|a| a.name.as_str()),
            Some("CrackIt-amd64.deb")
        );
        assert_eq!(
            sanitize_asset_filename("../evil.exe"),
            Some("evil.exe".into())
        );
        assert_eq!(sanitize_asset_filename(".."), None);
        assert!(is_trusted_github_url(
            "https://github.com/anshcodes22/just-crack-it.io/releases/download/v2.0.3/CrackIt-setup.exe"
        ));
        assert!(!is_trusted_github_url(
            "https://evil.example.com/payload.exe"
        ));
    }
}
