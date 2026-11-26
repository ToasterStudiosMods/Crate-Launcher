//! LeviLauncher `instance.json` (`VersionMeta`) + BedrockLauncher & cross-platform metadata.
//!
//! Mirrors `LeviLauncher/internal/versions/meta.go` and `internal/uwp/manifest.go`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{BedrockError, BedrockResult};

pub const VALID_WINDOWS_EXECUTABLES: &[&str] =
    &["Minecraft.Windows.exe", "Minecraft.Win10.DX11.exe"];

pub const UWP_RELEASE_FAMILY: &str = "Microsoft.MinecraftUWP_8wekyb3d8bbwe";
pub const UWP_PREVIEW_FAMILY: &str = "Microsoft.MinecraftWindowsBeta_8wekyb3d8bbwe";
pub const UWP_RELEASE_IDENTITY: &str = "Microsoft.MinecraftUWP";
pub const UWP_PREVIEW_IDENTITY: &str = "Microsoft.MinecraftWindowsBeta";

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum BedrockChannel {
    #[default]
    Release,
    Preview,
    Beta,
}

impl BedrockChannel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Release => "release",
            Self::Preview => "preview",
            Self::Beta => "beta",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Release => "Release",
            Self::Preview => "Preview",
            Self::Beta => "Beta",
        }
    }

    pub fn uwp_family_name(self) -> &'static str {
        match self {
            Self::Preview => UWP_PREVIEW_FAMILY,
            Self::Release | Self::Beta => UWP_RELEASE_FAMILY,
        }
    }

    pub fn uwp_identity_name(self) -> &'static str {
        match self {
            Self::Preview => UWP_PREVIEW_IDENTITY,
            Self::Release | Self::Beta => UWP_RELEASE_IDENTITY,
        }
    }

    pub fn gdk_data_folder_name(self) -> &'static str {
        match self {
            Self::Preview => "Minecraft Bedrock Preview",
            Self::Beta => "Minecraft Bedrock Beta",
            Self::Release => "Minecraft Bedrock",
        }
    }

    pub fn protocol_scheme(self) -> &'static str {
        match self {
            Self::Preview => "minecraft-preview",
            Self::Release | Self::Beta => "minecraft",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum BedrockPackageType {
    /// Windows GDK (MSIXVC / Game Development Kit) — also used on macOS via Wine
    #[default]
    Gdk,
    /// Windows UWP / Appx (legacy & modern Store packages, including pre-1.19.70.2)
    Uwp,
    /// Linux / macOS Android APK via `mcpelauncher-client`
    ApkLinux,
}

impl BedrockPackageType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gdk => "gdk",
            Self::Uwp => "uwp",
            Self::ApkLinux => "apk_linux",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Gdk => "GDK",
            Self::Uwp => "UWP / Appx",
            Self::ApkLinux => "Linux APK (mcpelauncher)",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum WineRuntimeKind {
    #[default]
    Auto,
    Sikarugir,
    CrossOver,
    SystemWine,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum WineSyncMode {
    #[default]
    Msync,
    Esync,
    None,
}

/// Complete instance metadata stored in `<instance>/.levilauncher/instance.json`
/// (fully backwards-compatible with LeviLauncher's `instance.json` & legacy `version.json`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BedrockVersionMeta {
    pub name: String,
    #[serde(rename = "gameVersion", default)]
    pub game_version: String,
    #[serde(rename = "type", default)]
    pub channel: BedrockChannel,
    #[serde(rename = "packageType", default)]
    pub package_type: BedrockPackageType,
    #[serde(rename = "enableIsolation", default = "default_true")]
    pub enable_isolation: bool,
    #[serde(rename = "enableConsole", default)]
    pub enable_console: bool,
    #[serde(rename = "enableEditorMode", default)]
    pub enable_editor_mode: bool,
    #[serde(rename = "launchArgs", default)]
    pub launch_args: String,
    #[serde(rename = "envVars", default)]
    pub env_vars: String,
    #[serde(rename = "createdAt", default)]
    pub created_at: String,
    #[serde(default)]
    pub registered: bool,

    // --- BedrockLauncher backwards-compat & cross-platform options ---
    /// Use BedrockLauncher's directory symlink save redirection (works on pre-1.19.70.2 UWP without DLL injection).
    #[serde(rename = "useLegacyUwpSymlink", default)]
    pub use_legacy_uwp_symlink: bool,
    /// Swap `gamelaunchhelper.dll` (BedrockLauncher-dll) to suppress Windows auto-update on registered GDK.
    #[serde(rename = "patchGameLaunchHelper", default)]
    pub patch_game_launch_helper: bool,
    /// Strip restricted FullTrust caps and normalize EntryPoint for legacy UWP registration.
    #[serde(rename = "legacyUwpManifestCompat", default)]
    pub legacy_uwp_manifest_compat: bool,

    // --- macOS Wine / GDK runner options (from LeviLauncher) ---
    #[serde(rename = "wineRuntime", default)]
    pub wine_runtime: WineRuntimeKind,
    #[serde(rename = "wineSyncMode", default)]
    pub wine_sync_mode: WineSyncMode,
    #[serde(rename = "wineD3dMetal", default = "default_true")]
    pub wine_d3d_metal: bool,
    #[serde(rename = "wineLeftCommandIsCtrl", default = "default_true")]
    pub wine_left_command_is_ctrl: bool,

    // --- Linux mcpelauncher options ---
    #[serde(rename = "mcpeTexturePatch", default)]
    pub mcpe_texture_patch: bool,
    #[serde(rename = "mcpeForceOpenGlEs", default)]
    pub mcpe_force_opengl_es: bool,
    #[serde(rename = "mcpeWindowWidth", default = "default_win_w")]
    pub mcpe_window_width: u32,
    #[serde(rename = "mcpeWindowHeight", default = "default_win_h")]
    pub mcpe_window_height: u32,
}

fn default_true() -> bool {
    true
}
fn default_win_w() -> u32 {
    1280
}
fn default_win_h() -> u32 {
    720
}

impl Default for BedrockVersionMeta {
    fn default() -> Self {
        Self {
            name: "Bedrock Instance".to_string(),
            game_version: String::new(),
            channel: BedrockChannel::Release,
            package_type: default_platform_package_type(),
            enable_isolation: true,
            enable_console: false,
            enable_editor_mode: false,
            launch_args: String::new(),
            env_vars: String::new(),
            created_at: chrono::Utc::now().to_rfc3339(),
            registered: false,
            use_legacy_uwp_symlink: false,
            patch_game_launch_helper: false,
            legacy_uwp_manifest_compat: false,
            wine_runtime: WineRuntimeKind::Auto,
            wine_sync_mode: WineSyncMode::Msync,
            wine_d3d_metal: true,
            wine_left_command_is_ctrl: true,
            mcpe_texture_patch: false,
            mcpe_force_opengl_es: false,
            mcpe_window_width: 1280,
            mcpe_window_height: 720,
        }
    }
}

pub fn default_platform_package_type() -> BedrockPackageType {
    BedrockPackageType::Gdk
}

impl BedrockVersionMeta {
    /// Reads `.levilauncher/instance.json` (with fallback to legacy `version.json`),
    /// stripping optional UTF-8 BOM `\xEF\xBB\xBF`.
    pub async fn load_from_instance_dir(instance_dir: &Path) -> BedrockResult<Self> {
        let modern = instance_dir.join(".levilauncher").join("instance.json");
        let legacy = instance_dir.join("version.json");
        let path = if modern.is_file() {
            modern
        } else if legacy.is_file() {
            legacy
        } else {
            return Err(BedrockError::NotFound(format!(
                "no instance.json or version.json in {}",
                instance_dir.display()
            )));
        };

        let raw = tokio::fs::read_to_string(&path).await?;
        let trimmed = raw.trim_start_matches('\u{feff}');
        let mut meta: Self = serde_json::from_str(trimmed)?;
        if meta.name.trim().is_empty() {
            meta.name = instance_dir
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("Bedrock")
                .to_string();
        }
        Ok(meta)
    }

    pub async fn save_to_instance_dir(&self, instance_dir: &Path) -> BedrockResult<()> {
        let meta_dir = instance_dir.join(".levilauncher");
        tokio::fs::create_dir_all(&meta_dir).await?;
        let json = serde_json::to_string_pretty(self)?;
        tokio::fs::write(meta_dir.join("instance.json"), json).await?;
        Ok(())
    }

    pub fn parsed_env_vars(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        for line in self.env_vars.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                let k = k.trim();
                if !k.is_empty() {
                    map.insert(k.to_string(), v.trim().to_string());
                }
            }
        }
        map
    }

    /// True if UWP version is `>= 1.19.70.2`, where LeviLauncher's COM vtable isolation applies.
    /// Older versions automatically benefit from BedrockLauncher's legacy symlink isolation.
    pub fn supports_levi_uwp_isolation(&self) -> bool {
        version_gte(&self.game_version, &[1, 19, 70, 2])
    }

    /// True if Editor mode is supported (Release >= 1.21.50 or Preview >= 1.19.80.20).
    pub fn supports_editor_mode(&self) -> bool {
        match self.channel {
            BedrockChannel::Release => version_gte(&self.game_version, &[1, 21, 50, 0]),
            BedrockChannel::Preview | BedrockChannel::Beta => {
                version_gte(&self.game_version, &[1, 19, 80, 20])
            }
        }
    }
}

/// Auto-detects package type from an extracted instance directory (`meta.go` precedence):
/// `MicrosoftGame.config` -> GDK, `AppxManifest.xml` -> UWP, `AndroidManifest.xml` -> ApkLinux.
pub fn detect_package_type(instance_dir: &Path) -> BedrockPackageType {
    if instance_dir.join("MicrosoftGame.config").is_file()
        || instance_dir.join("MicrosoftGame.Config").is_file()
    {
        BedrockPackageType::Gdk
    } else if instance_dir.join("AppxManifest.xml").is_file() {
        BedrockPackageType::Uwp
    } else if instance_dir.join("AndroidManifest.xml").is_file()
        || instance_dir.join("lib").is_dir()
    {
        BedrockPackageType::ApkLinux
    } else {
        default_platform_package_type()
    }
}

pub fn find_windows_executable(instance_dir: &Path) -> Option<PathBuf> {
    if let Some(direct) = VALID_WINDOWS_EXECUTABLES
        .iter()
        .map(|name| instance_dir.join(name))
        .find(|p| p.is_file())
    {
        return Some(direct);
    }
    find_windows_executable_recursive(instance_dir, 4)
}

fn find_windows_executable_recursive(dir: &Path, depth: usize) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    let rd = std::fs::read_dir(dir).ok()?;
    let mut subdirs = Vec::new();
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_file() {
            if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                if VALID_WINDOWS_EXECUTABLES
                    .iter()
                    .any(|cand| cand.eq_ignore_ascii_case(name))
                {
                    return Some(p);
                }
            }
        } else if p.is_dir() {
            subdirs.push(p);
        }
    }
    for sub in subdirs {
        if let Some(found) = find_windows_executable_recursive(&sub, depth - 1) {
            return Some(found);
        }
    }
    None
}

/// Validates LeviLauncher instance folder names: 1–64 chars, no trailing `.`/space,
/// no forbidden Windows filename chars or control characters.
pub fn validate_instance_name(name: &str) -> BedrockResult<()> {
    if name.is_empty() || name.len() > 64 {
        return Err(BedrockError::InvalidFormat(
            "instance name must be 1–64 characters".into(),
        ));
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Err(BedrockError::InvalidFormat(
            "instance name cannot end with '.' or space".into(),
        ));
    }
    for ch in name.chars() {
        if (ch as u32) < 32 || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            return Err(BedrockError::InvalidFormat(format!(
                "instance name contains invalid character '{ch}'"
            )));
        }
    }
    Ok(())
}

/// Decodes UWP/GDK packed Store version numbers:
/// - `0.x`: `0.<p1/10>.<p1%10>.<p2>` (e.g. `0.150.0.0` -> `0.15.0.0`)
/// - `>= 1.0`: `<p0>.<p1>.<p2/100>.<p2%100>` (e.g. `1.21.12004.0` -> `1.21.120.4`)
pub fn decode_uwp_version(packed: &str) -> String {
    let parts: Vec<u32> = packed
        .split('.')
        .filter_map(|p| p.parse::<u32>().ok())
        .collect();
    if parts.len() < 3 {
        return packed.to_string();
    }
    if parts[0] == 0 {
        format!("0.{}.{}.{}", parts[1] / 10, parts[1] % 10, parts[2])
    } else if parts[2] >= 100 {
        format!("{}.{}.{}.{}", parts[0], parts[1], parts[2] / 100, parts[2] % 100)
    } else {
        packed.to_string()
    }
}

pub fn version_sort_key(version: &str) -> [u32; 4] {
    let mut nums = [0u32; 4];
    for (i, part) in version
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .take(4)
        .enumerate()
    {
        nums[i] = part.parse::<u32>().unwrap_or(0);
    }
    nums
}

pub fn version_gte(version: &str, target: &[u32; 4]) -> bool {
    version_sort_key(version) >= *target
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_packed_uwp_and_checks_isolation_threshold() {
        assert_eq!(decode_uwp_version("1.26.4501.0"), "1.26.45.1");
        assert_eq!(decode_uwp_version("0.154.0.0"), "0.15.4.0");
        assert!(version_gte("1.19.70.2", &[1, 19, 70, 2]));
        assert!(!version_gte("1.19.63.0", &[1, 19, 70, 2]));
        assert!(validate_instance_name("Survival 1.21").is_ok());
        assert!(validate_instance_name("bad:name").is_err());
    }
}
