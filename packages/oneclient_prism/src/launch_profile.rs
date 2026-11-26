//! Prism `LaunchProfile` merger, `jarmods/` patcher, legacy Java launch planner,
//! legacy FML library catalog (1.3.2–1.5.2), and legacy virtual/resources asset reconstruction.
//!
//! Mirrors `launcher/minecraft/LaunchProfile.cpp`, `launcher/minecraft/launch/ModMinecraftJar.cpp`,
//! `launcher/minecraft/launch/ReconstructAssets.cpp`, `launcher/minecraft/update/LegacyFMLLibrariesTask.cpp`,
//! and `launcher/minecraft/MinecraftInstance.cpp`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use futures_util::io::{AsyncReadExt, AsyncWriteExt};
use serde::{Deserialize, Serialize};

use crate::instance_cfg::PrismInstanceConfig;
use crate::meta::{
    AssetIndexInfo, JavaAgent, Library, MetaClient, PrismVersion, RuntimeContext, VersionFile,
};
use crate::pack_profile::PackProfile;
use crate::{PrismError, PrismResult};

pub const DEFAULT_LEGACY_FML_LIBS_URL: &str = "https://files.prismlauncher.org/fmllibs/";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum LegacyLaunchMode {
    /// Modern OneSix / StandardLauncher (`mainClass` + `--username` etc.)
    Standard,
    /// Pre-1.6 / Beta / Classic (`legacyLaunch` trait — applet/legacy `mainClass` + user.dir redirect)
    Legacy,
    /// Alpha (`alphaLaunch` trait — legacy applet launch)
    Alpha,
}

/// Merged launch profile across all ordered components (`mmc-pack.json` + `patches/*.json` + Meta).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ResolvedLaunchProfile {
    pub minecraft_version: Option<String>,
    pub minecraft_version_type: Option<String>,
    pub main_class: Option<String>,
    pub applet_class: Option<String>,
    pub minecraft_arguments: Option<String>,
    pub main_jar: Option<Library>,
    pub asset_index: Option<AssetIndexInfo>,
    pub compatible_java_majors: Vec<u32>,
    pub compatible_java_name: Option<String>,
    pub traits: BTreeSet<String>,
    pub tweakers: Vec<String>,
    pub jvm_args: Vec<String>,
    pub agents: Vec<JavaAgent>,
    pub libraries: Vec<Library>,
    pub native_libraries: Vec<Library>,
    pub maven_files: Vec<Library>,
    pub jar_mods: Vec<Library>,
    pub mods: Vec<Library>,
    pub problems: Vec<String>,
}

impl ResolvedLaunchProfile {
    pub fn has_trait(&self, name: &str) -> bool {
        self.traits.contains(name)
    }

    pub fn launch_mode(&self) -> LegacyLaunchMode {
        if self.has_trait("alphaLaunch") {
            LegacyLaunchMode::Alpha
        } else if self.has_trait("legacyLaunch") {
            LegacyLaunchMode::Legacy
        } else {
            LegacyLaunchMode::Standard
        }
    }

    /// True if pre-1.6 texture packs folder (`texturepacks/`) is used instead of `resourcepacks/`.
    pub fn uses_texture_packs(&self) -> bool {
        self.has_trait("texturepacks")
    }

    pub fn hides_resource_packs(&self) -> bool {
        self.has_trait("no-texturepacks")
    }

    pub fn requires_first_thread_on_macos(&self) -> bool {
        self.has_trait("FirstThreadOnMacOS")
    }

    pub fn supports_quick_play_multiplayer(&self) -> bool {
        self.has_trait("feature:is_quick_play_multiplayer")
    }

    pub fn supports_quick_play_singleplayer(&self) -> bool {
        self.has_trait("feature:is_quick_play_singleplayer")
    }

    pub fn needs_legacy_fml_libs(&self) -> bool {
        self.has_trait("legacyFML")
    }

    pub fn supports_online_fixes(&self) -> bool {
        self.has_trait("legacyServices")
    }

    /// Applies one `VersionFile` on top of this profile, matching `LaunchProfile.cpp` semantics.
    pub fn apply_version_file(&mut self, vf: &VersionFile, ctx: &RuntimeContext) {
        if vf.uid == "net.minecraft" {
            if let Some(v) = &vf.version {
                self.minecraft_version = Some(v.clone());
            }
            if let Some(t) = &vf.version_type {
                self.minecraft_version_type = Some(t.clone());
            }
            if let Some(ai) = &vf.asset_index {
                self.asset_index = Some(ai.clone());
            } else if let Some(assets) = &vf.assets {
                self.asset_index = Some(AssetIndexInfo {
                    id: assets.clone(),
                    ..Default::default()
                });
            }
        }

        if let Some(mc) = vf.main_class.as_ref().filter(|s| !s.is_empty()) {
            self.main_class = Some(mc.clone());
        }
        if let Some(ac) = vf.applet_class.as_ref().filter(|s| !s.is_empty()) {
            self.applet_class = Some(ac.clone());
        }
        if let Some(args) = vf.minecraft_arguments.as_ref().filter(|s| !s.is_empty()) {
            self.minecraft_arguments = Some(args.clone());
        }
        if let Some(mj) = &vf.main_jar {
            self.main_jar = Some(mj.clone());
        }
        if let Some(name) = vf.compatible_java_name.as_ref().filter(|s| !s.is_empty()) {
            self.compatible_java_name = Some(name.clone());
        }

        for t in &vf.traits {
            self.traits.insert(t.clone());
        }

        // Tweakers: deduplicate by moving re-applied tweakers to the end
        for tw in &vf.tweakers {
            self.tweakers.retain(|existing| existing != tw);
            self.tweakers.push(tw.clone());
        }

        self.jvm_args.extend(vf.jvm_args.iter().cloned());
        self.agents.extend(vf.agents.iter().cloned());
        self.jar_mods.extend(vf.jar_mods.iter().cloned());
        self.maven_files.extend(vf.maven_files.iter().cloned());
        for major in &vf.compatible_java_majors {
            if !self.compatible_java_majors.contains(major) {
                self.compatible_java_majors.push(*major);
            }
        }

        for lib in &vf.libraries {
            if !lib.is_active(ctx) {
                continue;
            }
            if lib.is_native() {
                merge_library(&mut self.native_libraries, lib.clone());
            } else {
                merge_library(&mut self.libraries, lib.clone());
            }
        }

        for m in &vf.mods {
            if m.is_active(ctx) {
                merge_library(&mut self.mods, m.clone());
            }
        }
    }
}

/// Deduplicates by `group:artifact:classifier`, keeping the highest `PrismVersion` (`LaunchProfile.cpp`).
fn merge_library(target: &mut Vec<Library>, incoming: Library) {
    let Some(in_spec) = incoming.specifier() else {
        target.push(incoming);
        return;
    };
    let in_key = in_spec.dedup_key();
    let in_ver = PrismVersion::parse(&in_spec.version);

    if let Some(existing) = target
        .iter_mut()
        .find(|lib| lib.specifier().is_some_and(|s| s.dedup_key() == in_key))
    {
        let keep_new = existing
            .specifier()
            .is_none_or(|s| in_ver > PrismVersion::parse(&s.version));
        if keep_new {
            *existing = incoming;
        }
    } else {
        target.push(incoming);
    }
}

/// Loads and resolves a complete `ResolvedLaunchProfile` for an instance:
/// local `patches/<uid>.json` shadows Prism Meta for that component.
pub async fn resolve_launch_profile(
    instance_root: &Path,
    pack: &PackProfile,
    meta: Option<&MetaClient>,
    ctx: &RuntimeContext,
) -> PrismResult<ResolvedLaunchProfile> {
    let mut profile = ResolvedLaunchProfile::default();
    let patches_dir = instance_root.join("patches");

    for comp in &pack.components {
        if !comp.is_enabled() {
            continue;
        }
        let patch_path = patches_dir.join(format!("{}.json", comp.uid));
        let vf = if patch_path.is_file() {
            let mut loaded = VersionFile::load(&patch_path).await?;
            if loaded.uid != comp.uid {
                loaded.uid = comp.uid.clone();
            }
            loaded
        } else if let (Some(client), Some(ver)) = (meta, comp.effective_version()) {
            match client.fetch_version_file(&comp.uid, ver, None, false).await {
                Ok(vf) => vf,
                Err(err) => {
                    profile
                        .problems
                        .push(format!("failed to fetch {} {}: {}", comp.uid, ver, err));
                    continue;
                }
            }
        } else {
            profile.problems.push(format!(
                "component {} has no local patch and no Meta client/version",
                comp.uid
            ));
            continue;
        };

        profile.apply_version_file(&vf, ctx);
    }

    Ok(profile)
}

// =============================================================================
// JarMod Patching (`ModMinecraftJar.cpp` + `MMCZip.cpp:87-164`)
// =============================================================================

/// Builds `<game_root>/bin/minecraft.jar` by applying enabled `jar_mods` in reverse order
/// (later component overrides earlier), followed by `main_jar` with `META-INF` stripped.
pub async fn apply_jar_mods(
    main_jar_path: &Path,
    jar_mod_paths: &[PathBuf],
    output_jar_path: &Path,
) -> PrismResult<PathBuf> {
    if let Some(parent) = output_jar_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let out_file = tokio::fs::File::create(output_jar_path).await?;
    let mut writer = async_zip::tokio::write::ZipFileWriter::with_tokio(out_file);
    let mut added_paths: HashSet<String> = HashSet::new();

    // 1. Apply jar mods in reverse order so later components override earlier ones
    for mod_path in jar_mod_paths.iter().rev() {
        if !mod_path.is_file() {
            return Err(PrismError::NotFound(format!(
                "jar mod not found: {}",
                mod_path.display()
            )));
        }
        copy_zip_entries(mod_path, &mut writer, &mut added_paths, false).await?;
    }

    // 2. Apply vanilla main jar last, stripping any entry containing "META-INF"
    copy_zip_entries(main_jar_path, &mut writer, &mut added_paths, true).await?;

    writer
        .close()
        .await
        .map_err(|e| PrismError::Zip(format!("closing patched minecraft.jar: {e}")))?;
    Ok(output_jar_path.to_path_buf())
}

async fn copy_zip_entries(
    src_zip: &Path,
    writer: &mut async_zip::tokio::write::ZipFileWriter<tokio::fs::File>,
    added_paths: &mut HashSet<String>,
    strip_meta_inf: bool,
) -> PrismResult<()> {
    #[allow(deprecated)]
    let reader = async_zip::tokio::read::fs::ZipFileReader::new(src_zip)
        .await
        .map_err(|e| PrismError::Zip(format!("opening {}: {e}", src_zip.display())))?;

    let count = reader.file().entries().len();
    for idx in 0..count {
        let entry = &reader.file().entries()[idx];
        let name = entry
            .filename()
            .as_str()
            .map_err(|e| PrismError::Zip(format!("invalid filename in zip: {e}")))?
            .to_string();

        if name.ends_with('/') {
            continue;
        }
        if strip_meta_inf && name.contains("META-INF") {
            continue;
        }
        if !added_paths.insert(name.clone()) {
            continue;
        }

        let mut entry_reader = reader
            .reader_with_entry(idx)
            .await
            .map_err(|e| PrismError::Zip(format!("reading entry {name}: {e}")))?;
        let mut buf = Vec::new();
        entry_reader.read_to_end(&mut buf).await?;

        let builder = async_zip::ZipEntryBuilder::new(
            async_zip::ZipString::from(name.as_str()),
            async_zip::Compression::Deflate,
        );
        let mut entry_writer = writer
            .write_entry_stream(builder)
            .await
            .map_err(|e| PrismError::Zip(format!("writing entry {name}: {e}")))?;
        entry_writer.write_all(&buf).await?;
        entry_writer
            .close()
            .await
            .map_err(|e| PrismError::Zip(format!("closing entry {name}: {e}")))?;
    }
    Ok(())
}

// =============================================================================
// Legacy FML Libraries (Minecraft 1.3.2 – 1.5.2, `VersionFilterData.cpp:8-53`)
// =============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegacyFmlLib {
    pub filename: &'static str,
    pub sha1: &'static str,
}

/// Hardcoded FML libraries for Minecraft 1.3.2 – 1.5.2 fetched from `files.prismlauncher.org/fmllibs/`.
pub fn legacy_fml_libraries_for(mc_version: &str) -> Vec<LegacyFmlLib> {
    match mc_version {
        "1.3.2" => vec![
            LegacyFmlLib { filename: "argo-2.25.jar", sha1: "bb672829fde76cb163004752b86b0484bd0a7f4b" },
            LegacyFmlLib { filename: "guava-12.0.1.jar", sha1: "b8e78b9af7bf45900e14c6f958486b6ca682195f" },
            LegacyFmlLib { filename: "asm-all-4.0.jar", sha1: "98308890597acb64047f7e896638e0d98753ae82" },
        ],
        "1.4" | "1.4.1" | "1.4.2" | "1.4.3" | "1.4.4" | "1.4.5" | "1.4.6" | "1.4.7" => vec![
            LegacyFmlLib { filename: "argo-2.25.jar", sha1: "bb672829fde76cb163004752b86b0484bd0a7f4b" },
            LegacyFmlLib { filename: "guava-12.0.1.jar", sha1: "b8e78b9af7bf45900e14c6f958486b6ca682195f" },
            LegacyFmlLib { filename: "asm-all-4.0.jar", sha1: "98308890597acb64047f7e896638e0d98753ae82" },
            LegacyFmlLib { filename: "bcprov-jdk15on-147.jar", sha1: "b6f5d9926b0afbde9f4dbe3db88c5247be7794bb" },
        ],
        "1.5" | "1.5.1" => vec![
            LegacyFmlLib { filename: "argo-small-3.2.jar", sha1: "58912ea2858d168c50781f956fa5b59f0f7c6b51" },
            LegacyFmlLib { filename: "guava-14.0-rc3.jar", sha1: "931ae21fa8014c3ce686aaa621eae565fefb1a6a" },
            LegacyFmlLib { filename: "asm-all-4.1.jar", sha1: "054986e962b88d8660ae4566475658469595ef58" },
            LegacyFmlLib { filename: "bcprov-jdk15on-148.jar", sha1: "960dea7c9181ba0b17e8bab0c06a43f0a5f04e65" },
            LegacyFmlLib { filename: "deobfuscation_data_1.5.1.zip", sha1: "22e221a0d89516c1f721d6cab056a7e37471d0a6" },
            LegacyFmlLib { filename: "scala-library.jar", sha1: "458d046151ad179c85429ed7420ffb1eaf6ddf85" },
        ],
        "1.5.2" => vec![
            LegacyFmlLib { filename: "argo-small-3.2.jar", sha1: "58912ea2858d168c50781f956fa5b59f0f7c6b51" },
            LegacyFmlLib { filename: "guava-14.0-rc3.jar", sha1: "931ae21fa8014c3ce686aaa621eae565fefb1a6a" },
            LegacyFmlLib { filename: "asm-all-4.1.jar", sha1: "054986e962b88d8660ae4566475658469595ef58" },
            LegacyFmlLib { filename: "bcprov-jdk15on-148.jar", sha1: "960dea7c9181ba0b17e8bab0c06a43f0a5f04e65" },
            LegacyFmlLib { filename: "deobfuscation_data_1.5.2.zip", sha1: "446e55cd986582c70fcf12cb27bc00114c5adfd9" },
            LegacyFmlLib { filename: "scala-library.jar", sha1: "458d046151ad179c85429ed7420ffb1eaf6ddf85" },
        ],
        _ => Vec::new(),
    }
}

// =============================================================================
// Legacy Asset Reconstruction (`ReconstructAssets.cpp`)
// =============================================================================

#[derive(Debug, Deserialize)]
struct AssetIndexDocument {
    #[serde(default)]
    r#virtual: bool,
    #[serde(default)]
    map_to_resources: bool,
    #[serde(default)]
    objects: HashMap<String, AssetObject>,
}

#[derive(Debug, Deserialize)]
struct AssetObject {
    hash: String,
}

/// Reconstructs `assets/virtual/<id>/` (if `virtual: true`) or `<game_root>/resources/`
/// (if `map_to_resources: true`) for legacy Minecraft versions.
pub async fn reconstruct_legacy_assets(
    assets_dir: &Path,
    index_id: &str,
    game_root: &Path,
) -> PrismResult<Option<PathBuf>> {
    let index_path = assets_dir.join("indexes").join(format!("{index_id}.json"));
    if !index_path.is_file() {
        return Ok(None);
    }
    let text = tokio::fs::read_to_string(&index_path).await?;
    let doc: AssetIndexDocument = serde_json::from_str(&text)?;
    if !doc.r#virtual && !doc.map_to_resources {
        return Ok(None);
    }

    let target_root = if doc.map_to_resources {
        game_root.join("resources")
    } else {
        assets_dir.join("virtual").join(index_id)
    };
    tokio::fs::create_dir_all(&target_root).await?;

    let objects_dir = assets_dir.join("objects");
    for (rel_path, obj) in &doc.objects {
        if obj.hash.len() < 2 {
            continue;
        }
        let src = objects_dir.join(&obj.hash[..2]).join(&obj.hash);
        if !src.is_file() {
            continue;
        }
        let dst = target_root.join(rel_path);
        if let Some(parent) = dst.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        if !dst.is_file() {
            let _ = tokio::fs::copy(&src, &dst).await;
        }
    }

    Ok(Some(target_root))
}

// =============================================================================
// Complete Launch Command Plan
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrismLaunchPlan {
    pub mode: LegacyLaunchMode,
    pub java_path: PathBuf,
    pub working_dir: PathBuf,
    pub main_class: String,
    pub applet_class: Option<String>,
    pub classpath: Vec<PathBuf>,
    pub jvm_args: Vec<String>,
    pub game_args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub pre_load_command: Option<String>,
    pub pre_launch_command: Option<String>,
    pub wrapper_command: Option<String>,
    pub post_exit_command: Option<String>,
}

impl PrismLaunchPlan {
    /// Builds a complete JVM + Minecraft launch plan from a resolved profile, instance config,
    /// and token map (username, uuid, access token, assets dir, natives dir, etc.).
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        profile: &ResolvedLaunchProfile,
        cfg: &PrismInstanceConfig,
        java_path: PathBuf,
        java_major: u32,
        game_root: PathBuf,
        natives_dir: &Path,
        assets_dir: &Path,
        classpath: Vec<PathBuf>,
        agent_paths: &[(PathBuf, Option<String>)],
        tokens: &HashMap<String, String>,
        ctx: &RuntimeContext,
    ) -> PrismResult<Self> {
        let main_class = profile
            .main_class
            .clone()
            .ok_or_else(|| PrismError::Launch("resolved profile has no mainClass".into()))?;

        let mut jvm_args = Vec::new();
        let mut env = if cfg.override_env {
            cfg.env.clone()
        } else {
            BTreeMap::new()
        };

        // Memory flags
        let min_mem = if cfg.override_memory {
            cfg.min_mem_alloc
        } else {
            512
        };
        let max_mem = if cfg.override_memory {
            cfg.max_mem_alloc
        } else {
            4096
        };
        jvm_args.push(format!("-Xms{min_mem}m"));
        jvm_args.push(format!("-Xmx{max_mem}m"));
        if java_major <= 7 && cfg.override_memory && cfg.perm_gen > 0 {
            jvm_args.push(format!("-XX:PermSize={}m", cfg.perm_gen));
        }

        // macOS FirstThreadOnMacOS trait
        if ctx.system == "osx" && profile.requires_first_thread_on_macos() {
            jvm_args.push("-XstartOnFirstThread".to_string());
        }

        // Native library path + launcher brand properties
        jvm_args.push(format!("-Djava.library.path={}", natives_dir.display()));
        jvm_args.push("-Dminecraft.launcher.brand=OneClient-Prism".to_string());
        jvm_args.push("-Dminecraft.launcher.version=2.12.0".to_string());
        jvm_args.push(format!("-Dorg.prismlauncher.instance.name={}", cfg.name));

        // JarMod FML bypass flags (`MinecraftInstance.cpp:534-537`)
        if !profile.jar_mods.is_empty() {
            jvm_args.push("-Dfml.ignoreInvalidMinecraftCertificates=true".to_string());
            jvm_args.push("-Dfml.ignorePatchDiscrepancies=true".to_string());
        }

        // Legacy online fixes on Java 9+ (`MinecraftInstance.cpp:667-670`)
        if cfg.override_legacy_settings && cfg.online_fixes && profile.supports_online_fixes() && java_major >= 9 {
            jvm_args.push("--add-opens".to_string());
            jvm_args.push("java.base/java.net=ALL-UNNAMED".to_string());
        }

        // Native workarounds (OpenAL / GLFW / SDL)
        if cfg.override_native_workarounds {
            if cfg.use_native_openal && !cfg.custom_openal_path.is_empty() {
                jvm_args.push(format!(
                    "-Dorg.lwjgl.openal.libname={}",
                    cfg.custom_openal_path
                ));
            }
            if cfg.use_native_glfw && !cfg.custom_glfw_path.is_empty() {
                jvm_args.push(format!("-Dorg.lwjgl.glfw.libname={}", cfg.custom_glfw_path));
            }
        }

        // Performance toggles
        if cfg.override_performance {
            if cfg.use_discrete_gpu {
                env.insert("DRI_PRIME".to_string(), "1".to_string());
                env.insert("__NV_PRIME_RENDER_OFFLOAD".to_string(), "1".to_string());
                env.insert(
                    "__GLX_VENDOR_LIBRARY_NAME".to_string(),
                    "nvidia".to_string(),
                );
            }
            if cfg.use_zink {
                env.insert("MESA_LOADER_DRIVER_OVERRIDE".to_string(), "zink".to_string());
            }
            if cfg.enable_mangohud {
                env.insert("MANGOHUD".to_string(), "1".to_string());
            }
        }

        // Profile +jvmArgs with token substitution
        for arg in &profile.jvm_args {
            jvm_args.push(substitute_tokens(arg, tokens));
        }

        // Java agents (`+agents`)
        for (path, arg) in agent_paths {
            match arg {
                Some(a) if !a.is_empty() => {
                    jvm_args.push(format!("-javaagent:{}={a}", path.display()));
                }
                _ => jvm_args.push(format!("-javaagent:{}", path.display())),
            }
        }

        // User custom JVM args
        if cfg.override_java_args && !cfg.jvm_args.trim().is_empty() {
            for part in cfg.jvm_args.split_whitespace() {
                jvm_args.push(part.to_string());
            }
        }

        // Minecraft arguments
        let mut game_args = Vec::new();
        if let Some(raw_args) = &profile.minecraft_arguments {
            for part in raw_args.split_whitespace() {
                game_args.push(substitute_tokens(part, tokens));
            }
        } else {
            // Sensible fallback for legacy profiles lacking minecraftArguments
            if let Some(user) = tokens.get("auth_player_name") {
                game_args.push(user.clone());
            }
            if let Some(sess) = tokens.get("auth_session") {
                game_args.push(sess.clone());
            }
        }

        // Tweakers (`+tweakers` -> `--tweakClass <t>`)
        for tweaker in &profile.tweakers {
            game_args.push("--tweakClass".to_string());
            game_args.push(tweaker.clone());
        }

        // Window dimensions
        if cfg.override_window {
            if cfg.launch_maximized {
                game_args.push("--fullscreen".to_string());
            } else {
                game_args.push("--width".to_string());
                game_args.push(cfg.minecraft_win_width.to_string());
                game_args.push("--height".to_string());
                game_args.push(cfg.minecraft_win_height.to_string());
            }
        }

        // Quick join server / world
        if cfg.join_server_on_launch && !cfg.join_server_on_launch_address.trim().is_empty() {
            let addr = cfg.join_server_on_launch_address.trim();
            if profile.supports_quick_play_multiplayer() {
                game_args.push("--quickPlayMultiplayer".to_string());
                game_args.push(addr.to_string());
            } else {
                let (host, port) = match addr.rsplit_once(':') {
                    Some((h, p)) if p.parse::<u16>().is_ok() => (h, p),
                    _ => (addr, "25565"),
                };
                game_args.push("--server".to_string());
                game_args.push(host.to_string());
                game_args.push("--port".to_string());
                game_args.push(port.to_string());
            }
        } else if !cfg.join_world_on_launch.trim().is_empty()
            && profile.supports_quick_play_singleplayer()
        {
            game_args.push("--quickPlaySingleplayer".to_string());
            game_args.push(cfg.join_world_on_launch.trim().to_string());
        }

        let _ = assets_dir;

        let wrapper_command = if cfg.override_commands && !cfg.wrapper_command.trim().is_empty() {
            Some(cfg.wrapper_command.clone())
        } else if cfg.override_performance && cfg.enable_feral_gamemode {
            Some("gamemoderun".to_string())
        } else {
            None
        };

        Ok(Self {
            mode: profile.launch_mode(),
            java_path,
            working_dir: game_root,
            main_class,
            applet_class: profile.applet_class.clone(),
            classpath,
            jvm_args,
            game_args,
            env,
            pre_load_command: (cfg.override_commands && !cfg.pre_load_command.trim().is_empty())
                .then(|| cfg.pre_load_command.clone()),
            pre_launch_command: (cfg.override_commands && !cfg.pre_launch_command.trim().is_empty())
                .then(|| cfg.pre_launch_command.clone()),
            wrapper_command,
            post_exit_command: (cfg.override_commands && !cfg.post_exit_command.trim().is_empty())
                .then(|| cfg.post_exit_command.clone()),
        })
    }
}

fn substitute_tokens(input: &str, tokens: &HashMap<String, String>) -> String {
    let mut out = input.to_string();
    for (k, v) in tokens {
        let placeholder = format!("${{{k}}}");
        if out.contains(&placeholder) {
            out = out.replace(&placeholder, v);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_profiles_and_deduplicates_libraries() {
        let ctx = RuntimeContext {
            system: "linux".into(),
            arch: "x86_64".into(),
            arch_bits: "64".into(),
            os_version: String::new(),
        };
        let mc = VersionFile {
            uid: "net.minecraft".into(),
            version: Some("1.7.10".into()),
            main_class: Some("net.minecraft.client.main.Main".into()),
            traits: vec!["texturepacks".into(), "legacyServices".into()],
            libraries: vec![Library {
                name: "org.ow2.asm:asm-all:4.1".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let liteloader = VersionFile {
            uid: "com.mumfrey.liteloader".into(),
            version: Some("1.7.10".into()),
            main_class: Some("net.minecraft.launchwrapper.Launch".into()),
            tweakers: vec!["com.mumfrey.liteloader.launch.LiteLoaderTweaker".into()],
            libraries: vec![Library {
                name: "org.ow2.asm:asm-all:5.0.3".into(),
                ..Default::default()
            }],
            ..Default::default()
        };

        let mut resolved = ResolvedLaunchProfile::default();
        resolved.apply_version_file(&mc, &ctx);
        resolved.apply_version_file(&liteloader, &ctx);

        assert_eq!(
            resolved.main_class.as_deref(),
            Some("net.minecraft.launchwrapper.Launch")
        );
        assert_eq!(resolved.libraries.len(), 1);
        assert_eq!(resolved.libraries[0].name, "org.ow2.asm:asm-all:5.0.3");
        assert!(resolved.uses_texture_packs());
        assert!(resolved.supports_online_fixes());
        assert_eq!(
            resolved.tweakers,
            vec!["com.mumfrey.liteloader.launch.LiteLoaderTweaker"]
        );
    }
}
