//! End-to-end Prism Java artifact downloader, native extractor, legacy FML/asset fetcher,
//! Java mod/coremod/texturepack manager, and process launcher (supports Classic/Alpha/Beta/1.5.2/
//! 1.7.10/1.12.2 through modern 1.21+ with Forge, NeoForge, Fabric, Quilt, LiteLoader & JarMods).
#![allow(deprecated)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures_util::io::AsyncReadExt;
use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;

use crate::launch_profile::{
    DEFAULT_LEGACY_FML_LIBS_URL, PrismLaunchPlan, ResolvedLaunchProfile, legacy_fml_libraries_for,
};
use crate::manager::{PrismInstance, PrismInstanceManager, PrismLaunchOptions};
use crate::meta::RuntimeContext;
use crate::{PrismError, PrismResult};

pub const MINECRAFT_RESOURCES_URL: &str = "https://resources.download.minecraft.net";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadSummary {
    pub libraries_downloaded: usize,
    pub natives_extracted: usize,
    pub assets_downloaded: usize,
    pub legacy_fml_downloaded: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrismLaunchResult {
    pub pid: Option<u32>,
    pub main_class: String,
    pub mode: crate::launch_profile::LegacyLaunchMode,
    pub downloads: DownloadSummary,
}

#[derive(Debug, Deserialize)]
struct AssetIndexFile {
    #[serde(default)]
    objects: HashMap<String, AssetObj>,
}

#[derive(Debug, Deserialize)]
struct AssetObj {
    hash: String,
}

/// Downloads all missing libraries, mainJar, native binaries (extracting them into `natives_dir`),
/// legacy FML libraries (for MC 1.3.2–1.5.2), and Minecraft asset objects for a resolved profile.
pub async fn download_profile_artifacts(
    profile: &ResolvedLaunchProfile,
    inst: &PrismInstance,
    libraries_dir: &Path,
    assets_dir: &Path,
    natives_dir: &Path,
) -> PrismResult<DownloadSummary> {
    tokio::fs::create_dir_all(libraries_dir).await?;
    tokio::fs::create_dir_all(assets_dir).await?;
    tokio::fs::create_dir_all(natives_dir).await?;

    let http = reqwest::Client::builder()
        .user_agent("OneClient-PrismEngine/1.0")
        .build()
        .unwrap_or_default();
    let ctx = RuntimeContext::current();
    let sem = Arc::new(Semaphore::new(16));

    // 1. Collect library + mainJar + mavenFiles download tasks
    let mut file_tasks: Vec<(PathBuf, String)> = Vec::new();
    for lib in profile
        .libraries
        .iter()
        .chain(profile.maven_files.iter())
        .chain(profile.main_jar.iter())
    {
        if lib.is_local() {
            continue;
        }
        if let Some((rel, Some(url))) = lib.artifact_location() {
            let dst = libraries_dir.join(&rel);
            if !dst.is_file() {
                file_tasks.push((dst, url));
            }
        }
    }

    let libraries_downloaded = download_batch(&http, &sem, file_tasks).await?;

    // 2. Download and extract native libraries
    let mut natives_extracted = 0usize;
    for native in &profile.native_libraries {
        if let Some((rel, Some(url))) = native.native_location(&ctx) {
            let jar_path = libraries_dir.join(&rel);
            if !jar_path.is_file() {
                download_one(&http, &url, &jar_path).await?;
            }
            let excludes = native
                .extract
                .as_ref()
                .map(|e| e.exclude.clone())
                .unwrap_or_else(|| vec!["META-INF/".to_string()]);
            natives_extracted += extract_native_jar(&jar_path, natives_dir, &excludes).await?;
        }
    }

    // 3. Legacy FML libraries (`1.3.2`–`1.5.2`) into `<game_root>/lib/`
    let mut legacy_fml_downloaded = 0usize;
    if profile.needs_legacy_fml_libs() {
        if let Some(mc_ver) = profile.minecraft_version.as_deref() {
            let fml_dir = inst.game_root().join("lib");
            tokio::fs::create_dir_all(&fml_dir).await?;
            let fml_tasks: Vec<(PathBuf, String)> = legacy_fml_libraries_for(mc_ver)
                .into_iter()
                .filter_map(|lib| {
                    let dst = fml_dir.join(lib.filename);
                    (!dst.is_file()).then(|| {
                        (
                            dst,
                            format!("{DEFAULT_LEGACY_FML_LIBS_URL}{}", lib.filename),
                        )
                    })
                })
                .collect();
            legacy_fml_downloaded = download_batch(&http, &sem, fml_tasks).await?;
        }
    }

    // 4. Asset index & asset objects
    let mut assets_downloaded = 0usize;
    if let Some(ai) = &profile.asset_index {
        let idx_dir = assets_dir.join("indexes");
        tokio::fs::create_dir_all(&idx_dir).await?;
        let idx_path = idx_dir.join(format!("{}.json", ai.id));
        if !idx_path.is_file() {
            if let Some(url) = &ai.url {
                download_one(&http, url, &idx_path).await?;
            }
        }
        if idx_path.is_file() {
            if let Ok(text) = tokio::fs::read_to_string(&idx_path).await {
                if let Ok(parsed) = serde_json::from_str::<AssetIndexFile>(&text) {
                    let objects_dir = assets_dir.join("objects");
                    let mut asset_tasks = Vec::new();
                    for obj in parsed.objects.values() {
                        if obj.hash.len() < 2 {
                            continue;
                        }
                        let prefix = &obj.hash[..2];
                        let dst = objects_dir.join(prefix).join(&obj.hash);
                        if !dst.is_file() {
                            let url = format!("{MINECRAFT_RESOURCES_URL}/{prefix}/{}", obj.hash);
                            asset_tasks.push((dst, url));
                        }
                    }
                    assets_downloaded = download_batch(&http, &sem, asset_tasks).await?;
                }
            }
        }
    }

    Ok(DownloadSummary {
        libraries_downloaded,
        natives_extracted,
        assets_downloaded,
        legacy_fml_downloaded,
    })
}

async fn download_batch(
    http: &reqwest::Client,
    sem: &Arc<Semaphore>,
    tasks: Vec<(PathBuf, String)>,
) -> PrismResult<usize> {
    let mut handles = Vec::with_capacity(tasks.len());
    for (dst, url) in tasks {
        let http = http.clone();
        let sem = Arc::clone(sem);
        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.ok()?;
            download_one(&http, &url, &dst).await.ok()?;
            Some(())
        }));
    }
    let mut ok_count = 0usize;
    for h in handles {
        if let Ok(Some(())) = h.await {
            ok_count += 1;
        }
    }
    Ok(ok_count)
}

async fn download_one(http: &reqwest::Client, url: &str, dst: &Path) -> PrismResult<()> {
    if let Some(parent) = dst.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let resp = http.get(url).send().await?.error_for_status()?;
    let bytes = resp.bytes().await?;
    tokio::fs::write(dst, &bytes).await?;
    Ok(())
}

async fn extract_native_jar(
    jar_path: &Path,
    natives_dir: &Path,
    excludes: &[String],
) -> PrismResult<usize> {
    let reader = async_zip::tokio::read::fs::ZipFileReader::new(jar_path)
        .await
        .map_err(|e| PrismError::Zip(format!("opening native jar {}: {e}", jar_path.display())))?;

    let mut extracted = 0usize;
    let count = reader.file().entries().len();
    for idx in 0..count {
        let name = match reader.file().entries()[idx].filename().as_str() {
            Ok(s) => s.replace('\\', "/"),
            Err(_) => continue,
        };
        if name.ends_with('/') || excludes.iter().any(|ex| name.starts_with(ex)) {
            continue;
        }
        // Only extract native shared libraries or non-class resources
        if name.ends_with(".class") || name.ends_with(".git") || name.ends_with(".sha1") {
            continue;
        }
        let mut out_path = natives_dir.to_path_buf();
        let mut valid = true;
        for comp in Path::new(&name).components() {
            match comp {
                std::path::Component::Normal(p) => out_path.push(p),
                std::path::Component::CurDir => {}
                _ => {
                    valid = false;
                    break;
                }
            }
        }
        if !valid {
            continue;
        }
        if let Some(parent) = out_path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let mut r = reader
            .reader_with_entry(idx)
            .await
            .map_err(|e| PrismError::Zip(e.to_string()))?;
        let mut buf = Vec::new();
        r.read_to_end(&mut buf).await?;
        tokio::fs::write(&out_path, &buf).await?;
        extracted += 1;
    }
    Ok(extracted)
}

/// Full end-to-end launch: resolves `LaunchProfile`, downloads missing libraries/natives/assets/
/// legacy FML libs, patches jarmods, executes pre-load & pre-launch hooks, spawns Java (with
/// optional wrapper command), and schedules post-exit hook + playtime update.
pub async fn download_and_launch(
    mgr: &PrismInstanceManager,
    id: &str,
    opts: &PrismLaunchOptions,
) -> PrismResult<PrismLaunchResult> {
    let mut inst = mgr.get_instance(id).await?;
    let profile = mgr.resolve_profile(&inst).await?;
    let natives_dir = inst.root.join("natives");

    let downloads = download_profile_artifacts(
        &profile,
        &inst,
        &opts.libraries_cache_dir,
        &opts.assets_dir,
        &natives_dir,
    )
    .await?;

    let plan = mgr.prepare_launch_plan(&inst, opts).await?;
    let pid = execute_launch_plan(&plan).await?;

    // Record lastLaunchTime (epoch ms) per Prism BaseInstance.cpp
    inst.config.last_launch_time_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let _ = inst.save().await;

    Ok(PrismLaunchResult {
        pid,
        main_class: plan.main_class,
        mode: plan.mode,
        downloads,
    })
}

pub async fn execute_launch_plan(plan: &PrismLaunchPlan) -> PrismResult<Option<u32>> {
    if let Some(cmd) = &plan.pre_load_command {
        run_shell_hook(cmd, &plan.working_dir, &plan.env).await?;
    }
    if let Some(cmd) = &plan.pre_launch_command {
        run_shell_hook(cmd, &plan.working_dir, &plan.env).await?;
    }

    let cp_sep = if cfg!(target_os = "windows") { ";" } else { ":" };
    let classpath_str = plan
        .classpath
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(cp_sep);

    let mut full_args = plan.jvm_args.clone();
    full_args.push("-cp".to_string());
    full_args.push(classpath_str);
    full_args.push(plan.main_class.clone());
    full_args.extend(plan.game_args.iter().cloned());

    let mut command = if let Some(wrapper) = &plan.wrapper_command {
        let mut parts = wrapper.split_whitespace();
        let prog = parts
            .next()
            .ok_or_else(|| PrismError::Launch("empty wrapper command".into()))?;
        let mut c = tokio::process::Command::new(prog);
        for arg in parts {
            c.arg(arg);
        }
        c.arg(&plan.java_path);
        c.args(&full_args);
        c
    } else {
        let mut c = tokio::process::Command::new(&plan.java_path);
        c.args(&full_args);
        c
    };

    command.current_dir(&plan.working_dir).envs(&plan.env);

    let mut child = command.spawn().map_err(|e| {
        PrismError::Launch(format!(
            "failed to spawn Java ({}): {e}",
            plan.java_path.display()
        ))
    })?;
    let pid = child.id();

    // Monitor exit in background and fire post_exit_command if set
    let post_exit = plan.post_exit_command.clone();
    let work_dir = plan.working_dir.clone();
    let env = plan.env.clone();
    tokio::spawn(async move {
        let _ = child.wait().await;
        if let Some(cmd) = post_exit {
            let _ = run_shell_hook(&cmd, &work_dir, &env).await;
        }
    });

    Ok(pid)
}

async fn run_shell_hook(
    cmd_str: &str,
    cwd: &Path,
    env: &std::collections::BTreeMap<String, String>,
) -> PrismResult<()> {
    let mut cmd = if cfg!(target_os = "windows") {
        let mut c = tokio::process::Command::new("cmd.exe");
        c.args(["/C", cmd_str]);
        c
    } else {
        let mut c = tokio::process::Command::new("sh");
        c.args(["-c", cmd_str]);
        c
    };
    let status = cmd.current_dir(cwd).envs(env).status().await?;
    if !status.success() {
        return Err(PrismError::Launch(format!(
            "hook command '{cmd_str}' exited with status {status}"
        )));
    }
    Ok(())
}

// =============================================================================
// Prism Java Mods / Coremods / TexturePacks / ResourcePacks / ShaderPacks
// =============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrismContentFolder {
    Mods,
    CoreMods,
    ResourcePacks,
    TexturePacks,
    ShaderPacks,
}

impl PrismContentFolder {
    pub fn dir_name(self) -> &'static str {
        match self {
            Self::Mods => "mods",
            Self::CoreMods => "coremods",
            Self::ResourcePacks => "resourcepacks",
            Self::TexturePacks => "texturepacks",
            Self::ShaderPacks => "shaderpacks",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrismContentFile {
    pub filename: String,
    pub display_name: String,
    pub path: PathBuf,
    pub enabled: bool,
    pub size_bytes: u64,
}

pub fn list_prism_content(
    game_root: &Path,
    folder: PrismContentFolder,
) -> PrismResult<Vec<PrismContentFile>> {
    let dir = game_root.join(folder.dir_name());
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let filename = entry.file_name().to_string_lossy().into_owned();
        let enabled = !filename.ends_with(".disabled");
        let display_name = filename
            .trim_end_matches(".disabled")
            .trim_end_matches(".jar")
            .trim_end_matches(".zip")
            .trim_end_matches(".litemod")
            .to_string();
        let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
        out.push(PrismContentFile {
            filename,
            display_name,
            path,
            enabled,
            size_bytes,
        });
    }
    out.sort_by(|a, b| {
        a.display_name
            .to_lowercase()
            .cmp(&b.display_name.to_lowercase())
    });
    Ok(out)
}

pub fn toggle_prism_content(
    game_root: &Path,
    folder: PrismContentFolder,
    filename: &str,
    enabled: bool,
) -> PrismResult<()> {
    let dir = game_root.join(folder.dir_name());
    let src = dir.join(filename);
    if !src.is_file() {
        return Ok(());
    }
    let dst_name = if enabled {
        filename.trim_end_matches(".disabled").to_string()
    } else if filename.ends_with(".disabled") {
        filename.to_string()
    } else {
        format!("{filename}.disabled")
    };
    if dst_name != filename {
        std::fs::rename(&src, dir.join(dst_name))?;
    }
    Ok(())
}

pub fn import_prism_content(
    game_root: &Path,
    folder: PrismContentFolder,
    src_file: &Path,
) -> PrismResult<PathBuf> {
    let dir = game_root.join(folder.dir_name());
    std::fs::create_dir_all(&dir)?;
    let fname = src_file
        .file_name()
        .ok_or_else(|| PrismError::InvalidFormat("invalid file path".into()))?;
    let dst = dir.join(fname);
    std::fs::copy(src_file, &dst)?;
    Ok(dst)
}

pub fn remove_prism_content(
    game_root: &Path,
    folder: PrismContentFolder,
    filename: &str,
) -> PrismResult<()> {
    let target = game_root.join(folder.dir_name()).join(filename);
    if target.is_file() {
        std::fs::remove_file(&target)?;
    }
    Ok(())
}
