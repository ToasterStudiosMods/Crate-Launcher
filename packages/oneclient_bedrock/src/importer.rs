//! Discovery and import of existing **LeviLauncher**, **BedrockLauncher**, and
//! **mcpelauncher** installations, instances, worlds, packs, and mods.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::meta::{BedrockChannel, BedrockPackageType, BedrockVersionMeta, detect_package_type};
use crate::{BedrockError, BedrockResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExternalBedrockSource {
    LeviLauncher,
    BedrockLauncher,
    McpeLauncher,
}

impl ExternalBedrockSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::LeviLauncher => "LeviLauncher",
            Self::BedrockLauncher => "BedrockLauncher",
            Self::McpeLauncher => "mcpelauncher (Linux/macOS)",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredBedrockRoot {
    pub source: ExternalBedrockSource,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportedBedrockInstance {
    pub source: ExternalBedrockSource,
    pub name: String,
    pub game_version: String,
    pub channel: BedrockChannel,
    pub package_type: BedrockPackageType,
    pub source_dir: PathBuf,
    pub save_data_dir: Option<PathBuf>,
}

/// Scans standard Windows/macOS/Linux locations for existing LeviLauncher,
/// BedrockLauncher, and mcpelauncher data directories.
pub fn discover_external_bedrock_installations() -> Vec<DiscoveredBedrockRoot> {
    let mut found = Vec::new();
    if let Some(base) = directories::BaseDirs::new() {
        let local = base.data_local_dir();
        let roaming = base.config_dir();
        let data = base.data_dir();

        // LeviLauncher (`%LOCALAPPDATA%\LeviLauncher` or macOS config/data)
        for cand in [local.join("LeviLauncher"), data.join("LeviLauncher")] {
            if cand.join("Instances").is_dir() || cand.join("versions").is_dir() {
                found.push(DiscoveredBedrockRoot {
                    source: ExternalBedrockSource::LeviLauncher,
                    path: cand,
                });
                break;
            }
        }

        // BedrockLauncher (`%APPDATA%\.minecraft_bedrock`)
        let bl = roaming.join(".minecraft_bedrock");
        if bl.join("user_profile.json").is_file() || bl.join("versions").is_dir() {
            found.push(DiscoveredBedrockRoot {
                source: ExternalBedrockSource::BedrockLauncher,
                path: bl,
            });
        }

        // mcpelauncher (`~/.local/share/mcpelauncher` / `~/Library/Application Support/mcpelauncher`)
        let mcpe = data.join("mcpelauncher");
        if mcpe.join("profiles").is_dir() || mcpe.join("versions").is_dir() {
            found.push(DiscoveredBedrockRoot {
                source: ExternalBedrockSource::McpeLauncher,
                path: mcpe,
            });
        }
    }
    found
}

/// Reads existing LeviLauncher instances from `<root>/Instances/*` and legacy `<root>/versions/*`.
pub async fn import_levi_launcher_instances(
    levi_root: &Path,
) -> BedrockResult<Vec<ImportedBedrockInstance>> {
    let mut out = Vec::new();
    for subdir in ["Instances", "versions"] {
        let dir = levi_root.join(subdir);
        if !dir.is_dir() {
            continue;
        }
        let mut rd = tokio::fs::read_dir(&dir).await?;
        while let Some(entry) = rd.next_entry().await? {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            if let Ok(meta) = BedrockVersionMeta::load_from_instance_dir(&p).await {
                out.push(ImportedBedrockInstance {
                    source: ExternalBedrockSource::LeviLauncher,
                    name: meta.name,
                    game_version: meta.game_version,
                    channel: meta.channel,
                    package_type: meta.package_type,
                    source_dir: p,
                    save_data_dir: None,
                });
            }
        }
    }
    Ok(out)
}

#[derive(Debug, Deserialize)]
struct BlProfileList {
    #[serde(default)]
    profiles: BTreeMap<String, BlProfile>,
}

#[derive(Debug, Deserialize)]
struct BlProfile {
    #[serde(rename = "Name", default)]
    #[allow(dead_code)]
    name: String,
    #[serde(rename = "ProfilePath", default)]
    profile_path: String,
    #[serde(rename = "Installations", default)]
    installations: Vec<BlInstallation>,
}

#[derive(Debug, Deserialize)]
struct BlInstallation {
    #[serde(rename = "DisplayName", default)]
    display_name: String,
    #[serde(rename = "VersionUUID", default)]
    version_uuid: String,
    #[serde(rename = "DirectoryName", default)]
    directory_name: String,
}

/// Reads existing BedrockLauncher profiles from `<root>/user_profile.json` and `versions/`.
pub async fn import_bedrock_launcher_profiles(
    bl_root: &Path,
) -> BedrockResult<Vec<ImportedBedrockInstance>> {
    let profile_path = bl_root.join("user_profile.json");
    if !profile_path.is_file() {
        return Err(BedrockError::NotFound(format!(
            "user_profile.json not found in {}",
            bl_root.display()
        )));
    }
    let raw = tokio::fs::read_to_string(&profile_path).await?;
    let parsed: BlProfileList = serde_json::from_str(raw.trim_start_matches('\u{feff}'))?;

    let mut out = Vec::new();
    for profile in parsed.profiles.values() {
        for inst in &profile.installations {
            let save_dir = bl_root
                .join("installations")
                .join(&profile.profile_path)
                .join(&inst.directory_name)
                .join("packageData");

            let channel = if inst.version_uuid.contains("preview") {
                BedrockChannel::Preview
            } else if inst.version_uuid.contains("beta") {
                BedrockChannel::Beta
            } else {
                BedrockChannel::Release
            };

            let ver_dir = bl_root
                .join("versions")
                .join(format!("Minecraft-{}", inst.version_uuid));
            let pkg_type = if ver_dir.is_dir() {
                detect_package_type(&ver_dir)
            } else {
                BedrockPackageType::Uwp
            };

            out.push(ImportedBedrockInstance {
                source: ExternalBedrockSource::BedrockLauncher,
                name: if inst.display_name.is_empty() {
                    inst.directory_name.clone()
                } else {
                    inst.display_name.clone()
                },
                game_version: inst.version_uuid.clone(),
                channel,
                package_type: pkg_type,
                source_dir: ver_dir,
                save_data_dir: save_dir.is_dir().then_some(save_dir),
            });
        }
    }
    Ok(out)
}

/// Reads existing Linux/macOS `mcpelauncher` profiles from `<root>/profiles/profiles.ini`.
pub async fn import_mcpelauncher_profiles(
    mcpe_root: &Path,
) -> BedrockResult<Vec<ImportedBedrockInstance>> {
    let ini_path = mcpe_root.join("profiles").join("profiles.ini");
    if !ini_path.is_file() {
        return Err(BedrockError::NotFound(format!(
            "profiles.ini not found in {}",
            mcpe_root.display()
        )));
    }
    let raw = tokio::fs::read_to_string(&ini_path).await?;
    let mut current_section: Option<String> = None;
    let mut sections: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            current_section = Some(trimmed[1..trimmed.len() - 1].to_string());
            continue;
        }
        if let (Some(sec), Some((k, v))) = (&current_section, trimmed.split_once('=')) {
            sections
                .entry(sec.clone())
                .or_default()
                .insert(k.trim().to_string(), v.trim().to_string());
        }
    }

    let mut out = Vec::new();
    for (name, kv) in sections {
        let ver_spec = kv.get("version").cloned().unwrap_or_default();
        let data_dir = kv
            .get("dataDir")
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        let source_dir = if let Some(dir_name) = ver_spec.strip_prefix("dir ") {
            mcpe_root.join("versions").join(dir_name.trim())
        } else {
            mcpe_root.join("versions")
        };
        out.push(ImportedBedrockInstance {
            source: ExternalBedrockSource::McpeLauncher,
            name,
            game_version: ver_spec,
            channel: BedrockChannel::Release,
            package_type: BedrockPackageType::ApkLinux,
            source_dir,
            save_data_dir: data_dir,
        });
    }
    Ok(out)
}
