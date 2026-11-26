//! Prism Meta API (`https://meta.prismlauncher.org/v1/`) client, schemas,
//! `VersionFile`, Gradle specifiers, OS/arch rule evaluation, and `PrismVersion` ordering.
//!
//! Mirrors `launcher/meta/*`, `launcher/minecraft/OneSixVersionFormat.cpp`,
//! `launcher/minecraft/Library.cpp`, `launcher/minecraft/Rule.cpp`,
//! `launcher/minecraft/GradleSpecifier.h`, and `launcher/RuntimeContext.h`.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{PrismError, PrismResult};

pub const DEFAULT_META_URL: &str = "https://meta.prismlauncher.org/v1";

// =============================================================================
// Version comparison (MultiMC / Prism natural version ordering)
// =============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrismVersion {
    raw: String,
    sections: Vec<VersionToken>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum VersionToken {
    Numeric(u128),
    Alpha(String),
}

impl PrismVersion {
    pub fn parse(raw: &str) -> Self {
        let mut sections = Vec::new();
        let mut cur = String::new();
        let mut is_num: Option<bool> = None;

        for ch in raw.chars() {
            if !ch.is_ascii_alphanumeric() {
                if !cur.is_empty() {
                    Self::push_token(&mut sections, &cur, is_num.unwrap_or(false));
                    cur.clear();
                    is_num = None;
                }
                continue;
            }
            let d = ch.is_ascii_digit();
            if let Some(prev) = is_num {
                if prev != d {
                    Self::push_token(&mut sections, &cur, prev);
                    cur.clear();
                }
            }
            is_num = Some(d);
            cur.push(ch);
        }
        if !cur.is_empty() {
            Self::push_token(&mut sections, &cur, is_num.unwrap_or(false));
        }

        Self {
            raw: raw.to_string(),
            sections,
        }
    }

    fn push_token(out: &mut Vec<VersionToken>, s: &str, numeric: bool) {
        if numeric {
            if let Ok(n) = s.parse::<u128>() {
                out.push(VersionToken::Numeric(n));
                return;
            }
        }
        out.push(VersionToken::Alpha(s.to_ascii_lowercase()));
    }

    pub fn as_str(&self) -> &str {
        &self.raw
    }
}

impl Ord for PrismVersion {
    fn cmp(&self, other: &Self) -> Ordering {
        let len = self.sections.len().max(other.sections.len());
        for i in 0..len {
            let a = self.sections.get(i);
            let b = other.sections.get(i);
            let ord = match (a, b) {
                (Some(VersionToken::Numeric(x)), Some(VersionToken::Numeric(y))) => x.cmp(y),
                (Some(VersionToken::Alpha(x)), Some(VersionToken::Alpha(y))) => x.cmp(y),
                (Some(VersionToken::Numeric(_)), Some(VersionToken::Alpha(_))) => Ordering::Greater,
                (Some(VersionToken::Alpha(_)), Some(VersionToken::Numeric(_))) => Ordering::Less,
                (Some(VersionToken::Numeric(0)), None) => Ordering::Equal,
                (None, Some(VersionToken::Numeric(0))) => Ordering::Equal,
                (Some(_), None) => Ordering::Greater,
                (None, Some(_)) => Ordering::Less,
                (None, None) => Ordering::Equal,
            };
            if ord != Ordering::Equal {
                return ord;
            }
        }
        Ordering::Equal
    }
}

impl PartialOrd for PrismVersion {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

// =============================================================================
// Gradle Specifier: group:artifact:version[:classifier][@ext]
// =============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GradleSpecifier {
    pub group: String,
    pub artifact: String,
    pub version: String,
    pub classifier: Option<String>,
    pub extension: String,
}

impl GradleSpecifier {
    pub fn parse(spec: &str) -> Option<Self> {
        let (main, ext) = match spec.split_once('@') {
            Some((m, e)) => (m, e.to_string()),
            None => (spec, "jar".to_string()),
        };
        let parts: Vec<&str> = main.split(':').collect();
        if parts.len() < 3 || parts.len() > 4 {
            return None;
        }
        Some(Self {
            group: parts[0].to_string(),
            artifact: parts[1].to_string(),
            version: parts[2].to_string(),
            classifier: parts.get(3).filter(|c| !c.is_empty()).map(|s| s.to_string()),
            extension: ext,
        })
    }

    /// Key used by Prism `LaunchProfile` to deduplicate libraries (`group:artifact:classifier`).
    pub fn dedup_key(&self) -> String {
        match &self.classifier {
            Some(c) => format!("{}:{}:{}", self.group, self.artifact, c),
            None => format!("{}:{}", self.group, self.artifact),
        }
    }

    /// Relative Maven repository path (`group/path/artifact/version/artifact-version[-classifier].ext`).
    pub fn to_maven_path(&self) -> String {
        let group_path = self.group.replace('.', "/");
        let filename = match &self.classifier {
            Some(c) => format!("{}-{}-{}.{}", self.artifact, self.version, c, self.extension),
            None => format!("{}-{}.{}", self.artifact, self.version, self.extension),
        };
        format!("{}/{}/{}/{}", group_path, self.artifact, self.version, filename)
    }
}

// =============================================================================
// RuntimeContext & Rule evaluation (`RuntimeContext.h`, `Rule.cpp`)
// =============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeContext {
    /// `"windows"`, `"linux"`, or `"osx"`
    pub system: String,
    /// `"x86"`, `"x86_64"`, `"arm64"`, `"arm32"`
    pub arch: String,
    /// `"32"` or `"64"`
    pub arch_bits: String,
    pub os_version: String,
}

impl RuntimeContext {
    pub fn current() -> Self {
        let system = if cfg!(target_os = "windows") {
            "windows"
        } else if cfg!(target_os = "macos") {
            "osx"
        } else {
            "linux"
        };
        let (arch, arch_bits) = if cfg!(target_arch = "x86_64") {
            ("x86_64", "64")
        } else if cfg!(target_arch = "x86") {
            ("x86", "32")
        } else if cfg!(target_arch = "aarch64") {
            ("arm64", "64")
        } else if cfg!(target_arch = "arm") {
            ("arm32", "32")
        } else {
            (std::env::consts::ARCH, "64")
        };
        Self {
            system: system.to_string(),
            arch: arch.to_string(),
            arch_bits: arch_bits.to_string(),
            os_version: String::new(),
        }
    }

    /// Matches Prism's `RuntimeContext::classifierMatches` (`RuntimeContext.h:59-68`):
    /// matches `[os]-[arch]` exactly, or `[os]` if arch is `x86` or `x86_64`.
    pub fn os_matches(&self, os_name: &str) -> bool {
        let composite = format!("{}-{}", self.system, self.arch);
        if os_name == composite {
            return true;
        }
        if os_name == self.system && matches!(self.arch.as_str(), "x86" | "x86_64") {
            return true;
        }
        // Also allow macos alias for osx
        if self.system == "osx" && os_name == "macos" && matches!(self.arch.as_str(), "x86" | "x86_64") {
            return true;
        }
        false
    }

    pub fn native_classifier_keys(&self) -> Vec<String> {
        let mut keys = vec![format!("{}-{}", self.system, self.arch)];
        if matches!(self.arch.as_str(), "x86" | "x86_64") {
            keys.push(self.system.clone());
        }
        keys
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct OsRule {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Rule {
    pub action: String,
    #[serde(default)]
    pub os: Option<OsRule>,
}

impl Rule {
    pub fn applies(&self, ctx: &RuntimeContext) -> bool {
        let Some(os) = &self.os else {
            return true;
        };
        if let Some(name) = &os.name {
            if !ctx.os_matches(name) {
                return false;
            }
        }
        if let Some(ver_pattern) = &os.version {
            if !ctx.os_version.is_empty() {
                if let Ok(re) = regex::Regex::new(ver_pattern) {
                    if !re.is_match(&ctx.os_version) {
                        return false;
                    }
                }
            }
        }
        true
    }
}

pub fn rules_allow(rules: &[Rule], ctx: &RuntimeContext) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in rules {
        if rule.applies(ctx) {
            allowed = rule.action == "allow";
        }
    }
    allowed
}

// =============================================================================
// Prism Meta JSON Schemas
// =============================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct MetaIndex {
    #[serde(rename = "formatVersion", default)]
    pub format_version: u32,
    #[serde(default)]
    pub packages: Vec<MetaIndexPackage>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct MetaIndexPackage {
    pub uid: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct VersionRequirement {
    pub uid: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equals: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggests: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct MetaPackageIndex {
    #[serde(rename = "formatVersion", default)]
    pub format_version: u32,
    #[serde(default)]
    pub uid: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub versions: Vec<MetaVersionEntry>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct MetaVersionEntry {
    pub version: String,
    #[serde(rename = "releaseTime", default)]
    pub release_time: Option<String>,
    #[serde(rename = "type", default)]
    pub version_type: Option<String>,
    #[serde(default)]
    pub recommended: bool,
    #[serde(default)]
    pub volatile: bool,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub requires: Vec<VersionRequirement>,
    #[serde(default)]
    pub conflicts: Vec<VersionRequirement>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct DownloadInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha1: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct AssetIndexInfo {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha1: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(rename = "totalSize", default, skip_serializing_if = "Option::is_none")]
    pub total_size: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct LibraryDownloads {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact: Option<DownloadInfo>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub classifiers: BTreeMap<String, DownloadInfo>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExtractRules {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Library {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downloads: Option<LibraryDownloads>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub natives: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extract: Option<ExtractRules>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Rule>,
    #[serde(rename = "MMC-hint", default, skip_serializing_if = "Option::is_none")]
    pub mmc_hint: Option<String>,
    #[serde(
        rename = "MMC-absoluteUrl",
        alias = "MMC-absulute_url",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub mmc_absolute_url: Option<String>,
    #[serde(
        rename = "MMC-filename",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub mmc_filename: Option<String>,
    #[serde(
        rename = "MMC-displayname",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub mmc_displayname: Option<String>,
}

impl Library {
    pub fn is_active(&self, ctx: &RuntimeContext) -> bool {
        rules_allow(&self.rules, ctx)
    }

    pub fn is_native(&self) -> bool {
        !self.natives.is_empty()
    }

    pub fn is_local(&self) -> bool {
        self.mmc_hint.as_deref() == Some("local")
    }

    pub fn specifier(&self) -> Option<GradleSpecifier> {
        GradleSpecifier::parse(&self.name)
    }

    pub fn native_classifier(&self, ctx: &RuntimeContext) -> Option<String> {
        for key in ctx.native_classifier_keys() {
            if let Some(raw) = self.natives.get(&key) {
                return Some(raw.replace("${arch}", &ctx.arch_bits));
            }
        }
        None
    }

    /// Computes relative storage path and download URL for a non-native artifact.
    pub fn artifact_location(&self) -> Option<(String, Option<String>)> {
        if let Some(dl) = self.downloads.as_ref().and_then(|d| d.artifact.as_ref()) {
            let rel = dl
                .path
                .clone()
                .or_else(|| self.specifier().map(|s| s.to_maven_path()))?;
            let url = dl.url.clone().or_else(|| self.mmc_absolute_url.clone());
            return Some((rel, url));
        }
        let spec = self.specifier()?;
        let rel = spec.to_maven_path();
        if self.is_local() {
            return Some((
                self.mmc_filename.clone().unwrap_or(rel),
                None,
            ));
        }
        let url = self.mmc_absolute_url.clone().or_else(|| {
            let base = self
                .url
                .as_deref()
                .unwrap_or("https://libraries.minecraft.net/");
            let trimmed = base.trim_end_matches('/');
            Some(format!("{trimmed}/{rel}"))
        });
        Some((rel, url))
    }

    /// Computes relative storage path and download URL for a native classifier.
    pub fn native_location(&self, ctx: &RuntimeContext) -> Option<(String, Option<String>)> {
        let classifier = self.native_classifier(ctx)?;
        if let Some(dl) = self
            .downloads
            .as_ref()
            .and_then(|d| d.classifiers.get(&classifier))
        {
            let rel = dl.path.clone().or_else(|| {
                let mut spec = self.specifier()?;
                spec.classifier = Some(classifier.clone());
                Some(spec.to_maven_path())
            })?;
            return Some((rel, dl.url.clone()));
        }
        let mut spec = self.specifier()?;
        spec.classifier = Some(classifier);
        let rel = spec.to_maven_path();
        let base = self
            .url
            .as_deref()
            .unwrap_or("https://libraries.minecraft.net/");
        let url = format!("{}/{}", base.trim_end_matches('/'), rel);
        Some((rel, Some(url)))
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct JavaAgent {
    #[serde(flatten)]
    pub library: Library,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub argument: Option<String>,
}

/// Complete Prism `VersionFile` JSON (used both by Prism Meta and `<instance>/patches/*.json`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct VersionFile {
    #[serde(rename = "formatVersion", default)]
    pub format_version: u32,
    #[serde(default, alias = "fileId")]
    pub uid: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<i32>,
    #[serde(default)]
    pub volatile: bool,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub version_type: Option<String>,
    #[serde(rename = "releaseTime", default, skip_serializing_if = "Option::is_none")]
    pub release_time: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<String>,
    #[serde(rename = "mcVersion", default, skip_serializing_if = "Option::is_none")]
    pub mc_version: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<VersionRequirement>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conflicts: Vec<VersionRequirement>,

    #[serde(rename = "mainClass", default, skip_serializing_if = "Option::is_none")]
    pub main_class: Option<String>,
    #[serde(rename = "appletClass", default, skip_serializing_if = "Option::is_none")]
    pub applet_class: Option<String>,
    #[serde(
        rename = "minecraftArguments",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub minecraft_arguments: Option<String>,
    #[serde(rename = "+traits", default, skip_serializing_if = "Vec::is_empty")]
    pub traits: Vec<String>,
    #[serde(rename = "+tweakers", default, skip_serializing_if = "Vec::is_empty")]
    pub tweakers: Vec<String>,
    #[serde(rename = "+jvmArgs", default, skip_serializing_if = "Vec::is_empty")]
    pub jvm_args: Vec<String>,
    #[serde(rename = "+agents", default, skip_serializing_if = "Vec::is_empty")]
    pub agents: Vec<JavaAgent>,

    #[serde(
        rename = "compatibleJavaMajors",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    pub compatible_java_majors: Vec<u32>,
    #[serde(
        rename = "compatibleJavaName",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub compatible_java_name: Option<String>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assets: Option<String>,
    #[serde(rename = "assetIndex", default, skip_serializing_if = "Option::is_none")]
    pub asset_index: Option<AssetIndexInfo>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub downloads: BTreeMap<String, DownloadInfo>,
    #[serde(rename = "mainJar", default, skip_serializing_if = "Option::is_none")]
    pub main_jar: Option<Library>,
    #[serde(default, alias = "+libraries", skip_serializing_if = "Vec::is_empty")]
    pub libraries: Vec<Library>,
    #[serde(rename = "mavenFiles", default, skip_serializing_if = "Vec::is_empty")]
    pub maven_files: Vec<Library>,
    #[serde(
        rename = "jarMods",
        alias = "+jarMods",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    pub jar_mods: Vec<Library>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mods: Vec<Library>,
}

impl VersionFile {
    pub fn from_json_str(text: &str) -> PrismResult<Self> {
        let mut vf: Self = serde_json::from_str(text)?;
        // Legacy mcVersion -> net.minecraft requirement
        if let Some(mc) = vf.mc_version.clone() {
            if !vf.requires.iter().any(|r| r.uid == "net.minecraft") {
                vf.requires.push(VersionRequirement {
                    uid: "net.minecraft".to_string(),
                    equals: Some(mc),
                    suggests: None,
                });
            }
        }
        // Synthesize mainJar from Mojang downloads.client if absent
        if vf.main_jar.is_none() {
            if let (Some(client), Some(id)) = (
                vf.downloads.get("client").cloned(),
                vf.id.as_deref().or(vf.version.as_deref()),
            ) {
                vf.main_jar = Some(Library {
                    name: format!("com.mojang:minecraft:{id}:client"),
                    downloads: Some(LibraryDownloads {
                        artifact: Some(client),
                        classifiers: BTreeMap::new(),
                    }),
                    ..Default::default()
                });
            }
        }
        Ok(vf)
    }

    pub async fn load(path: &Path) -> PrismResult<Self> {
        let text = tokio::fs::read_to_string(path).await?;
        Self::from_json_str(&text)
    }

    pub async fn save(&self, path: &Path) -> PrismResult<()> {
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let json = serde_json::to_string_pretty(self)?;
        tokio::fs::write(path, json).await?;
        Ok(())
    }
}

// =============================================================================
// Prism Meta HTTP + SHA-256 Disk-Cached Client
// =============================================================================

#[derive(Debug, Clone)]
pub struct MetaClient {
    base_url: String,
    cache_dir: PathBuf,
    http: reqwest::Client,
}

impl MetaClient {
    pub fn new(cache_dir: PathBuf, meta_url_override: Option<String>) -> Self {
        let base_url = meta_url_override
            .filter(|u| !u.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_META_URL.to_string())
            .trim_end_matches('/')
            .to_string();
        let http = reqwest::Client::builder()
            .user_agent("OneClient-PrismEngine/1.0")
            .build()
            .unwrap_or_default();
        Self {
            base_url,
            cache_dir,
            http,
        }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub async fn fetch_root_index(&self, force_refresh: bool) -> PrismResult<MetaIndex> {
        let bytes = self
            .fetch_cached("index.json", None, force_refresh)
            .await?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    pub async fn fetch_package_index(
        &self,
        uid: &str,
        expected_sha256: Option<&str>,
        force_refresh: bool,
    ) -> PrismResult<MetaPackageIndex> {
        let rel = format!("{uid}/index.json");
        let bytes = self
            .fetch_cached(&rel, expected_sha256, force_refresh)
            .await?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    pub async fn fetch_version_file(
        &self,
        uid: &str,
        version: &str,
        expected_sha256: Option<&str>,
        force_refresh: bool,
    ) -> PrismResult<VersionFile> {
        let rel = format!("{uid}/{version}.json");
        let bytes = self
            .fetch_cached(&rel, expected_sha256, force_refresh)
            .await?;
        let text = String::from_utf8(bytes)
            .map_err(|e| PrismError::InvalidFormat(format!("invalid utf8 in {rel}: {e}")))?;
        VersionFile::from_json_str(&text)
    }

    async fn fetch_cached(
        &self,
        rel_path: &str,
        expected_sha256: Option<&str>,
        force_refresh: bool,
    ) -> PrismResult<Vec<u8>> {
        let local = self.cache_dir.join(rel_path);
        if !force_refresh && local.is_file() {
            if let Ok(bytes) = tokio::fs::read(&local).await {
                if expected_sha256.is_none_or(|exp| sha256_hex(&bytes).eq_ignore_ascii_case(exp)) {
                    return Ok(bytes);
                }
            }
        }

        let url = format!("{}/{rel_path}", self.base_url);
        let resp = self.http.get(&url).send().await?.error_for_status()?;
        let bytes = resp.bytes().await?.to_vec();

        if let Some(exp) = expected_sha256 {
            let actual = sha256_hex(&bytes);
            if !actual.eq_ignore_ascii_case(exp) {
                return Err(PrismError::InvalidFormat(format!(
                    "SHA-256 mismatch for {url}: expected {exp}, got {actual}"
                )));
            }
        }

        if let Some(parent) = local.parent() {
            let _ = tokio::fs::create_dir_all(parent).await;
        }
        let _ = tokio::fs::write(&local, &bytes).await;
        Ok(bytes)
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut s = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gradle_specifier_and_compares_versions() {
        let spec = GradleSpecifier::parse("org.lwjgl:lwjgl:3.3.2:natives-windows@jar").unwrap();
        assert_eq!(spec.dedup_key(), "org.lwjgl:lwjgl:natives-windows");
        assert_eq!(
            spec.to_maven_path(),
            "org/lwjgl/lwjgl/3.3.2/lwjgl-3.3.2-natives-windows.jar"
        );
        assert!(PrismVersion::parse("1.21.4") > PrismVersion::parse("1.20.6"));
        assert!(PrismVersion::parse("3.3.3") > PrismVersion::parse("3.3.2"));
    }

    #[test]
    fn evaluates_runtime_context_rules() {
        let win = RuntimeContext {
            system: "windows".into(),
            arch: "x86_64".into(),
            arch_bits: "64".into(),
            os_version: "10.0".into(),
        };
        let rules = vec![
            Rule {
                action: "allow".into(),
                os: None,
            },
            Rule {
                action: "disallow".into(),
                os: Some(OsRule {
                    name: Some("osx".into()),
                    version: None,
                }),
            },
        ];
        assert!(rules_allow(&rules, &win));
        let mac = RuntimeContext {
            system: "osx".into(),
            arch: "x86_64".into(),
            arch_bits: "64".into(),
            os_version: "14.0".into(),
        };
        assert!(!rules_allow(&rules, &mac));
    }
}
