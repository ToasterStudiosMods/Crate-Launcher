//! Multi-platform modpack auto-detection, import, and export.
//!
//! Mirrors `launcher/InstanceImportTask.cpp` (detection priority: Modrinth -> Technic ->
//! CurseForge/Flame -> Prism/MultiMC) plus FTB, ATLauncher, Prism `.zip` export,
//! and mod list export (`ExportToModList.cpp`).
#![allow(deprecated)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use futures_util::io::{AsyncReadExt, AsyncWriteExt};
use serde::{Deserialize, Serialize};

use crate::instance_cfg::{ManagedPackInfo, PrismInstanceConfig};
use crate::pack_profile::{PackComponent, PackProfile};
use crate::{PrismError, PrismResult};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ModpackFormat {
    Modrinth,
    CurseForge,
    PrismMultiMc,
    Technic,
    AtLauncher,
    Ftb,
}

impl ModpackFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Modrinth => "Modrinth (.mrpack)",
            Self::CurseForge => "CurseForge / Flame (.zip)",
            Self::PrismMultiMc => "Prism / MultiMC (.zip)",
            Self::Technic => "Technic (.zip)",
            Self::AtLauncher => "ATLauncher",
            Self::Ftb => "FTB Modpack",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModpackManifestSummary {
    pub format: ModpackFormat,
    pub name: String,
    pub version: String,
    pub summary: String,
    pub mc_version: Option<String>,
    pub loader_uid: Option<String>,
    pub loader_version: Option<String>,
    pub file_count: usize,
    pub root_prefix: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedModpack {
    pub archive_path: PathBuf,
    pub manifest: ModpackManifestSummary,
}

// --- Modrinth .mrpack ---
#[derive(Debug, Deserialize)]
struct MrpackIndex {
    name: String,
    #[serde(rename = "versionId", default)]
    version_id: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    dependencies: BTreeMap<String, String>,
    #[serde(default)]
    files: Vec<MrpackFile>,
}

#[derive(Debug, Deserialize)]
struct MrpackFile {
    path: String,
    #[serde(default)]
    downloads: Vec<String>,
    #[serde(default)]
    env: Option<MrpackEnv>,
}

#[derive(Debug, Deserialize)]
struct MrpackEnv {
    #[serde(default)]
    client: Option<String>,
}

// --- CurseForge manifest.json ---
#[derive(Debug, Deserialize)]
struct CurseForgeManifest {
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    author: String,
    minecraft: CurseForgeMc,
    #[serde(default)]
    files: Vec<CurseForgeFile>,
    #[serde(default = "default_overrides")]
    overrides: String,
}

fn default_overrides() -> String {
    "overrides".to_string()
}

#[derive(Debug, Deserialize)]
struct CurseForgeMc {
    version: String,
    #[serde(rename = "modLoaders", default)]
    mod_loaders: Vec<CurseForgeLoader>,
}

#[derive(Debug, Deserialize)]
struct CurseForgeLoader {
    id: String,
    #[serde(default)]
    primary: bool,
}

#[derive(Debug, Deserialize)]
struct CurseForgeFile {
    #[serde(rename = "projectID")]
    #[allow(dead_code)]
    project_id: u64,
    #[serde(rename = "fileID")]
    #[allow(dead_code)]
    file_id: u64,
}

/// Auto-detects a modpack archive using Prism Launcher's priority order:
/// `modrinth.index.json` -> `bin/modpack.jar|bin/version.json` -> `manifest.json` -> `*/instance.cfg`.
pub async fn detect_modpack_archive(archive_path: &Path) -> PrismResult<DetectedModpack> {
    let reader = async_zip::tokio::read::fs::ZipFileReader::new(archive_path)
        .await
        .map_err(|e| PrismError::Zip(format!("opening {}: {e}", archive_path.display())))?;

    let mut names: Vec<(usize, String)> = Vec::new();
    for (idx, entry) in reader.file().entries().iter().enumerate() {
        if let Ok(name) = entry.filename().as_str() {
            names.push((idx, name.replace('\\', "/")));
        }
    }

    // 1. Modrinth
    if let Some((idx, _)) = names.iter().find(|(_, n)| n == "modrinth.index.json") {
        let bytes = read_zip_entry(&reader, *idx).await?;
        let mr: MrpackIndex = serde_json::from_slice(&bytes)?;
        let (loader_uid, loader_version) = map_mrpack_loader(&mr.dependencies);
        return Ok(DetectedModpack {
            archive_path: archive_path.to_path_buf(),
            manifest: ModpackManifestSummary {
                format: ModpackFormat::Modrinth,
                name: mr.name,
                version: mr.version_id,
                summary: mr.summary,
                mc_version: mr.dependencies.get("minecraft").cloned(),
                loader_uid,
                loader_version,
                file_count: mr.files.len(),
                root_prefix: String::new(),
            },
        });
    }

    // 2. Technic
    if names
        .iter()
        .any(|(_, n)| n == "bin/modpack.jar" || n == "bin/version.json")
    {
        let fallback_name = archive_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Technic Pack")
            .to_string();
        return Ok(DetectedModpack {
            archive_path: archive_path.to_path_buf(),
            manifest: ModpackManifestSummary {
                format: ModpackFormat::Technic,
                name: fallback_name,
                version: "1.0".to_string(),
                summary: "Technic modpack archive".to_string(),
                mc_version: None,
                loader_uid: None,
                loader_version: None,
                file_count: names.len(),
                root_prefix: String::new(),
            },
        });
    }

    // 3. CurseForge / Flame
    if let Some((idx, _)) = names.iter().find(|(_, n)| n == "manifest.json") {
        let bytes = read_zip_entry(&reader, *idx).await?;
        if let Ok(cf) = serde_json::from_slice::<CurseForgeManifest>(&bytes) {
            let primary = cf
                .minecraft
                .mod_loaders
                .iter()
                .find(|l| l.primary)
                .or_else(|| cf.minecraft.mod_loaders.first());
            let (loader_uid, loader_version) = primary
                .map(|l| map_curseforge_loader(&l.id))
                .unwrap_or((None, None));
            return Ok(DetectedModpack {
                archive_path: archive_path.to_path_buf(),
                manifest: ModpackManifestSummary {
                    format: ModpackFormat::CurseForge,
                    name: cf.name,
                    version: cf.version,
                    summary: if cf.author.is_empty() {
                        "CurseForge modpack".to_string()
                    } else {
                        format!("By {}", cf.author)
                    },
                    mc_version: Some(cf.minecraft.version),
                    loader_uid,
                    loader_version,
                    file_count: cf.files.len(),
                    root_prefix: cf.overrides,
                },
            });
        }
    }

    // 4. Prism / MultiMC (`instance.cfg` at root or nested one level)
    if let Some((idx, cfg_path)) = names
        .iter()
        .find(|(_, n)| n == "instance.cfg" || n.ends_with("/instance.cfg"))
    {
        let root_prefix = cfg_path
            .strip_suffix("instance.cfg")
            .unwrap_or("")
            .to_string();
        let bytes = read_zip_entry(&reader, *idx).await?;
        let text = String::from_utf8_lossy(&bytes);
        let cfg = PrismInstanceConfig::from_ini_str(&text)?;

        let pack_path = format!("{root_prefix}mmc-pack.json");
        let (mc_ver, loader_uid, loader_ver) = if let Some((pidx, _)) =
            names.iter().find(|(_, n)| n == &pack_path)
        {
            let pbytes = read_zip_entry(&reader, *pidx).await?;
            let ptext = String::from_utf8_lossy(&pbytes);
            if let Ok(pack) = PackProfile::from_json_str(&ptext) {
                let mc = pack.minecraft_version().map(str::to_string);
                let loader = pack
                    .components
                    .iter()
                    .find(|c| crate::pack_profile::KNOWN_MODLOADERS.contains(&c.uid.as_str()));
                (
                    mc,
                    loader.map(|c| c.uid.clone()),
                    loader.and_then(|c| c.effective_version().map(str::to_string)),
                )
            } else {
                (None, None, None)
            }
        } else {
            (None, None, None)
        };

        return Ok(DetectedModpack {
            archive_path: archive_path.to_path_buf(),
            manifest: ModpackManifestSummary {
                format: ModpackFormat::PrismMultiMc,
                name: cfg.name,
                version: cfg.managed_pack.version_name,
                summary: cfg.notes,
                mc_version: mc_ver,
                loader_uid,
                loader_version: loader_ver,
                file_count: names.len(),
                root_prefix,
            },
        });
    }

    Err(PrismError::InvalidFormat(format!(
        "unrecognized modpack archive: {}",
        archive_path.display()
    )))
}

/// Imports a detected modpack archive into `dest_instance_dir`, producing valid
/// `instance.cfg`, `mmc-pack.json`, and extracted `minecraft/` overrides/files.
pub async fn import_modpack_archive(
    archive_path: &Path,
    dest_instance_dir: &Path,
    name_override: Option<&str>,
) -> PrismResult<(PrismInstanceConfig, PackProfile)> {
    let detected = detect_modpack_archive(archive_path).await?;
    tokio::fs::create_dir_all(dest_instance_dir).await?;

    let reader = async_zip::tokio::read::fs::ZipFileReader::new(archive_path)
        .await
        .map_err(|e| PrismError::Zip(format!("opening {}: {e}", archive_path.display())))?;

    match detected.manifest.format {
        ModpackFormat::PrismMultiMc => {
            let prefix = &detected.manifest.root_prefix;
            extract_zip_with_prefix(&reader, prefix, dest_instance_dir).await?;
            let cfg_path = dest_instance_dir.join("instance.cfg");
            let mut cfg = PrismInstanceConfig::load(&cfg_path).await?;
            // Reset playtime and regenerate UUID per Prism InstanceImportTask.cpp:352-377
            cfg.total_time_played_secs = 0;
            cfg.last_time_played_secs = 0;
            cfg.last_launch_time_ms = 0;
            cfg.uuid = uuid::Uuid::new_v4().simple().to_string();
            if let Some(n) = name_override {
                cfg.name = n.to_string();
            }
            cfg.save(&cfg_path).await?;

            let pack_path = dest_instance_dir.join("mmc-pack.json");
            let pack = if pack_path.is_file() {
                PackProfile::load(&pack_path).await?
            } else {
                PackProfile::default()
            };
            Ok((cfg, pack))
        }
        ModpackFormat::Modrinth => {
            let mc_dir = dest_instance_dir.join("minecraft");
            tokio::fs::create_dir_all(&mc_dir).await?;
            extract_zip_with_prefix(&reader, "overrides/", &mc_dir).await?;
            extract_zip_with_prefix(&reader, "client-overrides/", &mc_dir).await?;

            // Keep mrpack/modrinth.index.json for in-place pack updates
            let mr_dir = dest_instance_dir.join("mrpack");
            tokio::fs::create_dir_all(&mr_dir).await?;
            if let Some(idx) = find_zip_entry(&reader, "modrinth.index.json") {
                let bytes = read_zip_entry(&reader, idx).await?;
                tokio::fs::write(mr_dir.join("modrinth.index.json"), &bytes).await?;

                // Download client-compatible files from Modrinth index
                if let Ok(mr) = serde_json::from_slice::<MrpackIndex>(&bytes) {
                    let http = reqwest::Client::new();
                    for f in &mr.files {
                        if f.env
                            .as_ref()
                            .and_then(|e| e.client.as_deref())
                            == Some("unsupported")
                        {
                            continue;
                        }
                        if let Some(target) = safe_join(&mc_dir, &f.path) {
                            if let Some(url) = f.downloads.first() {
                                if let Some(parent) = target.parent() {
                                    let _ = tokio::fs::create_dir_all(parent).await;
                                }
                                if let Ok(resp) = http.get(url).send().await {
                                    if resp.status().is_success() {
                                        if let Ok(data) = resp.bytes().await {
                                            let _ = tokio::fs::write(&target, &data).await;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            let (cfg, pack) = build_imported_metadata(
                &detected.manifest,
                "modrinth",
                name_override,
            );
            cfg.save(&dest_instance_dir.join("instance.cfg")).await?;
            pack.save(&dest_instance_dir.join("mmc-pack.json")).await?;
            Ok((cfg, pack))
        }
        ModpackFormat::CurseForge => {
            let mc_dir = dest_instance_dir.join("minecraft");
            tokio::fs::create_dir_all(&mc_dir).await?;
            let overrides_prefix = format!("{}/", detected.manifest.root_prefix.trim_end_matches('/'));
            extract_zip_with_prefix(&reader, &overrides_prefix, &mc_dir).await?;
            if let Some(idx) = find_zip_entry(&reader, "manifest.json") {
                let bytes = read_zip_entry(&reader, idx).await?;
                tokio::fs::write(dest_instance_dir.join("manifest.json"), &bytes).await?;
            }
            let (cfg, pack) = build_imported_metadata(
                &detected.manifest,
                "flame",
                name_override,
            );
            cfg.save(&dest_instance_dir.join("instance.cfg")).await?;
            pack.save(&dest_instance_dir.join("mmc-pack.json")).await?;
            Ok((cfg, pack))
        }
        ModpackFormat::Technic | ModpackFormat::AtLauncher | ModpackFormat::Ftb => {
            let mc_dir = dest_instance_dir.join("minecraft");
            tokio::fs::create_dir_all(&mc_dir).await?;
            extract_zip_with_prefix(&reader, "", &mc_dir).await?;
            let pack_type = match detected.manifest.format {
                ModpackFormat::Technic => "technic",
                ModpackFormat::AtLauncher => "atlauncher",
                _ => "ftb",
            };
            let (cfg, pack) = build_imported_metadata(&detected.manifest, pack_type, name_override);
            cfg.save(&dest_instance_dir.join("instance.cfg")).await?;
            pack.save(&dest_instance_dir.join("mmc-pack.json")).await?;
            Ok((cfg, pack))
        }
    }
}

fn build_imported_metadata(
    manifest: &ModpackManifestSummary,
    pack_type: &str,
    name_override: Option<&str>,
) -> (PrismInstanceConfig, PackProfile) {
    let mut cfg = PrismInstanceConfig::default();
    cfg.name = name_override
        .map(str::to_string)
        .unwrap_or_else(|| manifest.name.clone());
    cfg.notes = manifest.summary.clone();
    cfg.managed_pack = ManagedPackInfo {
        enabled: true,
        pack_type: pack_type.to_string(),
        pack_id: String::new(),
        pack_name: manifest.name.clone(),
        version_id: manifest.version.clone(),
        version_name: manifest.version.clone(),
        url: String::new(),
    };

    let mut pack = PackProfile::default();
    if let Some(mc) = &manifest.mc_version {
        let mut comp = PackComponent::new("net.minecraft", mc);
        comp.cached_name = Some("Minecraft".to_string());
        comp.important = true;
        pack.components.push(comp);
    }
    if let (Some(uid), Some(ver)) = (&manifest.loader_uid, &manifest.loader_version) {
        pack.components.push(PackComponent::new(uid, ver));
    }
    let _ = pack.resolve_dependencies();
    (cfg, pack)
}

/// Exports a Prism instance directory into a Prism/MultiMC-compatible `.zip` archive,
/// excluding transient directories (`logs`, `crash-reports`, `.cache`, `.fabric`, `.quilt`).
pub async fn export_prism_zip(instance_root: &Path, output_zip: &Path) -> PrismResult<()> {
    const EXCLUDED_DIRS: &[&str] = &[
        "logs",
        "crash-reports",
        ".cache",
        ".fabric",
        ".quilt",
        ".DS_Store",
        "thumbs.db",
    ];
    if let Some(parent) = output_zip.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let out_file = tokio::fs::File::create(output_zip).await?;
    let mut writer = async_zip::tokio::write::ZipFileWriter::with_tokio(out_file);

    let mut stack = vec![instance_root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let mut rd = tokio::fs::read_dir(&dir).await?;
        while let Some(entry) = rd.next_entry().await? {
            let path = entry.path();
            let file_name = entry.file_name().to_string_lossy().into_owned();
            if EXCLUDED_DIRS.contains(&file_name.as_str()) {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
            } else if path.is_file() {
                let rel = path
                    .strip_prefix(instance_root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                let data = tokio::fs::read(&path).await?;
                let builder = async_zip::ZipEntryBuilder::new(
                    async_zip::ZipString::from(rel.as_str()),
                    async_zip::Compression::Deflate,
                );
                let mut ew = writer
                    .write_entry_stream(builder)
                    .await
                    .map_err(|e| PrismError::Zip(e.to_string()))?;
                ew.write_all(&data).await?;
                ew.close()
                    .await
                    .map_err(|e| PrismError::Zip(e.to_string()))?;
            }
        }
    }

    writer
        .close()
        .await
        .map_err(|e| PrismError::Zip(e.to_string()))?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModListExportFormat {
    PlainText,
    Markdown,
    Csv,
    Json,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExportedModEntry {
    pub name: String,
    pub filename: String,
    pub enabled: bool,
}

/// Exports the instance's `mods/` directory listing in PlainText / Markdown / CSV / JSON (`ExportToModList.cpp`).
pub fn export_mod_list(mods_dir: &Path, format: ModListExportFormat) -> PrismResult<String> {
    let mut entries = Vec::new();
    if mods_dir.is_dir() {
        for item in std::fs::read_dir(mods_dir)? {
            let item = item?;
            let path = item.path();
            if !path.is_file() {
                continue;
            }
            let filename = item.file_name().to_string_lossy().into_owned();
            let enabled = !filename.ends_with(".disabled");
            let name = filename
                .trim_end_matches(".disabled")
                .trim_end_matches(".jar")
                .to_string();
            entries.push(ExportedModEntry {
                name,
                filename,
                enabled,
            });
        }
    }
    entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

    let out = match format {
        ModListExportFormat::PlainText => entries
            .iter()
            .map(|e| {
                if e.enabled {
                    e.filename.clone()
                } else {
                    format!("{} (disabled)", e.filename)
                }
            })
            .collect::<Vec<_>>()
            .join("\n"),
        ModListExportFormat::Markdown => {
            let mut s = String::from("| Mod | File | Enabled |\n| --- | --- | --- |\n");
            for e in &entries {
                s.push_str(&format!(
                    "| {} | `{}` | {} |\n",
                    e.name,
                    e.filename,
                    if e.enabled { "Yes" } else { "No" }
                ));
            }
            s
        }
        ModListExportFormat::Csv => {
            let mut s = String::from("name,filename,enabled\n");
            for e in &entries {
                s.push_str(&format!("\"{}\",\"{}\",{}\n", e.name, e.filename, e.enabled));
            }
            s
        }
        ModListExportFormat::Json => serde_json::to_string_pretty(&entries)?,
    };
    Ok(out)
}

fn map_mrpack_loader(deps: &BTreeMap<String, String>) -> (Option<String>, Option<String>) {
    let mappings = [
        ("fabric-loader", "net.fabricmc.fabric-loader"),
        ("quilt-loader", "org.quiltmc.quilt-loader"),
        ("neoforge", "net.neoforged"),
        ("forge", "net.minecraftforge"),
    ];
    for (k, uid) in mappings {
        if let Some(v) = deps.get(k) {
            return (Some(uid.to_string()), Some(v.clone()));
        }
    }
    (None, None)
}

fn map_curseforge_loader(id: &str) -> (Option<String>, Option<String>) {
    if let Some(v) = id.strip_prefix("forge-") {
        (Some("net.minecraftforge".into()), Some(v.into()))
    } else if let Some(v) = id.strip_prefix("neoforge-") {
        (Some("net.neoforged".into()), Some(v.into()))
    } else if let Some(v) = id.strip_prefix("fabric-") {
        (Some("net.fabricmc.fabric-loader".into()), Some(v.into()))
    } else if let Some(v) = id.strip_prefix("quilt-") {
        (Some("org.quiltmc.quilt-loader".into()), Some(v.into()))
    } else {
        (None, None)
    }
}

fn find_zip_entry(
    reader: &async_zip::tokio::read::fs::ZipFileReader,
    target: &str,
) -> Option<usize> {
    reader.file().entries().iter().enumerate().find_map(|(i, e)| {
        e.filename()
            .as_str()
            .ok()
            .filter(|n| n.replace('\\', "/") == target)
            .map(|_| i)
    })
}

async fn read_zip_entry(
    reader: &async_zip::tokio::read::fs::ZipFileReader,
    idx: usize,
) -> PrismResult<Vec<u8>> {
    let mut r = reader
        .reader_with_entry(idx)
        .await
        .map_err(|e| PrismError::Zip(e.to_string()))?;
    let mut buf = Vec::new();
    r.read_to_end(&mut buf).await?;
    Ok(buf)
}

async fn extract_zip_with_prefix(
    reader: &async_zip::tokio::read::fs::ZipFileReader,
    prefix: &str,
    dest_dir: &Path,
) -> PrismResult<()> {
    let count = reader.file().entries().len();
    for idx in 0..count {
        let raw_name = match reader.file().entries()[idx].filename().as_str() {
            Ok(n) => n.replace('\\', "/"),
            Err(_) => continue,
        };
        if raw_name.ends_with('/') {
            continue;
        }
        let rel = if prefix.is_empty() {
            raw_name.as_str()
        } else if let Some(stripped) = raw_name.strip_prefix(prefix) {
            stripped
        } else {
            continue;
        };
        let Some(target) = safe_join(dest_dir, rel) else {
            continue;
        };
        if let Some(parent) = target.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let bytes = read_zip_entry(reader, idx).await?;
        tokio::fs::write(&target, &bytes).await?;
    }
    Ok(())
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
