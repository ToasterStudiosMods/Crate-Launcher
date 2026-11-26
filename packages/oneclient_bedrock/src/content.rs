//! Bedrock content management: Worlds (with NBT `level.dat` & `.mcworld` import/export),
//! Resource/Behavior/Skin Packs (`.mcpack` / `.mcaddon` `manifest.json` inspection & UUID dedup),
//! External Servers (`external_servers.txt`), Screenshots, and Players/Users discovery.
//!
//! Mirrors `LeviLauncher/internal/content/*` and `internal/mcservice/{versions.go, servers.go}`.

use std::path::{Path, PathBuf};

use futures_util::io::{AsyncReadExt, AsyncWriteExt};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::meta::{BedrockPackageType, BedrockVersionMeta};
use crate::nbt::LevelDat;
use crate::{BedrockError, BedrockResult};

/// Resolved `com.mojang` content directories for GDK, UWP, or Linux `mcpelauncher` instances.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BedrockContentPaths {
    pub base_data_dir: PathBuf,
    pub com_mojang_dir: PathBuf,
    pub shared_packs_dir: PathBuf,
    pub worlds_dir: PathBuf,
    pub resource_packs_dir: PathBuf,
    pub behavior_packs_dir: PathBuf,
    pub skin_packs_dir: PathBuf,
    pub screenshots_dir: PathBuf,
    pub external_servers_file: PathBuf,
}

impl BedrockContentPaths {
    pub fn resolve(instance_dir: &Path, meta: &BedrockVersionMeta, player_id: Option<&str>) -> Self {
        match meta.package_type {
            BedrockPackageType::Gdk => {
                let folder = meta.channel.gdk_data_folder_name();
                let isolated_direct = instance_dir.join(folder);
                let proton_roaming = instance_dir
                    .join("compatdata")
                    .join("pfx")
                    .join("drive_c")
                    .join("users")
                    .join("steamuser")
                    .join("AppData")
                    .join("Roaming")
                    .join(folder);
                let base = if meta.enable_isolation {
                    if cfg!(target_os = "linux")
                        && !isolated_direct.is_dir()
                        && proton_roaming.is_dir()
                    {
                        proton_roaming
                    } else {
                        isolated_direct
                    }
                } else if cfg!(target_os = "linux") && proton_roaming.is_dir() {
                    proton_roaming
                } else {
                    directories::BaseDirs::new()
                        .map(|b| b.config_dir().join(folder))
                        .unwrap_or(isolated_direct)
                };
                let users_root = base.join("Users");
                let shared_mojang = users_root.join("Shared").join("games").join("com.mojang");
                let user_folder = player_id
                    .map(str::to_string)
                    .or_else(|| first_gdk_user_id(&users_root))
                    .unwrap_or_else(|| "Shared".to_string());
                let user_mojang = users_root.join(&user_folder).join("games").join("com.mojang");

                Self {
                    base_data_dir: base,
                    worlds_dir: user_mojang.join("minecraftWorlds"),
                    resource_packs_dir: shared_mojang.join("resource_packs"),
                    behavior_packs_dir: shared_mojang.join("behavior_packs"),
                    skin_packs_dir: shared_mojang.join("skin_packs"),
                    screenshots_dir: user_mojang.join("Screenshots"),
                    external_servers_file: user_mojang
                        .join("minecraftpe")
                        .join("external_servers.txt"),
                    shared_packs_dir: shared_mojang,
                    com_mojang_dir: user_mojang,
                }
            }
            BedrockPackageType::Uwp => {
                let base = if cfg!(target_os = "linux") {
                    instance_dir.join("packageData").join("LocalState")
                } else if meta.enable_isolation && meta.use_legacy_uwp_symlink {
                    instance_dir.join("packageData")
                } else if meta.enable_isolation && meta.supports_levi_uwp_isolation() {
                    instance_dir.join(meta.channel.gdk_data_folder_name())
                } else {
                    let family = meta.channel.uwp_family_name();
                    directories::BaseDirs::new()
                        .map(|b| {
                            b.data_local_dir()
                                .join("Packages")
                                .join(family)
                                .join("LocalState")
                        })
                        .unwrap_or_else(|| instance_dir.join("LocalState"))
                };
                let mojang = base.join("games").join("com.mojang");
                Self {
                    base_data_dir: base,
                    worlds_dir: mojang.join("minecraftWorlds"),
                    resource_packs_dir: mojang.join("resource_packs"),
                    behavior_packs_dir: mojang.join("behavior_packs"),
                    skin_packs_dir: mojang.join("skin_packs"),
                    screenshots_dir: mojang.join("Screenshots"),
                    external_servers_file: mojang
                        .join("minecraftpe")
                        .join("external_servers.txt"),
                    shared_packs_dir: mojang.clone(),
                    com_mojang_dir: mojang,
                }
            }
            BedrockPackageType::ApkLinux => {
                let base = instance_dir.join("data");
                let mojang = base.join("games").join("com.mojang");
                Self {
                    base_data_dir: base,
                    worlds_dir: mojang.join("minecraftWorlds"),
                    resource_packs_dir: mojang.join("resource_packs"),
                    behavior_packs_dir: mojang.join("behavior_packs"),
                    skin_packs_dir: mojang.join("skin_packs"),
                    screenshots_dir: mojang.join("Screenshots"),
                    external_servers_file: mojang
                        .join("minecraftpe")
                        .join("external_servers.txt"),
                    shared_packs_dir: mojang.clone(),
                    com_mojang_dir: mojang,
                }
            }
        }
    }
}

fn first_gdk_user_id(users_root: &Path) -> Option<String> {
    let rd = std::fs::read_dir(users_root).ok()?;
    for entry in rd.flatten() {
        if entry.path().is_dir() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.eq_ignore_ascii_case("Shared") {
                return Some(name);
            }
        }
    }
    None
}

pub fn list_players(instance_dir: &Path, meta: &BedrockVersionMeta) -> Vec<String> {
    if meta.package_type != BedrockPackageType::Gdk {
        return vec!["Local".to_string()];
    }
    let paths = BedrockContentPaths::resolve(instance_dir, meta, None);
    let users_root = paths.base_data_dir.join("Users");
    let mut players = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&users_root) {
        for entry in rd.flatten() {
            if entry.path().is_dir() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if !name.eq_ignore_ascii_case("Shared") {
                    players.push(name);
                }
            }
        }
    }
    players.sort();
    players
}

// =============================================================================
// Worlds & `.mcworld` Import/Export
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BedrockWorld {
    pub folder_name: String,
    pub path: PathBuf,
    pub level_name: String,
    pub game_type: Option<i32>,
    pub difficulty: Option<i32>,
    pub cheats_enabled: bool,
    pub random_seed: Option<i64>,
    pub last_played: Option<i64>,
    pub storage_version: Option<i32>,
    pub icon_path: Option<PathBuf>,
}

pub async fn list_worlds(worlds_dir: &Path) -> BedrockResult<Vec<BedrockWorld>> {
    if !worlds_dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let mut rd = tokio::fs::read_dir(worlds_dir).await?;
    while let Some(entry) = rd.next_entry().await? {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let folder_name = entry.file_name().to_string_lossy().into_owned();
        let level_txt = tokio::fs::read_to_string(path.join("levelname.txt"))
            .await
            .ok()
            .map(|s| s.trim().to_string());
        let level_dat = LevelDat::load(&path.join("level.dat")).await.ok();
        let icon_path = ["world_icon.jpeg", "world_icon.png"]
            .iter()
            .map(|n| path.join(n))
            .find(|p| p.is_file());

        let level_name = level_dat
            .as_ref()
            .and_then(|d| d.level_name().map(str::to_string))
            .or(level_txt)
            .unwrap_or_else(|| folder_name.clone());

        out.push(BedrockWorld {
            folder_name,
            path,
            level_name,
            game_type: level_dat.as_ref().and_then(LevelDat::game_type),
            difficulty: level_dat.as_ref().and_then(LevelDat::difficulty),
            cheats_enabled: level_dat
                .as_ref()
                .map(LevelDat::cheats_enabled)
                .unwrap_or(false),
            random_seed: level_dat.as_ref().and_then(LevelDat::random_seed),
            last_played: level_dat.as_ref().and_then(LevelDat::last_played),
            storage_version: level_dat.as_ref().map(|d| d.storage_version),
            icon_path,
        });
    }
    out.sort_by(|a, b| b.last_played.cmp(&a.last_played));
    Ok(out)
}

pub async fn import_mcworld(mcworld_path: &Path, worlds_dir: &Path) -> BedrockResult<PathBuf> {
    tokio::fs::create_dir_all(worlds_dir).await?;
    let folder = Uuid::new_v4().simple().to_string()[..12].to_string();
    let dest = worlds_dir.join(&folder);
    tokio::fs::create_dir_all(&dest).await?;

    #[allow(deprecated)]
    let reader = async_zip::tokio::read::fs::ZipFileReader::new(mcworld_path)
        .await
        .map_err(|e| BedrockError::Zip(format!("opening .mcworld: {e}")))?;

    let count = reader.file().entries().len();
    for idx in 0..count {
        let raw = match reader.file().entries()[idx].filename().as_str() {
            Ok(s) => s.replace('\\', "/"),
            Err(_) => continue,
        };
        if raw.ends_with('/') {
            continue;
        }
        let Some(target) = safe_join(&dest, &raw) else {
            continue;
        };
        if let Some(parent) = target.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let bytes = read_zip_entry(&reader, idx).await?;
        tokio::fs::write(&target, &bytes).await?;
    }
    Ok(dest)
}

pub async fn export_mcworld(world_dir: &Path, output_mcworld: &Path) -> BedrockResult<()> {
    if let Some(parent) = output_mcworld.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let out_file = tokio::fs::File::create(output_mcworld).await?;
    let mut writer = async_zip::tokio::write::ZipFileWriter::with_tokio(out_file);

    let mut stack = vec![world_dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let mut rd = tokio::fs::read_dir(&dir).await?;
        while let Some(entry) = rd.next_entry().await? {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.is_file() {
                let rel = p
                    .strip_prefix(world_dir)
                    .unwrap_or(&p)
                    .to_string_lossy()
                    .replace('\\', "/");
                let data = tokio::fs::read(&p).await?;
                let builder = async_zip::ZipEntryBuilder::new(
                    async_zip::ZipString::from(rel.as_str()),
                    async_zip::Compression::Deflate,
                );
                let mut ew = writer
                    .write_entry_stream(builder)
                    .await
                    .map_err(|e| BedrockError::Zip(e.to_string()))?;
                ew.write_all(&data).await?;
                ew.close()
                    .await
                    .map_err(|e| BedrockError::Zip(e.to_string()))?;
            }
        }
    }
    writer
        .close()
        .await
        .map_err(|e| BedrockError::Zip(e.to_string()))?;
    Ok(())
}

// =============================================================================
// Resource / Behavior / Skin Packs (`.mcpack` / `.mcaddon`)
// =============================================================================

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum BedrockPackKind {
    ResourcePack,
    BehaviorPack,
    SkinPack,
}

impl BedrockPackKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::ResourcePack => "Resource Pack",
            Self::BehaviorPack => "Behavior Pack",
            Self::SkinPack => "Skin Pack",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BedrockPack {
    pub folder_name: String,
    pub path: PathBuf,
    pub kind: BedrockPackKind,
    pub uuid: String,
    pub name: String,
    pub description: String,
    pub version: String,
}

#[derive(Debug, Deserialize)]
struct PackManifestJson {
    header: PackManifestHeader,
    #[serde(default)]
    modules: Vec<PackManifestModule>,
}

#[derive(Debug, Deserialize)]
struct PackManifestHeader {
    #[serde(default)]
    uuid: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    version: Vec<u32>,
}

#[derive(Debug, Deserialize)]
struct PackManifestModule {
    #[serde(rename = "type", default)]
    module_type: String,
}

pub fn list_packs(paths: &BedrockContentPaths) -> BedrockResult<Vec<BedrockPack>> {
    let mut out = Vec::new();
    for (dir, kind) in [
        (&paths.resource_packs_dir, BedrockPackKind::ResourcePack),
        (&paths.behavior_packs_dir, BedrockPackKind::BehaviorPack),
        (&paths.skin_packs_dir, BedrockPackKind::SkinPack),
    ] {
        if !dir.is_dir() {
            continue;
        }
        for item in std::fs::read_dir(dir)? {
            let item = item?;
            let p = item.path();
            if !p.is_dir() {
                continue;
            }
            let manifest_path = p.join("manifest.json");
            if !manifest_path.is_file() {
                continue;
            }
            if let Ok(raw) = std::fs::read_to_string(&manifest_path) {
                if let Ok(m) = serde_json::from_str::<PackManifestJson>(raw.trim_start_matches('\u{feff}')) {
                    let ver = m
                        .header
                        .version
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(".");
                    out.push(BedrockPack {
                        folder_name: item.file_name().to_string_lossy().into_owned(),
                        path: p,
                        kind,
                        uuid: m.header.uuid,
                        name: m.header.name,
                        description: m.header.description,
                        version: ver,
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(out)
}

/// Imports a `.mcpack` or `.mcaddon` archive into the matching `resource_packs/`,
/// `behavior_packs/`, or `skin_packs/` folder with `header.uuid` deduplication.
pub async fn import_mcpack_or_mcaddon(
    archive_path: &Path,
    paths: &BedrockContentPaths,
) -> BedrockResult<Vec<BedrockPack>> {
    #[allow(deprecated)]
    let reader = async_zip::tokio::read::fs::ZipFileReader::new(archive_path)
        .await
        .map_err(|e| BedrockError::Zip(format!("opening pack archive: {e}")))?;

    // Find every `manifest.json` inside the archive (`.mcaddon` can contain multiple packs!)
    let mut manifests: Vec<(usize, String)> = Vec::new();
    for (idx, e) in reader.file().entries().iter().enumerate() {
        if let Ok(name) = e.filename().as_str() {
            let norm = name.replace('\\', "/");
            if norm == "manifest.json" || norm.ends_with("/manifest.json") {
                let prefix = norm.strip_suffix("manifest.json").unwrap_or("").to_string();
                manifests.push((idx, prefix));
            }
        }
    }

    if manifests.is_empty() {
        return Err(BedrockError::InvalidFormat(
            "no manifest.json found in .mcpack/.mcaddon".into(),
        ));
    }

    let existing = list_packs(paths).unwrap_or_default();
    let mut imported = Vec::new();

    for (m_idx, prefix) in manifests {
        let bytes = read_zip_entry(&reader, m_idx).await?;
        let parsed: PackManifestJson =
            serde_json::from_str(String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}'))?;

        let kind = classify_pack_kind(&parsed.modules);
        if !parsed.header.uuid.is_empty()
            && existing
                .iter()
                .any(|p| p.uuid.eq_ignore_ascii_case(&parsed.header.uuid))
        {
            return Err(BedrockError::InvalidFormat(format!(
                "pack with UUID {} is already installed",
                parsed.header.uuid
            )));
        }

        let target_parent = match kind {
            BedrockPackKind::ResourcePack => &paths.resource_packs_dir,
            BedrockPackKind::BehaviorPack => &paths.behavior_packs_dir,
            BedrockPackKind::SkinPack => &paths.skin_packs_dir,
        };
        let folder_name = Uuid::new_v4().simple().to_string()[..11].to_string();
        let dest_dir = target_parent.join(&folder_name);
        tokio::fs::create_dir_all(&dest_dir).await?;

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
            let Some(dst) = safe_join(&dest_dir, rel) else {
                continue;
            };
            if let Some(parent) = dst.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }
            let data = read_zip_entry(&reader, idx).await?;
            tokio::fs::write(&dst, &data).await?;
        }

        let ver = parsed
            .header
            .version
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(".");
        imported.push(BedrockPack {
            folder_name,
            path: dest_dir,
            kind,
            uuid: parsed.header.uuid,
            name: parsed.header.name,
            description: parsed.header.description,
            version: ver,
        });
    }

    Ok(imported)
}

fn classify_pack_kind(modules: &[PackManifestModule]) -> BedrockPackKind {
    for m in modules {
        match m.module_type.to_ascii_lowercase().as_str() {
            "data" | "script" => return BedrockPackKind::BehaviorPack,
            "skin_pack" => return BedrockPackKind::SkinPack,
            "resources" => return BedrockPackKind::ResourcePack,
            _ => {}
        }
    }
    BedrockPackKind::ResourcePack
}

// =============================================================================
// External Servers (`external_servers.txt`)
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BedrockServer {
    pub index: u32,
    pub name: String,
    pub address: String,
    pub port: u16,
    pub timestamp: i64,
}

pub fn list_servers(path: &Path) -> BedrockResult<Vec<BedrockServer>> {
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let raw = std::fs::read_to_string(path)?;
    let mut out = Vec::new();
    for line in raw.lines() {
        let parts: Vec<&str> = line.trim().split(':').collect();
        if parts.len() >= 4 {
            let index = parts[0].parse::<u32>().unwrap_or((out.len() + 1) as u32);
            let name = parts[1].to_string();
            let address = parts[2].to_string();
            let port = parts[3].parse::<u16>().unwrap_or(19132);
            let timestamp = parts
                .get(4)
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(0);
            out.push(BedrockServer {
                index,
                name,
                address,
                port,
                timestamp,
            });
        }
    }
    Ok(out)
}

pub fn save_servers(path: &Path, servers: &[BedrockServer]) -> BedrockResult<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut out = String::new();
    for (i, s) in servers.iter().enumerate() {
        let idx = if s.index == 0 { (i + 1) as u32 } else { s.index };
        out.push_str(&format!(
            "{idx}:{}:{}:{}:{}\n",
            s.name, s.address, s.port, s.timestamp
        ));
    }
    std::fs::write(path, out)?;
    Ok(())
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
