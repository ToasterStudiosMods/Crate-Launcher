//! High-level `BedrockManager` coordinating all Bedrock instances, versions,
//! installers, mods (LeviLamina/Lip/preload-native/CurseForge), worlds/NBT,
//! packs, servers, backups, diagnostics, imports, and cross-platform launches.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::catalog::{BedrockCatalogClient, BedrockCatalogVersion};
use crate::content::{
    BedrockContentPaths, BedrockPack, BedrockServer, BedrockWorld, export_mcworld,
    import_mcpack_or_mcaddon, import_mcworld, list_packs, list_players, list_servers, list_worlds,
    save_servers,
};
use crate::diagnose::{DiagnosticReport, run_diagnostics};
use crate::importer::{
    DiscoveredBedrockRoot, ImportedBedrockInstance, discover_external_bedrock_installations,
    import_bedrock_launcher_profiles, import_levi_launcher_instances,
    import_mcpelauncher_profiles,
};
use crate::installer::{extract_android_apk, extract_uwp_package, inspect_msixvc_header};
use crate::meta::{
    BedrockChannel, BedrockPackageType, BedrockVersionMeta, detect_package_type,
    validate_instance_name,
};
use crate::mods::{
    BedrockModEntry, LeviLaminaVersionDb, LipCatalogEntry, LipClient, LipState, import_mod_file,
    list_instance_mods, remove_instance_mod, set_mod_enabled,
};
use crate::nbt::LevelDat;
use crate::platform::{
    LaunchOutcome, register_windows_package, unregister_windows_package,
};
use crate::{BedrockError, BedrockResult};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BedrockInstance {
    pub id: String,
    pub path: PathBuf,
    pub meta: BedrockVersionMeta,
    pub mod_count: usize,
    pub world_count: usize,
    pub has_executable: bool,
}

#[derive(Debug, Clone)]
pub struct BedrockManager {
    data_root: PathBuf,
    catalog: BedrockCatalogClient,
    lip: LipClient,
}

impl BedrockManager {
    pub fn new(data_root: PathBuf) -> Self {
        Self {
            data_root,
            catalog: BedrockCatalogClient::new(),
            lip: LipClient::default(),
        }
    }

    pub fn data_root(&self) -> &Path {
        &self.data_root
    }

    pub fn instances_dir(&self) -> PathBuf {
        self.data_root.join("Instances")
    }

    pub fn cache_installers_dir(&self) -> PathBuf {
        self.data_root.join("Cache").join("Installers")
    }

    pub fn backups_worlds_dir(&self) -> PathBuf {
        self.data_root.join("Backups").join("Worlds")
    }

    pub fn catalog(&self) -> &BedrockCatalogClient {
        &self.catalog
    }

    pub fn lip(&self) -> &LipClient {
        &self.lip
    }

    pub async fn list_instances(&self) -> BedrockResult<Vec<BedrockInstance>> {
        let dir = self.instances_dir();
        if !dir.is_dir() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        let mut rd = tokio::fs::read_dir(&dir).await?;
        while let Some(entry) = rd.next_entry().await? {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let id = entry.file_name().to_string_lossy().into_owned();
            if id.starts_with('.') {
                continue;
            }
            let meta = match BedrockVersionMeta::load_from_instance_dir(&path).await {
                Ok(m) => m,
                Err(_) => continue,
            };
            let mod_count = list_instance_mods(&path).map(|m| m.len()).unwrap_or(0);
            let paths = BedrockContentPaths::resolve(&path, &meta, None);
            let world_count = list_worlds(&paths.worlds_dir)
                .await
                .map(|w| w.len())
                .unwrap_or(0);
            let has_executable = has_instance_executable(&path, &meta);
            out.push(BedrockInstance {
                id,
                path,
                meta,
                mod_count,
                world_count,
                has_executable,
            });
        }
        out.sort_by(|a, b| a.meta.name.to_lowercase().cmp(&b.meta.name.to_lowercase()));
        Ok(out)
    }

    pub async fn get_instance(&self, id: &str) -> BedrockResult<BedrockInstance> {
        let path = self.instances_dir().join(id);
        if !path.is_dir() {
            return Err(BedrockError::NotFound(format!("bedrock instance '{id}'")));
        }
        let meta = BedrockVersionMeta::load_from_instance_dir(&path).await?;
        let mod_count = list_instance_mods(&path).map(|m| m.len()).unwrap_or(0);
        let paths = BedrockContentPaths::resolve(&path, &meta, None);
        let world_count = list_worlds(&paths.worlds_dir)
            .await
            .map(|w| w.len())
            .unwrap_or(0);
        let has_executable = has_instance_executable(&path, &meta);
        Ok(BedrockInstance {
            id: id.to_string(),
            path,
            meta,
            mod_count,
            world_count,
            has_executable,
        })
    }

    pub async fn create_instance(
        &self,
        name: &str,
        game_version: &str,
        channel: BedrockChannel,
        package_type: BedrockPackageType,
    ) -> BedrockResult<BedrockInstance> {
        validate_instance_name(name)?;
        let id = self.unique_folder_name(name);
        let path = self.instances_dir().join(&id);
        tokio::fs::create_dir_all(&path).await?;

        let mut meta = BedrockVersionMeta {
            name: name.to_string(),
            game_version: game_version.to_string(),
            channel,
            package_type,
            ..Default::default()
        };
        // Auto-enable BedrockLauncher legacy UWP symlink isolation for pre-1.19.70.2 builds
        if package_type == BedrockPackageType::Uwp
            && !game_version.is_empty()
            && !meta.supports_levi_uwp_isolation()
        {
            meta.use_legacy_uwp_symlink = true;
            meta.legacy_uwp_manifest_compat = true;
        }
        meta.save_to_instance_dir(&path).await?;
        self.get_instance(&id).await
    }

    /// Creates an instance directly from a local installer file (`.appx`, `.msix`, `.appxbundle`,
    /// `.msixbundle`, `.msixvc`, or Android `.apk`/`.xapk`/`.apkm`).
    pub async fn install_from_file(
        &self,
        name: &str,
        game_version: &str,
        channel: BedrockChannel,
        package_file: &Path,
    ) -> BedrockResult<BedrockInstance> {
        validate_instance_name(name)?;
        let id = self.unique_folder_name(name);
        let dest = self.instances_dir().join(&id);
        tokio::fs::create_dir_all(&dest).await?;

        let pkg_type = match self.extract_package_to_dir(package_file, &dest, true).await {
            Ok(t) => t,
            Err(e) => {
                let _ = tokio::fs::remove_dir_all(&dest).await;
                return Err(e);
            }
        };

        let mut meta = BedrockVersionMeta {
            name: name.to_string(),
            game_version: game_version.to_string(),
            channel,
            package_type: pkg_type,
            ..Default::default()
        };
        if pkg_type == BedrockPackageType::Uwp && !meta.supports_levi_uwp_isolation() {
            meta.use_legacy_uwp_symlink = true;
            meta.legacy_uwp_manifest_compat = true;
        }
        meta.save_to_instance_dir(&dest).await?;
        self.get_instance(&id).await
    }

    pub async fn install_file_into_instance(
        &self,
        id: &str,
        package_file: &Path,
    ) -> BedrockResult<BedrockInstance> {
        let dest = self.instances_dir().join(id);
        if !dest.is_dir() {
            return Err(BedrockError::NotFound(format!("bedrock instance '{id}'")));
        }
        let mut meta = BedrockVersionMeta::load_from_instance_dir(&dest).await?;
        let pkg_type = self.extract_package_to_dir(package_file, &dest, false).await?;

        meta.package_type = pkg_type;
        if pkg_type == BedrockPackageType::Uwp && !meta.supports_levi_uwp_isolation() {
            meta.use_legacy_uwp_symlink = true;
            meta.legacy_uwp_manifest_compat = true;
        }
        meta.save_to_instance_dir(&dest).await?;
        self.get_instance(id).await
    }

    async fn extract_package_to_dir(
        &self,
        package_file: &Path,
        dest: &Path,
        allow_fallback: bool,
    ) -> BedrockResult<BedrockPackageType> {
        let kind = detect_package_format_from_file(package_file).await;
        match kind {
            Some(DetectedPackageKind::Uwp) => {
                extract_uwp_package(package_file, dest).await?;
                Ok(BedrockPackageType::Uwp)
            }
            Some(DetectedPackageKind::Apk) => {
                extract_android_apk(&[package_file.to_path_buf()], dest).await?;
                Ok(BedrockPackageType::ApkLinux)
            }
            Some(DetectedPackageKind::Msixvc) => {
                let hdr = inspect_msixvc_header(package_file)?;
                tracing::info!(
                    content_id = %hdr.content_id,
                    segmented = hdr.is_segmented_msixvc,
                    "inspected MSIXVC package"
                );
                let cache_dir = self.cache_installers_dir();
                tokio::fs::create_dir_all(&cache_dir).await?;
                if let Some(fname) = package_file.file_name() {
                    let _ = tokio::fs::copy(package_file, cache_dir.join(fname)).await;
                }
                if cfg!(target_os = "linux") && crate::meta::find_windows_executable(dest).is_none() {
                    return Err(BedrockError::InvalidFormat(
                        "Raw encrypted .msixvc files cannot be decrypted offline on Linux. Choose Download instead to stream & decrypt directly with your Microsoft Store account.".into(),
                    ));
                }
                Ok(BedrockPackageType::Gdk)
            }
            None => {
                if allow_fallback {
                    Ok(detect_package_type(dest))
                } else {
                    let ext = package_file
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("(none)");
                    Err(BedrockError::InvalidFormat(format!(
                        "unrecognized Bedrock package format '{ext}'"
                    )))
                }
            }
        }
    }

    pub fn xodus_signed_in(&self) -> bool {
        crate::gdk_linux::is_xodus_signed_in(&self.data_root)
    }

    pub fn xodus_device_registered(&self) -> bool {
        crate::gdk_linux::xodus_device_registered(&self.data_root)
    }

    pub async fn xodus_sign_in(&self) -> BedrockResult<()> {
        self.xodus_sign_in_with_progress(None).await
    }

    pub async fn xodus_sign_in_with_progress(
        &self,
        progress: Option<crate::gdk_linux::XodusProgressCallback>,
    ) -> BedrockResult<()> {
        crate::gdk_linux::xodus_login_with_progress(&self.data_root, progress).await
    }

    pub async fn xodus_sign_out(&self) -> BedrockResult<()> {
        crate::gdk_linux::xodus_logout(&self.data_root).await
    }

    pub async fn update_meta(&self, id: &str, meta: &BedrockVersionMeta) -> BedrockResult<()> {
        let path = self.instances_dir().join(id);
        if !path.is_dir() {
            return Err(BedrockError::NotFound(format!("bedrock instance '{id}'")));
        }
        meta.save_to_instance_dir(&path).await
    }

    pub async fn delete_instance(&self, id: &str) -> BedrockResult<()> {
        let path = self.instances_dir().join(id);
        if path.is_dir() {
            let _ = crate::peeditor::restore_gamelaunchhelper_dll(&path);
            tokio::fs::remove_dir_all(&path).await?;
        }
        Ok(())
    }

    pub async fn launch(&self, id: &str) -> BedrockResult<LaunchOutcome> {
        self.launch_with_xbl_auth(id, None).await
    }

    pub async fn launch_with_xbl_auth(
        &self,
        id: &str,
        xbl_auth: Option<crate::uwp_auth::UwpXblAuthConfig>,
    ) -> BedrockResult<LaunchOutcome> {
        let inst = self.get_instance(id).await?;
        let log_path = inst.path.join(".levilauncher").join("last-launch.log");
        crate::platform::begin_bedrock_session(id, &inst.meta.name, log_path);

        let res: BedrockResult<LaunchOutcome> = async {
            #[allow(unused_mut)]
            let mut extra_env = std::collections::BTreeMap::new();
            #[allow(unused_mut)]
            let mut broker_handle = None;

            #[cfg(target_os = "linux")]
            if matches!(
                inst.meta.package_type,
                BedrockPackageType::Gdk | BedrockPackageType::Uwp
            ) {
                if let Some(exe) = crate::meta::find_windows_executable(&inst.path) {
                    let exe_dir = exe.parent().unwrap_or(&inst.path);
                    if crate::gdk_linux::has_xodus_package_cache(exe_dir) {
                        crate::platform::append_bedrock_session_line(
                            id,
                            "[launcher] Checking Xodus DRM runtime & Microsoft Store login...",
                        );
                        crate::gdk_linux::ensure_xodus_cli(&self.data_root).await?;
                        if !crate::gdk_linux::is_xodus_signed_in(&self.data_root) {
                            crate::gdk_linux::xodus_login(&self.data_root).await?;
                        }
                    }
                    let has_proton = crate::gdk_linux::find_gdk_proton(&self.data_root).is_some();
                    let has_wine = crate::platform::find_binary_in_path("wine64")
                        .or_else(|| crate::platform::find_binary_in_path("wine"))
                        .is_some();
                    if inst.meta.package_type == BedrockPackageType::Uwp {
                        let proton_dir = if has_proton {
                            crate::gdk_linux::find_gdk_proton(&self.data_root)
                        } else {
                            crate::platform::append_bedrock_session_line(
                                id,
                                "[launcher] Downloading GDK-Proton runtime...",
                            );
                            Some(crate::gdk_linux::ensure_gdk_proton(&self.data_root).await?)
                        };
                        if let Some(proton_dir) = proton_dir {
                            crate::platform::append_bedrock_session_line(
                                id,
                                "[launcher] Preparing Linux UWP compatibility runtime (VCLibs + shims + prefix)...",
                            );
                            crate::uwp_linux::prepare_linux_uwp_instance(
                                &self.data_root,
                                &inst.path,
                                exe_dir,
                                &proton_dir,
                            )
                            .await?;
                        }
                        if let Some(cfg) = xbl_auth {
                            match crate::uwp_auth::start_uwp_auth_broker(cfg).await {
                                Ok(handle) => {
                                    crate::platform::append_bedrock_session_line(
                                        id,
                                        "[launcher] Started Xbox Live loopback sign-in broker.",
                                    );
                                    extra_env.insert("MC_UWP_AUTH_URL".into(), handle.url.clone());
                                    extra_env
                                        .insert("MC_UWP_AUTH_TOKEN".into(), handle.token.clone());
                                    broker_handle = Some(handle);
                                }
                                Err(err) => {
                                    crate::platform::append_bedrock_session_line(
                                        id,
                                        format!("[launcher] Warning: Xbox Live auth broker unavailable ({err}); launching offline."),
                                    );
                                }
                            }
                        }
                    } else if !has_proton && !has_wine {
                        crate::platform::append_bedrock_session_line(
                            id,
                            "[launcher] Downloading GDK-Proton runtime...",
                        );
                        crate::gdk_linux::ensure_gdk_proton(&self.data_root).await?;
                    }
                }
            }
            #[cfg(not(target_os = "linux"))]
            let _ = xbl_auth;

            crate::platform::launch_instance_with_options(
                &self.data_root,
                &inst.path,
                id,
                &inst.meta,
                &extra_env,
                broker_handle,
            )
            .await
        }
        .await;

        if let Err(ref err) = res {
            crate::platform::append_bedrock_session_line(id, format!("[launcher] ERROR: {err}"));
            crate::platform::finish_bedrock_session(id, Some(1));
        }
        res
    }

    pub async fn register(&self, id: &str) -> BedrockResult<String> {
        let mut inst = self.get_instance(id).await?;
        let msg = register_windows_package(&inst.path, &inst.meta).await?;
        inst.meta.registered = true;
        inst.meta.save_to_instance_dir(&inst.path).await?;
        Ok(msg)
    }

    pub async fn unregister(&self, id: &str, package_full_name: &str) -> BedrockResult<()> {
        let mut inst = self.get_instance(id).await?;
        unregister_windows_package(&inst.path, package_full_name).await?;
        inst.meta.registered = false;
        inst.meta.save_to_instance_dir(&inst.path).await?;
        Ok(())
    }

    // --- Mods & Lip & LeviLamina ---
    pub fn list_mods(&self, id: &str) -> BedrockResult<Vec<BedrockModEntry>> {
        list_instance_mods(&self.instances_dir().join(id))
    }

    pub fn toggle_mod(&self, id: &str, folder: &str, enabled: bool) -> BedrockResult<()> {
        set_mod_enabled(&self.instances_dir().join(id), folder, enabled)
    }

    pub fn remove_mod(&self, id: &str, folder: &str) -> BedrockResult<()> {
        remove_instance_mod(&self.instances_dir().join(id), folder)
    }

    pub async fn import_mod(&self, id: &str, file: &Path) -> BedrockResult<BedrockModEntry> {
        import_mod_file(&self.instances_dir().join(id), file).await
    }

    pub async fn lip_state(&self, id: &str) -> LipState {
        LipState::load(&self.instances_dir().join(id)).await
    }

    pub async fn search_lip_catalog(&self, query: &str) -> BedrockResult<Vec<LipCatalogEntry>> {
        self.lip.search_catalog(query).await
    }

    pub async fn install_lip_package(
        &self,
        id: &str,
        mod_id: &str,
    ) -> BedrockResult<crate::mods::LipInstalledPackage> {
        let path = self.instances_dir().join(id);
        if !path.is_dir() {
            return Err(BedrockError::NotFound(format!("bedrock instance '{id}'")));
        }
        self.lip.install_package(&path, mod_id).await
    }

    pub async fn fetch_levilamina_db(&self) -> BedrockResult<LeviLaminaVersionDb> {
        LeviLaminaVersionDb::fetch().await
    }

    /// One-click download & install from the GDK or Legacy UWP/FE3 catalog directly into a new Bedrock instance.
    pub async fn install_catalog_version(
        &self,
        entry: &BedrockCatalogVersion,
        instance_name: Option<&str>,
    ) -> BedrockResult<BedrockInstance> {
        self.install_catalog_version_with_progress(entry, instance_name, None)
            .await
    }

    pub async fn install_catalog_version_with_progress(
        &self,
        entry: &BedrockCatalogVersion,
        instance_name: Option<&str>,
        progress: Option<crate::gdk_linux::XodusProgressCallback>,
    ) -> BedrockResult<BedrockInstance> {
        let name = instance_name
            .map(str::to_string)
            .unwrap_or_else(|| format!("Minecraft {}", entry.version));

        #[cfg(target_os = "linux")]
        if entry.package_type == BedrockPackageType::Gdk {
            validate_instance_name(&name)?;
            let id = self.unique_folder_name(&name);
            let dest = self.instances_dir().join(&id);
            tokio::fs::create_dir_all(&dest).await?;

            if let Err(e) = crate::gdk_linux::xodus_stream_install_with_progress(
                &self.data_root,
                &entry.urls,
                &dest,
                progress,
            )
            .await
            {
                let _ = tokio::fs::remove_dir_all(&dest).await;
                return Err(e);
            }

            let meta = BedrockVersionMeta {
                name: name.clone(),
                game_version: entry.version.clone(),
                channel: entry.channel,
                package_type: BedrockPackageType::Gdk,
                ..Default::default()
            };
            meta.save_to_instance_dir(&dest).await?;
            return self.get_instance(&id).await;
        }
        let downloaded = self
            .resolve_and_download_catalog_file(entry, progress.as_ref())
            .await?;
        if let Some(cb) = progress.as_ref() {
            cb(crate::gdk_linux::XodusProgressEvent::Stage(
                "Extracting Bedrock package...".into(),
            ));
        }
        self.install_from_file(&name, &entry.version, entry.channel, &downloaded)
            .await
    }

    pub async fn download_catalog_into_instance(
        &self,
        id: &str,
        entry: &BedrockCatalogVersion,
    ) -> BedrockResult<BedrockInstance> {
        self.download_catalog_into_instance_with_progress(id, entry, None)
            .await
    }

    pub async fn download_catalog_into_instance_with_progress(
        &self,
        id: &str,
        entry: &BedrockCatalogVersion,
        progress: Option<crate::gdk_linux::XodusProgressCallback>,
    ) -> BedrockResult<BedrockInstance> {
        let dest = self.instances_dir().join(id);
        if !dest.is_dir() {
            return Err(BedrockError::NotFound(format!("bedrock instance '{id}'")));
        }

        #[cfg(target_os = "linux")]
        if entry.package_type == BedrockPackageType::Gdk {
            crate::gdk_linux::xodus_stream_install_with_progress(
                &self.data_root,
                &entry.urls,
                &dest,
                progress,
            )
            .await?;
            let mut meta = BedrockVersionMeta::load_from_instance_dir(&dest).await?;
            meta.package_type = BedrockPackageType::Gdk;
            meta.game_version = entry.version.clone();
            meta.channel = entry.channel;
            meta.save_to_instance_dir(&dest).await?;
            return self.get_instance(id).await;
        }

        let downloaded = self
            .resolve_and_download_catalog_file(entry, progress.as_ref())
            .await?;
        if let Some(cb) = progress.as_ref() {
            cb(crate::gdk_linux::XodusProgressEvent::Stage(
                "Extracting Bedrock package...".into(),
            ));
        }
        self.install_file_into_instance(id, &downloaded).await
    }

    async fn resolve_and_download_catalog_file(
        &self,
        entry: &BedrockCatalogVersion,
        progress: Option<&crate::gdk_linux::XodusProgressCallback>,
    ) -> BedrockResult<PathBuf> {
        let url = if let Some(first) = entry.urls.first() {
            first.clone()
        } else if entry.package_type == BedrockPackageType::Uwp {
            if let Some(cb) = progress {
                cb(crate::gdk_linux::XodusProgressEvent::Stage(
                    "Resolving Microsoft CDN download URL...".into(),
                ));
            }
            let locs = self
                .catalog
                .wu_client()
                .get_download_url(&entry.update_id, 1, None)
                .await
                .map_err(|err| {
                    if cfg!(target_os = "linux") {
                        BedrockError::Soap(format!(
                            "{err}. Legacy UWP/FE3 downloads may fail or require Windows Store tickets; retry, import a local .appx file, or pick a Windows GDK build (1.21.120+)."
                        ))
                    } else {
                        err
                    }
                })?;
            locs.into_iter()
                .next()
                .map(|l| l.url)
                .ok_or_else(|| {
                    if cfg!(target_os = "linux") {
                        BedrockError::Soap(
                            "FE3 returned no download URLs for this legacy UWP build. Retry, import a local .appx file, or pick a Windows GDK build (1.21.120+).".into(),
                        )
                    } else {
                        BedrockError::Soap("FE3 returned no download URLs".into())
                    }
                })?
        } else {
            return Err(BedrockError::InvalidFormat(
                "no download URL available for selected Bedrock version".into(),
            ));
        };

        self.catalog
            .download_resumable_with_progress(
                &url,
                &self.cache_installers_dir(),
                entry.md5.as_deref(),
                progress,
            )
            .await
    }

    /// Imports all discovered instances from an existing LeviLauncher, BedrockLauncher, or mcpelauncher root.
    pub async fn import_external_root(
        &self,
        root: &DiscoveredBedrockRoot,
    ) -> BedrockResult<Vec<BedrockInstance>> {
        let discovered = self.inspect_external(root).await?;
        let mut imported = Vec::new();
        for item in discovered {
            let safe_name = sanitize_filename::sanitize(&item.name);
            let name = if safe_name.is_empty() {
                "Imported Bedrock".to_string()
            } else {
                safe_name
            };
            let inst = self
                .create_instance(&name, &item.game_version, item.channel, item.package_type)
                .await?;

            // Copy save data if available
            if let Some(save_src) = &item.save_data_dir {
                if save_src.is_dir() {
                    let dst = inst.path.join("packageData");
                    let _ = copy_dir_all(save_src, &dst).await;
                }
            }
            imported.push(inst);
        }
        Ok(imported)
    }

    // --- Content (Worlds, NBT, Packs, Servers, Players, Backups) ---
    pub async fn content_paths(
        &self,
        id: &str,
        player_id: Option<&str>,
    ) -> BedrockResult<BedrockContentPaths> {
        let inst = self.get_instance(id).await?;
        Ok(BedrockContentPaths::resolve(&inst.path, &inst.meta, player_id))
    }

    pub async fn list_players(&self, id: &str) -> BedrockResult<Vec<String>> {
        let inst = self.get_instance(id).await?;
        Ok(list_players(&inst.path, &inst.meta))
    }

    pub async fn list_worlds(
        &self,
        id: &str,
        player_id: Option<&str>,
    ) -> BedrockResult<Vec<BedrockWorld>> {
        let paths = self.content_paths(id, player_id).await?;
        list_worlds(&paths.worlds_dir).await
    }

    pub async fn read_world_nbt(&self, world_dir: &Path) -> BedrockResult<LevelDat> {
        LevelDat::load(&world_dir.join("level.dat")).await
    }

    pub async fn save_world_nbt(&self, world_dir: &Path, lvl: &LevelDat) -> BedrockResult<()> {
        lvl.save(&world_dir.join("level.dat")).await
    }

    pub async fn import_world(
        &self,
        id: &str,
        mcworld_file: &Path,
        player_id: Option<&str>,
    ) -> BedrockResult<PathBuf> {
        let paths = self.content_paths(id, player_id).await?;
        import_mcworld(mcworld_file, &paths.worlds_dir).await
    }

    pub async fn backup_world(&self, world_dir: &Path, world_name: &str) -> BedrockResult<PathBuf> {
        let ts = chrono::Utc::now().format("%Y%m%d-%H%M%S");
        let safe = sanitize_filename::sanitize(world_name);
        let out = self
            .backups_worlds_dir()
            .join(format!("{safe}_{ts}.mcworld"));
        export_mcworld(world_dir, &out).await?;
        Ok(out)
    }

    pub async fn list_packs(&self, id: &str) -> BedrockResult<Vec<BedrockPack>> {
        let paths = self.content_paths(id, None).await?;
        list_packs(&paths)
    }

    pub async fn import_pack(&self, id: &str, archive: &Path) -> BedrockResult<Vec<BedrockPack>> {
        let paths = self.content_paths(id, None).await?;
        import_mcpack_or_mcaddon(archive, &paths).await
    }

    pub async fn list_servers(
        &self,
        id: &str,
        player_id: Option<&str>,
    ) -> BedrockResult<Vec<BedrockServer>> {
        let paths = self.content_paths(id, player_id).await?;
        list_servers(&paths.external_servers_file)
    }

    pub async fn save_servers(
        &self,
        id: &str,
        player_id: Option<&str>,
        servers: &[BedrockServer],
    ) -> BedrockResult<()> {
        let paths = self.content_paths(id, player_id).await?;
        save_servers(&paths.external_servers_file, servers)
    }

    // --- Catalog & Diagnostics & External Imports ---
    pub async fn fetch_all_catalog_versions_checked(
        &self,
    ) -> BedrockResult<Vec<BedrockCatalogVersion>> {
        let (gdk, links, uwp) = tokio::join!(
            self.catalog.fetch_levi_gdk_catalog(),
            self.catalog.fetch_bedrock_launcher_gdk_links(),
            self.catalog.fetch_legacy_uwp_catalog(),
        );
        let mut all = Vec::new();
        let mut errors = Vec::new();
        for (label, res) in [
            ("LeviLauncher GDK", gdk),
            ("BedrockLauncher GDKLinks", links),
            ("BedrockLauncher UWP", uwp),
        ] {
            match res {
                Ok(entries) => all.extend(entries),
                Err(err) => {
                    tracing::warn!(catalog = label, error = %err, "bedrock catalog fetch failed");
                    errors.push(format!("{label}: {err}"));
                }
            }
        }
        if all.is_empty() && !errors.is_empty() {
            return Err(BedrockError::InvalidFormat(errors.join("; ")));
        }
        Ok(normalize_catalog_versions(all))
    }

    pub async fn fetch_all_catalog_versions(&self) -> Vec<BedrockCatalogVersion> {
        self.fetch_all_catalog_versions_checked()
            .await
            .unwrap_or_default()
    }

    pub async fn doctor(&self, check_network: bool) -> DiagnosticReport {
        run_diagnostics(&self.data_root, check_network).await
    }

    pub fn discover_external(&self) -> Vec<DiscoveredBedrockRoot> {
        discover_external_bedrock_installations()
    }

    pub async fn inspect_external(
        &self,
        root: &DiscoveredBedrockRoot,
    ) -> BedrockResult<Vec<ImportedBedrockInstance>> {
        match root.source {
            crate::importer::ExternalBedrockSource::LeviLauncher => {
                import_levi_launcher_instances(&root.path).await
            }
            crate::importer::ExternalBedrockSource::BedrockLauncher => {
                import_bedrock_launcher_profiles(&root.path).await
            }
            crate::importer::ExternalBedrockSource::McpeLauncher => {
                import_mcpelauncher_profiles(&root.path).await
            }
        }
    }

    fn unique_folder_name(&self, name: &str) -> String {
        let base = sanitize_filename::sanitize(name.trim());
        let base = if base.is_empty() {
            "BedrockInstance".to_string()
        } else {
            base
        };
        let mut candidate = base.clone();
        let mut n = 1usize;
        while self.instances_dir().join(&candidate).exists() {
            candidate = format!("{base}_{n}");
            n += 1;
        }
        candidate
    }
}

pub fn normalize_catalog_versions(
    entries: Vec<BedrockCatalogVersion>,
) -> Vec<BedrockCatalogVersion> {
    let mut index_by_key: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();
    let mut deduped: Vec<BedrockCatalogVersion> = Vec::with_capacity(entries.len());

    for mut entry in entries {
        entry.version = crate::catalog::canonical_version_str(&entry.version);
        let key = entry.picker_key();
        if let Some(&idx) = index_by_key.get(&key) {
            let existing = &mut deduped[idx];
            if existing.urls.is_empty() && !entry.urls.is_empty() {
                let mut merged_urls = entry.urls;
                for u in existing.urls.drain(..) {
                    if !merged_urls.contains(&u) {
                        merged_urls.push(u);
                    }
                }
                entry.urls = merged_urls;
                if entry.md5.is_none() {
                    entry.md5 = existing.md5.clone();
                }
                if entry.timestamp.is_none() {
                    entry.timestamp = existing.timestamp;
                }
                *existing = entry;
            } else {
                for u in entry.urls {
                    if !existing.urls.contains(&u) {
                        existing.urls.push(u);
                    }
                }
                if existing.md5.is_none() {
                    existing.md5 = entry.md5;
                }
                if existing.timestamp.is_none() {
                    existing.timestamp = entry.timestamp;
                }
            }
        } else {
            index_by_key.insert(key, deduped.len());
            deduped.push(entry);
        }
    }

    deduped.sort_by_key(|v| {
        let ch_rank = match v.channel {
            BedrockChannel::Release => 0u8,
            BedrockChannel::Preview => 1,
            BedrockChannel::Beta => 2,
        };
        let pkg_rank = match v.package_type {
            BedrockPackageType::Gdk => 0u8,
            BedrockPackageType::Uwp => 1,
            BedrockPackageType::ApkLinux => 2,
        };
        let arch_rank = match v.arch.to_ascii_lowercase().as_str() {
            "x64" => 0u8,
            "arm64" => 1,
            "x86" => 2,
            _ => 3,
        };
        (
            std::cmp::Reverse(crate::meta::version_sort_key(&v.version)),
            ch_rank,
            pkg_rank,
            arch_rank,
        )
    });

    deduped
}

async fn copy_dir_all(src: &Path, dst: &Path) -> BedrockResult<()> {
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
                let _ = tokio::fs::copy(&fp, &tp).await;
            }
        }
    }
    Ok(())
}

fn has_instance_executable(path: &Path, meta: &BedrockVersionMeta) -> bool {
    match meta.package_type {
        BedrockPackageType::ApkLinux => crate::platform::find_linux_apk_abi(path).is_some(),
        _ => crate::meta::find_windows_executable(path).is_some(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectedPackageKind {
    Uwp,
    Apk,
    Msixvc,
}

pub async fn detect_package_format_from_file(package_file: &Path) -> Option<DetectedPackageKind> {
    let ext = package_file
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "appx" | "msix" | "appxbundle" | "msixbundle" => return Some(DetectedPackageKind::Uwp),
        "apk" | "xapk" | "apkm" => return Some(DetectedPackageKind::Apk),
        "msixvc" => return Some(DetectedPackageKind::Msixvc),
        _ => {}
    }

    use tokio::io::AsyncReadExt as _;
    let Ok(mut f) = tokio::fs::File::open(package_file).await else {
        return None;
    };
    let mut hdr = vec![0u8; 0x220];
    let n = f.read(&mut hdr).await.unwrap_or(0);
    if n >= 0x208 && &hdr[0x200..0x208] == b"msft-xvd" {
        return Some(DetectedPackageKind::Msixvc);
    }
    if n >= 4 && &hdr[0..4] == b"PK\x03\x04" {
        #[allow(deprecated)]
        if let Ok(reader) = async_zip::tokio::read::fs::ZipFileReader::new(package_file).await {
            let mut is_uwp = false;
            let mut is_apk = false;
            for entry in reader.file().entries() {
                let Ok(name) = entry.filename().as_str() else {
                    continue;
                };
                let norm = name.replace('\\', "/").to_ascii_lowercase();
                if norm == "appxmanifest.xml" || norm == "appxmetadata/appxbundlemanifest.xml" {
                    is_uwp = true;
                    break;
                }
                if norm == "androidmanifest.xml" || norm.starts_with("lib/") || norm.ends_with(".apk")
                {
                    is_apk = true;
                }
            }
            if is_uwp {
                return Some(DetectedPackageKind::Uwp);
            }
            if is_apk {
                return Some(DetectedPackageKind::Apk);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(
        version: &str,
        channel: BedrockChannel,
        package_type: BedrockPackageType,
        arch: &str,
        urls: Vec<&str>,
    ) -> BedrockCatalogVersion {
        BedrockCatalogVersion {
            version: version.to_string(),
            display_name: version.to_string(),
            channel,
            package_type,
            arch: arch.to_string(),
            update_id: format!("id-{version}"),
            urls: urls.into_iter().map(str::to_string).collect(),
            md5: None,
            timestamp: None,
            source: "test".to_string(),
        }
    }

    #[test]
    fn normalize_sorts_newest_first_and_orders_channel_and_package() {
        let out = normalize_catalog_versions(vec![
            entry("0.15.4.0", BedrockChannel::Release, BedrockPackageType::Uwp, "x64", vec![]),
            entry(
                "1.21.120.4",
                BedrockChannel::Preview,
                BedrockPackageType::Gdk,
                "x64",
                vec!["https://example.invalid/preview.msixvc"],
            ),
            entry(
                "1.21.120.4",
                BedrockChannel::Release,
                BedrockPackageType::Uwp,
                "x86",
                vec![],
            ),
            entry(
                "1.21.120.4",
                BedrockChannel::Release,
                BedrockPackageType::Gdk,
                "x64",
                vec!["https://example.invalid/rel.msixvc"],
            ),
            entry(
                "1.21.120.4",
                BedrockChannel::Release,
                BedrockPackageType::Uwp,
                "x64",
                vec![],
            ),
            entry(
                "1.19.80.2",
                BedrockChannel::Beta,
                BedrockPackageType::Uwp,
                "x64",
                vec![],
            ),
        ]);

        let summary: Vec<(&str, BedrockChannel, BedrockPackageType, &str)> = out
            .iter()
            .map(|v| (v.version.as_str(), v.channel, v.package_type, v.arch.as_str()))
            .collect();

        assert_eq!(
            summary,
            vec![
                ("1.21.120.4", BedrockChannel::Release, BedrockPackageType::Gdk, "x64"),
                ("1.21.120.4", BedrockChannel::Release, BedrockPackageType::Uwp, "x64"),
                ("1.21.120.4", BedrockChannel::Release, BedrockPackageType::Uwp, "x86"),
                ("1.21.120.4", BedrockChannel::Preview, BedrockPackageType::Gdk, "x64"),
                ("1.19.80.2", BedrockChannel::Beta, BedrockPackageType::Uwp, "x64"),
                ("0.15.4.0", BedrockChannel::Release, BedrockPackageType::Uwp, "x64"),
            ]
        );
    }

    #[test]
    fn normalize_dedup_prefers_entries_with_urls() {
        let out = normalize_catalog_versions(vec![
            entry("1.21.120.4", BedrockChannel::Release, BedrockPackageType::Gdk, "x64", vec![]),
            entry(
                "1.21.120.04",
                BedrockChannel::Release,
                BedrockPackageType::Gdk,
                "x64",
                vec!["https://example.invalid/gdk.msixvc"],
            ),
            entry(
                "1.21.120.4",
                BedrockChannel::Release,
                BedrockPackageType::Gdk,
                "x64",
                vec!["https://mirror2.invalid/gdk.msixvc"],
            ),
        ]);

        assert_eq!(out.len(), 1);
        assert_eq!(out[0].version, "1.21.120.4");
        assert_eq!(
            out[0].urls,
            vec![
                "https://example.invalid/gdk.msixvc",
                "https://mirror2.invalid/gdk.msixvc"
            ]
        );
        assert!(out[0].is_downloadable());
    }

    #[tokio::test]
    async fn legacy_uwp_1_16_0_2_instance_lifecycle_and_launch_guard() {
        let tmp = std::env::temp_dir().join(format!(
            "oc_bedrock_1_16_0_2_{}",
            uuid::Uuid::new_v4()
        ));
        let mgr = BedrockManager::new(tmp.clone());
        let inst = mgr
            .create_instance(
                "Bedrock 1.16.0.2",
                "1.16.0.2",
                BedrockChannel::Release,
                BedrockPackageType::Uwp,
            )
            .await
            .expect("creating 1.16.0.2 UWP instance should succeed");

        assert!(inst.meta.use_legacy_uwp_symlink);
        assert!(inst.meta.legacy_uwp_manifest_compat);
        assert!(!inst.meta.supports_levi_uwp_isolation());

        let listed = mgr
            .list_instances()
            .await
            .expect("listing instances should succeed");
        assert!(listed.iter().any(|entry| entry.id == inst.id));

        let worlds = mgr
            .list_worlds(&inst.id, None)
            .await
            .expect("listing worlds on empty 1.16.0.2 instance should succeed");
        assert!(worlds.is_empty());

        let err = mgr
            .launch(&inst.id)
            .await
            .expect_err("launching 1.16.0.2 without game files should fail gracefully");
        assert!(matches!(
            err,
            BedrockError::Platform { ref code, .. } if code == "ERR_MISSING_GAME_FILES"
        ));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
