//! High-level `PrismInstanceManager` for creating, loading, importing, modifying,
//! and launching Prism/MultiMC-format Java instances natively inside OneClient.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::instance_cfg::PrismInstanceConfig;
use crate::launch_profile::{
    PrismLaunchPlan, ResolvedLaunchProfile, apply_jar_mods, reconstruct_legacy_assets,
    resolve_launch_profile,
};
use crate::meta::{MetaClient, RuntimeContext, VersionFile};
use crate::modpack::{export_prism_zip, import_modpack_archive};
use crate::pack_profile::{
    InstGroupsFile, PackComponent, PackProfile, build_agent_patch, build_custom_jar_patch,
    build_jarmod_patch,
};
use crate::{PrismError, PrismResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrismInstanceSummary {
    pub id: String,
    pub path: PathBuf,
    pub name: String,
    pub icon_key: String,
    pub group: Option<String>,
    pub mc_version: Option<String>,
    pub loader_summary: String,
    pub total_time_played_secs: i64,
    pub last_launch_time_ms: i64,
    pub notes: String,
    pub component_count: usize,
    pub has_custom_patches: bool,
    pub has_jar_mods: bool,
}

#[derive(Debug, Clone)]
pub struct PrismInstance {
    pub id: String,
    pub root: PathBuf,
    pub config: PrismInstanceConfig,
    pub pack: PackProfile,
}

impl PrismInstance {
    pub fn game_root(&self) -> PathBuf {
        PrismInstanceConfig::resolve_game_root(&self.root)
    }

    pub fn patches_dir(&self) -> PathBuf {
        self.root.join("patches")
    }

    pub fn jarmods_dir(&self) -> PathBuf {
        self.root.join("jarmods")
    }

    pub fn libraries_dir(&self) -> PathBuf {
        self.root.join("libraries")
    }

    pub async fn load(root: PathBuf) -> PrismResult<Self> {
        let id = root
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| PrismError::InvalidFormat("invalid instance directory name".into()))?
            .to_string();
        let config = PrismInstanceConfig::load(&root.join("instance.cfg")).await?;
        let pack_path = root.join("mmc-pack.json");
        let pack = if pack_path.is_file() {
            PackProfile::load(&pack_path).await?
        } else {
            PackProfile::default()
        };
        Ok(Self {
            id,
            root,
            config,
            pack,
        })
    }

    pub async fn save(&self) -> PrismResult<()> {
        self.config.save(&self.root.join("instance.cfg")).await?;
        self.pack.save(&self.root.join("mmc-pack.json")).await?;
        Ok(())
    }

    pub fn summary(&self, groups: &InstGroupsFile) -> PrismInstanceSummary {
        let mc_version = self.pack.minecraft_version().map(str::to_string);
        let loaders: Vec<String> = self
            .pack
            .components
            .iter()
            .filter(|c| {
                c.is_enabled() && crate::pack_profile::KNOWN_MODLOADERS.contains(&c.uid.as_str())
            })
            .map(|c| {
                let ver = c.effective_version().unwrap_or("");
                let short = match c.uid.as_str() {
                    "net.minecraftforge" => "Forge",
                    "net.neoforged" => "NeoForge",
                    "net.fabricmc.fabric-loader" => "Fabric",
                    "org.quiltmc.quilt-loader" => "Quilt",
                    "com.mumfrey.liteloader" => "LiteLoader",
                    other => other,
                };
                if ver.is_empty() {
                    short.to_string()
                } else {
                    format!("{short} {ver}")
                }
            })
            .collect();

        let patches_dir = self.patches_dir();
        let has_custom_patches = patches_dir.is_dir()
            && std::fs::read_dir(&patches_dir)
                .map(|mut rd| rd.next().is_some())
                .unwrap_or(false);
        let has_jar_mods = self
            .pack
            .components
            .iter()
            .any(|c| c.uid.starts_with("custom.jarmod."));

        PrismInstanceSummary {
            id: self.id.clone(),
            path: self.root.clone(),
            name: self.config.name.clone(),
            icon_key: self.config.icon_key.clone(),
            group: groups.group_of(&self.id).map(str::to_string),
            mc_version,
            loader_summary: if loaders.is_empty() {
                "Vanilla".to_string()
            } else {
                loaders.join(" + ")
            },
            total_time_played_secs: self.config.total_time_played_secs,
            last_launch_time_ms: self.config.last_launch_time_ms,
            notes: self.config.notes.clone(),
            component_count: self.pack.components.len(),
            has_custom_patches,
            has_jar_mods,
        }
    }

    /// Customize a component by writing its Meta `VersionFile` into `patches/<uid>.json`.
    pub async fn customize_component(&self, uid: &str, vf: &VersionFile) -> PrismResult<PathBuf> {
        let path = self.patches_dir().join(format!("{uid}.json"));
        vf.save(&path).await?;
        Ok(path)
    }

    /// Revert a customized component by deleting `patches/<uid>.json`.
    pub async fn revert_component(&self, uid: &str) -> PrismResult<bool> {
        let path = self.patches_dir().join(format!("{uid}.json"));
        if path.is_file() {
            tokio::fs::remove_file(&path).await?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Installs a jar mod into `jarmods/`, generates `patches/custom.jarmod.<uuid>.json`,
    /// and registers the component in `mmc-pack.json`.
    pub async fn install_jar_mod(&mut self, src_jar: &Path) -> PrismResult<String> {
        let display_name = src_jar
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("jarmod.jar")
            .to_string();
        let (uid, vf) = build_jarmod_patch(&display_name, &format!("{}.jar", uuid::Uuid::new_v4().simple()));
        let filename = vf.jar_mods[0]
            .mmc_filename
            .clone()
            .unwrap_or_else(|| "jarmod.jar".to_string());

        let dst_dir = self.jarmods_dir();
        tokio::fs::create_dir_all(&dst_dir).await?;
        tokio::fs::copy(src_jar, dst_dir.join(&filename)).await?;
        vf.save(&self.patches_dir().join(format!("{uid}.json")))
            .await?;

        let mut comp = PackComponent::new(&uid, "1");
        comp.cached_name = Some(display_name);
        self.pack.components.push(comp);
        self.save().await?;
        Ok(uid)
    }

    /// Replaces the Minecraft main jar with a custom jar via `patches/customjar.json`.
    pub async fn install_custom_jar(&mut self, src_jar: &Path) -> PrismResult<()> {
        let display_name = src_jar
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("customjar.jar")
            .to_string();
        let libs_dir = self.libraries_dir();
        tokio::fs::create_dir_all(&libs_dir).await?;
        tokio::fs::copy(src_jar, libs_dir.join("customjar-1.jar")).await?;

        let vf = build_custom_jar_patch(&display_name);
        vf.save(&self.patches_dir().join("customjar.json")).await?;
        let mut comp = PackComponent::new("customjar", "1");
        comp.cached_name = Some(display_name);
        self.pack.set_component(comp);
        self.save().await?;
        Ok(())
    }

    /// Installs a `-javaagent` jar into `libraries/` and registers `patches/custom.agent.<uuid>.json`.
    pub async fn install_java_agent(
        &mut self,
        src_jar: &Path,
        argument: Option<String>,
    ) -> PrismResult<String> {
        let display_name = src_jar
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("agent.jar")
            .to_string();
        let filename = format!("{}.jar", uuid::Uuid::new_v4().simple());
        let (uid, vf) = build_agent_patch(&display_name, &filename, argument);
        let libs_dir = self.libraries_dir();
        tokio::fs::create_dir_all(&libs_dir).await?;
        tokio::fs::copy(src_jar, libs_dir.join(&filename)).await?;
        vf.save(&self.patches_dir().join(format!("{uid}.json")))
            .await?;

        let mut comp = PackComponent::new(&uid, "1");
        comp.cached_name = Some(display_name);
        self.pack.components.push(comp);
        self.save().await?;
        Ok(uid)
    }
}

#[derive(Debug, Clone)]
pub struct PrismLaunchAccount {
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    pub account_type: String,
    pub is_offline: bool,
}

impl PrismLaunchAccount {
    pub fn offline(username: impl Into<String>) -> Self {
        let username = username.into();
        let uuid = uuid::Uuid::new_v4().simple().to_string();
        Self {
            username,
            uuid,
            access_token: "0".to_string(),
            account_type: "legacy".to_string(),
            is_offline: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PrismLaunchOptions {
    pub java_path: PathBuf,
    pub java_major: u32,
    pub libraries_cache_dir: PathBuf,
    pub assets_dir: PathBuf,
    pub account: PrismLaunchAccount,
}

#[derive(Debug, Clone)]
pub struct PrismInstanceManager {
    data_root: PathBuf,
    meta: MetaClient,
}

impl PrismInstanceManager {
    pub fn new(data_root: PathBuf, meta_url_override: Option<String>) -> Self {
        let meta = MetaClient::new(data_root.join("meta"), meta_url_override);
        Self { data_root, meta }
    }

    pub fn instances_dir(&self) -> PathBuf {
        self.data_root.join("instances")
    }

    pub fn groups_path(&self) -> PathBuf {
        self.data_root.join("instgroups.json")
    }

    pub fn meta_client(&self) -> &MetaClient {
        &self.meta
    }

    pub async fn load_groups(&self) -> InstGroupsFile {
        let primary = self.groups_path();
        if primary.is_file() {
            if let Ok(g) = InstGroupsFile::load(&primary).await {
                return g;
            }
        }
        // Automatic legacy migration from `<instances_dir>/instgroups.json`
        let legacy = self.instances_dir().join("instgroups.json");
        if legacy.is_file() {
            if let Ok(g) = InstGroupsFile::load(&legacy).await {
                let _ = g.save(&primary).await;
                return g;
            }
        }
        InstGroupsFile::default()
    }

    pub async fn save_groups(&self, groups: &InstGroupsFile) -> PrismResult<()> {
        groups.save(&self.groups_path()).await
    }

    pub async fn list_instances(&self) -> PrismResult<Vec<PrismInstanceSummary>> {
        let dir = self.instances_dir();
        if !dir.is_dir() {
            return Ok(Vec::new());
        }
        let groups = self.load_groups().await;
        let mut out = Vec::new();
        let mut rd = tokio::fs::read_dir(&dir).await?;
        while let Some(entry) = rd.next_entry().await? {
            let folder = entry.file_name().to_string_lossy().into_owned();
            if folder.starts_with(['.', '_']) || !entry.path().is_dir() {
                continue;
            }
            if !entry.path().join("instance.cfg").is_file() {
                continue;
            }
            if let Ok(inst) = PrismInstance::load(entry.path()).await {
                out.push(inst.summary(&groups));
            }
        }
        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        Ok(out)
    }

    pub async fn get_instance(&self, id: &str) -> PrismResult<PrismInstance> {
        let path = self.instances_dir().join(id);
        if !path.is_dir() {
            return Err(PrismError::NotFound(format!("prism instance '{id}'")));
        }
        PrismInstance::load(path).await
    }

    /// Creates a new Prism-format instance (supports modern + legacy Alpha/Beta/Forge/LiteLoader).
    pub async fn create_instance(
        &self,
        name: &str,
        mc_version: &str,
        loader: Option<(&str, &str)>,
        group: Option<&str>,
    ) -> PrismResult<PrismInstance> {
        let folder = self.unique_folder_name(name);
        let root = self.instances_dir().join(&folder);
        tokio::fs::create_dir_all(root.join("minecraft")).await?;

        let mut config = PrismInstanceConfig::default();
        config.name = name.to_string();

        let mut pack = PackProfile::default();
        let mut mc_comp = PackComponent::new("net.minecraft", mc_version);
        mc_comp.cached_name = Some("Minecraft".to_string());
        mc_comp.important = true;
        pack.components.push(mc_comp);

        if let Some((uid, ver)) = loader {
            pack.components.push(PackComponent::new(uid, ver));
        }

        let _ = pack.resolve_dependencies();
        let inst = PrismInstance {
            id: folder.clone(),
            root,
            config,
            pack,
        };
        inst.save().await?;

        if let Some(gname) = group.filter(|s| !s.trim().is_empty()) {
            let mut groups = self.load_groups().await;
            groups.assign_instance(&folder, Some(gname));
            let _ = self.save_groups(&groups).await;
        }

        Ok(inst)
    }

    /// Imports an existing Prism Launcher / MultiMC / PolyMC instance directory on disk.
    pub async fn import_existing_directory(
        &self,
        src_instance_dir: &Path,
        name_override: Option<&str>,
    ) -> PrismResult<PrismInstance> {
        if !src_instance_dir.join("instance.cfg").is_file() {
            return Err(PrismError::InvalidFormat(format!(
                "no instance.cfg in {}",
                src_instance_dir.display()
            )));
        }
        let src_cfg = PrismInstanceConfig::load(&src_instance_dir.join("instance.cfg")).await?;
        let final_name = name_override.unwrap_or(&src_cfg.name);
        let folder = self.unique_folder_name(final_name);
        let dest = self.instances_dir().join(&folder);
        copy_dir_recursive(src_instance_dir, &dest).await?;

        let mut inst = PrismInstance::load(dest).await?;
        inst.config.name = final_name.to_string();
        inst.save().await?;
        Ok(inst)
    }

    /// Imports a `.mrpack`, CurseForge `.zip`, Prism/MultiMC `.zip`, Technic, ATLauncher, or FTB archive.
    pub async fn import_archive(
        &self,
        archive_path: &Path,
        name_override: Option<&str>,
    ) -> PrismResult<PrismInstance> {
        let base_name = name_override
            .map(str::to_string)
            .or_else(|| {
                archive_path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .map(str::to_string)
            })
            .unwrap_or_else(|| "Imported Pack".to_string());
        let folder = self.unique_folder_name(&base_name);
        let dest = self.instances_dir().join(&folder);
        import_modpack_archive(archive_path, &dest, name_override).await?;
        PrismInstance::load(dest).await
    }

    pub async fn export_instance(&self, id: &str, output_zip: &Path) -> PrismResult<()> {
        let inst = self.get_instance(id).await?;
        export_prism_zip(&inst.root, output_zip).await
    }

    pub async fn delete_instance(&self, id: &str) -> PrismResult<()> {
        let path = self.instances_dir().join(id);
        if path.is_dir() {
            tokio::fs::remove_dir_all(&path).await?;
        }
        let mut groups = self.load_groups().await;
        groups.assign_instance(id, None);
        let _ = self.save_groups(&groups).await;
        Ok(())
    }

    pub async fn resolve_profile(&self, inst: &PrismInstance) -> PrismResult<ResolvedLaunchProfile> {
        let ctx = RuntimeContext::current();
        resolve_launch_profile(&inst.root, &inst.pack, Some(&self.meta), &ctx).await
    }

    /// Prepares jarmods, legacy assets, and builds the executable `PrismLaunchPlan`.
    pub async fn prepare_launch_plan(
        &self,
        inst: &PrismInstance,
        opts: &PrismLaunchOptions,
    ) -> PrismResult<PrismLaunchPlan> {
        let ctx = RuntimeContext::current();
        let profile = resolve_launch_profile(&inst.root, &inst.pack, Some(&self.meta), &ctx).await?;
        let game_root = inst.game_root();
        tokio::fs::create_dir_all(&game_root).await?;
        let natives_dir = inst.root.join("natives");
        tokio::fs::create_dir_all(&natives_dir).await?;

        // Reconstruct legacy virtual/resources assets when needed
        let asset_index_id = profile
            .asset_index
            .as_ref()
            .map(|a| a.id.as_str())
            .unwrap_or("legacy");
        let virtual_assets =
            reconstruct_legacy_assets(&opts.assets_dir, asset_index_id, &game_root).await?;

        // Resolve classpath libraries
        let mut classpath = Vec::new();
        for lib in &profile.libraries {
            if let Some((rel, _)) = lib.artifact_location() {
                let path = if lib.is_local() {
                    inst.libraries_dir().join(&rel)
                } else {
                    opts.libraries_cache_dir.join(&rel)
                };
                classpath.push(path);
            }
        }

        // Main jar (with jarmods patching if any jarMods exist)
        if let Some(main_jar) = &profile.main_jar {
            if let Some((rel, _)) = main_jar.artifact_location() {
                let main_path = if main_jar.is_local() {
                    inst.libraries_dir().join(&rel)
                } else {
                    opts.libraries_cache_dir.join(&rel)
                };
                if !profile.jar_mods.is_empty() && main_path.is_file() {
                    let mod_paths: Vec<PathBuf> = profile
                        .jar_mods
                        .iter()
                        .filter_map(|jm| {
                            let fname = jm.mmc_filename.clone().or_else(|| {
                                jm.specifier().map(|s| s.to_maven_path())
                            })?;
                            Some(inst.jarmods_dir().join(fname))
                        })
                        .collect();
                    let patched = game_root.join("bin").join("minecraft.jar");
                    apply_jar_mods(&main_path, &mod_paths, &patched).await?;
                    classpath.push(patched);
                } else {
                    classpath.push(main_path);
                }
            }
        }

        // Java agents
        let agent_paths: Vec<(PathBuf, Option<String>)> = profile
            .agents
            .iter()
            .filter_map(|a| {
                let (rel, _) = a.library.artifact_location()?;
                let path = if a.library.is_local() {
                    inst.libraries_dir().join(rel)
                } else {
                    opts.libraries_cache_dir.join(rel)
                };
                Some((path, a.argument.clone()))
            })
            .collect();

        // Launch tokens
        let mut tokens = HashMap::new();
        tokens.insert("auth_player_name".into(), opts.account.username.clone());
        tokens.insert("auth_uuid".into(), opts.account.uuid.clone());
        tokens.insert("auth_access_token".into(), opts.account.access_token.clone());
        tokens.insert(
            "auth_session".into(),
            format!("token:{}:{}", opts.account.access_token, opts.account.uuid),
        );
        tokens.insert("user_type".into(), opts.account.account_type.clone());
        tokens.insert("user_properties".into(), "{}".into());
        tokens.insert(
            "version_name".into(),
            profile
                .minecraft_version
                .clone()
                .unwrap_or_else(|| "unknown".into()),
        );
        tokens.insert(
            "version_type".into(),
            profile
                .minecraft_version_type
                .clone()
                .unwrap_or_else(|| "release".into()),
        );
        tokens.insert(
            "game_directory".into(),
            game_root.to_string_lossy().into_owned(),
        );
        tokens.insert(
            "assets_root".into(),
            opts.assets_dir.to_string_lossy().into_owned(),
        );
        tokens.insert(
            "game_assets".into(),
            virtual_assets
                .unwrap_or_else(|| opts.assets_dir.join("virtual").join(asset_index_id))
                .to_string_lossy()
                .into_owned(),
        );
        tokens.insert("assets_index_name".into(), asset_index_id.to_string());
        tokens.insert(
            "natives_directory".into(),
            natives_dir.to_string_lossy().into_owned(),
        );
        tokens.insert("launcher_name".into(), "OneClient-Prism".into());
        tokens.insert("launcher_version".into(), "2.12.0".into());

        PrismLaunchPlan::build(
            &profile,
            &inst.config,
            opts.java_path.clone(),
            opts.java_major,
            game_root,
            &natives_dir,
            &opts.assets_dir,
            classpath,
            &agent_paths,
            &tokens,
            &ctx,
        )
    }

    /// Scans common OS paths for existing Prism Launcher / MultiMC / PolyMC installations.
    pub fn discover_external_installations() -> Vec<(String, PathBuf)> {
        let mut found = Vec::new();
        if let Ok(env_dir) = std::env::var("PRISM_DIR") {
            let p = PathBuf::from(env_dir);
            if p.is_dir() {
                found.push(("Prism Launcher (PRISM_DIR)".into(), p));
            }
        }
        if let Some(base) = directories::BaseDirs::new() {
            let data = base.data_dir();
            for (label, folder) in [
                ("Prism Launcher", "PrismLauncher"),
                ("PolyMC", "PolyMC"),
                ("MultiMC", "MultiMC"),
            ] {
                let p = data.join(folder);
                if p.is_dir() {
                    found.push((label.into(), p));
                }
            }
        }
        #[cfg(target_os = "linux")]
        if let Some(home) = directories::UserDirs::new().map(|u| u.home_dir().to_path_buf()) {
            let flatpak = home.join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher");
            if flatpak.is_dir() {
                found.push(("Prism Launcher (Flatpak)".into(), flatpak));
            }
        }
        found
    }

    fn unique_folder_name(&self, name: &str) -> String {
        let base = sanitize_filename::sanitize(name.trim());
        let base = if base.is_empty() {
            "PrismInstance".to_string()
        } else {
            base
        };
        let mut candidate = base.clone();
        let mut idx = 1usize;
        while self.instances_dir().join(&candidate).exists() {
            candidate = format!("{base}_{idx}");
            idx += 1;
        }
        candidate
    }
}

async fn copy_dir_recursive(src: &Path, dst: &Path) -> PrismResult<()> {
    tokio::fs::create_dir_all(dst).await?;
    let mut stack = vec![(src.to_path_buf(), dst.to_path_buf())];
    while let Some((from, to)) = stack.pop() {
        tokio::fs::create_dir_all(&to).await?;
        let mut rd = tokio::fs::read_dir(&from).await?;
        while let Some(entry) = rd.next_entry().await? {
            let fp = entry.path();
            let tp = to.join(entry.file_name());
            if fp.is_dir() {
                stack.push((fp, tp));
            } else if fp.is_file() {
                tokio::fs::copy(&fp, &tp).await?;
            }
        }
    }
    Ok(())
}
