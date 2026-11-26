use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use freya::prelude::*;
use oneclient_bedrock::{BedrockCatalogVersion, BedrockChannel, BedrockPackageType};
use oneclient_cluster::naming::{MAX_NAME_CHARS, validate_instance_name};
use oneclient_core::clusters::DirTarget;
use oneclient_core::{BundleArchive, BundleFile};

use super::cards::{
    BUNDLE_CARD_H, BUNDLE_COLUMNS, CARD_RADIUS, CellCard, LOADER_CARD_H, LOADER_COLUMNS,
    LOADER_MARK_SIZE, VERSION_ROW_H, VERSION_ROW_SPACING, WideCard, cell_card, loader_mark,
    version_row, wide_card,
};
use super::data::{Picks, row_fits};
use super::details::{details_body, field};
use super::import::ImportStep;
use super::model::{
    BedrockInstallMethod, BedrockPackageFilter, FolderChoice, ImportMode, ImportSource,
    LoaderChoice, ModpackOrigin, Step, TypeChoice, VersionCheck, Wizard, bedrock_channel_bit,
    bedrock_channels, kind_bit, version_kinds,
};
use super::rail::version_art;
use crate::components::{
    Button, CARD_GRID_H, Dropdown, GRID_GAP, Icon, IconType, OptionalModCard, ScrollArea,
    TextInput, centered_spinner, toggle_controlled,
};
use crate::hooks::{
    ClusterAction, bedrock_store_signed_in, invalidate_bedrock_catalog, settled_or_loading,
    spawn_bedrock_store_signin, spawn_bedrock_store_signout, try_default_account,
    use_bedrock_store_signed_in, use_cluster_mutation, use_clusters, use_current_account,
    use_dispatch, use_shared_groups,
};
use crate::i18n::{t, tf};
use crate::theme::{colors, rounded, text_size};
use crate::ui::{border_all_color, centered_note, divider, fixed_grid, note};
use crate::utils::bundle_display_name;
use crate::view::app::cluster::package_manager::make_row;
use crate::view::onboarding::{UNCREATED_CLUSTER, is_default_file, pkg_key};
use oneclient_common::GameLoader;
use oneclient_content::packages::release_migration::migration_check;
use oneclient_events::{Choice, Prompt};

const MOD_COLUMNS: usize = 2;

pub fn body(wizard: Wizard, picks: &Picks) -> Element {
    let (key, inner) = match picks.step {
        Step::Type => ("step-type", type_step(wizard, picks)),
        Step::Folder => (
            "step-folder",
            FolderStep {
                folder: wizard.folder,
                selected: picks.folder.clone(),
            }
            .into_element(),
        ),
        Step::Loader => ("step-loader", loader_step(wizard, picks)),
        Step::Version => ("step-version", version_step(wizard, picks)),
        Step::Bundles => ("step-bundles", bundles_step(wizard, picks)),
        Step::Modpack => ("step-modpack", modpack_step(wizard, picks)),
        Step::ImportSource => ("step-import-source", import_source_step(wizard, picks)),
        Step::ImportMode => ("step-import-mode", import_mode_step(wizard, picks)),
        Step::Import => (
            "step-import",
            ImportStep {
                chosen: wizard.import_chosen,
                extra: wizard.import_extra,
                prism_only: picks.choice == TypeChoice::Prism,
            }
            .into_element(),
        ),
        Step::Customize if picks.choice == TypeChoice::Bedrock => (
            "step-bedrock-details",
            bedrock_customize_step(wizard, picks),
        ),
        Step::Customize => (
            "step-details",
            details_body(
                wizard.details,
                picks.suggested.clone(),
                None,
                version_art(picks.versions.chosen.as_deref(), picks.loader.chosen),
                validate_instance_name(&picks.name).err(),
                Some(MAX_NAME_CHARS),
            ),
        ),
    };

    rect()
        .key(key)
        .width(Size::fill())
        .height(
            if matches!(
                picks.step,
                Step::Folder | Step::Version | Step::Import
            ) {
                Size::fill()
            } else {
                Size::auto()
            },
        )
        .child(inner)
        .into_element()
}

fn type_step(mut wizard: Wizard, picks: &Picks) -> Element {
    let cards = [
        (
            TypeChoice::OneClient,
            IconType::IconLogo,
            "OneClient",
            Some(t("oneclient.clusters.instance.steps.recommended")),
            t("oneclient.clusters.instance.steps.type.oneclient.blurb"),
            t("oneclient.clusters.instance.steps.type.oneclient.meta"),
        ),
        (
            TypeChoice::Scratch,
            IconType::Sliders04,
            t("oneclient.clusters.instance.steps.type.scratch.title"),
            None,
            t("oneclient.clusters.instance.steps.type.scratch.blurb"),
            t("oneclient.clusters.instance.steps.own_folder"),
        ),
        (
            TypeChoice::Bedrock,
            IconType::Cube01,
            t("oneclient.clusters.instance.steps.type.bedrock.title"),
            None,
            t("oneclient.clusters.instance.steps.type.bedrock.blurb"),
            t("oneclient.clusters.instance.steps.own_folder"),
        ),
        (
            TypeChoice::Prism,
            IconType::LayersThree01,
            t("oneclient.clusters.instance.steps.type.prism.title"),
            None,
            t("oneclient.clusters.instance.steps.type.prism.blurb"),
            t("oneclient.clusters.instance.steps.type.prism.meta"),
        ),
        (
            TypeChoice::Modpack,
            IconType::DownloadCloud02,
            t("oneclient.clusters.instance.steps.type.modpack.title"),
            None,
            t("oneclient.clusters.instance.steps.type.modpack.blurb"),
            t("oneclient.clusters.instance.steps.own_folder"),
        ),
        (
            TypeChoice::Import,
            IconType::FolderDownload,
            t("oneclient.clusters.instance.steps.type.import.title"),
            None,
            t("oneclient.clusters.instance.steps.type.import.blurb"),
            t("oneclient.clusters.instance.steps.own_folder"),
        ),
    ];

    rect()
        .vertical()
        .width(Size::fill())
        .spacing(10.)
        .children(
            cards
                .into_iter()
                .map(|(choice, icon, title, badge, blurb, meta)| {
                    let blocked = match choice {
                        TypeChoice::Bedrock | TypeChoice::Prism => {
                            picks.migrate_loader.is_some() || picks.invite_locked
                        }
                        TypeChoice::Modpack | TypeChoice::Import => {
                            picks.migrate_loader.is_some()
                        }
                        TypeChoice::OneClient | TypeChoice::Scratch => false,
                    };
                    let card = wide_card(WideCard {
                        icon,
                        title: title.to_string(),
                        badge: badge.map(str::to_string),
                        blurb: blurb.to_string(),
                        meta: meta.to_string(),
                        selected: picks.choice == choice,
                        on_press: (move |()| {
                            if !blocked {
                                wizard.choice.set(choice);
                                wizard.version.set(None);
                                wizard.bedrock_use_custom.set(false);
                                wizard.bedrock_package_type.set(None);
                                wizard.bedrock_install_method.set(None);
                                wizard.picked.set(None);
                                wizard.editing.set(None);
                                wizard.import_chosen.set(Vec::new());
                                wizard.import_bundles.set(HashMap::new());
                                wizard.bundle_page.set(0);
                                wizard.finishing.set(false);
                            }
                        })
                        .into(),
                        trailing: None,
                    });
                    dimmed(card, blocked, Size::auto())
                }),
        )
        .into_element()
}

fn modpack_step(wizard: Wizard, picks: &Picks) -> Element {
    let cards = [
        (
            ModpackOrigin::Browse,
            IconType::Globe01,
            t("oneclient.clusters.instance.steps.modpack.browse.title"),
            t("oneclient.clusters.instance.steps.modpack.browse.blurb"),
            t("oneclient.clusters.instance.steps.modpack.browse.meta"),
        ),
        (
            ModpackOrigin::File,
            IconType::File02,
            t("oneclient.clusters.instance.steps.modpack.file.title"),
            t("oneclient.clusters.instance.steps.modpack.file.blurb"),
            t("oneclient.clusters.instance.steps.modpack.file.meta"),
        ),
    ];

    rect()
        .vertical()
        .width(Size::fill())
        .spacing(10.)
        .children(cards.into_iter().map(|(origin, icon, title, blurb, meta)| {
            let mut chosen = wizard.modpack_origin;
            wide_card(WideCard {
                icon,
                title: title.to_string(),
                badge: None,
                blurb: blurb.to_string(),
                meta: meta.to_string(),
                selected: picks.modpack_origin == origin,
                on_press: (move |()| chosen.set(origin)).into(),
                trailing: None,
            })
        }))
        .into_element()
}

fn import_source_step(wizard: Wizard, picks: &Picks) -> Element {
    let cards = [
        (
            ImportSource::File,
            IconType::File02,
            t("oneclient.clusters.instance.steps.import_source.file.title"),
            t("oneclient.clusters.instance.steps.import_source.file.blurb"),
            t("oneclient.clusters.instance.steps.import_source.file.meta"),
        ),
        (
            ImportSource::Code,
            IconType::Users01,
            t("oneclient.clusters.instance.steps.import_source.code.title"),
            t("oneclient.clusters.instance.steps.import_source.code.blurb"),
            t("oneclient.clusters.instance.steps.import_source.code.meta"),
        ),
        (
            ImportSource::Launcher,
            IconType::FolderDownload,
            t("oneclient.clusters.instance.steps.import_source.launcher.title"),
            t("oneclient.clusters.instance.steps.import_source.launcher.blurb"),
            t("oneclient.clusters.instance.steps.import_source.launcher.meta"),
        ),
    ];

    let by_code = picks.import_source == ImportSource::Code;
    rect()
        .vertical()
        .width(Size::fill())
        .spacing(10.)
        .children(cards.into_iter().map(|(source, icon, title, blurb, meta)| {
            let mut chosen = wizard.import_source;
            wide_card(WideCard {
                icon,
                title: title.to_string(),
                badge: None,
                blurb: blurb.to_string(),
                meta: meta.to_string(),
                selected: picks.import_source == source,
                on_press: (move |()| chosen.set(source)).into(),
                trailing: None,
            })
        }))
        .maybe_child(by_code.then(|| {
            TextInput::new(wizard.share_code)
                .width(Size::fill())
                .placeholder(t(
                    "oneclient.clusters.instance.steps.import_source.code.placeholder",
                ))
                .auto_focus(true)
                .into_element()
        }))
        .into_element()
}

fn import_mode_step(wizard: Wizard, picks: &Picks) -> Element {
    let pack = picks.choice == TypeChoice::Modpack;
    let cards = [
        (
            ImportMode::Improve,
            IconType::IconLogo,
            t("oneclient.clusters.instance.steps.import_mode.improve.title"),
            Some(t("oneclient.clusters.instance.steps.recommended")),
            t("oneclient.clusters.instance.steps.import_mode.improve.blurb"),
            if pack {
                t("oneclient.clusters.instance.steps.import_mode.improve.meta_modpack")
            } else {
                t("oneclient.clusters.instance.steps.import_mode.improve.meta")
            },
        ),
        (
            ImportMode::AsIs,
            IconType::FolderDownload,
            if pack {
                t("oneclient.clusters.instance.steps.import_mode.as_is.title_modpack")
            } else {
                t("oneclient.clusters.instance.steps.import_mode.as_is.title")
            },
            None,
            if pack {
                t("oneclient.clusters.instance.steps.import_mode.as_is.blurb_modpack")
            } else {
                t("oneclient.clusters.instance.steps.import_mode.as_is.blurb")
            },
            t("oneclient.clusters.instance.steps.import_mode.as_is.meta"),
        ),
    ];

    rect()
        .vertical()
        .width(Size::fill())
        .spacing(10.)
        .children(
            cards
                .into_iter()
                .map(|(mode, icon, title, badge, blurb, meta)| {
                    let mut chosen = wizard.import_mode;
                    wide_card(WideCard {
                        icon,
                        title: title.to_string(),
                        badge: badge.map(str::to_string),
                        blurb: blurb.to_string(),
                        meta: meta.to_string(),
                        selected: picks.import_mode == mode,
                        on_press: (move |()| chosen.set(mode)).into(),
                        trailing: None,
                    })
                }),
        )
        .into_element()
}

#[derive(PartialEq)]
struct FolderStep {
    folder: State<FolderChoice>,
    selected: FolderChoice,
}

impl Component for FolderStep {
    fn render(&self) -> impl IntoElement {
        let groups = settled_or_loading(&use_shared_groups()).unwrap_or_default();
        let clusters = settled_or_loading(&use_clusters()).unwrap_or_default();
        let mutation = use_cluster_mutation();
        let dispatch = use_dispatch();
        let cards = [
            (
                FolderChoice::Shared,
                IconType::Link03,
                t("oneclient.clusters.instance.steps.folder.shared.title").to_string(),
                Some(t("oneclient.clusters.instance.steps.recommended")),
                t("oneclient.clusters.instance.steps.folder.shared.blurb").to_string(),
                t("oneclient.clusters.instance.steps.folder.shared.meta").to_string(),
            ),
            (
                FolderChoice::Dedicated,
                IconType::Folder,
                t("oneclient.clusters.instance.steps.folder.dedicated.title").to_string(),
                None,
                t("oneclient.clusters.instance.steps.folder.dedicated.blurb").to_string(),
                t("oneclient.clusters.instance.steps.folder.dedicated.meta").to_string(),
            ),
        ];
        let custom = groups.into_iter().map(|group| {
            let target = DirTarget::Shared(Some(group.clone()));
            let members = clusters
                .iter()
                .filter(|cluster| cluster.dir_target == target)
                .count();
            let used_by = match members {
                0 => t("oneclient.clusters.instance.steps.folder.custom.used_by.none").to_string(),
                1 => t("oneclient.clusters.instance.steps.folder.custom.used_by.one").to_string(),
                n => tf(
                    "oneclient.clusters.instance.steps.folder.custom.used_by.other",
                    &[&n],
                ),
            };
            (
                (
                    FolderChoice::Custom(group.clone()),
                    IconType::Link03,
                    group,
                    None,
                    t("oneclient.clusters.instance.steps.folder.custom.blurb").to_string(),
                    used_by,
                ),
                members == 0,
            )
        });

        let folder = self.folder;
        let selected = self.selected.clone();
        let row = move |(choice, icon, title, badge, blurb, meta): (
            FolderChoice,
            IconType,
            String,
            Option<&str>,
            String,
            String,
        ),
                        trailing: Option<Element>| {
            let mut chosen = folder;
            wide_card(WideCard {
                icon,
                title,
                badge: badge.map(str::to_string),
                blurb,
                meta,
                selected: selected == choice,
                on_press: (move |()| chosen.set(choice.clone())).into(),
                trailing,
            })
        };
        let custom: Vec<Element> = custom
            .map(|(card, empty)| {
                let FolderChoice::Custom(group) = card.0.clone() else {
                    return row(card, None);
                };
                let dispatch = dispatch.clone();
                let selected = self.selected.clone();
                let delete = Button::new()
                    .secondary()
                    .icon()
                    .tooltip(if empty {
                        tf(
                            "oneclient.clusters.instance.steps.folder.custom.delete",
                            &[&group],
                        )
                    } else {
                        t("oneclient.clusters.instance.steps.folder.custom.delete_in_use")
                            .to_string()
                    })
                    .enabled(empty)
                    .width(Size::px(38.))
                    .height(Size::px(38.))
                    .on_press(move |e: Event<PressEventData>| {
                        e.stop_propagation();
                        let dispatch = dispatch.clone();
                        let group = group.clone();
                        let mut folder = folder;
                        let picked = selected == FolderChoice::Custom(group.clone());
                        spawn_in_window(async move {
                            let linked = match oneclient_common::paths::shared_group_dir(Some(&group)) {
                                Ok(dir) => polyio::symlink_metadata(dir)
                                    .await
                                    .is_ok_and(|meta| meta.file_type().is_symlink()),
                                Err(_) => false,
                            };
                            let body = if linked {
                                t("oneclient.clusters.instance.steps.folder.custom.delete_prompt.link")
                            } else {
                                t("oneclient.clusters.instance.steps.folder.custom.delete_prompt.body")
                            };
                            let title = tf(
                                "oneclient.clusters.instance.steps.folder.custom.delete_prompt.title",
                                &[&group],
                            );
                            let prompt = Prompt::new(title, body)
                                .option(
                                    Choice::danger(
                                        "shared_group.delete",
                                        t("oneclient.common.delete"),
                                    ),
                                    (),
                                )
                                .dismiss(t("oneclient.common.cancel"));
                            if !matches!(dispatch.events().ask(prompt).await, Ok(Some(_))) {
                                return;
                            }
                            if picked {
                                folder.set(FolderChoice::Shared);
                            }
                            mutation.mutate(ClusterAction::DeleteSharedGroup { name: group });
                        });
                    })
                    .child(Icon::new(IconType::Trash01).size(16.));
                row(card, Some(delete.into_element()))
            })
            .collect();

        rect()
            .vertical()
            .width(Size::fill())
            .height(Size::fill())
            .content(Content::Flex)
            .spacing(10.)
            .children(cards.into_iter().map(|card| row(card, None)))
            .maybe_child((!custom.is_empty()).then(divider))
            .maybe_child((!custom.is_empty()).then(|| {
                ScrollArea::new()
                    .width(Size::fill())
                    .height(Size::flex(1.0))
                    .scrollbar_gutter(true)
                    .spacing(10.)
                    .children(custom)
            }))
            .into_element()
    }
}

fn dimmed(element: Element, disabled: bool, height: Size) -> Element {
    if !disabled {
        return element;
    }
    rect()
        .width(Size::fill())
        .height(height)
        .opacity(colors::disabled_opacity())
        .child(element)
        .into_element()
}

fn select_loader(mut wizard: Wizard, choice: LoaderChoice) {
    if *wizard.loader.peek() == choice {
        return;
    }
    wizard.loader.set(choice);
    wizard.loader_version.set(None);
    wizard.picked.set(None);
    wizard.editing.set(None);
}

fn loader_step(wizard: Wizard, picks: &Picks) -> Element {
    let chosen = *wizard.loader.read();

    let cards: Vec<Element> = LoaderChoice::ALL
        .into_iter()
        .map(|choice| {
            let resolved = picks
                .loader
                .available
                .as_ref()
                .map_or(Some(choice.primary()), |available| {
                    choice.resolve(available)
                });
            let incompatible = resolved.is_some_and(|loader| !picks.fits(loader));
            let offered = resolved.is_some() && !incompatible;
            let card = cell_card(CellCard {
                id: choice.name(),
                title: choice.name(),
                blurb: choice.blurb().to_string(),
                meta: (!offered).then(|| match picks.versions.chosen.as_deref() {
                    _ if incompatible => tf(
                        "oneclient.clusters.instance.steps.loader.not_migratable",
                        &[&picks
                            .migrate_loader
                            .map(|l| l.to_string())
                            .unwrap_or_default()],
                    ),
                    Some(version) => tf(
                        "oneclient.clusters.instance.steps.loader.no_build",
                        &[&version],
                    ),
                    None => t("oneclient.clusters.instance.steps.loader.no_build_any").to_string(),
                }),
                corner: loader_mark(choice, chosen == choice, LOADER_MARK_SIZE),
                selected: offered && chosen == choice,
                checkbox: false,
                on_press: (move |()| {
                    if offered {
                        select_loader(wizard, choice);
                    }
                })
                .into(),
            });
            dimmed(card, !offered, Size::fill())
        })
        .collect();

    let shows_versions = chosen != LoaderChoice::Vanilla && !picks.loader.versions.is_empty();

    rect()
        .vertical()
        .width(Size::fill())
        .spacing(GRID_GAP)
        .child(
            rect()
                .key("loader-grid")
                .width(Size::fill())
                .child(fixed_grid(cards, LOADER_COLUMNS, LOADER_CARD_H, GRID_GAP)),
        )
        .maybe_child(shows_versions.then(|| {
            rect()
                .key("loader-version")
                .width(Size::fill())
                .child(loader_version_card(wizard, picks, chosen))
                .into_element()
        }))
        .into_element()
}

fn loader_version_card(mut wizard: Wizard, picks: &Picks, chosen: LoaderChoice) -> Element {
    let options = picks.loader.versions.to_vec();
    let selected = picks.loader.version.clone().unwrap_or_default();

    rect()
        .horizontal()
        .width(Size::fill())
        .content(Content::Flex)
        .cross_align(Alignment::Center)
        .spacing(16.)
        .padding(Gaps::new_all(16.))
        .corner_radius(rounded(CARD_RADIUS))
        .background(colors::component_bg())
        .border(border_all_color(1., colors::component_border()))
        .child(
            rect()
                .vertical()
                .width(Size::flex(1.0))
                .spacing(4.)
                .child(
                    label()
                        .text(tf(
                            "oneclient.clusters.instance.steps.loader_version.title",
                            &[&chosen.name()],
                        ))
                        .font_size(text_size(14.))
                        .font_weight(FontWeight::MEDIUM)
                        .color(colors::fg_primary()),
                )
                .child(
                    label()
                        .text(t(
                            "oneclient.clusters.instance.steps.loader_version.description",
                        ))
                        .font_size(text_size(12.))
                        .line_height(1.4)
                        .color(colors::fg_secondary()),
                ),
        )
        .child(
            Dropdown::new(selected, options.clone())
                .width(Size::px(200.))
                .height(Size::px(32.))
                .on_select(move |index: usize| {
                    if let Some(chosen) = options.get(index) {
                        wizard.loader_version.set(Some(chosen.clone()));
                    }
                }),
        )
        .into_element()
}

fn version_step(wizard: Wizard, picks: &Picks) -> Element {
    let content = if picks.choice == TypeChoice::Bedrock && picks.bedrock.use_custom {
        bedrock_custom_version_card(wizard, picks)
    } else {
        version_list(wizard, picks)
    };

    rect()
        .vertical()
        .width(Size::fill())
        .height(Size::fill())
        .content(Content::Flex)
        .spacing(12.)
        .child(
            rect()
                .key("version-controls")
                .width(Size::fill())
                .child(version_controls(wizard, picks)),
        )
        .child(
            rect()
                .key("version-list")
                .width(Size::fill())
                .height(Size::flex(1.0))
                .child(content),
        )
        .into_element()
}

fn version_controls(mut wizard: Wizard, picks: &Picks) -> Element {
    let filter = *wizard.filter.read();
    let placeholder = if picks.choice == TypeChoice::Bedrock {
        t("oneclient.clusters.instance.steps.bedrock.search")
    } else {
        t("oneclient.clusters.instance.steps.version.search")
    };

    rect()
        .horizontal()
        .width(Size::fill())
        .content(Content::Flex)
        .cross_align(Alignment::Center)
        .spacing(10.)
        .child(
            rect().width(Size::flex(1.0)).child(
                TextInput::new(wizard.query)
                    .placeholder(placeholder)
                    .width(Size::fill())
                    .leading(Icon::new(IconType::SearchMd).size(14.)),
            ),
        )
        .maybe_child((picks.choice == TypeChoice::Bedrock).then(|| {
            let channel_filter = picks.bedrock.channel_filter;
            let pkg_filter = picks.bedrock.package_filter;
            let use_custom = picks.bedrock.use_custom;
            rect()
                .horizontal()
                .cross_align(Alignment::Center)
                .spacing(8.)
                .child(
                    Dropdown::new(
                        bedrock_channel_summary(channel_filter),
                        bedrock_channels()
                            .iter()
                            .map(|(name, _)| (*name).to_string())
                            .collect(),
                    )
                    .checked(
                        bedrock_channels()
                            .iter()
                            .map(|(_, ch)| channel_filter & bedrock_channel_bit(*ch) != 0)
                            .collect(),
                    )
                    .width(Size::px(130.))
                    .height(Size::px(32.))
                    .on_select(move |index: usize| {
                        if let Some((_, ch)) = bedrock_channels().get(index) {
                            let mask = *wizard.bedrock_channel_filter.peek();
                            wizard
                                .bedrock_channel_filter
                                .set(mask ^ bedrock_channel_bit(*ch));
                            wizard.version.set(None);
                            wizard.bedrock_package_type.set(None);
                            wizard.bedrock_install_method.set(None);
                        }
                    }),
                )
                .child(
                    Dropdown::new(
                        pkg_filter.label().to_string(),
                        BedrockPackageFilter::ALL
                            .iter()
                            .map(|f| f.label().to_string())
                            .collect(),
                    )
                    .width(Size::px(132.))
                    .height(Size::px(32.))
                    .on_select(move |index: usize| {
                        if let Some(f) = BedrockPackageFilter::ALL.get(index) {
                            wizard.bedrock_package_filter.set(*f);
                            wizard.version.set(None);
                            wizard.bedrock_package_type.set(None);
                            wizard.bedrock_install_method.set(None);
                        }
                    }),
                )
                .child(
                    Button::new()
                        .secondary()
                        .small()
                        .on_press(move |_| {
                            let next = !*wizard.bedrock_use_custom.peek();
                            wizard.bedrock_use_custom.set(next);
                        })
                        .text(if use_custom {
                            t("oneclient.clusters.instance.steps.bedrock.use_list")
                        } else {
                            t("oneclient.clusters.instance.steps.bedrock.custom_toggle")
                        }),
                )
                .into_element()
        }))
        .maybe_child(
            (picks.choice != TypeChoice::OneClient && picks.choice != TypeChoice::Bedrock).then(
                || {
                    rect()
                        .horizontal()
                        .cross_align(Alignment::Center)
                        .spacing(10.)
                        .child(
                            label()
                                .text(t("oneclient.clusters.instance.steps.version.show"))
                                .font_size(text_size(12.))
                                .color(colors::fg_secondary()),
                        )
                        .child(
                            Dropdown::new(
                                filter_summary(filter),
                                version_kinds()
                                    .iter()
                                    .map(|(name, _)| (*name).to_string())
                                    .collect(),
                            )
                            .checked(
                                version_kinds()
                                    .iter()
                                    .map(|(_, kind)| filter & kind_bit(*kind) != 0)
                                    .collect(),
                            )
                            .width(Size::px(168.))
                            .height(Size::px(32.))
                            .on_select(move |index: usize| {
                                if let Some((_, kind)) = version_kinds().get(index) {
                                    let mask = *wizard.filter.peek();
                                    wizard.filter.set(mask ^ kind_bit(*kind));
                                    wizard.version.set(None);
                                    wizard.picked.set(None);
                                    wizard.editing.set(None);
                                }
                            }),
                        )
                        .into_element()
                },
            ),
        )
        .into_element()
}

fn bedrock_channel_summary(filter: u8) -> String {
    let picked: Vec<&str> = bedrock_channels()
        .iter()
        .filter(|(_, ch)| filter & bedrock_channel_bit(*ch) != 0)
        .map(|(name, _)| *name)
        .collect();
    match picked.as_slice() {
        [] => t("oneclient.clusters.instance.steps.version.filter.none").to_string(),
        [only] => (*only).to_string(),
        all if all.len() == bedrock_channels().len() => {
            t("oneclient.clusters.instance.steps.bedrock.channel.all").to_string()
        }
        [first, rest @ ..] => format!("{first} +{}", rest.len()),
    }
}

fn bedrock_custom_version_card(mut wizard: Wizard, picks: &Picks) -> Element {
    let channels = [
        BedrockChannel::Release,
        BedrockChannel::Preview,
        BedrockChannel::Beta,
    ];
    let ch_labels: Vec<String> = channels.iter().map(|c| c.label().to_string()).collect();

    rect()
        .vertical()
        .width(Size::fill())
        .spacing(16.)
        .padding(Gaps::new_all(18.))
        .corner_radius(rounded(CARD_RADIUS))
        .background(colors::component_bg())
        .border(border_all_color(1., colors::component_border()))
        .child(
            rect()
                .vertical()
                .spacing(4.)
                .child(
                    label()
                        .text(t("oneclient.clusters.instance.steps.bedrock.custom.title"))
                        .font_size(text_size(14.))
                        .font_weight(FontWeight::MEDIUM)
                        .color(colors::fg_primary()),
                )
                .child(
                    label()
                        .text(t("oneclient.clusters.instance.steps.bedrock.custom.description"))
                        .font_size(text_size(12.))
                        .color(colors::fg_secondary()),
                ),
        )
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .content(Content::Flex)
                .cross_align(Alignment::Center)
                .spacing(10.)
                .child(
                    rect().width(Size::flex(1.0)).child(
                        TextInput::new(wizard.bedrock_custom_version)
                            .placeholder(t(
                                "oneclient.clusters.instance.steps.bedrock.custom.placeholder",
                            ))
                            .width(Size::fill())
                            .auto_focus(true),
                    ),
                )
                .child(
                    Dropdown::new(picks.bedrock.channel.label().to_string(), ch_labels)
                        .width(Size::px(130.))
                        .height(Size::px(36.))
                        .outlined()
                        .on_select(move |idx: usize| {
                            if let Some(ch) = channels.get(idx) {
                                wizard.bedrock_custom_channel.set(*ch);
                            }
                        }),
                ),
        )
        .child(
            rect()
                .horizontal()
                .main_align(Alignment::Start)
                .child(
                    Button::new()
                        .secondary()
                        .small()
                        .on_press(move |_| wizard.bedrock_use_custom.set(false))
                        .text(t("oneclient.clusters.instance.steps.bedrock.use_list")),
                ),
        )
        .into_element()
}

fn filter_summary(filter: u8) -> String {
    let picked: Vec<&str> = version_kinds()
        .iter()
        .filter(|(_, kind)| filter & kind_bit(*kind) != 0)
        .map(|(name, _)| *name)
        .collect();
    match picked.as_slice() {
        [] => t("oneclient.clusters.instance.steps.version.filter.none").to_string(),
        [only] => (*only).to_string(),
        all if all.len() == version_kinds().len() => {
            t("oneclient.clusters.instance.steps.version.filter.all").to_string()
        }
        [first, rest @ ..] => format!("{first} +{}", rest.len()),
    }
}

fn version_list(mut wizard: Wizard, picks: &Picks) -> Element {
    if let Some(error) = &picks.versions.error {
        if picks.choice == TypeChoice::Bedrock {
            return bedrock_catalog_failure(wizard, error);
        }
        return centered_failure(error);
    }
    if !picks.versions.loaded {
        return centered_spinner(t("oneclient.clusters.instance.steps.version.loading"));
    }
    if picks.versions.list.is_empty() {
        return centered_note(t("oneclient.clusters.instance.steps.version.no_matches"));
    }

    let versions = picks.versions.list.clone();
    let count = versions.len();
    let selected = picks.versions.chosen.clone();
    let migrate_loader = picks.migrate_loader;
    let checks = wizard.checks.read().clone();
    let scope = current_scope_id();
    let check_target = wizard
        .migrate_source
        .zip(picks.loader.chosen.filter(|loader| picks.fits(*loader)));

    ScrollArea::new()
        .width(Size::fill())
        .height(Size::fill())
        .scrollbar_gutter(true)
        .reset_key(list_reset_key(picks, &wizard.query.read()))
        .lazy(count, VERSION_ROW_H, VERSION_ROW_SPACING, move |index| {
            let Some(row) = versions.row(index) else {
                return rect().into_element();
            };
            let disabled = !row_fits(migrate_loader, row.loader);
            let row_key = row.key.clone();
            let is_selected = selected.as_deref() == Some(row.key.as_str());
            let trailing = check_target
                .filter(|_| is_selected)
                .map(|(source, loader)| {
                    let key = (row.id.clone(), loader);
                    let state = checks.get(&key).copied();
                    version_check(wizard, scope, source, key, state)
                });

            let element = version_row(
                &row,
                is_selected,
                (move |()| {
                    if !disabled && wizard.version.peek().as_ref() != Some(&row_key) {
                        wizard.version.set(Some(row_key.clone()));
                        wizard.bedrock_package_type.set(None);
                        wizard.bedrock_install_method.set(None);
                        wizard.picked.set(None);
                        wizard.editing.set(None);
                    }
                })
                .into(),
                trailing,
            );
            dimmed(element, disabled, Size::auto())
        })
        .into_element()
}

fn version_check(
    wizard: Wizard,
    scope: ScopeId,
    source: i64,
    key: (String, GameLoader),
    state: Option<VersionCheck>,
) -> Element {
    if let Some(VersionCheck::Done(found, total)) = state {
        return label()
            .text(tf(
                "oneclient.clusters.instance.steps.version.coverage",
                &[&found, &total],
            ))
            .font_size(text_size(12.))
            .max_lines(1)
            .color(colors::fg_secondary())
            .into_element();
    }
    let text = match state {
        Some(VersionCheck::Running) => t("oneclient.clusters.instance.steps.version.checking"),
        Some(VersionCheck::Failed) => t("oneclient.clusters.instance.steps.version.check_failed"),
        _ => t("oneclient.clusters.instance.steps.version.check"),
    };
    Button::new()
        .secondary()
        .small()
        .enabled(state != Some(VersionCheck::Running))
        .on_press(move |e: Event<PressEventData>| {
            e.stop_propagation();
            let mut checks = wizard.checks;
            let key = key.clone();
            checks.write().insert(key.clone(), VersionCheck::Running);
            spawn_in_scope(
                async move {
                    let result = run_version_check(source, key.0.clone(), key.1).await;
                    checks.write().insert(key, result);
                },
                scope,
            );
        })
        .text(text)
        .into_element()
}

async fn run_version_check(source: i64, version: String, loader: GameLoader) -> VersionCheck {
    let Ok(state) = crate::launcher::state() else {
        return VersionCheck::Failed;
    };
    let result = crate::launcher::off_ui(async move {
        migration_check(source, &version, loader, &state.services.content()).await
    })
    .await;
    match result {
        Ok((found, total)) => VersionCheck::Done(found, total),
        Err(err) => {
            tracing::warn!(source, error = %err, "migration check failed");
            VersionCheck::Failed
        }
    }
}

fn bedrock_catalog_failure(mut wizard: Wizard, message: &str) -> Element {
    rect()
        .vertical()
        .width(Size::fill())
        .height(Size::fill())
        .center()
        .spacing(12.)
        .padding(Gaps::new_symmetric(0., 16.))
        .child(note(
            tf(
                "oneclient.clusters.instance.steps.version.load_failed",
                &[&message],
            ),
            colors::danger(),
        ))
        .child(
            rect()
                .horizontal()
                .spacing(8.)
                .child(
                    Button::new()
                        .secondary()
                        .small()
                        .on_press(move |_| {
                            spawn_in_window(async move {
                                invalidate_bedrock_catalog().await;
                            });
                        })
                        .child(Icon::new(IconType::RefreshCw01).size(13.))
                        .text(t("oneclient.clusters.instance.steps.bedrock.retry")),
                )
                .child(
                    Button::new()
                        .primary()
                        .small()
                        .on_press(move |_| wizard.bedrock_use_custom.set(true))
                        .text(t("oneclient.clusters.instance.steps.bedrock.custom_toggle")),
                ),
        )
        .into_element()
}

fn centered_failure(message: &str) -> Element {
    rect()
        .width(Size::fill())
        .height(Size::fill())
        .center()
        .padding(Gaps::new_symmetric(0., 16.))
        .child(note(
            tf(
                "oneclient.clusters.instance.steps.version.load_failed",
                &[&message],
            ),
            colors::danger(),
        ))
        .into_element()
}

fn list_reset_key(picks: &Picks, needle: &str) -> u64 {
    use std::hash::{Hash, Hasher};

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::mem::discriminant(&picks.choice).hash(&mut hasher);
    picks.versions.filter.hash(&mut hasher);
    picks.bedrock.channel_filter.hash(&mut hasher);
    picks.bedrock.package_filter.hash(&mut hasher);
    needle.hash(&mut hasher);
    hasher.finish()
}

fn bundle_file_name(file: &BundleFile, names: &HashMap<String, String>) -> String {
    names
        .get(&file.kind.package_id())
        .cloned()
        .unwrap_or_else(|| super::tidy_file_name(&file.display_name()))
}

/// The files a bundle card lists: the picked ones once the bundle is taken, otherwise its defaults
fn shown_files<'a>(
    archive: &'a BundleArchive,
    picked: &HashSet<String>,
    taken: bool,
) -> impl Iterator<Item = &'a BundleFile> {
    archive.manifest.files.iter().filter(move |file| {
        !file.hidden
            && if taken {
                picked.contains(&pkg_key(
                    UNCREATED_CLUSTER,
                    &archive.manifest.name,
                    &file.kind.package_id(),
                ))
            } else {
                file.enabled
            }
    })
}

pub(crate) fn bundle_blurb<'a>(
    files: impl Iterator<Item = &'a BundleFile>,
    names: &HashMap<String, String>,
) -> String {
    let mut listed: Vec<String> = files.map(|file| bundle_file_name(file, names)).collect();

    let total = listed.len();
    listed.truncate(3);
    let head = listed.join(", ");

    match total.saturating_sub(3) {
        0 if head.is_empty() => {
            t("oneclient.clusters.instance.steps.bundle.config_only").to_string()
        }
        0 => head,
        rest => tf(
            "oneclient.clusters.instance.steps.bundle.more",
            &[&head, &rest],
        ),
    }
}

fn update_picked(
    mut wizard: Wizard,
    target: Option<PathBuf>,
    defaults: &HashSet<String>,
    change: impl FnOnce(&mut HashSet<String>),
) {
    let mut next = defaults.clone();
    change(&mut next);
    match target {
        Some(key) => {
            wizard.import_picked.write().insert(key, next);
        }
        None => wizard.picked.set(Some(next)),
    }
}

pub(crate) fn file_keys(
    cluster_id: i64,
    archive: &BundleArchive,
    keep: impl Fn(&BundleFile) -> bool,
) -> Vec<String> {
    archive
        .manifest
        .files
        .iter()
        .filter(|file| !file.hidden && keep(file))
        .map(|file| pkg_key(cluster_id, &archive.manifest.name, &file.kind.package_id()))
        .collect()
}

fn bundles_step(mut wizard: Wizard, picks: &Picks) -> Element {
    let target = picks.bundle_target().map(|target| target.key.clone());
    if picks.improving && target.is_none() {
        return match &picks.improve_targets {
            None => centered_spinner(t("oneclient.clusters.instance.steps.bundles.loading")),
            Some(_) => centered_note(t("oneclient.clusters.instance.steps.bundles.none_improve")),
        };
    }
    if picks.bundles.archives.is_empty() {
        return centered_note(if picks.bundles.loaded {
            t("oneclient.clusters.instance.steps.bundles.none")
        } else {
            t("oneclient.clusters.instance.steps.bundles.loading")
        });
    }

    let editing = wizard.editing.read().clone();
    if let Some(archive) = editing.and_then(|name| {
        picks
            .bundles
            .archives
            .iter()
            .find(|archive| archive.manifest.name == name)
    }) {
        return bundle_mods(wizard, picks, archive);
    }

    let cards: Vec<Element> = picks
        .bundles
        .archives
        .iter()
        .map(|archive| {
            let name = archive.manifest.name.clone();
            let taken = picks.bundles.taken(archive);
            let count = shown_files(archive, &picks.bundles.picked, taken).count();
            let visible = file_keys(UNCREATED_CLUSTER, archive, |_| true);
            let mut turn_on = file_keys(UNCREATED_CLUSTER, archive, is_default_file);
            if turn_on.is_empty() {
                turn_on = visible.clone();
            }

            let edit = Button::new()
                .secondary()
                .small()
                .text(t("oneclient.common.edit"))
                .on_press({
                    let name = name.clone();
                    move |e: Event<PressEventData>| {
                        e.stop_propagation();
                        wizard.editing.set(Some(name.clone()));
                    }
                })
                .into_element();

            cell_card(CellCard {
                id: name,
                title: bundle_display_name(archive),
                blurb: bundle_blurb(
                    shown_files(archive, &picks.bundles.picked, taken),
                    &picks.bundles.names,
                ),
                meta: Some(match count {
                    1 => t("oneclient.clusters.instance.steps.bundle.packages.one").to_string(),
                    many => tf(
                        "oneclient.clusters.instance.steps.bundle.packages.other",
                        &[&many],
                    ),
                }),
                corner: Some(edit),
                selected: taken,
                checkbox: true,
                on_press: {
                    let defaults = picks.bundles.picked.clone();
                    let target = target.clone();
                    (move |()| {
                        update_picked(wizard, target.clone(), &defaults, |picked| {
                            if taken {
                                for key in &visible {
                                    picked.remove(key);
                                }
                            } else {
                                picked.extend(turn_on.iter().cloned());
                            }
                        });
                    })
                    .into()
                },
            })
        })
        .collect();

    fixed_grid(cards, BUNDLE_COLUMNS, BUNDLE_CARD_H, GRID_GAP)
}

fn bundle_mods(mut wizard: Wizard, picks: &Picks, archive: &BundleArchive) -> Element {
    let rows: Vec<Element> = archive
        .manifest
        .files
        .iter()
        .filter(|file| !file.hidden)
        .map(|file| {
            let key = pkg_key(
                UNCREATED_CLUSTER,
                &archive.manifest.name,
                &file.kind.package_id(),
            );
            let provider = file.kind.metadata_provider();
            let entry = make_row(
                file.kind.package_id(),
                Some(archive.manifest.name.clone()),
                provider,
                file.size,
                Vec::new(),
                picks.bundles.picked.contains(&key),
                file.enabled,
                file.is_github_hosted(),
                None,
                picks.bundles.meta.get(&(provider, file.kind.package_id())),
                bundle_file_name(file, &picks.bundles.names),
                false,
                false,
                true,
            );
            let defaults = picks.bundles.picked.clone();
            let target = picks.bundle_target().map(|target| target.key.clone());
            let on_toggle: EventHandler<()> = (move |()| {
                update_picked(wizard, target.clone(), &defaults, |picked| {
                    if !picked.remove(&key) {
                        picked.insert(key.clone());
                    }
                });
            })
            .into();

            OptionalModCard {
                entry,
                cluster_id: UNCREATED_CLUSTER,
                on_toggle,
            }
            .into_element()
        })
        .collect();

    rect()
        .vertical()
        .width(Size::fill())
        .height(Size::fill())
        .content(Content::Flex)
        .spacing(12.)
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .cross_align(Alignment::Center)
                .spacing(10.)
                .child(
                    Button::new()
                        .secondary()
                        .small()
                        .text(t("oneclient.common.back"))
                        .on_press(move |_: Event<PressEventData>| wizard.editing.set(None)),
                )
                .child(
                    label()
                        .text(bundle_display_name(archive))
                        .font_size(text_size(14.))
                        .font_weight(FontWeight::MEDIUM)
                        .max_lines(1)
                        .color(colors::fg_primary()),
                ),
        )
        .child(
            ScrollArea::new()
                .width(Size::fill())
                .height(Size::flex(1.0))
                .scrollbar_gutter(true)
                .child(fixed_grid(rows, MOD_COLUMNS, CARD_GRID_H, GRID_GAP)),
        )
        .into_element()
}

fn bedrock_customize_step(mut wizard: Wizard, picks: &Picks) -> Element {
    let mut touched = wizard.details.name_touched;
    let name = wizard.details.name;
    let name_problem = oneclient_bedrock::validate_instance_name(picks.name.trim()).err();

    let show_linux_store_card = cfg!(target_os = "linux")
        && picks.bedrock.install_method == BedrockInstallMethod::Download
        && picks.bedrock.package_type == BedrockPackageType::Gdk;
    let show_linux_uwp_info = cfg!(target_os = "linux")
        && picks.bedrock.package_type == BedrockPackageType::Uwp
        && matches!(
            picks.bedrock.install_method,
            BedrockInstallMethod::Download | BedrockInstallMethod::LocalFile
        );

    let can_download = picks
        .bedrock
        .selected_entry
        .as_ref()
        .is_some_and(BedrockCatalogVersion::is_downloadable);

    let download_card = dimmed(
        wide_card(WideCard {
            icon: IconType::DownloadCloud02,
            title: t("oneclient.clusters.instance.steps.bedrock.method.download.title")
                .to_string(),
            badge: can_download
                .then(|| t("oneclient.clusters.instance.steps.recommended").to_string()),
            blurb: if can_download {
                t("oneclient.clusters.instance.steps.bedrock.method.download.blurb").to_string()
            } else {
                t("oneclient.clusters.instance.steps.bedrock.method.download.unavailable")
                    .to_string()
            },
            meta: picks
                .bedrock
                .selected_entry
                .as_ref()
                .filter(|_| can_download)
                .map(|entry| format!("{} · {}", entry.package_type.label(), entry.source))
                .unwrap_or_default(),
            selected: picks.bedrock.install_method == BedrockInstallMethod::Download,
            on_press: (move |()| {
                if can_download {
                    wizard
                        .bedrock_install_method
                        .set(Some(BedrockInstallMethod::Download));
                }
            })
            .into(),
            trailing: None,
        }),
        !can_download,
        Size::auto(),
    );

    let local_name = picks
        .bedrock
        .local_file
        .as_ref()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| {
            t("oneclient.clusters.instance.steps.bedrock.method.local.none").to_string()
        });
    let choose_btn = Button::new()
        .secondary()
        .small()
        .on_press(move |e: Event<PressEventData>| {
            e.stop_propagation();
            pick_bedrock_package(wizard);
        })
        .text(t(
            "oneclient.clusters.instance.steps.bedrock.method.local.choose",
        ))
        .into_element();

    let local_card = wide_card(WideCard {
        icon: IconType::FolderDownload,
        title: t("oneclient.clusters.instance.steps.bedrock.method.local.title").to_string(),
        badge: None,
        blurb: t("oneclient.clusters.instance.steps.bedrock.method.local.blurb").to_string(),
        meta: local_name,
        selected: picks.bedrock.install_method == BedrockInstallMethod::LocalFile,
        on_press: (move |()| {
            wizard
                .bedrock_install_method
                .set(Some(BedrockInstallMethod::LocalFile));
        })
        .into(),
        trailing: Some(choose_btn),
    });

    let empty_card = wide_card(WideCard {
        icon: IconType::Folder,
        title: t("oneclient.clusters.instance.steps.bedrock.method.empty.title").to_string(),
        badge: None,
        blurb: t("oneclient.clusters.instance.steps.bedrock.method.empty.blurb").to_string(),
        meta: t("oneclient.clusters.instance.steps.bedrock.method.empty.meta").to_string(),
        selected: picks.bedrock.install_method == BedrockInstallMethod::Empty,
        on_press: (move |()| {
            wizard
                .bedrock_install_method
                .set(Some(BedrockInstallMethod::Empty));
        })
        .into(),
        trailing: None,
    });

    let pkg_options = [
        (BedrockPackageType::Gdk, "Windows/macOS GDK"),
        (BedrockPackageType::Uwp, "Windows UWP / Legacy Appx"),
        (BedrockPackageType::ApkLinux, "Linux APK (mcpelauncher)"),
    ];
    let selected_pkg_label = pkg_options
        .iter()
        .find(|(pkg, _)| *pkg == picks.bedrock.package_type)
        .map(|(_, label)| (*label).to_string())
        .unwrap_or_else(|| picks.bedrock.package_type.label().to_string());
    let pkg_labels: Vec<String> = pkg_options.iter().map(|(_, l)| (*l).to_string()).collect();

    rect()
        .vertical()
        .width(Size::fill())
        .spacing(18.)
        .child(field(
            t("oneclient.clusters.instance.details.name"),
            rect()
                .vertical()
                .width(Size::fill())
                .spacing(6.)
                .child(
                    TextInput::new(wizard.details.name)
                        .placeholder(picks.suggested.clone())
                        .width(Size::fill())
                        .on_validate(move |validator: InputValidator| {
                            touched.set(true);
                            let next = validator.text();
                            let current = name.peek();
                            validator.set_valid(
                                next.chars().count() <= 64
                                    || next.chars().count() < current.chars().count(),
                            );
                        }),
                )
                .maybe_child(name_problem.map(|problem| {
                    label()
                        .text(problem.to_string())
                        .font_size(text_size(12.))
                        .color(colors::danger())
                        .into_element()
                }))
                .into_element(),
        ))
        .child(field(
            t("oneclient.clusters.instance.steps.bedrock.method.title"),
            rect()
                .vertical()
                .width(Size::fill())
                .spacing(10.)
                .child(download_card)
                .maybe_child(show_linux_store_card.then(|| BedrockStoreCard.into_element()))
                .maybe_child(show_linux_uwp_info.then(|| {
                    rect()
                        .horizontal()
                        .width(Size::fill())
                        .content(Content::Flex)
                        .cross_align(Alignment::Center)
                        .spacing(12.)
                        .padding(Gaps::new_all(14.))
                        .corner_radius(rounded(CARD_RADIUS))
                        .background(colors::component_bg())
                        .border(border_all_color(1., colors::brand().with_a(95)))
                        .child(
                            Icon::new(IconType::InfoCircle)
                                .size(20.)
                                .color(colors::brand()),
                        )
                        .child(
                            rect()
                                .vertical()
                                .width(Size::flex(1.0))
                                .overflow(Overflow::Clip)
                                .spacing(3.)
                                .child(
                                    label()
                                        .text(t(
                                            "oneclient.clusters.instance.steps.bedrock.uwp_linux.title",
                                        ))
                                        .font_size(text_size(13.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .color(colors::fg_primary()),
                                )
                                .child(
                                    label()
                                        .text(t(
                                            "oneclient.clusters.instance.steps.bedrock.uwp_linux.body",
                                        ))
                                        .font_size(text_size(12.))
                                        .line_height(1.4)
                                        .color(colors::fg_secondary()),
                                ),
                        )
                        .into_element()
                }))
                .child(local_card)
                .child(empty_card)
                .into_element(),
        ))
        .maybe_child(
            (picks.bedrock.install_method == BedrockInstallMethod::Empty).then(|| {
                field(
                    t("oneclient.clusters.instance.steps.bedrock.runtime.title"),
                    Dropdown::new(selected_pkg_label, pkg_labels)
                        .width(Size::fill())
                        .height(Size::px(36.))
                        .outlined()
                        .on_select(move |idx: usize| {
                            if let Some((pkg, _)) = pkg_options.get(idx) {
                                wizard.bedrock_package_type.set(Some(*pkg));
                            }
                        })
                        .into_element(),
                )
            }),
        )
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .content(Content::Flex)
                .main_align(Alignment::SpaceBetween)
                .cross_align(Alignment::Center)
                .spacing(12.)
                .padding(Gaps::new_all(14.))
                .corner_radius(rounded(CARD_RADIUS))
                .background(colors::component_bg())
                .border(border_all_color(1., colors::component_border()))
                .child(
                    rect()
                        .vertical()
                        .width(Size::flex(1.0))
                        .spacing(2.)
                        .child(
                            label()
                                .text(t("oneclient.clusters.instance.steps.bedrock.isolation.title"))
                                .font_size(text_size(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .color(colors::fg_primary()),
                        )
                        .child(
                            label()
                                .text(t(
                                    "oneclient.clusters.instance.steps.bedrock.isolation.description",
                                ))
                                .font_size(text_size(12.))
                                .color(colors::fg_secondary()),
                        ),
                )
                .child(toggle_controlled(
                    picks.bedrock.isolation,
                    EventHandler::new(move |_| {
                        let next = !*wizard.bedrock_isolation.peek();
                        wizard.bedrock_isolation.set(next);
                    }),
                )),
        )
        .into_element()
}

#[derive(PartialEq)]
struct BedrockStoreCard;

impl Component for BedrockStoreCard {
    fn render(&self) -> impl IntoElement {
        let store_session_query = use_bedrock_store_signed_in();
        let current_account_query = use_current_account();
        let dispatch = use_dispatch();

        let store_signed_in = bedrock_store_signed_in(&store_session_query);
        let saved_username = try_default_account(&current_account_query)
            .map(|a| a.username)
            .filter(|u| !u.trim().is_empty());

        let store_title = if store_signed_in {
            t("oneclient.clusters.instance.steps.bedrock.store.connected_title")
        } else {
            t("oneclient.clusters.instance.steps.bedrock.store.required_title")
        };
        let store_body = if store_signed_in {
            t("oneclient.clusters.instance.steps.bedrock.store.connected_body").to_string()
        } else if let Some(user) = saved_username.as_deref() {
            tf(
                "oneclient.clusters.instance.steps.bedrock.store.not_signed_in_named",
                &[&user],
            )
        } else {
            t("oneclient.clusters.instance.steps.bedrock.store.not_signed_in").to_string()
        };

        rect()
            .horizontal()
            .width(Size::fill())
            .content(Content::Flex)
            .cross_align(Alignment::Center)
            .spacing(12.)
            .padding(Gaps::new_all(14.))
            .corner_radius(rounded(CARD_RADIUS))
            .background(colors::component_bg())
            .border(border_all_color(
                1.,
                if store_signed_in {
                    colors::success().with_a(95)
                } else {
                    colors::brand().with_a(95)
                },
            ))
            .child(
                Icon::new(if store_signed_in {
                    IconType::CheckCircle
                } else {
                    IconType::Key01
                })
                .size(20.)
                .color(if store_signed_in {
                    colors::success()
                } else {
                    colors::brand()
                }),
            )
            .child(
                rect()
                    .vertical()
                    .width(Size::flex(1.0))
                    .overflow(Overflow::Clip)
                    .spacing(3.)
                    .child(
                        label()
                            .text(store_title)
                            .font_size(text_size(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .color(colors::fg_primary()),
                    )
                    .child(
                        label()
                            .text(store_body)
                            .font_size(text_size(12.))
                            .line_height(1.4)
                            .color(colors::fg_secondary()),
                    ),
            )
            .child(if store_signed_in {
                Button::new()
                    .secondary()
                    .small()
                    .on_press(move |_| {
                        spawn_bedrock_store_signout(dispatch.clone(), None);
                    })
                    .child(Icon::new(IconType::LogOut01).size(13.))
                    .text(t("oneclient.clusters.instance.steps.bedrock.store.sign_out"))
            } else {
                Button::new()
                    .primary()
                    .small()
                    .on_press(move |_| {
                        spawn_bedrock_store_signin(dispatch.clone(), None);
                    })
                    .child(Icon::new(IconType::Key01).size(13.))
                    .text(t("oneclient.clusters.instance.steps.bedrock.store.sign_in"))
            })
    }
}

fn pick_bedrock_package(mut wizard: Wizard) {
    spawn(async move {
        let picked = rfd::AsyncFileDialog::new()
            .set_title(t(
                "oneclient.clusters.instance.steps.bedrock.method.local.dialog",
            ))
            .add_filter(
                "Bedrock Packages",
                &[
                    "msixvc",
                    "appx",
                    "msix",
                    "appxbundle",
                    "msixbundle",
                    "apk",
                    "xapk",
                    "apkm",
                ],
            )
            .pick_file()
            .await;
        if let Some(file) = picked {
            wizard.bedrock_local_file.set(Some(file.path().to_path_buf()));
            wizard
                .bedrock_install_method
                .set(Some(BedrockInstallMethod::LocalFile));
        }
    });
}
