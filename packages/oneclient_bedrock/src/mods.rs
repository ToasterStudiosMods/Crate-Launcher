//! LeviLauncher modding ecosystem in pure Rust:
//! - Native mods (`mods/<folder>/manifest.json` & `.close` toggle, `.mcmod`/`.zip`/`.dll` import)
//! - LeviLamina Client Version DB (`LiteLDev/levilamina-client-version-db/v2/version-db.json`)
//! - **Lip v4** (`lip.toml`) & legacy **tooth.json** (v1–v3) package index (`levimc.org/api/v4/mods/index.json`)
//!   with GitHub mirror proxy support and `<instance>/.lip/state.json` persistence
//! - **CurseForge** Bedrock mod/addon/world search client.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use futures_util::io::AsyncReadExt;
use serde::{Deserialize, Serialize};

use crate::catalog::LEVI_GITHUB_MIRRORS;
use crate::{BedrockError, BedrockResult};

pub const LIP_INDEX_V4_URL: &str = "https://levimc.org/api/v4/mods/index.json";
pub const LEVILAMINA_VERSION_DB_URL: &str =
    "https://raw.githubusercontent.com/LiteLDev/levilamina-client-version-db/refs/heads/main/v2/version-db.json";
pub const CURSEFORGE_API_BASE: &str = "https://api.curseforge.com";
/// CurseForge Game ID for Minecraft Bedrock Edition (78022).
pub const CURSEFORGE_BEDROCK_GAME_ID: u32 = 78022;

// =============================================================================
// LeviLauncher `preload-native` / `.mcmod` Mod Manager (`internal/mods/mods.go`)
// =============================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct BedrockModManifest {
    pub name: String,
    pub entry: String,
    #[serde(default)]
    pub version: String,
    #[serde(rename = "type", default = "default_mod_type")]
    pub mod_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

fn default_mod_type() -> String {
    "preload-native".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BedrockModEntry {
    pub folder_name: String,
    pub path: PathBuf,
    pub enabled: bool,
    pub manifest: BedrockModManifest,
}

pub fn list_instance_mods(instance_dir: &Path) -> BedrockResult<Vec<BedrockModEntry>> {
    let mods_dir = instance_dir.join("mods");
    if !mods_dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut entries = Vec::new();
    for item in std::fs::read_dir(&mods_dir)? {
        let item = item?;
        let path = item.path();
        if !path.is_dir() {
            continue;
        }
        let enabled_manifest = path.join("manifest.json");
        let disabled_manifest = path.join("manifest.json.close");
        let (manifest_path, enabled) = if enabled_manifest.is_file() {
            (enabled_manifest, true)
        } else if disabled_manifest.is_file() {
            (disabled_manifest, false)
        } else {
            continue;
        };
        if let Ok(raw) = std::fs::read_to_string(&manifest_path) {
            let trimmed = raw.trim_start_matches('\u{feff}');
            if let Ok(manifest) = serde_json::from_str::<BedrockModManifest>(trimmed) {
                entries.push(BedrockModEntry {
                    folder_name: item.file_name().to_string_lossy().into_owned(),
                    path,
                    enabled,
                    manifest,
                });
            }
        }
    }
    entries.sort_by(|a, b| {
        a.manifest
            .name
            .to_lowercase()
            .cmp(&b.manifest.name.to_lowercase())
    });
    Ok(entries)
}

/// Toggles a Bedrock native mod by renaming `manifest.json` <-> `manifest.json.close`.
pub fn set_mod_enabled(instance_dir: &Path, folder_name: &str, enabled: bool) -> BedrockResult<()> {
    let dir = instance_dir.join("mods").join(folder_name);
    let active = dir.join("manifest.json");
    let closed = dir.join("manifest.json.close");
    if enabled && closed.is_file() && !active.exists() {
        std::fs::rename(&closed, &active)?;
    } else if !enabled && active.is_file() && !closed.exists() {
        std::fs::rename(&active, &closed)?;
    }
    Ok(())
}

pub fn remove_instance_mod(instance_dir: &Path, folder_name: &str) -> BedrockResult<()> {
    let dir = instance_dir.join("mods").join(folder_name);
    if dir.is_dir() {
        std::fs::remove_dir_all(&dir)?;
    }
    Ok(())
}

/// Imports a `.mcmod`, `.zip`, or bare `.dll` file into `<instance_dir>/mods/`.
pub async fn import_mod_file(instance_dir: &Path, src_file: &Path) -> BedrockResult<BedrockModEntry> {
    let ext = src_file
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let mods_dir = instance_dir.join("mods");
    tokio::fs::create_dir_all(&mods_dir).await?;

    if ext == "dll" {
        let stem = src_file
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("NativeMod");
        let folder_name = sanitize_filename::sanitize(stem);
        let dll_name = src_file
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("mod.dll")
            .to_string();
        let target_dir = mods_dir.join(&folder_name);
        tokio::fs::create_dir_all(&target_dir).await?;
        tokio::fs::copy(src_file, target_dir.join(&dll_name)).await?;

        let manifest = BedrockModManifest {
            name: stem.to_string(),
            entry: dll_name,
            version: "1.0.0".to_string(),
            mod_type: "preload-native".to_string(),
            author: None,
            description: Some("Imported bare DLL mod".to_string()),
        };
        tokio::fs::write(
            target_dir.join("manifest.json"),
            serde_json::to_string_pretty(&manifest)?,
        )
        .await?;
        return Ok(BedrockModEntry {
            folder_name,
            path: target_dir,
            enabled: true,
            manifest,
        });
    }

    // `.mcmod` or `.zip` archive with manifest.json validation
    #[allow(deprecated)]
    let reader = async_zip::tokio::read::fs::ZipFileReader::new(src_file)
        .await
        .map_err(|e| BedrockError::Zip(format!("opening mod archive: {e}")))?;

    let mut manifest_entry: Option<(usize, String)> = None;
    for (idx, entry) in reader.file().entries().iter().enumerate() {
        if let Ok(name) = entry.filename().as_str() {
            let norm = name.replace('\\', "/");
            if norm == "manifest.json" || norm.ends_with("/manifest.json") {
                let prefix = norm.strip_suffix("manifest.json").unwrap_or("").to_string();
                manifest_entry = Some((idx, prefix));
                break;
            }
        }
    }

    let (m_idx, prefix) = manifest_entry.ok_or_else(|| {
        BedrockError::InvalidFormat("mod archive does not contain manifest.json".into())
    })?;

    let manifest_bytes = read_zip_entry(&reader, m_idx).await?;
    let manifest: BedrockModManifest =
        serde_json::from_str(String::from_utf8_lossy(&manifest_bytes).trim_start_matches('\u{feff}'))?;

    if manifest.name.trim().is_empty()
        || manifest.entry.trim().is_empty()
        || manifest.mod_type.trim().is_empty()
    {
        return Err(BedrockError::InvalidFormat(
            "manifest.json requires non-empty name, entry, and type".into(),
        ));
    }

    let folder_name = sanitize_filename::sanitize(manifest.name.trim());
    let target_dir = mods_dir.join(&folder_name);
    tokio::fs::create_dir_all(&target_dir).await?;

    let count = reader.file().entries().len();
    for idx in 0..count {
        let raw = match reader.file().entries()[idx].filename().as_str() {
            Ok(s) => s.replace('\\', "/"),
            Err(_) => continue,
        };
        if raw.ends_with('/') {
            continue;
        }
        let rel = if prefix.is_empty() {
            raw.as_str()
        } else if let Some(s) = raw.strip_prefix(&prefix) {
            s
        } else {
            continue;
        };
        let Some(dst) = safe_join(&target_dir, rel) else {
            return Err(BedrockError::InvalidFormat(format!(
                "path traversal detected in mod archive: {raw}"
            )));
        };
        if let Some(parent) = dst.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let data = read_zip_entry(&reader, idx).await?;
        tokio::fs::write(&dst, &data).await?;
    }

    if !target_dir.join(&manifest.entry).is_file() {
        return Err(BedrockError::InvalidFormat(format!(
            "mod entry '{}' not found after extraction",
            manifest.entry
        )));
    }

    Ok(BedrockModEntry {
        folder_name,
        path: target_dir,
        enabled: true,
        manifest,
    })
}

// =============================================================================
// LeviLamina Client Version DB (`mcservice/levilamina.go`)
// =============================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LeviLaminaVersionDb {
    #[serde(default)]
    pub format_version: u32,
    #[serde(default)]
    pub versions: BTreeMap<String, Vec<String>>,
}

impl LeviLaminaVersionDb {
    pub async fn fetch() -> BedrockResult<Self> {
        let http = reqwest::Client::builder()
            .user_agent("OneClient-BedrockEngine/1.0")
            .build()
            .unwrap_or_default();
        for mirror in LEVI_GITHUB_MIRRORS {
            let url = format!("{mirror}{LEVILAMINA_VERSION_DB_URL}");
            if let Ok(resp) = http.get(&url).send().await {
                if resp.status().is_success() {
                    if let Ok(db) = resp.json::<Self>().await {
                        return Ok(db);
                    }
                }
            }
        }
        Err(BedrockError::InvalidFormat(
            "could not fetch LeviLamina version DB".into(),
        ))
    }

    pub fn versions_for_mc(&self, mc_version: &str) -> Vec<String> {
        self.versions.get(mc_version).cloned().unwrap_or_default()
    }
}

// =============================================================================
// Lip v4 (`lip.toml`) & Legacy `tooth.json` Package Manager (`internal/lip*`)
// =============================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LipCatalogIndex {
    #[serde(default)]
    pub mods: Vec<LipCatalogEntry>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LipCatalogEntry {
    pub id: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub side: Vec<String>,
    #[serde(default)]
    pub platform: Vec<String>,
}

/// Unified manifest supporting both Lip format 4 (`lip.toml`) and legacy `tooth.json` (v1–v3).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LipToothManifest {
    #[serde(default)]
    pub format: u32,
    #[serde(default, alias = "tooth")]
    pub id: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub info: Option<LipPackageInfo>,
    #[serde(default)]
    pub variants: Vec<LipVariant>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LipPackageInfo {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LipVariant {
    #[serde(default)]
    pub side: Option<String>,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub deps: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LipInstalledPackage {
    pub id: String,
    pub version: String,
    pub installed_at: String,
    #[serde(default)]
    pub files: Vec<String>,
}

/// Workspace lock/state file persisted at `<instanceDir>/.lip/state.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LipState {
    #[serde(default = "default_lip_state_format")]
    pub format: u32,
    #[serde(default)]
    pub packages: BTreeMap<String, LipInstalledPackage>,
}

fn default_lip_state_format() -> u32 {
    4
}

impl LipState {
    pub async fn load(instance_dir: &Path) -> Self {
        let p = instance_dir.join(".lip").join("state.json");
        if let Ok(raw) = tokio::fs::read_to_string(&p).await {
            if let Ok(s) = serde_json::from_str::<Self>(&raw) {
                return s;
            }
        }
        Self::default()
    }

    pub async fn save(&self, instance_dir: &Path) -> BedrockResult<()> {
        let dir = instance_dir.join(".lip");
        tokio::fs::create_dir_all(&dir).await?;
        tokio::fs::write(dir.join("state.json"), serde_json::to_string_pretty(self)?).await?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct LipClient {
    http: reqwest::Client,
    github_mirror: Option<String>,
}

impl Default for LipClient {
    fn default() -> Self {
        Self::new(None)
    }
}

impl LipClient {
    pub fn new(github_mirror: Option<String>) -> Self {
        let http = reqwest::Client::builder()
            .user_agent("OneClient-Lip/4.0")
            .build()
            .unwrap_or_default();
        Self {
            http,
            github_mirror,
        }
    }

    pub fn parse_manifest_toml(text: &str) -> BedrockResult<LipToothManifest> {
        Ok(toml::from_str(text)?)
    }

    pub fn parse_legacy_tooth_json(text: &str) -> BedrockResult<LipToothManifest> {
        Ok(serde_json::from_str(text)?)
    }

    pub async fn fetch_catalog(&self) -> BedrockResult<Vec<LipCatalogEntry>> {
        let index: LipCatalogIndex = self
            .http
            .get(LIP_INDEX_V4_URL)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(index.mods)
    }

    pub async fn search_catalog(&self, query: &str) -> BedrockResult<Vec<LipCatalogEntry>> {
        let q = query.trim().to_ascii_lowercase();
        let all = self.fetch_catalog().await?;
        if q.is_empty() {
            return Ok(all);
        }
        Ok(all
            .into_iter()
            .filter(|m| {
                m.id.to_ascii_lowercase().contains(&q)
                    || m.description.to_ascii_lowercase().contains(&q)
            })
            .collect())
    }

    pub async fn fetch_package_detail(&self, raw_id: &str) -> BedrockResult<serde_json::Value> {
        let clean = raw_id
            .split('#')
            .next()
            .unwrap_or(raw_id)
            .trim_start_matches("https://")
            .trim_start_matches("http://");
        let escaped = clean
            .split('/')
            .map(|seg| percent_encoding::utf8_percent_encode(seg, percent_encoding::NON_ALPHANUMERIC).to_string())
            .collect::<Vec<_>>()
            .join("/");
        let url = format!("https://levimc.org/api/v4/mods/{escaped}/index.json");
        Ok(self.http.get(&url).send().await?.error_for_status()?.json().await?)
    }

    pub fn resolve_github_url(&self, raw_url: &str) -> String {
        if let Some(mirror) = self.github_mirror.as_deref().filter(|m| !m.is_empty()) {
            let trimmed = mirror.trim_end_matches('/');
            if raw_url.starts_with("https://github.com/") {
                return format!("{trimmed}/{raw_url}");
            }
        }
        raw_url.to_string()
    }

    /// Fetches a Lip v4 package descriptor, downloads the best matching release archive
    /// (`.mcmod` / `.zip`), extracts it into `instance_dir`, and updates `<instance>/.lip/state.json`.
    pub async fn install_package(
        &self,
        instance_dir: &Path,
        mod_id: &str,
    ) -> BedrockResult<LipInstalledPackage> {
        let detail = self.fetch_package_detail(mod_id).await?;
        let versions = detail
            .get("versions")
            .and_then(|v| v.as_array())
            .ok_or_else(|| {
                BedrockError::InvalidFormat(format!("no versions listed for Lip package {mod_id}"))
            })?;
        let latest = versions.first().ok_or_else(|| {
            BedrockError::NotFound(format!("empty version list for Lip package {mod_id}"))
        })?;
        let ver_str = latest
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or("latest")
            .to_string();

        // Collect candidate asset URL from Lip v4 metadata or GitHub release fallback
        let mut download_url = latest
            .get("assets")
            .and_then(|a| a.as_array())
            .and_then(|arr| {
                arr.iter().find_map(|item| {
                    item.get("urls")
                        .and_then(|u| u.as_array())
                        .and_then(|u| u.first())
                        .and_then(|s| s.as_str())
                        .or_else(|| item.get("url").and_then(|s| s.as_str()))
                })
            })
            .map(str::to_string);

        if download_url.is_none() {
            let clean = mod_id
                .split('#')
                .next()
                .unwrap_or(mod_id)
                .trim_start_matches("https://");
            if clean.starts_with("github.com/") {
                download_url = Some(format!(
                    "https://{clean}/archive/refs/tags/v{ver_str}.zip"
                ));
            }
        }

        let mut installed_files = Vec::new();
        if let Some(raw_url) = download_url {
            let url = self.resolve_github_url(&raw_url);
            let resp = self.http.get(&url).send().await?.error_for_status()?;
            let bytes = resp.bytes().await?;
            let tmp_dir = instance_dir.join(".lip").join("downloads");
            tokio::fs::create_dir_all(&tmp_dir).await?;
            let tmp_file = tmp_dir.join(format!(
                "{}.zip",
                sanitize_filename::sanitize(mod_id)
            ));
            tokio::fs::write(&tmp_file, &bytes).await?;

            if let Ok(entry) = import_mod_file(instance_dir, &tmp_file).await {
                installed_files.push(format!("mods/{}", entry.folder_name));
            }
            let _ = tokio::fs::remove_file(&tmp_file).await;
        }

        let pkg = LipInstalledPackage {
            id: mod_id.to_string(),
            version: ver_str,
            installed_at: chrono::Utc::now().to_rfc3339(),
            files: installed_files,
        };
        let mut state = LipState::load(instance_dir).await;
        state.packages.insert(mod_id.to_string(), pkg.clone());
        state.save(instance_dir).await?;
        Ok(pkg)
    }
}

// =============================================================================
// CurseForge Bedrock Client (`internal/curseforge/client`)
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurseForgeModSummary {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub summary: String,
    pub download_count: u64,
    pub icon_url: Option<String>,
    pub website_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CurseForgeBedrockClient {
    http: reqwest::Client,
    api_key: String,
}

impl CurseForgeBedrockClient {
    pub fn new(api_key: impl Into<String>) -> Self {
        let http = reqwest::Client::builder()
            .user_agent("OneClient-BedrockEngine/1.0")
            .build()
            .unwrap_or_default();
        Self {
            http,
            api_key: api_key.into(),
        }
    }

    pub async fn search_mods(
        &self,
        query: &str,
        page_size: u32,
    ) -> BedrockResult<Vec<CurseForgeModSummary>> {
        if self.api_key.trim().is_empty() {
            return Err(BedrockError::InvalidFormat(
                "CurseForge API key not configured".into(),
            ));
        }
        let url = url::Url::parse_with_params(
            &format!("{CURSEFORGE_API_BASE}/v1/mods/search"),
            &[
                ("gameId", CURSEFORGE_BEDROCK_GAME_ID.to_string()),
                ("searchFilter", query.to_string()),
                ("pageSize", page_size.to_string()),
            ],
        )
        .map_err(|e| BedrockError::InvalidFormat(e.to_string()))?;

        let resp: serde_json::Value = self
            .http
            .get(url)
            .header("x-api-key", &self.api_key)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let mut out = Vec::new();
        if let Some(arr) = resp.get("data").and_then(|d| d.as_array()) {
            for item in arr {
                out.push(CurseForgeModSummary {
                    id: item.get("id").and_then(|v| v.as_u64()).unwrap_or(0),
                    name: item
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                    slug: item
                        .get("slug")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                    summary: item
                        .get("summary")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                    download_count: item
                        .get("downloadCount")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0),
                    icon_url: item
                        .get("logo")
                        .and_then(|l| l.get("thumbnailUrl"))
                        .and_then(|v| v.as_str())
                        .map(str::to_string),
                    website_url: item
                        .get("links")
                        .and_then(|l| l.get("websiteUrl"))
                        .and_then(|v| v.as_str())
                        .map(str::to_string),
                });
            }
        }
        Ok(out)
    }
}

#[allow(deprecated)]
async fn read_zip_entry(
    reader: &async_zip::tokio::read::fs::ZipFileReader,
    idx: usize,
) -> BedrockResult<Vec<u8>> {
    let mut r = reader
        .reader_with_entry(idx)
        .await
        .map_err(|e| BedrockError::Zip(e.to_string()))?;
    let mut buf = Vec::new();
    r.read_to_end(&mut buf).await?;
    Ok(buf)
}

fn safe_join(base: &Path, rel: &str) -> Option<PathBuf> {
    let mut out = base.to_path_buf();
    for comp in Path::new(rel).components() {
        match comp {
            std::path::Component::Normal(p) => out.push(p),
            std::path::Component::CurDir => {}
            _ => return None,
        }
    }
    Some(out)
}
