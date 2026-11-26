use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use freya::prelude::*;
use oneclient_bedrock::{BedrockCatalogVersion, BedrockChannel, BedrockPackageType};
use oneclient_common::domain::GameLoader;
use oneclient_core::{
    ExternalDetection, ExternalInstance, FlaggedImportMod, GameVersionKind, ImportAlternative,
};

use super::details::DetailsState;
use crate::hooks::GameVersion;
use crate::i18n::t;

pub fn bedrock_channels() -> [(&'static str, BedrockChannel); 3] {
    [
        (
            t("oneclient.clusters.instance.model.bedrock.channel.release"),
            BedrockChannel::Release,
        ),
        (
            t("oneclient.clusters.instance.model.bedrock.channel.preview"),
            BedrockChannel::Preview,
        ),
        (
            t("oneclient.clusters.instance.model.bedrock.channel.beta"),
            BedrockChannel::Beta,
        ),
    ]
}

pub fn bedrock_channel_bit(channel: BedrockChannel) -> u8 {
    let index = bedrock_channels()
        .iter()
        .position(|(_, c)| *c == channel)
        .unwrap_or(0);
    1 << index
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum BedrockPackageFilter {
    All,
    Gdk,
    Uwp,
}

impl BedrockPackageFilter {
    pub const ALL: [Self; 3] = [Self::All, Self::Gdk, Self::Uwp];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => t("oneclient.clusters.instance.model.bedrock.package.all"),
            Self::Gdk => t("oneclient.clusters.instance.model.bedrock.package.gdk"),
            Self::Uwp => t("oneclient.clusters.instance.model.bedrock.package.uwp"),
        }
    }

    pub fn matches(self, kind: BedrockPackageType) -> bool {
        match self {
            Self::All => true,
            Self::Gdk => kind == BedrockPackageType::Gdk,
            Self::Uwp => kind == BedrockPackageType::Uwp,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BedrockInstallMethod {
    Download,
    LocalFile,
    Empty,
}

pub fn version_kinds() -> [(&'static str, GameVersionKind); 4] {
    [
        (
            t("oneclient.clusters.instance.model.kind.releases"),
            GameVersionKind::Release,
        ),
        (
            t("oneclient.clusters.instance.model.kind.snapshots"),
            GameVersionKind::Snapshot,
        ),
        (
            t("oneclient.clusters.instance.model.kind.beta"),
            GameVersionKind::Beta,
        ),
        (
            t("oneclient.clusters.instance.model.kind.alpha"),
            GameVersionKind::Alpha,
        ),
    ]
}

pub fn kind_bit(kind: GameVersionKind) -> u8 {
    let index = version_kinds()
        .iter()
        .position(|(_, k)| *k == kind)
        .unwrap_or(0);
    1 << index
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TypeChoice {
    OneClient,
    Scratch,
    Bedrock,
    Prism,
    Modpack,
    Import,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ImportSource {
    File,
    Code,
    Launcher,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ImportMode {
    AsIs,
    Improve,
}

pub fn default_replacement(flagged: &FlaggedImportMod) -> Option<&ImportAlternative> {
    flagged
        .alternatives
        .iter()
        .find(|alternative| alternative.already_installed)
        .or_else(|| {
            flagged
                .alternatives
                .iter()
                .find(|alternative| alternative.resolved.version_number.is_some())
        })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ModpackOrigin {
    Browse,
    File,
}

#[derive(Clone, PartialEq, Eq)]
pub enum FolderChoice {
    Shared,
    Dedicated,
    Custom(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LoaderChoice {
    Fabric,
    Forge,
    NeoForge,
    Vanilla,
}

impl LoaderChoice {
    pub const ALL: [Self; 4] = [Self::Fabric, Self::Forge, Self::NeoForge, Self::Vanilla];

    pub fn of(loader: GameLoader) -> Self {
        match loader {
            GameLoader::Forge => Self::Forge,
            GameLoader::NeoForge => Self::NeoForge,
            GameLoader::Vanilla => Self::Vanilla,
            GameLoader::Fabric | GameLoader::Quilt | GameLoader::Ornithe => Self::Fabric,
        }
    }

    pub fn primary(self) -> GameLoader {
        match self {
            Self::Fabric => GameLoader::Fabric,
            Self::Forge => GameLoader::Forge,
            Self::NeoForge => GameLoader::NeoForge,
            Self::Vanilla => GameLoader::Vanilla,
        }
    }

    pub fn name(self) -> String {
        self.primary().to_string()
    }

    pub fn mark(self) -> &'static str {
        match self {
            Self::Fabric => "icons/fabric.png",
            Self::Forge => "icons/forge.png",
            Self::NeoForge => "icons/neo-forge.png",
            Self::Vanilla => "icons/vanilla.png",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::Fabric => "FA",
            Self::Forge => "FO",
            Self::NeoForge => "NF",
            Self::Vanilla => "MC",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Self::Fabric => t("oneclient.clusters.instance.model.loader.fabric"),
            Self::Forge => t("oneclient.clusters.instance.model.loader.forge"),
            Self::NeoForge => t("oneclient.clusters.instance.model.loader.neoforge"),
            Self::Vanilla => t("oneclient.clusters.instance.model.loader.vanilla"),
        }
    }

    pub fn resolve_exact(
        self,
        available: &[GameLoader],
        exact: Option<GameLoader>,
    ) -> Option<GameLoader> {
        exact
            .filter(|loader| Self::of(*loader) == self && available.contains(loader))
            .or_else(|| self.resolve(available))
    }

    pub fn resolve(self, available: &[GameLoader]) -> Option<GameLoader> {
        match self {
            Self::Vanilla => Some(GameLoader::Vanilla),
            Self::Fabric => available
                .contains(&GameLoader::Fabric)
                .then_some(GameLoader::Fabric)
                .or_else(|| {
                    available
                        .contains(&GameLoader::Ornithe)
                        .then_some(GameLoader::Ornithe)
                }),
            other => {
                let loader = other.primary();
                available.contains(&loader).then_some(loader)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Type,
    Folder,
    Loader,
    Version,
    Bundles,
    Customize,
    Modpack,
    ImportSource,
    ImportMode,
    Import,
}

impl Step {
    pub fn label(self) -> &'static str {
        match self {
            Self::Type => t("oneclient.clusters.instance.model.step.type"),
            Self::Folder => t("oneclient.clusters.instance.model.step.folder"),
            Self::Loader => t("oneclient.clusters.instance.model.step.loader"),
            Self::Version => t("oneclient.clusters.instance.model.step.version"),
            Self::Bundles => t("oneclient.clusters.instance.model.step.bundles"),
            Self::Customize => t("oneclient.clusters.instance.model.step.customize"),
            Self::Modpack => t("oneclient.clusters.instance.model.step.source"),
            Self::ImportSource => t("oneclient.clusters.instance.model.step.source"),
            Self::ImportMode => t("oneclient.clusters.instance.model.step.import_mode"),
            Self::Import => t("oneclient.clusters.instance.model.step.import"),
        }
    }
}

const ONECLIENT_STEPS: [Step; 5] = [
    Step::Type,
    Step::Folder,
    Step::Version,
    Step::Bundles,
    Step::Customize,
];
const SCRATCH_STEPS: [Step; 4] = [Step::Type, Step::Version, Step::Loader, Step::Customize];
const BEDROCK_STEPS: [Step; 3] = [Step::Type, Step::Version, Step::Customize];
const PRISM_STEPS: [Step; 3] = [Step::Type, Step::ImportMode, Step::Import];
const PRISM_IMPROVE_STEPS: [Step; 4] = [Step::Type, Step::ImportMode, Step::Import, Step::Bundles];
const MODPACK_STEPS: [Step; 2] = [Step::Type, Step::Modpack];
const MODPACK_FILE_STEPS: [Step; 3] = [Step::Type, Step::Modpack, Step::ImportMode];
const MODPACK_IMPROVE_STEPS: [Step; 4] = [
    Step::Type,
    Step::Modpack,
    Step::ImportMode,
    Step::Bundles,
];
const IMPORT_FILE_STEPS: [Step; 2] = [Step::Type, Step::ImportSource];
const IMPORT_STEPS: [Step; 4] = [
    Step::Type,
    Step::ImportSource,
    Step::ImportMode,
    Step::Import,
];
const IMPROVE_STEPS: [Step; 5] = [
    Step::Type,
    Step::ImportSource,
    Step::ImportMode,
    Step::Import,
    Step::Bundles,
];

pub fn improves(steps: &[Step], mode: ImportMode) -> bool {
    mode == ImportMode::Improve && steps.contains(&Step::ImportMode)
}

pub fn step_order(
    choice: TypeChoice,
    source: ImportSource,
    mode: ImportMode,
    origin: ModpackOrigin,
) -> &'static [Step] {
    match (choice, source, mode) {
        (TypeChoice::OneClient, _, _) => &ONECLIENT_STEPS,
        (TypeChoice::Scratch, _, _) => &SCRATCH_STEPS,
        (TypeChoice::Bedrock, _, _) => &BEDROCK_STEPS,
        (TypeChoice::Prism, _, ImportMode::AsIs) => &PRISM_STEPS,
        (TypeChoice::Prism, _, ImportMode::Improve) => &PRISM_IMPROVE_STEPS,
        (TypeChoice::Modpack, _, mode) => match (origin, mode) {
            (ModpackOrigin::Browse, _) => &MODPACK_STEPS,
            (ModpackOrigin::File, ImportMode::AsIs) => &MODPACK_FILE_STEPS,
            (ModpackOrigin::File, ImportMode::Improve) => &MODPACK_IMPROVE_STEPS,
        },
        (TypeChoice::Import, ImportSource::File | ImportSource::Code, _) => &IMPORT_FILE_STEPS,
        (TypeChoice::Import, ImportSource::Launcher, ImportMode::AsIs) => &IMPORT_STEPS,
        (TypeChoice::Import, ImportSource::Launcher, ImportMode::Improve) => &IMPROVE_STEPS,
    }
}

#[derive(Clone)]
pub struct VersionRow {
    pub key: String,
    pub id: String,
    pub meta: String,
    pub badge: Option<String>,
    pub date: String,
    pub loader: Option<GameLoader>,
}

#[derive(Clone)]
pub enum VersionList {
    Curated(Arc<[VersionRow]>),
    Catalogue {
        all: Arc<[GameVersion]>,
        visible: Arc<[u32]>,
    },
    Bedrock {
        all: Arc<[BedrockCatalogVersion]>,
        visible: Arc<[u32]>,
    },
}

fn format_bedrock_timestamp(ts: Option<i64>) -> String {
    ts.and_then(|secs| chrono::DateTime::from_timestamp(secs, 0))
        .map(|dt| dt.format("%d %b %Y").to_string())
        .unwrap_or_default()
}

impl VersionList {
    pub fn len(&self) -> usize {
        match self {
            Self::Curated(rows) => rows.len(),
            Self::Catalogue { visible, .. } | Self::Bedrock { visible, .. } => visible.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn row(&self, index: usize) -> Option<VersionRow> {
        match self {
            Self::Curated(rows) => rows.get(index).cloned(),
            Self::Catalogue { all, visible } => {
                let entry = all.get(*visible.get(index)? as usize)?;
                Some(VersionRow {
                    key: entry.id.clone(),
                    id: entry.id.clone(),
                    meta: String::new(),
                    badge: (!entry.kind.is_release()).then(|| entry.kind.label().to_string()),
                    date: entry.released.clone(),
                    loader: None,
                })
            }
            Self::Bedrock { all, visible } => {
                let entry = all.get(*visible.get(index)? as usize)?;
                Some(VersionRow {
                    key: entry.picker_key(),
                    id: entry.version.clone(),
                    meta: format!("{} \u{b7} {}", entry.package_type.label(), entry.arch),
                    badge: (entry.channel != BedrockChannel::Release)
                        .then(|| entry.channel.label().to_string()),
                    date: format_bedrock_timestamp(entry.timestamp),
                    loader: None,
                })
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum VersionCheck {
    Running,
    Done(usize, usize),
    Failed,
}

#[derive(Clone, Copy)]
pub struct Wizard {
    pub exact_loader: Option<GameLoader>,
    pub migrate_loader: Option<GameLoader>,
    pub migrate_source: Option<i64>,
    pub invite_locked: bool,
    pub checks: State<HashMap<(String, GameLoader), VersionCheck>>,
    pub step: State<usize>,
    pub choice: State<TypeChoice>,
    pub version: State<Option<String>>,
    pub filter: State<u8>,
    pub query: State<String>,
    pub loader: State<LoaderChoice>,
    pub loader_version: State<Option<String>>,
    pub picked: State<Option<HashSet<String>>>,
    pub editing: State<Option<String>>,
    pub modpack_origin: State<ModpackOrigin>,
    pub import_source: State<ImportSource>,
    pub share_code: State<String>,
    /// Instances ticked on the import step, in the order they were ticked
    pub import_chosen: State<Vec<ExternalInstance>>,
    /// Installs the user pointed at by hand (portable launchers)
    pub import_extra: State<Vec<ExternalDetection>>,
    pub import_mode: State<ImportMode>,
    pub bundle_page: State<usize>,
    pub import_picked: State<HashMap<PathBuf, HashSet<String>>>,
    pub import_bundles: State<HashMap<PathBuf, Vec<String>>>,
    pub finishing: State<bool>,
    pub modpack_file: State<Option<PathBuf>>,
    pub folder: State<FolderChoice>,
    pub details: DetailsState,
    pub bedrock_channel_filter: State<u8>,
    pub bedrock_package_filter: State<BedrockPackageFilter>,
    pub bedrock_custom_version: State<String>,
    pub bedrock_use_custom: State<bool>,
    pub bedrock_custom_channel: State<BedrockChannel>,
    pub bedrock_package_type: State<Option<BedrockPackageType>>,
    pub bedrock_install_method: State<Option<BedrockInstallMethod>>,
    pub bedrock_local_file: State<Option<PathBuf>>,
    pub bedrock_isolation: State<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_modpack_file_offers_the_improve_bundles() {
        let modpack =
            |origin, mode| step_order(TypeChoice::Modpack, ImportSource::File, mode, origin);

        assert!(modpack(ModpackOrigin::Browse, ImportMode::Improve) == MODPACK_STEPS);
        assert!(modpack(ModpackOrigin::File, ImportMode::AsIs) == MODPACK_FILE_STEPS);
        assert!(modpack(ModpackOrigin::File, ImportMode::Improve) == MODPACK_IMPROVE_STEPS);
    }

    #[test]
    fn only_the_improve_flows_pick_bundles_per_import() {
        assert!(improves(&MODPACK_IMPROVE_STEPS, ImportMode::Improve));
        assert!(improves(&IMPROVE_STEPS, ImportMode::Improve));
        assert!(!improves(&ONECLIENT_STEPS, ImportMode::Improve));
        assert!(!improves(&IMPORT_STEPS, ImportMode::AsIs));
        assert!(!improves(&MODPACK_FILE_STEPS, ImportMode::AsIs));
    }

    #[test]
    fn an_ornithe_invite_stays_ornithe_in_the_wizard() {
        let choice = LoaderChoice::of(GameLoader::Ornithe);

        assert_eq!(
            choice.resolve(&[GameLoader::Forge, GameLoader::Ornithe]),
            Some(GameLoader::Ornithe)
        );
        assert_eq!(
            choice.resolve_exact(
                &[GameLoader::Fabric, GameLoader::Ornithe],
                Some(GameLoader::Ornithe),
            ),
            Some(GameLoader::Ornithe)
        );
        assert_eq!(
            LoaderChoice::Forge
                .resolve_exact(&[GameLoader::Forge], Some(GameLoader::Ornithe)),
            Some(GameLoader::Forge)
        );
    }

    #[test]
    fn bedrock_steps_use_type_version_and_customize() {
        assert_eq!(
            step_order(
                TypeChoice::Bedrock,
                ImportSource::File,
                ImportMode::Improve,
                ModpackOrigin::Browse
            ),
            &BEDROCK_STEPS
        );
    }

    #[test]
    fn prism_steps_skip_import_source_and_respect_import_mode() {
        assert_eq!(
            step_order(
                TypeChoice::Prism,
                ImportSource::File,
                ImportMode::AsIs,
                ModpackOrigin::Browse
            ),
            &PRISM_STEPS
        );
        assert_eq!(
            step_order(
                TypeChoice::Prism,
                ImportSource::File,
                ImportMode::Improve,
                ModpackOrigin::Browse
            ),
            &PRISM_IMPROVE_STEPS
        );
        assert!(improves(&PRISM_IMPROVE_STEPS, ImportMode::Improve));
        assert!(!improves(&PRISM_STEPS, ImportMode::AsIs));
    }

    #[test]
    fn bedrock_version_list_formats_rows_and_badges() {
        let entries = vec![
            BedrockCatalogVersion {
                version: "1.21.120.4".to_string(),
                display_name: "Release 1.21.120.4".to_string(),
                channel: BedrockChannel::Release,
                package_type: BedrockPackageType::Gdk,
                arch: "x64".to_string(),
                update_id: "u1".to_string(),
                urls: vec!["https://example.invalid/gdk.msixvc".to_string()],
                md5: None,
                timestamp: Some(1_735_689_600),
                source: "LeviLauncher GDK DB".to_string(),
            },
            BedrockCatalogVersion {
                version: "1.21.120.4".to_string(),
                display_name: "Preview 1.21.120.4".to_string(),
                channel: BedrockChannel::Preview,
                package_type: BedrockPackageType::Uwp,
                arch: "x64".to_string(),
                update_id: "u2".to_string(),
                urls: Vec::new(),
                md5: None,
                timestamp: None,
                source: "BedrockLauncher UWP DB".to_string(),
            },
        ];
        let list = VersionList::Bedrock {
            all: Arc::from(entries),
            visible: Arc::from([0, 1]),
        };

        assert_eq!(list.len(), 2);
        let rel = list.row(0).unwrap();
        let prev = list.row(1).unwrap();
        assert_eq!(rel.id, "1.21.120.4");
        assert_eq!(rel.badge, None);
        assert_eq!(rel.meta, "GDK · x64");
        assert_eq!(rel.date, "01 Jan 2025");
        assert_eq!(prev.badge.as_deref(), Some("Preview"));
        assert_eq!(prev.meta, "UWP / Appx · x64");
        assert_ne!(rel.key, prev.key);
    }
}
