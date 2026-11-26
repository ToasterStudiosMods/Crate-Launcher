//! Native Rust Minecraft: Bedrock Edition engine combining:
//! - **LeviLauncher**: GDK + UWP instance management, isolation (`>= 1.19.70.2`), PE32+ import table
//!   patching (`LeviLauncher.dll` / `PreLoader.dll`), console subsystem toggle, Editor launch,
//!   `preload-native` / `.mcmod` mods, LeviLamina version DB, Lip v4 (`lip.toml`) & legacy `tooth.json`
//!   package manager, CurseForge Bedrock, Bedrock little-endian NBT `level.dat` editor, worlds/packs/
//!   servers/screenshots, 28-check Doctor diagnostics, and macOS Wine/GDK (Sikarugir/CrossOver).
//! - **BedrockLauncher**: Windows Update FE3 SOAP downloader (`GetConfig`/`GetCookie`/`SyncUpdates`/
//!   `GetExtendedUpdateInfo2`), historical UWP & GDK version DBs, pre-1.19.70.2 legacy UWP symlink
//!   save redirection + AppContainer SID ACLs, `gamelaunchhelper.dll` backup/patch/restore, and
//!   existing BedrockLauncher `user_profile.json` import.
//! - **mcpelauncher (Linux/macOS)**: Android `.apk` / split-APK extraction, ABI detection,
//!   `mcpelauncher-client` invocation, and `profiles.ini` import.

pub mod anvil;
pub mod bedrock_db;
pub mod catalog;
pub mod content;
pub mod diagnose;
pub mod gdk_linux;
pub mod importer;
pub mod installer;
pub mod manager;
pub mod meta;
pub mod mods;
pub mod nbt;
pub mod peeditor;
pub mod platform;
pub mod snbt;
pub mod uwp_auth;
pub mod uwp_linux;
pub mod world_nbt;

pub use anvil::{AnvilDimension, list_all_populated_java_chunks, list_java_regions, read_anvil_chunk, write_anvil_chunk};
pub use bedrock_db::{BedrockLevelDb, encode_bedrock_chunk_key};
pub use catalog::{
    BedrockCatalogClient, BedrockCatalogVersion, Fe3Cookie, Fe3FileLocation, WuProtocolClient,
};
pub use content::{
    BedrockContentPaths, BedrockPack, BedrockPackKind, BedrockServer, BedrockWorld,
    export_mcworld, import_mcpack_or_mcaddon, import_mcworld, list_packs, list_servers,
    list_worlds, save_servers,
};
pub use diagnose::{CheckSeverity, DiagnosticCheck, DiagnosticReport, run_diagnostics};
pub use gdk_linux::{XodusProgressCallback, XodusProgressEvent};
pub use importer::{
    ExternalBedrockSource, ImportedBedrockInstance, discover_external_bedrock_installations,
    import_bedrock_launcher_profiles, import_levi_launcher_instances, import_mcpelauncher_profiles,
};
pub use installer::{
    MsixvcHeaderInfo, extract_android_apk, extract_uwp_package, inspect_msixvc_header,
};
pub use manager::{BedrockInstance, BedrockManager};
pub use meta::{
    BedrockChannel, BedrockPackageType, BedrockVersionMeta, WineRuntimeKind, WineSyncMode,
    decode_uwp_version, detect_package_type, validate_instance_name,
};
pub use mods::{
    BedrockModEntry, BedrockModManifest, CurseForgeBedrockClient, CurseForgeModSummary,
    LeviLaminaVersionDb, LipCatalogEntry, LipClient, LipState, LipToothManifest,
};
pub use nbt::{
    LevelDat, NbtDocument, NbtFormat, NbtPathSegment, NbtTag, NbtValue,
    parse_multi_compound_le, serialize_multi_compound_le,
};
pub use peeditor::{
    AuthKeyPatchStatus, GameLaunchHelperStatus, PeArch, deploy_gamelaunchhelper_dll,
    inspect_pe_arch, patch_import_table, patch_legacy_xbox_auth_key, restore_gamelaunchhelper_dll,
    set_pe_subsystem,
};
pub use platform::{
    BedrockLaunchCommand, BedrockSessionSnapshot, LaunchOutcome, UwpHresultError,
    bedrock_session_snapshot, stop_bedrock_instance,
};
pub use snbt::{format_snbt, parse_snbt};
pub use uwp_auth::{UwpAuthBrokerHandle, UwpXblAuthConfig};
pub use world_nbt::{NamedTargetEntry, WorldEdition, WorldNbtSession, WorldNbtTarget, WorldSearchHit};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum BedrockError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("TOML error: {0}")]
    Toml(#[from] toml::de::Error),

    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("ZIP error: {0}")]
    Zip(String),

    #[error("PE binary error: {0}")]
    Pe(String),

    #[error("NBT error: {0}")]
    Nbt(String),

    #[error("SOAP/FE3 protocol error: {0}")]
    Soap(String),

    #[error("Invalid format: {0}")]
    InvalidFormat(String),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Platform error ({code}): {message}")]
    Platform { code: String, message: String },
}

pub type BedrockResult<T> = Result<T, BedrockError>;
