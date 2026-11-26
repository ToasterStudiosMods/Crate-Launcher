//! Native Rust port of Prism Launcher's core engine.
//!
//! Covers:
//! - `instance.cfg` INI parser/serializer (ConfigVersion 1.0–1.3 backwards compatibility)
//! - `mmc-pack.json` component manifest & `instgroups.json` groups
//! - Prism Meta API (`https://meta.prismlauncher.org/v1/`) with SHA-256 caching
//! - `patches/*.json` custom overrides, custom main jars, java agents, and `jarmods/` patching
//! - `LaunchProfile` resolution, Gradle specifier version dedup, OS/arch rule evaluation
//! - Legacy Minecraft Java support (`legacyLaunch`, `alphaLaunch`, `legacyServices`,
//!   `legacyFML`, `texturepacks`, `FirstThreadOnMacOS`, LiteLoader, Alpha/Beta/Forge <= 1.5.2)
//! - Multi-platform modpack auto-detection, import, and export
//!   (Prism/MultiMC `.zip`, Modrinth `.mrpack`, CurseForge `.zip`, Technic, ATLauncher, FTB)

pub mod instance_cfg;
pub mod launch_profile;
pub mod manager;
pub mod meta;
pub mod modpack;
pub mod pack_profile;
pub mod runner;

pub use instance_cfg::{IniDocument, ManagedPackInfo, PrismInstanceConfig, ShortcutEntry};
pub use launch_profile::{
    LegacyLaunchMode, PrismLaunchPlan, ResolvedLaunchProfile, apply_jar_mods,
    legacy_fml_libraries_for, reconstruct_legacy_assets, resolve_launch_profile,
};
pub use manager::{
    PrismInstance, PrismInstanceManager, PrismInstanceSummary, PrismLaunchAccount,
    PrismLaunchOptions,
};
pub use meta::{
    AssetIndexInfo, DownloadInfo, GradleSpecifier, Library, LibraryDownloads, MetaClient,
    MetaIndex, MetaIndexPackage, MetaPackageIndex, MetaVersionEntry, OsRule, PrismVersion, Rule,
    RuntimeContext, VersionFile, VersionRequirement, DEFAULT_META_URL,
};
pub use modpack::{
    DetectedModpack, ModListExportFormat, ModpackFormat, ModpackManifestSummary,
    detect_modpack_archive, export_mod_list, export_prism_zip, import_modpack_archive,
};
pub use pack_profile::{
    InstGroup, InstGroupsFile, PackComponent, PackProfile, KNOWN_MODLOADERS,
    build_agent_patch, build_custom_jar_patch, build_jarmod_patch,
};
pub use runner::{
    DownloadSummary, PrismContentFile, PrismContentFolder, PrismLaunchResult,
    download_and_launch, download_profile_artifacts, execute_launch_plan, import_prism_content,
    list_prism_content, remove_prism_content, toggle_prism_content,
};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum PrismError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("ZIP error: {0}")]
    Zip(String),

    #[error("Invalid format: {0}")]
    InvalidFormat(String),

    #[error("Dependency conflict: {0}")]
    DependencyConflict(String),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Unsupported instance type: {0}")]
    UnsupportedInstanceType(String),

    #[error("Launch error: {0}")]
    Launch(String),
}

pub type PrismResult<T> = Result<T, PrismError>;
