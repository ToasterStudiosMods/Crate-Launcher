//! Prism Launcher Engine Hub inside OneClient's Freya 0.5 UI.
//!
//! Exposes `oneclient_prism` directly in OneClient's visual language:
//! - Prism/MultiMC instances (`instance.cfg`, `mmc-pack.json`, `instgroups.json`)
//! - Component & patch editor (`patches/*.json`, `jarmods/`, legacy Alpha/Beta/Forge/LiteLoader)
//! - Live Prism Meta API explorer (`meta.prismlauncher.org/v1/`)
//! - Multi-platform modpack & existing Prism/MultiMC/PolyMC importer.

use std::path::PathBuf;

use freya::prelude::*;
use oneclient_prism::{
    MetaIndexPackage, MetaVersionEntry, PackComponent, PackProfile, PrismContentFile,
    PrismContentFolder, PrismInstanceConfig, PrismInstanceSummary, PrismLaunchAccount,
    PrismLaunchOptions, download_and_launch, import_prism_content, list_prism_content,
    remove_prism_content, toggle_prism_content,
};

use crate::components::{
    Button, Dropdown, Icon, IconType, ScrollArea, TabBar, TabItem, TextInput, toggle_controlled,
};
use crate::launcher::{off_ui, state};
use crate::theme::{colors, rounded, text_size};
use crate::ui::border_all_color;

const SIDE_PADDING: f32 = 40.;
const TOP_PADDING: f32 = 96.;

#[derive(Clone, Copy, PartialEq, Eq)]
enum PrismTab {
    Instances,
    Components,
    ModsAndPacks,
    Meta,
    Import,
}

#[derive(PartialEq)]
pub struct PrismHub;

impl Component for PrismHub {
    fn render(&self) -> impl IntoElement {
        let mut active_tab = use_state(|| PrismTab::Instances);
        let mut instances = use_state(Vec::<PrismInstanceSummary>::new);
        let mut selected_id = use_state(|| Option::<String>::None);
        let mut selected_pack = use_state(|| Option::<PackProfile>::None);
        let mut selected_cfg = use_state(|| Option::<PrismInstanceConfig>::None);
        let mut status_msg = use_state(String::new);

        // Mods & Packs tab state
        let content_folder_idx = use_state(|| 0usize);
        let mut content_files = use_state(Vec::<PrismContentFile>::new);

        // Create-instance form state
        let new_name = use_state(|| "Prism Instance".to_string());
        let new_mc_ver = use_state(|| "1.21.4".to_string());
        let new_loader_idx = use_state(|| 0usize);
        let new_loader_ver = use_state(String::new);
        let new_group = use_state(String::new);

        // Component add form state
        let add_comp_uid = use_state(|| "com.mumfrey.liteloader".to_string());
        let add_comp_ver = use_state(String::new);

        // Meta explorer state
        let meta_packages = use_state(Vec::<MetaIndexPackage>::new);
        let meta_selected_uid = use_state(|| "net.minecraft".to_string());
        let meta_versions = use_state(Vec::<MetaVersionEntry>::new);
        let meta_search = use_state(String::new);

        // External Prism/MultiMC discoveries
        let mut external_roots = use_state(Vec::<(String, PathBuf)>::new);

        // Initial load
        use_hook(move || {
            spawn_in_window(async move {
                let list = off_ui(async {
                    let Ok(st) = state() else {
                        return Vec::new();
                    };
                    st.prism.list_instances().await.unwrap_or_default()
                })
                .await;
                if let Some(first) = list.first() {
                    selected_id.set(Some(first.id.clone()));
                }
                instances.set(list);

                let ext = off_ui(async {
                    oneclient_prism::PrismInstanceManager::discover_external_installations()
                })
                .await;
                external_roots.set(ext);
            });
        });

        // Load selected instance details + content files when selection/folder changes
        let cur_sel = selected_id.read().clone();
        let cur_folder_idx = *content_folder_idx.read();
        use_side_effect_with_deps(&(cur_sel, cur_folder_idx), move |(id, fidx): &(Option<String>, usize)| {
            let id = id.clone();
            let folder = folder_for_idx(*fidx);
            spawn_in_window(async move {
                let Some(id) = id else {
                    selected_pack.set(None);
                    selected_cfg.set(None);
                    content_files.set(Vec::new());
                    return;
                };
                let loaded = off_ui(async move {
                    let Ok(st) = state() else {
                        return None;
                    };
                    let inst = st.prism.get_instance(&id).await.ok()?;
                    let files = list_prism_content(&inst.game_root(), folder).unwrap_or_default();
                    Some((inst.pack, inst.config, files))
                })
                .await;
                if let Some((pack, cfg, files)) = loaded {
                    selected_pack.set(Some(pack));
                    selected_cfg.set(Some(cfg));
                    content_files.set(files);
                }
            });
        });

        let refresh_instances = move || {
            spawn_in_window(async move {
                let list = off_ui(async {
                    let Ok(st) = state() else {
                        return Vec::new();
                    };
                    st.prism.list_instances().await.unwrap_or_default()
                })
                .await;
                instances.set(list);
            });
        };

        let loader_options = vec![
            "Vanilla".to_string(),
            "Fabric".to_string(),
            "NeoForge".to_string(),
            "Forge".to_string(),
            "Quilt".to_string(),
            "LiteLoader".to_string(),
        ];

        let tab = *active_tab.read();
        let status = status_msg.read().clone();

        rect()
            .vertical()
            .width(Size::fill())
            .height(Size::fill())
            .padding(Gaps::new(TOP_PADDING, SIDE_PADDING, 24., SIDE_PADDING))
            .spacing(16.)
            .child(
                // Header
                rect()
                    .horizontal()
                    .width(Size::fill())
                    .cross_align(Alignment::Center)
                    .main_align(Alignment::SpaceBetween)
                    .child(
                        rect()
                            .vertical()
                            .spacing(4.)
                            .child(
                                label()
                                    .text("Prism Launcher Engine")
                                    .font_size(text_size(24.))
                                    .font_weight(FontWeight::BOLD)
                                    .color(colors::fg_primary()),
                            )
                            .child(
                                label()
                                    .text("Launch any Java Minecraft (Classic/Alpha/Beta/1.5.2/1.7.10 through 1.21+), mmc-pack.json, Prism Meta v1, jarmods, mods/coremods/texturepacks & modpacks")
                                    .font_size(text_size(13.))
                                    .color(colors::fg_secondary()),
                            ),
                    )
                    .child(
                        Button::new()
                            .secondary()
                            .on_press(move |_| refresh_instances())
                            .child(Icon::new(IconType::RefreshCw01).size(15.))
                            .text("Refresh"),
                    ),
            )
            .maybe(!status.is_empty(), |el| {
                el.child(
                    rect()
                        .horizontal()
                        .width(Size::fill())
                        .padding(Gaps::new_symmetric(10., 14.))
                        .corner_radius(rounded(10.))
                        .background(colors::page_elevated())
                        .border(border_all_color(1., colors::component_border()))
                        .main_align(Alignment::SpaceBetween)
                        .cross_align(Alignment::Center)
                        .child(
                            label()
                                .text(status.clone())
                                .font_size(text_size(13.))
                                .color(colors::fg_primary()),
                        )
                        .child(
                            Button::new()
                                .ghost()
                                .small()
                                .on_press(move |_| status_msg.set(String::new()))
                                .child(Icon::new(IconType::XClose).size(14.)),
                        ),
                )
            })
            .child(
                TabBar::new()
                    .height(Size::px(38.))
                    .spacing(22.)
                    .font_size(text_size(13.))
                    .tabs([
                        TabItem::new("Instances", tab == PrismTab::Instances)
                            .on_press(move |_| active_tab.set(PrismTab::Instances)),
                        TabItem::new("Components & Patches", tab == PrismTab::Components)
                            .on_press(move |_| active_tab.set(PrismTab::Components)),
                        TabItem::new("Mods & Packs", tab == PrismTab::ModsAndPacks)
                            .on_press(move |_| active_tab.set(PrismTab::ModsAndPacks)),
                        TabItem::new("Prism Meta Explorer", tab == PrismTab::Meta)
                            .on_press(move |_| active_tab.set(PrismTab::Meta)),
                        TabItem::new("Modpacks & Importer", tab == PrismTab::Import)
                            .on_press(move |_| active_tab.set(PrismTab::Import)),
                    ]),
            )
            .child(
                ScrollArea::new()
                    .width(Size::fill())
                    .height(Size::flex(1.0))
                    .show_scrollbar(true)
                    .scrollbar_gutter(true)
                    .spacing(14.)
                    .child(match tab {
                        PrismTab::Instances => render_instances_tab(
                            instances,
                            selected_id,
                            status_msg,
                            new_name,
                            new_mc_ver,
                            new_loader_idx,
                            new_loader_ver,
                            new_group,
                            loader_options,
                            active_tab,
                        )
                        .into_element(),
                        PrismTab::Components => render_components_tab(
                            selected_id,
                            selected_pack,
                            selected_cfg,
                            add_comp_uid,
                            add_comp_ver,
                            status_msg,
                        )
                        .into_element(),
                        PrismTab::ModsAndPacks => render_mods_packs_tab(
                            selected_id,
                            content_folder_idx,
                            content_files,
                            status_msg,
                        )
                        .into_element(),
                        PrismTab::Meta => render_meta_tab(
                            meta_packages,
                            meta_selected_uid,
                            meta_versions,
                            meta_search,
                            status_msg,
                        )
                        .into_element(),
                        PrismTab::Import => render_import_tab(
                            external_roots,
                            instances,
                            selected_id,
                            status_msg,
                        )
                        .into_element(),
                    }),
            )
    }
}

fn folder_for_idx(idx: usize) -> PrismContentFolder {
    match idx {
        1 => PrismContentFolder::CoreMods,
        2 => PrismContentFolder::ResourcePacks,
        3 => PrismContentFolder::TexturePacks,
        4 => PrismContentFolder::ShaderPacks,
        _ => PrismContentFolder::Mods,
    }
}

#[allow(clippy::too_many_arguments)]
fn render_instances_tab(
    mut instances: State<Vec<PrismInstanceSummary>>,
    mut selected_id: State<Option<String>>,
    mut status_msg: State<String>,
    new_name: State<String>,
    new_mc_ver: State<String>,
    mut new_loader_idx: State<usize>,
    new_loader_ver: State<String>,
    new_group: State<String>,
    loader_options: Vec<String>,
    mut active_tab: State<PrismTab>,
) -> impl IntoElement {
    let list = instances.read().clone();
    let sel = selected_id.read().clone();
    let cur_loader = *new_loader_idx.read();

    let create_card = card_box()
        .child(section_title("Create Prism Java Instance (Modern & Legacy Alpha/Beta)"))
        .child(
            rect()
                .horizontal()
                .spacing(10.)
                .cross_align(Alignment::Center)
                .child(
                    TextInput::new(new_name)
                        .placeholder("Instance name (e.g. Beta 1.7.3)")
                        .width(Size::px(220.)),
                )
                .child(
                    TextInput::new(new_mc_ver)
                        .placeholder("MC version (1.21.4, b1.7.3, a1.2.6)")
                        .width(Size::px(180.)),
                )
                .child(
                    Dropdown::new(loader_options[cur_loader].clone(), loader_options.clone())
                        .width(Size::px(130.))
                        .height(Size::px(36.))
                        .outlined()
                        .on_select(move |idx| new_loader_idx.set(idx)),
                )
                .child(
                    TextInput::new(new_loader_ver)
                        .placeholder("Loader version (optional)")
                        .width(Size::px(150.)),
                )
                .child(
                    TextInput::new(new_group)
                        .placeholder("Group (optional)")
                        .width(Size::px(130.)),
                )
                .child(
                    Button::new()
                        .primary()
                        .on_press(move |_| {
                            let name = new_name.peek().trim().to_string();
                            let mc_ver = new_mc_ver.peek().trim().to_string();
                            let loader_idx = *new_loader_idx.peek();
                            let loader_ver = new_loader_ver.peek().trim().to_string();
                            let group = new_group.peek().trim().to_string();
                            if name.is_empty() || mc_ver.is_empty() {
                                status_msg.set("Name and Minecraft version are required.".into());
                                return;
                            }
                            spawn_in_window(async move {
                                let res = off_ui(async move {
                                    let st = state().map_err(|e| e.to_string())?;
                                    let loader_uid = match loader_idx {
                                        1 => Some("net.fabricmc.fabric-loader"),
                                        2 => Some("net.neoforged"),
                                        3 => Some("net.minecraftforge"),
                                        4 => Some("org.quiltmc.quilt-loader"),
                                        5 => Some("com.mumfrey.liteloader"),
                                        _ => None,
                                    };
                                    let loader_pair = loader_uid.map(|uid| {
                                        let v = if loader_ver.is_empty() {
                                            "latest"
                                        } else {
                                            loader_ver.as_str()
                                        };
                                        (uid, v)
                                    });
                                    let grp = (!group.is_empty()).then_some(group.as_str());
                                    let inst = st
                                        .prism
                                        .create_instance(&name, &mc_ver, loader_pair, grp)
                                        .await
                                        .map_err(|e| e.to_string())?;
                                    let list = st
                                        .prism
                                        .list_instances()
                                        .await
                                        .unwrap_or_default();
                                    Ok::<_, String>((inst.id, list))
                                })
                                .await;
                                match res {
                                    Ok((id, list)) => {
                                        selected_id.set(Some(id.clone()));
                                        instances.set(list);
                                        status_msg.set(format!("Created Prism instance '{id}'."));
                                    }
                                    Err(e) => status_msg.set(format!("Create failed: {e}")),
                                }
                            });
                        })
                        .child(Icon::new(IconType::Plus).size(15.))
                        .text("Create"),
                ),
        );

    let mut list_col = rect().vertical().width(Size::fill()).spacing(10.);
    if list.is_empty() {
        list_col = list_col.child(
            card_box().child(
                label()
                    .text("No Prism instances yet. Create one above or import an existing Prism/MultiMC/Modrinth/CurseForge pack.")
                    .font_size(text_size(13.))
                    .color(colors::fg_secondary()),
            ),
        );
    } else {
        for item in list {
            let is_selected = sel.as_deref() == Some(item.id.as_str());
            let id_select = item.id.clone();
            let id_play = item.id.clone();
            let id_edit = item.id.clone();
            let id_export = item.id.clone();
            let id_del = item.id.clone();
            let subtitle = format!(
                "MC {}  •  {}  •  {} components{}{}",
                item.mc_version.as_deref().unwrap_or("?"),
                item.loader_summary,
                item.component_count,
                item.group
                    .as_deref()
                    .map(|g| format!("  •  Group: {g}"))
                    .unwrap_or_default(),
                if item.has_jar_mods { "  •  JarMods" } else { "" },
            );

            let row = rect()
                .horizontal()
                .width(Size::fill())
                .padding(Gaps::new_symmetric(12., 16.))
                .corner_radius(rounded(12.))
                .background(if is_selected {
                    colors::component_bg_hover()
                } else {
                    colors::page_elevated()
                })
                .border(border_all_color(
                    1.,
                    if is_selected {
                        colors::brand()
                    } else {
                        colors::component_border()
                    },
                ))
                .main_align(Alignment::SpaceBetween)
                .cross_align(Alignment::Center)
                .on_press(move |_| selected_id.set(Some(id_select.clone())))
                .child(
                    rect()
                        .vertical()
                        .spacing(3.)
                        .child(
                            label()
                                .text(item.name.clone())
                                .font_size(text_size(15.))
                                .font_weight(FontWeight::SEMI_BOLD)
                                .color(colors::fg_primary()),
                        )
                        .child(
                            label()
                                .text(subtitle)
                                .font_size(text_size(12.))
                                .color(colors::fg_secondary()),
                        ),
                )
                .child(
                    rect()
                        .horizontal()
                        .spacing(8.)
                        .child(
                            Button::new()
                                .primary()
                                .small()
                                .on_press(move |_| {
                                    let id = id_play.clone();
                                    spawn_in_window(async move {
                                        status_msg.set(format!(
                                            "Resolving Meta, downloading missing libs/assets & launching '{id}'..."
                                        ));
                                        let res = off_ui(async move {
                                            let st = state().map_err(|e| e.to_string())?;
                                            let account = match st.auth.default_account().await {
                                                Ok(Some(acc)) => PrismLaunchAccount {
                                                    username: acc.username,
                                                    uuid: acc.id.simple().to_string(),
                                                    access_token: acc.access_token,
                                                    account_type: "msa".to_string(),
                                                    is_offline: false,
                                                },
                                                _ => PrismLaunchAccount::offline("Player"),
                                            };
                                            let java_path = if cfg!(target_os = "windows") {
                                                PathBuf::from("javaw.exe")
                                            } else {
                                                PathBuf::from("java")
                                            };
                                            let data = oneclient_common::paths::data_dir()
                                                .map_err(|e| e.to_string())?;
                                            let opts = PrismLaunchOptions {
                                                java_path,
                                                java_major: 21,
                                                libraries_cache_dir: data
                                                    .join("metadata")
                                                    .join("libraries"),
                                                assets_dir: data.join("metadata").join("assets"),
                                                account,
                                            };
                                            download_and_launch(&st.prism, &id, &opts)
                                                .await
                                                .map_err(|e| e.to_string())
                                        })
                                        .await;
                                        match res {
                                            Ok(r) => status_msg.set(format!(
                                                "Launched {} (PID: {:?}, mode: {:?} | +{} libs, +{} natives, +{} assets, +{} legacyFML).",
                                                r.main_class,
                                                r.pid,
                                                r.mode,
                                                r.downloads.libraries_downloaded,
                                                r.downloads.natives_extracted,
                                                r.downloads.assets_downloaded,
                                                r.downloads.legacy_fml_downloaded
                                            )),
                                            Err(e) => status_msg.set(format!("Launch failed: {e}")),
                                        }
                                    });
                                })
                                .child(Icon::new(IconType::Play).size(14.))
                                .text("Launch"),
                        )
                        .child(
                            Button::new()
                                .secondary()
                                .small()
                                .on_press(move |_| {
                                    selected_id.set(Some(id_edit.clone()));
                                    active_tab.set(PrismTab::Components);
                                })
                                .child(Icon::new(IconType::LayersThree01).size(14.))
                                .text("Components"),
                        )
                        .child(
                            Button::new()
                                .secondary()
                                .small()
                                .on_press(move |_| {
                                    let id = id_export.clone();
                                    spawn_in_window(async move {
                                        let dest = rfd::AsyncFileDialog::new()
                                            .set_file_name(format!("{id}.zip"))
                                            .add_filter("Prism Instance", &["zip"])
                                            .save_file()
                                            .await;
                                        let Some(file) = dest else { return };
                                        let path = file.path().to_path_buf();
                                        let res = off_ui(async move {
                                            let st = state().map_err(|e| e.to_string())?;
                                            st.prism
                                                .export_instance(&id, &path)
                                                .await
                                                .map_err(|e| e.to_string())
                                        })
                                        .await;
                                        match res {
                                            Ok(()) => status_msg.set("Exported Prism .zip successfully.".into()),
                                            Err(e) => status_msg.set(format!("Export failed: {e}")),
                                        }
                                    });
                                })
                                .child(Icon::new(IconType::Share01).size(14.))
                                .text("Export"),
                        )
                        .child(
                            Button::new()
                                .danger()
                                .small()
                                .on_press(move |_| {
                                    let id = id_del.clone();
                                    spawn_in_window(async move {
                                        let res = off_ui(async move {
                                            let st = state().map_err(|e| e.to_string())?;
                                            st.prism
                                                .delete_instance(&id)
                                                .await
                                                .map_err(|e| e.to_string())?;
                                            Ok::<_, String>(
                                                st.prism.list_instances().await.unwrap_or_default(),
                                            )
                                        })
                                        .await;
                                        if let Ok(list) = res {
                                            instances.set(list);
                                            selected_id.set(None);
                                            status_msg.set("Deleted Prism instance.".into());
                                        }
                                    });
                                })
                                .child(Icon::new(IconType::Trash01).size(14.)),
                        ),
                );
            list_col = list_col.child(row);
        }
    }

    rect()
        .vertical()
        .width(Size::fill())
        .spacing(14.)
        .child(create_card)
        .child(list_col)
}

fn render_components_tab(
    selected_id: State<Option<String>>,
    mut selected_pack: State<Option<PackProfile>>,
    mut selected_cfg: State<Option<PrismInstanceConfig>>,
    add_comp_uid: State<String>,
    add_comp_ver: State<String>,
    mut status_msg: State<String>,
) -> impl IntoElement {
    let Some(inst_id) = selected_id.read().clone() else {
        return card_box()
            .child(
                label()
                    .text("Select a Prism instance from the Instances tab first to edit mmc-pack.json components, jarmods, and instance.cfg launch hooks.")
                    .font_size(text_size(13.))
                    .color(colors::fg_secondary()),
            );
    };

    let pack = selected_pack.read().clone().unwrap_or_default();
    let cfg = selected_cfg.read().clone().unwrap_or_default();

    let id_add = inst_id.clone();
    let id_jarmod = inst_id.clone();
    let id_resolve = inst_id.clone();

    let mut comp_card = card_box()
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .main_align(Alignment::SpaceBetween)
                .cross_align(Alignment::Center)
                .child(section_title(&format!(
                    "mmc-pack.json Components — {}",
                    cfg.name
                )))
                .child(
                    rect()
                        .horizontal()
                        .spacing(8.)
                        .child(
                            Button::new()
                                .secondary()
                                .small()
                                .on_press(move |_| {
                                    let id = id_jarmod.clone();
                                    spawn_in_window(async move {
                                        let picked = rfd::AsyncFileDialog::new()
                                            .add_filter("Jar Mod", &["jar", "zip"])
                                            .pick_file()
                                            .await;
                                        let Some(file) = picked else { return };
                                        let p = file.path().to_path_buf();
                                        let res = off_ui(async move {
                                            let st = state().map_err(|e| e.to_string())?;
                                            let mut inst = st
                                                .prism
                                                .get_instance(&id)
                                                .await
                                                .map_err(|e| e.to_string())?;
                                            let uid = inst
                                                .install_jar_mod(&p)
                                                .await
                                                .map_err(|e| e.to_string())?;
                                            Ok::<_, String>((uid, inst.pack))
                                        })
                                        .await;
                                        match res {
                                            Ok((uid, pack)) => {
                                                selected_pack.set(Some(pack));
                                                status_msg.set(format!("Installed JarMod ({uid})."));
                                            }
                                            Err(e) => status_msg.set(format!("JarMod failed: {e}")),
                                        }
                                    });
                                })
                                .child(Icon::new(IconType::FilePlus02).size(14.))
                                .text("Add to Minecraft.jar"),
                        )
                        .child(
                            Button::new()
                                .primary()
                                .small()
                                .on_press(move |_| {
                                    let id = id_resolve.clone();
                                    spawn_in_window(async move {
                                        let res = off_ui(async move {
                                            let st = state().map_err(|e| e.to_string())?;
                                            let inst = st
                                                .prism
                                                .get_instance(&id)
                                                .await
                                                .map_err(|e| e.to_string())?;
                                            let resolved = st
                                                .prism
                                                .resolve_profile(&inst)
                                                .await
                                                .map_err(|e| e.to_string())?;
                                            Ok::<_, String>(format!(
                                                "Resolved: mainClass={} | {} libs | {} natives | {} jarMods | traits=[{}]",
                                                resolved.main_class.as_deref().unwrap_or("none"),
                                                resolved.libraries.len(),
                                                resolved.native_libraries.len(),
                                                resolved.jar_mods.len(),
                                                resolved
                                                    .traits
                                                    .iter()
                                                    .cloned()
                                                    .collect::<Vec<_>>()
                                                    .join(", "),
                                            ))
                                        })
                                        .await;
                                        match res {
                                            Ok(msg) => status_msg.set(msg),
                                            Err(e) => status_msg.set(format!("Resolve error: {e}")),
                                        }
                                    });
                                })
                                .child(Icon::new(IconType::CheckCircle).size(14.))
                                .text("Resolve LaunchProfile"),
                        ),
                ),
        )
        .child(
            rect()
                .horizontal()
                .spacing(10.)
                .cross_align(Alignment::Center)
                .child(
                    TextInput::new(add_comp_uid)
                        .placeholder("Component UID (e.g. com.mumfrey.liteloader, org.lwjgl3)")
                        .width(Size::px(280.)),
                )
                .child(
                    TextInput::new(add_comp_ver)
                        .placeholder("Version")
                        .width(Size::px(140.)),
                )
                .child(
                    Button::new()
                        .secondary()
                        .on_press(move |_| {
                            let id = id_add.clone();
                            let uid = add_comp_uid.peek().trim().to_string();
                            let ver = add_comp_ver.peek().trim().to_string();
                            if uid.is_empty() {
                                return;
                            }
                            spawn_in_window(async move {
                                let res = off_ui(async move {
                                    let st = state().map_err(|e| e.to_string())?;
                                    let mut inst = st
                                        .prism
                                        .get_instance(&id)
                                        .await
                                        .map_err(|e| e.to_string())?;
                                    inst.pack.set_component(PackComponent::new(&uid, &ver));
                                    inst.pack.resolve_dependencies().map_err(|e| e.to_string())?;
                                    inst.save().await.map_err(|e| e.to_string())?;
                                    Ok::<_, String>(inst.pack)
                                })
                                .await;
                                match res {
                                    Ok(p) => {
                                        selected_pack.set(Some(p));
                                        status_msg.set("Updated mmc-pack.json component.".into());
                                    }
                                    Err(e) => status_msg.set(format!("Component error: {e}")),
                                }
                            });
                        })
                        .child(Icon::new(IconType::Plus).size(14.))
                        .text("Add Component"),
                ),
        );

    for comp in &pack.components {
        let uid = comp.uid.clone();
        let uid_rm = uid.clone();
        let id_rm = inst_id.clone();
        comp_card = comp_card.child(
            rect()
                .horizontal()
                .width(Size::fill())
                .padding(Gaps::new_symmetric(8., 12.))
                .corner_radius(rounded(8.))
                .background(colors::component_bg())
                .main_align(Alignment::SpaceBetween)
                .cross_align(Alignment::Center)
                .child(
                    rect()
                        .vertical()
                        .spacing(2.)
                        .child(
                            label()
                                .text(format!(
                                    "{}  ({})",
                                    comp.display_name(),
                                    comp.effective_version().unwrap_or("unspecified")
                                ))
                                .font_size(text_size(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .color(colors::fg_primary()),
                        )
                        .child(
                            label()
                                .text(format!(
                                    "{}{}{}",
                                    comp.uid,
                                    if comp.important { "  •  important" } else { "" },
                                    if comp.dependency_only {
                                        "  •  dependency"
                                    } else {
                                        ""
                                    }
                                ))
                                .font_size(text_size(11.))
                                .color(colors::fg_secondary()),
                        ),
                )
                .maybe(!comp.important, |el| {
                    el.child(
                        Button::new()
                            .ghost()
                            .small()
                            .on_press(move |_| {
                                let id = id_rm.clone();
                                let uid = uid_rm.clone();
                                spawn_in_window(async move {
                                    let res = off_ui(async move {
                                        let st = state().map_err(|e| e.to_string())?;
                                        let mut inst = st
                                            .prism
                                            .get_instance(&id)
                                            .await
                                            .map_err(|e| e.to_string())?;
                                        inst.pack.remove_component(&uid);
                                        inst.save().await.map_err(|e| e.to_string())?;
                                        Ok::<_, String>(inst.pack)
                                    })
                                    .await;
                                    if let Ok(p) = res {
                                        selected_pack.set(Some(p));
                                        status_msg.set("Removed component.".into());
                                    }
                                });
                            })
                            .child(Icon::new(IconType::Trash01).size(14.)),
                    )
                }),
        );
    }

    // Legacy & Launch Hooks Card (`instance.cfg`)
    let online_fixes = cfg.online_fixes;
    let id_toggle = inst_id.clone();
    let hooks_card = card_box()
        .child(section_title("Prism instance.cfg — Legacy Compatibility & Hooks"))
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .main_align(Alignment::SpaceBetween)
                .cross_align(Alignment::Center)
                .child(
                    rect()
                        .vertical()
                        .spacing(2.)
                        .child(
                            label()
                                .text("Legacy Online & Skin Fixes (Alpha / Beta / Pre-1.6)")
                                .font_size(text_size(13.))
                                .color(colors::fg_primary()),
                        )
                        .child(
                            label()
                                .text("Enables OverrideLegacySettings + OnlineFixes in instance.cfg")
                                .font_size(text_size(12.))
                                .color(colors::fg_secondary()),
                        ),
                )
                .child(toggle_controlled(
                    online_fixes,
                    EventHandler::new(move |_| {
                        let next = !online_fixes;
                        let id = id_toggle.clone();
                        spawn_in_window(async move {
                            let res = off_ui(async move {
                                let st = state().map_err(|e| e.to_string())?;
                                let mut inst = st
                                    .prism
                                    .get_instance(&id)
                                    .await
                                    .map_err(|e| e.to_string())?;
                                inst.config.override_legacy_settings = true;
                                inst.config.online_fixes = next;
                                inst.save().await.map_err(|e| e.to_string())?;
                                Ok::<_, String>(inst.config)
                            })
                            .await;
                            if let Ok(c) = res {
                                selected_cfg.set(Some(c));
                                status_msg.set("Saved instance.cfg legacy settings.".into());
                            }
                        });
                    }),
                )),
        )
        .child(
            label()
                .text(format!(
                    "Pre-Launch: {}  |  Wrapper: {}  |  Post-Exit: {}",
                    if cfg.pre_launch_command.is_empty() {
                        "(none)"
                    } else {
                        &cfg.pre_launch_command
                    },
                    if cfg.wrapper_command.is_empty() {
                        "(none)"
                    } else {
                        &cfg.wrapper_command
                    },
                    if cfg.post_exit_command.is_empty() {
                        "(none)"
                    } else {
                        &cfg.post_exit_command
                    },
                ))
                .font_size(text_size(12.))
                .color(colors::fg_secondary()),
        );

    rect()
        .vertical()
        .width(Size::fill())
        .spacing(14.)
        .child(comp_card)
        .child(hooks_card)
}

fn render_meta_tab(
    mut meta_packages: State<Vec<MetaIndexPackage>>,
    mut meta_selected_uid: State<String>,
    mut meta_versions: State<Vec<MetaVersionEntry>>,
    meta_search: State<String>,
    mut status_msg: State<String>,
) -> impl IntoElement {
    let pkgs = meta_packages.read().clone();
    let vers = meta_versions.read().clone();
    let filter = meta_search.read().to_ascii_lowercase();
    let cur_uid = meta_selected_uid.read().clone();

    let mut card = card_box()
        .child(section_title("Prism Meta API (meta.prismlauncher.org/v1/)"))
        .child(
            rect()
                .horizontal()
                .spacing(10.)
                .cross_align(Alignment::Center)
                .child(
                    Button::new()
                        .primary()
                        .on_press(move |_| {
                            spawn_in_window(async move {
                                status_msg.set("Fetching Prism Meta root index...".into());
                                let res = off_ui(async {
                                    let st = state().map_err(|e| e.to_string())?;
                                    let idx = st
                                        .prism
                                        .meta_client()
                                        .fetch_root_index(false)
                                        .await
                                        .map_err(|e| e.to_string())?;
                                    Ok::<_, String>(idx.packages)
                                })
                                .await;
                                match res {
                                    Ok(list) => {
                                        let n = list.len();
                                        meta_packages.set(list);
                                        status_msg.set(format!("Loaded {n} Prism Meta packages."));
                                    }
                                    Err(e) => status_msg.set(format!("Meta fetch error: {e}")),
                                }
                            });
                        })
                        .child(Icon::new(IconType::DownloadCloud02).size(15.))
                        .text("Fetch Meta Index"),
                )
                .child(
                    TextInput::new(meta_search)
                        .placeholder("Filter versions (e.g. b1.7.3, 1.21, 1.7.10)...")
                        .width(Size::px(260.)),
                ),
        );

    if !pkgs.is_empty() {
        let mut pkg_row = rect().horizontal().spacing(8.);
        for p in pkgs.iter().take(8) {
            let uid = p.uid.clone();
            let sha = p.sha256.clone();
            let active = cur_uid == uid;
            pkg_row = pkg_row.child(
                Button::new()
                    .secondary()
                    .small()
                    .on_press(move |_| {
                        let u = uid.clone();
                        let s = sha.clone();
                        meta_selected_uid.set(u.clone());
                        spawn_in_window(async move {
                            let res = off_ui(async move {
                                let st = state().map_err(|e| e.to_string())?;
                                let idx = st
                                    .prism
                                    .meta_client()
                                    .fetch_package_index(&u, s.as_deref(), false)
                                    .await
                                    .map_err(|e| e.to_string())?;
                                Ok::<_, String>(idx.versions)
                            })
                            .await;
                            match res {
                                Ok(v) => {
                                    status_msg.set(format!("Loaded {} versions.", v.len()));
                                    meta_versions.set(v);
                                }
                                Err(e) => status_msg.set(format!("Version list failed: {e}")),
                            }
                        });
                    })
                    .text(if active {
                        format!("• {}", p.name)
                    } else {
                        p.name.clone()
                    }),
            );
        }
        card = card.child(pkg_row);
    }

    for v in vers
        .iter()
        .filter(|v| filter.is_empty() || v.version.to_ascii_lowercase().contains(&filter))
        .take(40)
    {
        card = card.child(
            rect()
                .horizontal()
                .width(Size::fill())
                .padding(Gaps::new_symmetric(6., 10.))
                .corner_radius(rounded(6.))
                .background(colors::component_bg())
                .main_align(Alignment::SpaceBetween)
                .child(
                    label()
                        .text(format!(
                            "{}{}",
                            v.version,
                            if v.recommended { "  ★ recommended" } else { "" }
                        ))
                        .font_size(text_size(13.))
                        .color(colors::fg_primary()),
                )
                .child(
                    label()
                        .text(v.version_type.clone().unwrap_or_default())
                        .font_size(text_size(12.))
                        .color(colors::fg_secondary()),
                ),
        );
    }

    card
}

fn render_import_tab(
    external_roots: State<Vec<(String, PathBuf)>>,
    mut instances: State<Vec<PrismInstanceSummary>>,
    mut selected_id: State<Option<String>>,
    mut status_msg: State<String>,
) -> impl IntoElement {
    let roots = external_roots.read().clone();

    let archive_card = card_box()
        .child(section_title(
            "Import Modpack Archive (Prism/MultiMC .zip, Modrinth .mrpack, CurseForge .zip, Technic, ATLauncher, FTB)",
        ))
        .child(
            rect()
                .horizontal()
                .spacing(10.)
                .child(
                    Button::new()
                        .primary()
                        .on_press(move |_| {
                            spawn_in_window(async move {
                                let picked = rfd::AsyncFileDialog::new()
                                    .add_filter("Modpacks", &["mrpack", "zip"])
                                    .pick_file()
                                    .await;
                                let Some(file) = picked else { return };
                                let path = file.path().to_path_buf();
                                status_msg.set("Importing modpack archive...".into());
                                let res = off_ui(async move {
                                    let st = state().map_err(|e| e.to_string())?;
                                    let inst = st
                                        .prism
                                        .import_archive(&path, None)
                                        .await
                                        .map_err(|e| e.to_string())?;
                                    let list = st
                                        .prism
                                        .list_instances()
                                        .await
                                        .unwrap_or_default();
                                    Ok::<_, String>((inst.id, inst.config.name, list))
                                })
                                .await;
                                match res {
                                    Ok((id, name, list)) => {
                                        selected_id.set(Some(id));
                                        instances.set(list);
                                        status_msg.set(format!("Imported '{name}' successfully."));
                                    }
                                    Err(e) => status_msg.set(format!("Import failed: {e}")),
                                }
                            });
                        })
                        .child(Icon::new(IconType::FolderDownload).size(15.))
                        .text("Pick Modpack Archive"),
                )
                .child(
                    Button::new()
                        .secondary()
                        .on_press(move |_| {
                            spawn_in_window(async move {
                                let picked = rfd::AsyncFileDialog::new().pick_folder().await;
                                let Some(dir) = picked else { return };
                                let path = dir.path().to_path_buf();
                                let res = off_ui(async move {
                                    let st = state().map_err(|e| e.to_string())?;
                                    let inst = st
                                        .prism
                                        .import_existing_directory(&path, None)
                                        .await
                                        .map_err(|e| e.to_string())?;
                                    let list = st
                                        .prism
                                        .list_instances()
                                        .await
                                        .unwrap_or_default();
                                    Ok::<_, String>((inst.id, inst.config.name, list))
                                })
                                .await;
                                match res {
                                    Ok((id, name, list)) => {
                                        selected_id.set(Some(id));
                                        instances.set(list);
                                        status_msg.set(format!(
                                            "Imported Prism/MultiMC folder '{name}'."
                                        ));
                                    }
                                    Err(e) => status_msg.set(format!("Folder import failed: {e}")),
                                }
                            });
                        })
                        .child(Icon::new(IconType::Folder).size(15.))
                        .text("Import Existing Prism/MultiMC Instance Folder"),
                ),
        );

    let mut detected_card = card_box().child(section_title(
        "Detected Local Prism Launcher / MultiMC / PolyMC Installations",
    ));
    if roots.is_empty() {
        detected_card = detected_card.child(
            label()
                .text("No local PrismLauncher / PolyMC / MultiMC installations auto-detected on this machine.")
                .font_size(text_size(13.))
                .color(colors::fg_secondary()),
        );
    } else {
        for (name, path) in roots {
            detected_card = detected_card.child(
                label()
                    .text(format!("{name}: {}", path.display()))
                    .font_size(text_size(13.))
                    .color(colors::fg_primary()),
            );
        }
    }

    rect()
        .vertical()
        .width(Size::fill())
        .spacing(14.)
        .child(archive_card)
        .child(detected_card)
}

fn render_mods_packs_tab(
    selected_id: State<Option<String>>,
    mut content_folder_idx: State<usize>,
    mut content_files: State<Vec<PrismContentFile>>,
    mut status_msg: State<String>,
) -> impl IntoElement {
    let Some(inst_id) = selected_id.read().clone() else {
        return card_box().child(
            label()
                .text("Select a Prism instance from the Instances tab first to manage Mods, CoreMods (1.3–1.5.2), ResourcePacks, TexturePacks (pre-1.6), and ShaderPacks.")
                .font_size(text_size(13.))
                .color(colors::fg_secondary()),
        );
    };

    let folder_opts = vec![
        "Mods (mods/)".to_string(),
        "CoreMods (1.3–1.5.2 coremods/)".to_string(),
        "Resource Packs (resourcepacks/)".to_string(),
        "Legacy Texture Packs (pre-1.6 texturepacks/)".to_string(),
        "Shader Packs (shaderpacks/)".to_string(),
    ];
    let cur_idx = *content_folder_idx.read();
    let folder = folder_for_idx(cur_idx);
    let id_add = inst_id.clone();

    let mut card = card_box()
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .main_align(Alignment::SpaceBetween)
                .cross_align(Alignment::Center)
                .child(section_title("Prism Java Mods, CoreMods & Packs"))
                .child(
                    rect()
                        .horizontal()
                        .spacing(10.)
                        .cross_align(Alignment::Center)
                        .child(
                            Dropdown::new(folder_opts[cur_idx].clone(), folder_opts.clone())
                                .width(Size::px(290.))
                                .height(Size::px(36.))
                                .outlined()
                                .on_select(move |i| content_folder_idx.set(i)),
                        )
                        .child(
                            Button::new()
                                .primary()
                                .small()
                                .on_press(move |_| {
                                    let id = id_add.clone();
                                    let f = folder;
                                    spawn_in_window(async move {
                                        let picked = rfd::AsyncFileDialog::new()
                                            .add_filter("Mod / Pack", &["jar", "zip", "litemod"])
                                            .pick_file()
                                            .await;
                                        let Some(file) = picked else { return };
                                        let src = file.path().to_path_buf();
                                        let res = off_ui(async move {
                                            let st = state().map_err(|e| e.to_string())?;
                                            let inst = st
                                                .prism
                                                .get_instance(&id)
                                                .await
                                                .map_err(|e| e.to_string())?;
                                            let root = inst.game_root();
                                            import_prism_content(&root, f, &src)
                                                .map_err(|e| e.to_string())?;
                                            Ok::<_, String>(
                                                list_prism_content(&root, f).unwrap_or_default(),
                                            )
                                        })
                                        .await;
                                        match res {
                                            Ok(files) => {
                                                content_files.set(files);
                                                status_msg.set("Added file to Prism instance.".into());
                                            }
                                            Err(e) => status_msg.set(format!("Import error: {e}")),
                                        }
                                    });
                                })
                                .child(Icon::new(IconType::Plus).size(14.))
                                .text("Add .jar / .zip / .litemod"),
                        ),
                ),
        );

    let files = content_files.read().clone();
    if files.is_empty() {
        card = card.child(
            label()
                .text(format!("No files in {}/ yet.", folder.dir_name()))
                .font_size(text_size(13.))
                .color(colors::fg_secondary()),
        );
    } else {
        for item in files {
            let fname_t = item.filename.clone();
            let fname_d = item.filename.clone();
            let id_t = inst_id.clone();
            let id_d = inst_id.clone();
            let enabled = item.enabled;
            card = card.child(
                rect()
                    .horizontal()
                    .width(Size::fill())
                    .padding(Gaps::new_symmetric(8., 12.))
                    .corner_radius(rounded(8.))
                    .background(colors::component_bg())
                    .main_align(Alignment::SpaceBetween)
                    .cross_align(Alignment::Center)
                    .child(
                        rect()
                            .vertical()
                            .spacing(2.)
                            .child(
                                label()
                                    .text(item.display_name)
                                    .font_size(text_size(13.))
                                    .color(colors::fg_primary()),
                            )
                            .child(
                                label()
                                    .text(format!(
                                        "{}  •  {} KB",
                                        item.filename,
                                        item.size_bytes / 1024
                                    ))
                                    .font_size(text_size(11.))
                                    .color(colors::fg_secondary()),
                            ),
                    )
                    .child(
                        rect()
                            .horizontal()
                            .spacing(10.)
                            .cross_align(Alignment::Center)
                            .child(toggle_controlled(
                                enabled,
                                EventHandler::new(move |_| {
                                    let next = !enabled;
                                    let id = id_t.clone();
                                    let fname = fname_t.clone();
                                    let f = folder;
                                    spawn_in_window(async move {
                                        let res = off_ui(async move {
                                            let st = state().map_err(|e| e.to_string())?;
                                            let inst = st
                                                .prism
                                                .get_instance(&id)
                                                .await
                                                .map_err(|e| e.to_string())?;
                                            let root = inst.game_root();
                                            toggle_prism_content(&root, f, &fname, next)
                                                .map_err(|e| e.to_string())?;
                                            Ok::<_, String>(
                                                list_prism_content(&root, f).unwrap_or_default(),
                                            )
                                        })
                                        .await;
                                        if let Ok(list) = res {
                                            content_files.set(list);
                                        }
                                    });
                                }),
                            ))
                            .child(
                                Button::new()
                                    .ghost()
                                    .small()
                                    .on_press(move |_| {
                                        let id = id_d.clone();
                                        let fname = fname_d.clone();
                                        let f = folder;
                                        spawn_in_window(async move {
                                            let res = off_ui(async move {
                                                let st = state().map_err(|e| e.to_string())?;
                                                let inst = st
                                                    .prism
                                                    .get_instance(&id)
                                                    .await
                                                    .map_err(|e| e.to_string())?;
                                                let root = inst.game_root();
                                                remove_prism_content(&root, f, &fname)
                                                    .map_err(|e| e.to_string())?;
                                                Ok::<_, String>(
                                                    list_prism_content(&root, f).unwrap_or_default(),
                                                )
                                            })
                                            .await;
                                            if let Ok(list) = res {
                                                content_files.set(list);
                                                status_msg.set("Removed file.".into());
                                            }
                                        });
                                    })
                                    .child(Icon::new(IconType::Trash01).size(14.)),
                            ),
                    ),
            );
        }
    }

    card
}

fn card_box() -> Rect {
    rect()
        .vertical()
        .width(Size::fill())
        .padding(Gaps::new_all(16.))
        .spacing(12.)
        .corner_radius(rounded(12.))
        .background(colors::page_elevated())
        .border(border_all_color(1., colors::component_border()))
}

fn section_title(text: &str) -> Label {
    label()
        .text(text.to_string())
        .font_size(text_size(15.))
        .font_weight(FontWeight::SEMI_BOLD)
        .color(colors::fg_primary())
}
