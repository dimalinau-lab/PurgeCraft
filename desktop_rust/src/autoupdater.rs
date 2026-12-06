use std::fs::{self, File};
use std::io::{Read, Write};
use std::process::Command;
use std::sync::mpsc::Sender;
use serde::Deserialize;

use crate::i18n::{Language, t};

#[derive(Deserialize, Debug, Clone)]
pub struct GithubAsset {
    pub name: String,
    pub browser_download_url: String,
    pub size: u64,
}

#[derive(Deserialize, Debug, Clone)]
pub struct GithubRelease {
    pub tag_name: String,
    pub html_url: String,
    pub body: Option<String>,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub draft: bool,
    pub assets: Vec<GithubAsset>,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct UpdateInfo {
    pub version: String,
    pub tag_name: String,
    pub html_url: String,
    pub release_notes: String,
    pub download_url: String,
    pub asset_name: String,
    pub file_size: u64,
    pub sha256_url: Option<String>,
    pub is_prerelease: bool,
}

#[derive(Debug, Clone)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate,
    Available(UpdateInfo),
    Downloading { percent: f32, downloaded: u64, total: u64 },
    ReadyToRestart,
    Error(String),
}

/// Incremental pure-Rust SHA-256 (FIPS 180-4) hasher for verifying update binaries.
pub struct Sha256 {
    state: [u32; 8],
    bit_len: u64,
    buffer: [u8; 64],
    buf_len: usize,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];

    pub fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
                0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
            ],
            bit_len: 0,
            buffer: [0; 64],
            buf_len: 0,
        }
    }

    pub fn update(&mut self, data: &[u8]) {
        for &byte in data {
            self.buffer[self.buf_len] = byte;
            self.buf_len += 1;
            if self.buf_len == 64 {
                let block = self.buffer;
                self.compress(&block);
                self.bit_len += 512;
                self.buf_len = 0;
            }
        }
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for (i, &wi) in w.iter().enumerate() {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(Self::K[i])
                .wrapping_add(wi);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
        self.state[5] = self.state[5].wrapping_add(f);
        self.state[6] = self.state[6].wrapping_add(g);
        self.state[7] = self.state[7].wrapping_add(h);
    }

    pub fn finalize_hex(mut self) -> String {
        self.bit_len += (self.buf_len as u64) * 8;
        self.buffer[self.buf_len] = 0x80;
        self.buf_len += 1;

        if self.buf_len > 56 {
            while self.buf_len < 64 {
                self.buffer[self.buf_len] = 0;
                self.buf_len += 1;
            }
            let block = self.buffer;
            self.compress(&block);
            self.buf_len = 0;
        }
        while self.buf_len < 56 {
            self.buffer[self.buf_len] = 0;
            self.buf_len += 1;
        }
        self.buffer[56..64].copy_from_slice(&self.bit_len.to_be_bytes());
        let block = self.buffer;
        self.compress(&block);

        let mut out = String::with_capacity(64);
        for word in self.state {
            use std::fmt::Write;
            let _ = write!(&mut out, "{:08x}", word);
        }
        out
    }
}

pub fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize_hex()
}

pub fn parse_sha256sums(content: &str, asset_name: &str) -> Option<String> {
    let target = asset_name.trim().to_ascii_lowercase();
    for raw_line in content.lines() {
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let file = parts.next()?.trim_start_matches('*').to_ascii_lowercase();
        if hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) && file == target {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Cleanup leftover `.old` and `.download` files from previous updates.
pub fn cleanup_previous_update() {
    if let Ok(exe_path) = std::env::current_exe() {
        let old_exe = exe_path.with_extension("exe.old");
        if old_exe.exists() {
            let _ = fs::remove_file(old_exe);
        }
        let dl_exe = exe_path.with_extension("download");
        if dl_exe.exists() {
            let _ = fs::remove_file(dl_exe);
        }
    }
}

/// Compare SemVer-like version strings ("1.0.0" vs "1.0.1")
pub fn is_version_newer(current: &str, latest: &str) -> bool {
    let cur = current.trim_start_matches('v').trim();
    let lat = latest.trim_start_matches('v').trim();

    let cur_parts: Vec<u32> = cur.split('.').filter_map(|s| s.split('-').next().unwrap_or(s).parse().ok()).collect();
    let lat_parts: Vec<u32> = lat.split('.').filter_map(|s| s.split('-').next().unwrap_or(s).parse().ok()).collect();

    let max_len = std::cmp::max(cur_parts.len(), lat_parts.len());
    for i in 0..max_len {
        let c = cur_parts.get(i).copied().unwrap_or(0);
        let l = lat_parts.get(i).copied().unwrap_or(0);
        if l > c {
            return true;
        }
        if l < c {
            return false;
        }
    }
    false
}

/// Checks GitHub for the latest release in a background thread
pub fn check_for_updates_async(
    repo: String,
    current_version: String,
    check_beta: bool,
    lang: Language,
    tx: Sender<UpdateStatus>,
) {
    std::thread::spawn(move || {
        let _ = tx.send(UpdateStatus::Checking);
        match check_for_updates_sync(&repo, &current_version, check_beta, lang) {
            Ok(Some(info)) => {
                let _ = tx.send(UpdateStatus::Available(info));
            }
            Ok(None) => {
                let _ = tx.send(UpdateStatus::UpToDate);
            }
            Err(e) => {
                let _ = tx.send(UpdateStatus::Error(e));
            }
        }
    });
}

/// Synchronous check against GitHub Releases API
pub fn check_for_updates_sync(
    repo: &str,
    current_version: &str,
    check_beta: bool,
    lang: Language,
) -> Result<Option<UpdateInfo>, String> {
    let clean_repo = repo.trim().trim_matches('/');
    if clean_repo.is_empty() {
        return Err(t(lang, "Репозиторий GitHub не указан", "GitHub repository is not configured").to_string());
    }

    let release: GithubRelease = if check_beta {
        let url = format!("https://api.github.com/repos/{}/releases?per_page=10", clean_repo);
        let releases: Vec<GithubRelease> = ureq::get(&url)
            .set("User-Agent", &format!("PurgeCraft/{}", current_version))
            .set("Accept", "application/vnd.github+json")
            .timeout(std::time::Duration::from_secs(10))
            .call()
            .map_err(|e| format!("{}: {}", t(lang, "Ошибка сети при обращении к GitHub", "Network error querying GitHub"), e))?
            .into_json()
            .map_err(|e| format!("{}: {}", t(lang, "Не удалось разобрать ответ GitHub", "Failed to parse GitHub response"), e))?;

        match releases.into_iter().find(|r| !r.draft && is_version_newer(current_version, r.tag_name.trim_start_matches('v'))) {
            Some(r) => r,
            None => return Ok(None),
        }
    } else {
        let url = format!("https://api.github.com/repos/{}/releases/latest", clean_repo);
        let r: GithubRelease = ureq::get(&url)
            .set("User-Agent", &format!("PurgeCraft/{}", current_version))
            .set("Accept", "application/vnd.github+json")
            .timeout(std::time::Duration::from_secs(10))
            .call()
            .map_err(|e| format!("{}: {}", t(lang, "Ошибка сети при обращении к GitHub", "Network error querying GitHub"), e))?
            .into_json()
            .map_err(|e| format!("{}: {}", t(lang, "Не удалось разобрать ответ GitHub", "Failed to parse GitHub response"), e))?;

        let latest_tag = r.tag_name.trim_start_matches('v');
        if !is_version_newer(current_version, latest_tag) {
            return Ok(None);
        }
        r
    };

    let latest_tag = release.tag_name.trim_start_matches('v').to_string();
    let sha256_url = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
        .map(|a| a.browser_download_url.clone());

    let exe_asset = release
        .assets
        .iter()
        .find(|a| {
            let lower = a.name.to_lowercase();
            lower.ends_with(".exe") && !lower.contains("setup")
        })
        .or_else(|| release.assets.iter().find(|a| a.name.to_lowercase().ends_with(".exe")));

    if let Some(asset) = exe_asset {
        Ok(Some(UpdateInfo {
            version: latest_tag,
            tag_name: release.tag_name,
            html_url: release.html_url,
            release_notes: release
                .body
                .unwrap_or_else(|| t(lang, "Описание релиза отсутствует", "No release notes provided").to_string()),
            download_url: asset.browser_download_url.clone(),
            asset_name: asset.name.clone(),
            file_size: asset.size,
            sha256_url,
            is_prerelease: release.prerelease,
        }))
    } else {
        Err(format!(
            "{} {}",
            t(lang, "Не найден .exe для обновления в релизе", "No .exe update asset found in release"),
            release.tag_name
        ))
    }
}

/// Downloads, verifies SHA-256 (when SHA256SUMS.txt is published), and swaps the executable atomically.
pub fn download_and_apply_update_async(
    download_url: String,
    asset_name: String,
    sha256_url: Option<String>,
    lang: Language,
    tx: Sender<UpdateStatus>,
) {
    std::thread::spawn(move || {
        let result = (|| -> Result<(), String> {
            let current_exe = std::env::current_exe()
                .map_err(|e| format!("{}: {}", t(lang, "Не удалось определить путь к exe", "Failed to determine exe path"), e))?;
            let temp_exe = current_exe.with_extension("download");
            let old_exe = current_exe.with_extension("exe.old");

            let resp = ureq::get(&download_url)
                .set("User-Agent", "PurgeCraft-Updater")
                .timeout(std::time::Duration::from_secs(120))
                .call()
                .map_err(|e| format!("{}: {}", t(lang, "Ошибка загрузки обновления", "Update download error"), e))?;

            let total_size = resp
                .header("Content-Length")
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);

            let mut reader = resp.into_reader();
            let mut file = File::create(&temp_exe)
                .map_err(|e| format!("{}: {}", t(lang, "Не удалось создать временный файл", "Failed to create temporary file"), e))?;
            let mut buffer = [0u8; 16384];
            let mut downloaded: u64 = 0;
            let mut last_percent: f32 = 0.0;
            let mut hasher = Sha256::new();

            loop {
                let n = reader
                    .read(&mut buffer)
                    .map_err(|e| format!("{}: {}", t(lang, "Ошибка чтения потока", "Stream read error"), e))?;
                if n == 0 {
                    break;
                }
                hasher.update(&buffer[..n]);
                file.write_all(&buffer[..n])
                    .map_err(|e| format!("{}: {}", t(lang, "Ошибка записи файла", "File write error"), e))?;
                downloaded += n as u64;

                let percent = if total_size > 0 {
                    downloaded as f32 / total_size as f32
                } else {
                    0.0
                };

                if (percent - last_percent).abs() >= 0.02 || downloaded == total_size {
                    last_percent = percent;
                    let _ = tx.send(UpdateStatus::Downloading {
                        percent,
                        downloaded,
                        total: total_size,
                    });
                }
            }
            file.flush()
                .map_err(|e| format!("{}: {}", t(lang, "Ошибка сброса буфера на диск", "Disk flush error"), e))?;
            drop(file);

            // Verify SHA-256 against SHA256SUMS.txt if present in the release
            if let Some(sums_url) = sha256_url {
                let actual_hash = hasher.finalize_hex();
                let sums_resp = ureq::get(&sums_url)
                    .set("User-Agent", "PurgeCraft-Updater")
                    .timeout(std::time::Duration::from_secs(15))
                    .call()
                    .map_err(|e| {
                        let _ = fs::remove_file(&temp_exe);
                        format!(
                            "{}: {}",
                            t(lang, "Не удалось загрузить SHA256SUMS.txt", "Failed to download SHA256SUMS.txt"),
                            e
                        )
                    })?;
                let sums_text = sums_resp.into_string().map_err(|e| {
                    let _ = fs::remove_file(&temp_exe);
                    format!(
                        "{}: {}",
                        t(lang, "Не удалось загрузить SHA256SUMS.txt", "Failed to download SHA256SUMS.txt"),
                        e
                    )
                })?;

                if let Some(expected_hash) = parse_sha256sums(&sums_text, &asset_name) {
                    if !actual_hash.eq_ignore_ascii_case(&expected_hash) {
                        let _ = fs::remove_file(&temp_exe);
                        return Err(format!(
                            "{} ({} != {})",
                            t(lang, "Ошибка проверки SHA-256 обновления", "Update SHA-256 verification failed"),
                            &actual_hash[..12],
                            &expected_hash[..12]
                        ));
                    }
                } else {
                    let _ = fs::remove_file(&temp_exe);
                    return Err(format!(
                        "{}: {}",
                        t(lang, "Хэш файла не найден в SHA256SUMS.txt", "Asset hash missing from SHA256SUMS.txt"),
                        asset_name
                    ));
                }
            }

            if old_exe.exists() {
                let _ = fs::remove_file(&old_exe);
            }

            fs::rename(&current_exe, &old_exe).map_err(|e| {
                let _ = fs::remove_file(&temp_exe);
                format!("{}: {}", t(lang, "Не удалось переименовать текущий exe", "Failed to rename current exe"), e)
            })?;

            if let Err(e) = fs::rename(&temp_exe, &current_exe) {
                let _ = fs::rename(&old_exe, &current_exe);
                return Err(format!(
                    "{}: {}",
                    t(lang, "Ошибка установки нового exe (откат выполнен)", "Failed to install new exe (rolled back)"),
                    e
                ));
            }

            Ok(())
        })();

        match result {
            Ok(()) => {
                let _ = tx.send(UpdateStatus::ReadyToRestart);
            }
            Err(e) => {
                let _ = tx.send(UpdateStatus::Error(e));
            }
        }
    });
}

/// Spawns the updated executable and exits the current process
pub fn restart_app(lang: Language) -> Result<(), String> {
    let current_exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Command::new(&current_exe)
        .spawn()
        .map_err(|e| format!("{}: {}", t(lang, "Не удалось запустить обновленное приложение", "Failed to launch updated application"), e))?;
    std::process::exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_newer() {
        assert!(is_version_newer("1.0.0", "1.0.1"));
        assert!(is_version_newer("1.0.0", "1.1.0"));
        assert!(is_version_newer("1.0.0", "2.0.0"));
        assert!(is_version_newer("v1.0.0", "v1.0.1"));
        assert!(is_version_newer("1.0.0", "v1.0.1-beta"));
        assert!(!is_version_newer("1.0.1", "1.0.0"));
        assert!(!is_version_newer("1.0.0", "1.0.0"));
        assert!(!is_version_newer("1.2.0", "1.1.9"));
        assert!(is_version_newer("1.0.2", "1.0.10"));
        assert!(is_version_newer("1.0", "1.0.1"));
        assert!(!is_version_newer("2.0.0", "v1.9.9"));
    }

    #[test]
    fn test_sha256_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn test_parse_sha256sums() {
        let content = "\u{feff}0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  PurgeCraft.exe\n\
                       aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa *PurgeCraft.zip\n";
        assert_eq!(
            parse_sha256sums(content, "PurgeCraft.exe"),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string())
        );
        assert_eq!(
            parse_sha256sums(content, "purgecraft.zip"),
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_string())
        );
        assert_eq!(parse_sha256sums(content, "missing.exe"), None);
    }
}
