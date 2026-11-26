//! Unified Bedrock Edition Hub inside OneClient's Freya 0.5 UI.
//!
//! Combines all **LeviLauncher** features + **BedrockLauncher** backwards compatibility
//! (Windows GDK + legacy pre-1.19.70.2 UWP/Appx + `gamelaunchhelper.dll` + FE3 SOAP catalog)
//! + **macOS Wine/GDK** + **Linux `mcpelauncher`** natively in Rust.

use std::path::PathBuf;

use freya::prelude::*;
use freya::router::RouterContext;
use oneclient_bedrock::{
    BedrockCatalogVersion, BedrockChannel, BedrockInstance, BedrockModEntry, BedrockPack,
    BedrockPackageType, BedrockServer, BedrockWorld, CheckSeverity, DiagnosticReport,
    LipCatalogEntry,
};

use crate::components::{
    Button, Dropdown, Icon, IconType, NbtEditorModal, ScrollArea, TabBar, TabItem, TextInput,
    toggle_controlled,
};
use crate::hooks::{
    Actions, bedrock_catalog, bedrock_instances, bedrock_store_signed_in,
    invalidate_bedrock_catalog, invalidate_bedrock_instances, invalidate_bedrock_store_session,
    make_bedrock_progress_callback, query_error, query_is_loading, spawn_bedrock_store_signin,
    spawn_bedrock_store_signout, spawn_launch_bedrock_instance, take_requested_bedrock_instance,
    use_bedrock_catalog, use_bedrock_instances, use_bedrock_store_signed_in, use_dispatch,
};
use crate::i18n::{t, tf};
use crate::launcher::{off_ui, state};
use crate::routes::Route;
use crate::theme::{colors, rounded, text_size};
use crate::ui::border_all_color;
use crate::view::app::CreateInstanceModal;

const SIDE_PADDING: f32 = 40.;
const TOP_PADDING: f32 = 96.;

#[derive(Clone, PartialEq)]
enum BedrockNbtLaunch {
    World(PathBuf, String),
    Picker,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BedrockTab {
    Instances,
    ModsAndLip,
    WorldsAndNbt,
    PacksAndServers,
    Catalog,
    DoctorAndImport,
}

#[derive(PartialEq)]
pub struct BedrockHub;

impl Component for BedrockHub {
    fn render(&self) -> impl IntoElement {
        let mut active_tab = use_state(|| BedrockTab::Instances);
        let instances_query = use_bedrock_instances();
        let catalog_query = use_bedrock_catalog(true);
        let mut selected_id = use_state(|| Option::<String>::None);
        let mut status_msg = use_state(String::new);
        let mut show_create_wizard = use_state(|| false);

        // Create instance form
        let new_name = use_state(|| "Bedrock Survival".to_string());
        let new_version = use_state(|| "1.21.120.4".to_string());
        let new_channel_idx = use_state(|| 0usize);
        let new_pkg_idx = use_state(|| 0usize);

        // Mods & Lip state
        let mut mods_list = use_state(Vec::<BedrockModEntry>::new);
        let lip_query = use_state(String::new);
        let lip_results = use_state(Vec::<LipCatalogEntry>::new);
        let ll_compat = use_state(String::new);

        // Worlds & NBT state
        let mut worlds_list = use_state(Vec::<BedrockWorld>::new);
        let mut editing_nbt_file = use_state(|| Option::<BedrockNbtLaunch>::None);

        // Packs & Servers state
        let mut packs_list = use_state(Vec::<BedrockPack>::new);
        let mut servers_list = use_state(Vec::<BedrockServer>::new);
        let new_srv_name = use_state(String::new);
        let new_srv_addr = use_state(String::new);
        let new_srv_port = use_state(|| "19132".to_string());

        // Catalog state
        let catalog_search = use_state(String::new);
        let catalog_filter_idx = use_state(|| if cfg!(target_os = "linux") { 1usize } else { 0usize });

        // Doctor & External imports
        let doctor_report = use_state(|| Option::<DiagnosticReport>::None);
        let mut external_roots = use_state(Vec::<oneclient_bedrock::importer::DiscoveredBedrockRoot>::new);

        let dispatch = use_dispatch();
        let store_session_query = use_bedrock_store_signed_in();
        let store_signed_in = bedrock_store_signed_in(&store_session_query);
        let instances_opt = bedrock_instances(&instances_query);
        let instances = instances_opt.clone().unwrap_or_default();
        let catalog_versions = bedrock_catalog(&catalog_query)
            .map(|arc| arc.to_vec())
            .unwrap_or_default();
        let catalog_loading = query_is_loading(&catalog_query);
        let catalog_err = query_error(&catalog_query);

        if let Some(requested) = take_requested_bedrock_instance() {
            selected_id.set(Some(requested));
        }

        let loaded_ids = instances_opt.map(|list| list.into_iter().map(|i| i.id).collect::<Vec<_>>());
        use_side_effect_with_deps(&loaded_ids, move |loaded: &Option<Vec<String>>| {
            if let Some(ids) = loaded {
                let current = selected_id.peek().clone();
                let valid = current
                    .as_ref()
                    .is_some_and(|id| ids.iter().any(|known| known == id));
                if !valid {
                    selected_id.set(ids.first().cloned());
                }
            }
        });

        // Initial external discovery
        use_hook(move || {
            spawn_in_window(async move {
                let ext = off_ui(async {
                    state()
                        .map(|st| st.bedrock.discover_external())
                        .unwrap_or_default()
                })
                .await;
                external_roots.set(ext);
            });
        });

        // Refresh selected instance sub-resources when selected_id changes
        let cur_sel = selected_id.read().clone();
        use_side_effect_with_deps(&cur_sel, move |id: &Option<String>| {
            let id = id.clone();
            spawn_in_window(async move {
                let Some(id) = id else {
                    mods_list.set(Vec::new());
                    worlds_list.set(Vec::new());
                    packs_list.set(Vec::new());
                    servers_list.set(Vec::new());
                    return;
                };
                let (mods, worlds, packs, servers) = off_ui(async move {
                    let Ok(st) = state() else {
                        return (Vec::new(), Vec::new(), Vec::new(), Vec::new());
                    };
                    let mods = st.bedrock.list_mods(&id).unwrap_or_default();
                    let worlds = st.bedrock.list_worlds(&id, None).await.unwrap_or_default();
                    let packs = st.bedrock.list_packs(&id).await.unwrap_or_default();
                    let servers = st.bedrock.list_servers(&id, None).await.unwrap_or_default();
                    (mods, worlds, packs, servers)
                })
                .await;
                mods_list.set(mods);
                worlds_list.set(worlds);
                packs_list.set(packs);
                servers_list.set(servers);
            });
        });

        let refresh_all = move || {
            spawn_in_window(async move {
                invalidate_bedrock_instances().await;
                invalidate_bedrock_catalog().await;
            });
        };

        let tab = *active_tab.read();
        let status = status_msg.read().clone();

        rect()
            .vertical()
            .width(Size::fill())
            .height(Size::fill())
            .content(Content::Flex)
            .padding(Gaps::new(TOP_PADDING, SIDE_PADDING, 24., SIDE_PADDING))
            .spacing(16.)
            .child(
                rect()
                    .horizontal()
                    .width(Size::fill())
                    .content(Content::Flex)
                    .cross_align(Alignment::Center)
                    .spacing(12.)
                    .child(
                        rect()
                            .vertical()
                            .width(Size::flex(1.))
                            .overflow(Overflow::Clip)
                            .spacing(4.)
                            .child(
                                label()
                                    .text("Bedrock Edition (LeviLauncher + BedrockLauncher)")
                                    .font_size(text_size(24.))
                                    .font_weight(FontWeight::BOLD)
                                    .color(colors::fg_primary()),
                            )
                            .child(
                                label()
                                    .text("Windows GDK & Legacy UWP/Appx (pre-1.19.70.2 backwards compat), LeviLamina, Lip v4, NBT World Editor, macOS Wine/GDK & Linux GDK/Proton + mcpelauncher")
                                    .font_size(text_size(13.))
                                    .color(colors::fg_secondary()),
                            ),
                    )
                    .child(
                        rect()
                            .horizontal()
                            .spacing(8.)
                            .maybe_child(cfg!(target_os = "linux").then(|| {
                                let dispatch = dispatch.clone();
                                Button::new()
                                    .secondary()
                                    .on_press(move |_| {
                                        if store_signed_in {
                                            spawn_bedrock_store_signout(dispatch.clone(), None);
                                        } else {
                                            spawn_bedrock_store_signin(dispatch.clone(), None);
                                        }
                                    })
                                    .child(
                                        Icon::new(if store_signed_in {
                                            IconType::LogOut01
                                        } else {
                                            IconType::Key01
                                        })
                                        .size(15.),
                                    )
                                    .text(if store_signed_in {
                                        "MS Store Sign Out"
                                    } else {
                                        "MS Store Sign In"
                                    })
                            }))
                            .child(
                                Button::new()
                                    .primary()
                                    .on_press(move |_| show_create_wizard.set(true))
                                    .child(Icon::new(IconType::Plus).size(15.))
                                    .text("New Instance"),
                            )
                            .child(
                                Button::new()
                                    .secondary()
                                    .on_press(move |_| refresh_all())
                                    .child(Icon::new(IconType::RefreshCw01).size(15.))
                                    .text("Refresh"),
                            ),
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
                    .spacing(20.)
                    .font_size(text_size(13.))
                    .tabs([
                        TabItem::new("Instances", tab == BedrockTab::Instances)
                            .on_press(move |_| active_tab.set(BedrockTab::Instances)),
                        TabItem::new("Mods & Lip", tab == BedrockTab::ModsAndLip)
                            .on_press(move |_| active_tab.set(BedrockTab::ModsAndLip)),
                        TabItem::new("Worlds & NBT", tab == BedrockTab::WorldsAndNbt)
                            .on_press(move |_| active_tab.set(BedrockTab::WorldsAndNbt)),
                        TabItem::new("Packs & Servers", tab == BedrockTab::PacksAndServers)
                            .on_press(move |_| active_tab.set(BedrockTab::PacksAndServers)),
                        TabItem::new("Version Catalog", tab == BedrockTab::Catalog)
                            .on_press(move |_| active_tab.set(BedrockTab::Catalog)),
                        TabItem::new("Doctor & Import", tab == BedrockTab::DoctorAndImport)
                            .on_press(move |_| active_tab.set(BedrockTab::DoctorAndImport)),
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
                        BedrockTab::Instances => render_instances_tab(
                            dispatch.clone(),
                            &instances,
                            &catalog_versions,
                            catalog_loading,
                            selected_id,
                            status_msg,
                            new_name,
                            new_version,
                            new_channel_idx,
                            new_pkg_idx,
                        )
                        .into_element(),
                        BedrockTab::ModsAndLip => render_mods_tab(
                            &instances,
                            selected_id,
                            mods_list,
                            lip_query,
                            lip_results,
                            ll_compat,
                            status_msg,
                        )
                        .into_element(),
                        BedrockTab::WorldsAndNbt => render_worlds_tab(
                            selected_id,
                            worlds_list,
                            editing_nbt_file,
                            status_msg,
                        )
                        .into_element(),
                        BedrockTab::PacksAndServers => render_packs_servers_tab(
                            selected_id,
                            packs_list,
                            servers_list,
                            new_srv_name,
                            new_srv_addr,
                            new_srv_port,
                            status_msg,
                        )
                        .into_element(),
                        BedrockTab::Catalog => render_catalog_tab(
                            dispatch.clone(),
                            selected_id,
                            &catalog_versions,
                            catalog_loading,
                            catalog_err,
                            catalog_search,
                            catalog_filter_idx,
                            status_msg,
                        )
                        .into_element(),
                        BedrockTab::DoctorAndImport => render_doctor_import_tab(
                            selected_id,
                            doctor_report,
                            external_roots,
                            status_msg,
                        )
                        .into_element(),
                    }),
            )
            .maybe_child((*show_create_wizard.read()).then(|| {
                CreateInstanceModal::new(move |()| show_create_wizard.set(false))
                    .initial_bedrock()
                    .on_created_bedrock(move |id| {
                        if let Some(mut s) = selected_id.try_write() {
                            *s = Some(id);
                        }
                    })
                    .into_element()
            }))
            .maybe_child(editing_nbt_file.read().as_ref().map(|launch| {
                let id_for_reload = selected_id.read().clone();
                let modal = match launch {
                    BedrockNbtLaunch::World(path, title) => {
                        NbtEditorModal::for_world(path, title, move |_| editing_nbt_file.set(None))
                    }
                    BedrockNbtLaunch::Picker => {
                        NbtEditorModal::world_picker(move |_| editing_nbt_file.set(None))
                    }
                };
                modal
                    .on_saved(move |_| {
                        if let Some(id) = id_for_reload.clone() {
                            spawn(async move {
                                if let Ok(w) = off_ui(async move {
                                    let st = state().map_err(|e| e.to_string())?;
                                    st.bedrock
                                        .list_worlds(&id, None)
                                        .await
                                        .map_err(|e| e.to_string())
                                })
                                .await
                                {
                                    worlds_list.set(w);
                                }
                            });
                        }
                    })
                    .into_element()
            }))
    }
}

#[allow(clippy::too_many_arguments)]
fn render_instances_tab(
    dispatch: Actions,
    list: &[BedrockInstance],
    catalog_versions: &[BedrockCatalogVersion],
    catalog_loading: bool,
    mut selected_id: State<Option<String>>,
    mut status_msg: State<String>,
    new_name: State<String>,
    mut new_version: State<String>,
    mut new_channel_idx: State<usize>,
    mut new_pkg_idx: State<usize>,
) -> impl IntoElement {
    let channel_opts = vec![
        "Release".to_string(),
        "Preview".to_string(),
        "Beta".to_string(),
    ];
    let pkg_opts = vec![
        "Windows/macOS GDK".to_string(),
        "Windows UWP / Legacy Appx".to_string(),
        "Linux APK (mcpelauncher)".to_string(),
    ];
    let cur_ch = *new_channel_idx.read();
    let cur_pkg = *new_pkg_idx.read();
    let selected_channel = match cur_ch {
        1 => BedrockChannel::Preview,
        2 => BedrockChannel::Beta,
        _ => BedrockChannel::Release,
    };

    let picker_entries: Vec<BedrockCatalogVersion> = catalog_versions
        .iter()
        .filter(|v| v.channel == selected_channel)
        .take(100)
        .cloned()
        .collect();
    let picker_labels: Vec<String> = if picker_entries.is_empty() {
        vec![
            if catalog_loading {
                "Loading catalog..."
            } else {
                "No catalog builds"
            }
            .to_string(),
        ]
    } else {
        picker_entries
            .iter()
            .map(|v| format!("{} ({})", v.version, v.package_type.label()))
            .collect()
    };
    let current_ver_str = new_version.read().trim().to_string();
    let picker_selected = picker_entries
        .iter()
        .find(|v| v.version == current_ver_str)
        .map(|v| format!("{} ({})", v.version, v.package_type.label()))
        .unwrap_or_else(|| {
            if catalog_loading && picker_entries.is_empty() {
                "Loading versions...".to_string()
            } else {
                "Pick version...".to_string()
            }
        });

    let create_card = card_box()
        .child(section_title("Create or Install Bedrock Instance"))
        .child(
            rect()
                .horizontal()
                .spacing(10.)
                .cross_align(Alignment::Center)
                .child(
                    TextInput::new(new_name)
                        .placeholder("Instance name")
                        .width(Size::px(170.)),
                )
                .child(
                    Dropdown::new(picker_selected, picker_labels)
                        .width(Size::px(200.))
                        .height(Size::px(36.))
                        .outlined()
                        .on_select(move |idx: usize| {
                            if let Some(entry) = picker_entries.get(idx) {
                                new_version.set(entry.version.clone());
                                if !cfg!(target_os = "linux") {
                                    new_pkg_idx.set(match entry.package_type {
                                        BedrockPackageType::Gdk => 0,
                                        BedrockPackageType::Uwp => 1,
                                        BedrockPackageType::ApkLinux => 2,
                                    });
                                }
                            }
                        }),
                )
                .child(
                    TextInput::new(new_version)
                        .placeholder("Version (e.g. 1.21.120.4)")
                        .width(Size::px(150.)),
                )
                .child(
                    Dropdown::new(channel_opts[cur_ch].clone(), channel_opts.clone())
                        .width(Size::px(105.))
                        .height(Size::px(36.))
                        .outlined()
                        .on_select(move |i| new_channel_idx.set(i)),
                )
                .child(
                    Dropdown::new(pkg_opts[cur_pkg].clone(), pkg_opts.clone())
                        .width(Size::px(200.))
                        .height(Size::px(36.))
                        .outlined()
                        .on_select(move |i| new_pkg_idx.set(i)),
                )
                .child(
                    Button::new()
                        .primary()
                        .on_press(move |_| {
                            let name = new_name.peek().trim().to_string();
                            let ver = new_version.peek().trim().to_string();
                            let ch = match *new_channel_idx.peek() {
                                1 => BedrockChannel::Preview,
                                2 => BedrockChannel::Beta,
                                _ => BedrockChannel::Release,
                            };
                            let pkg = match *new_pkg_idx.peek() {
                                1 => BedrockPackageType::Uwp,
                                2 => BedrockPackageType::ApkLinux,
                                _ => BedrockPackageType::Gdk,
                            };
                            spawn_in_window(async move {
                                let res = off_ui(async move {
                                    let st = state().map_err(|e| e.to_string())?;
                                    let inst = st
                                        .bedrock
                                        .create_instance(&name, &ver, ch, pkg)
                                        .await
                                        .map_err(|e| e.to_string())?;
                                    Ok::<_, String>(inst.id)
                                })
                                .await;
                                match res {
                                    Ok(id) => {
                                        invalidate_bedrock_instances().await;
                                        selected_id.set(Some(id.clone()));
                                        status_msg.set(format!("Created Bedrock instance '{id}'."));
                                    }
                                    Err(e) => status_msg.set(format!("Create failed: {e}")),
                                }
                            });
                        })
                        .child(Icon::new(IconType::Plus).size(15.))
                        .text("Create"),
                )
                .child(
                    Button::new()
                        .secondary()
                        .on_press(move |_| {
                            let name = new_name.peek().trim().to_string();
                            let ver = new_version.peek().trim().to_string();
                            let ch = match *new_channel_idx.peek() {
                                1 => BedrockChannel::Preview,
                                2 => BedrockChannel::Beta,
                                _ => BedrockChannel::Release,
                            };
                            spawn_in_window(async move {
                                let picked = rfd::AsyncFileDialog::new()
                                    .add_filter(
                                        "Bedrock Packages",
                                        &["msixvc", "appx", "msix", "appxbundle", "msixbundle", "apk"],
                                    )
                                    .pick_file()
                                    .await;
                                let Some(file) = picked else { return };
                                let p = file.path().to_path_buf();
                                status_msg.set("Extracting Bedrock package...".into());
                                let res = off_ui(async move {
                                    let st = state().map_err(|e| e.to_string())?;
                                    let inst = st
                                        .bedrock
                                        .install_from_file(&name, &ver, ch, &p)
                                        .await
                                        .map_err(|e| e.to_string())?;
                                    Ok::<_, String>(inst.id)
                                })
                                .await;
                                match res {
                                    Ok(id) => {
                                        invalidate_bedrock_instances().await;
                                        selected_id.set(Some(id.clone()));
                                        status_msg.set(format!("Installed package into '{id}'."));
                                    }
                                    Err(e) => status_msg.set(format!("Install failed: {e}")),
                                }
                            });
                        })
                        .child(Icon::new(IconType::FolderDownload).size(15.))
                        .text("Install File"),
                ),
        );

    let sel = selected_id.read().clone();

    let mut list_col = rect().vertical().width(Size::fill()).spacing(10.);
    if list.is_empty() {
        list_col = list_col.child(
            card_box().child(
                label()
                    .text("No Bedrock instances yet. Create one above, install a local .msixvc/.appx/.apk, or browse the Version Catalog.")
                    .font_size(text_size(13.))
                    .color(colors::fg_secondary()),
            ),
        );
    } else {
        for inst in list {
            let is_sel = sel.as_deref() == Some(inst.id.as_str());
            let id_sel = inst.id.clone();
            let id_play = inst.id.clone();
            let name_play = inst.meta.name.clone();
            let dispatch_play = dispatch.clone();
            let id_log = inst.id.clone();
            let id_reg = inst.id.clone();
            let id_del = inst.id.clone();
            let compat_note = if inst.meta.package_type == BedrockPackageType::Uwp
                && (inst.meta.use_legacy_uwp_symlink || !inst.meta.supports_levi_uwp_isolation())
            {
                "  •  Legacy UWP Symlink Compat"
            } else if inst.meta.enable_isolation {
                "  •  Isolated"
            } else {
                "  •  Shared Data"
            };
            let sub = format!(
                "{}  •  {}  •  {}  •  {} mods  •  {} worlds{}",
                inst.meta.game_version,
                inst.meta.channel.as_str(),
                inst.meta.package_type.label(),
                inst.mod_count,
                inst.world_count,
                compat_note
            );

            list_col = list_col.child(
                rect()
                    .horizontal()
                    .width(Size::fill())
                    .padding(Gaps::new_symmetric(12., 16.))
                    .corner_radius(rounded(12.))
                    .background(if is_sel {
                        colors::component_bg_hover()
                    } else {
                        colors::page_elevated()
                    })
                    .border(border_all_color(
                        1.,
                        if is_sel {
                            colors::brand()
                        } else {
                            colors::component_border()
                        },
                    ))
                    .main_align(Alignment::SpaceBetween)
                    .cross_align(Alignment::Center)
                    .on_press(move |_| selected_id.set(Some(id_sel.clone())))
                    .child(
                        rect()
                            .vertical()
                            .spacing(3.)
                            .child(
                                label()
                                    .text(inst.meta.name.clone())
                                    .font_size(text_size(15.))
                                    .font_weight(FontWeight::SEMI_BOLD)
                                    .color(colors::fg_primary()),
                            )
                            .child(
                                label()
                                    .text(sub)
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
                                        spawn_launch_bedrock_instance(
                                            dispatch_play.clone(),
                                            id_play.clone(),
                                            name_play.clone(),
                                        );
                                    })
                                    .child(Icon::new(IconType::Play).size(14.))
                                    .text("Launch"),
                            )
                            .child(
                                Button::new()
                                    .secondary()
                                    .small()
                                    .on_press(move |_| {
                                        let _ = RouterContext::get().push(Route::BedrockLogs {
                                            instance_id: id_log.clone(),
                                        });
                                    })
                                    .child(Icon::new(IconType::Terminal).size(14.))
                                    .text("Live Log"),
                            )
                            .child(
                                Button::new()
                                    .secondary()
                                    .small()
                                    .on_press(move |_| {
                                        let id = id_reg.clone();
                                        spawn_in_window(async move {
                                            let res = off_ui(async move {
                                                let st = state().map_err(|e| e.to_string())?;
                                                st.bedrock
                                                    .register(&id)
                                                    .await
                                                    .map_err(|e| e.to_string())
                                            })
                                            .await;
                                            match res {
                                                Ok(msg) => status_msg.set(msg),
                                                Err(e) => status_msg.set(format!("Register: {e}")),
                                            }
                                        });
                                    })
                                    .text("Register"),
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
                                                st.bedrock
                                                    .delete_instance(&id)
                                                    .await
                                                    .map_err(|e| e.to_string())
                                            })
                                            .await;
                                            match res {
                                                Ok(()) => {
                                                    invalidate_bedrock_instances().await;
                                                    selected_id.set(None);
                                                    status_msg.set("Deleted Bedrock instance.".into());
                                                }
                                                Err(e) => status_msg.set(format!("Delete failed: {e}")),
                                            }
                                        });
                                    })
                                    .child(Icon::new(IconType::Trash01).size(14.)),
                            ),
                    ),
            );
        }
    }

    // Selected instance LeviLauncher + BedrockLauncher Backwards-Compat Settings Panel
    let settings_panel = sel
        .as_deref()
        .and_then(|id| list.iter().find(|i| i.id == id))
        .map(|inst| render_instance_settings_card(inst.clone(), status_msg));

    rect()
        .vertical()
        .width(Size::fill())
        .spacing(14.)
        .child(create_card)
        .child(list_col)
        .maybe_child(settings_panel.map(IntoElement::into_element))
}

fn render_instance_settings_card(
    inst: BedrockInstance,
    mut status_msg: State<String>,
) -> impl IntoElement {
    let meta_snap = inst.meta.clone();
    let inst_id = inst.id.clone();
    let make_toggle_row = move |title: &str,
                                desc: &str,
                                checked: bool,
                                updater: fn(&mut oneclient_bedrock::BedrockVersionMeta, bool)| {
        let id = inst_id.clone();
        let mut meta = meta_snap.clone();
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
                            .text(title.to_string())
                            .font_size(text_size(13.))
                            .color(colors::fg_primary()),
                    )
                    .child(
                        label()
                            .text(desc.to_string())
                            .font_size(text_size(12.))
                            .color(colors::fg_secondary()),
                    ),
            )
            .child(toggle_controlled(
                checked,
                EventHandler::new(move |_| {
                    let next = !checked;
                    let id = id.clone();
                    updater(&mut meta, next);
                    let updated = meta.clone();
                    spawn_in_window(async move {
                        let res = off_ui(async move {
                            let st = state().map_err(|e| e.to_string())?;
                            st.bedrock
                                .update_meta(&id, &updated)
                                .await
                                .map_err(|e| e.to_string())
                        })
                        .await;
                        if res.is_ok() {
                            invalidate_bedrock_instances().await;
                            status_msg.set("Saved Bedrock instance.json.".into());
                        }
                    });
                }),
            ))
    };

    card_box()
        .child(section_title(&format!(
            "Instance Settings & Backwards Compatibility — {}",
            inst.meta.name
        )))
        .child(make_toggle_row(
            "Instance Data Isolation",
            "Keep worlds, resource/behavior packs, and config isolated inside this instance folder",
            inst.meta.enable_isolation,
            |m, v| m.enable_isolation = v,
        ))
        .child(make_toggle_row(
            "Native Debug Console (PE CUI / UWP AllocConsole)",
            "Toggle Windows console window for LeviLamina & preload-native mod logs",
            inst.meta.enable_console,
            |m, v| m.enable_console = v,
        ))
        .child(make_toggle_row(
            "Minecraft Creator Editor Mode (-Editor true)",
            "Launch directly into Bedrock Editor (Release >= 1.21.50 / Preview >= 1.19.80.20)",
            inst.meta.enable_editor_mode,
            |m, v| m.enable_editor_mode = v,
        ))
        .child(make_toggle_row(
            "BedrockLauncher Legacy UWP Symlink Redirect (pre-1.19.70.2)",
            "Use directory symlink + AppContainer SID ACL redirection instead of x64 COM hooks",
            inst.meta.use_legacy_uwp_symlink,
            |m, v| m.use_legacy_uwp_symlink = v,
        ))
        .child(make_toggle_row(
            "Patch gamelaunchhelper.dll (GDK Auto-Update Suppression)",
            "Back up & swap gamelaunchhelper.dll (auto-restored before unregister/update)",
            inst.meta.patch_game_launch_helper,
            |m, v| m.patch_game_launch_helper = v,
        ))
        .child(make_toggle_row(
            "macOS Wine D3DMetal Renderer",
            "Use Apple Game Porting Toolkit D3DMetal (disable for WineD3D fallback)",
            inst.meta.wine_d3d_metal,
            |m, v| m.wine_d3d_metal = v,
        ))
        .child(make_toggle_row(
            "Linux mcpelauncher Texture Patch (1.16.210–1.17.4x)",
            "Pass -tp 1 to mcpelauncher-client for legacy Bedrock Android APKs",
            inst.meta.mcpe_texture_patch,
            |m, v| m.mcpe_texture_patch = v,
        ))
}

#[allow(clippy::too_many_arguments)]
fn render_mods_tab(
    instances: &[BedrockInstance],
    selected_id: State<Option<String>>,
    mut mods_list: State<Vec<BedrockModEntry>>,
    lip_query: State<String>,
    mut lip_results: State<Vec<LipCatalogEntry>>,
    mut ll_compat: State<String>,
    mut status_msg: State<String>,
) -> impl IntoElement {
    let sel_id = selected_id.read().clone();
    let mc_ver = sel_id
        .as_deref()
        .and_then(|id| {
            instances
                .iter()
                .find(|i| i.id == id)
                .map(|i| i.meta.game_version.clone())
        })
        .unwrap_or_default();

    let mut native_card = card_box().child(
        rect()
            .horizontal()
            .width(Size::fill())
            .main_align(Alignment::SpaceBetween)
            .cross_align(Alignment::Center)
            .child(section_title("preload-native / .mcmod Mods & LeviLamina"))
            .child(
                rect()
                    .horizontal()
                    .spacing(8.)
                    .child(
                        Button::new()
                            .secondary()
                            .small()
                            .on_press(move |_| {
                                let ver = mc_ver.clone();
                                spawn_in_window(async move {
                                    let res = off_ui(async move {
                                        let st = state().map_err(|e| e.to_string())?;
                                        let db = st
                                            .bedrock
                                            .fetch_levilamina_db()
                                            .await
                                            .map_err(|e| e.to_string())?;
                                        let versions = db.versions_for_mc(&ver);
                                        Ok::<_, String>(if versions.is_empty() {
                                            format!(
                                                "No LeviLamina build registered for MC {ver} ({} total MC versions in DB).",
                                                db.versions.len()
                                            )
                                        } else {
                                            format!(
                                                "Compatible LeviLamina builds for MC {ver}: {}",
                                                versions.join(", ")
                                            )
                                        })
                                    })
                                    .await;
                                    match res {
                                        Ok(s) => ll_compat.set(s),
                                        Err(e) => ll_compat.set(format!("LeviLamina DB error: {e}")),
                                    }
                                });
                            })
                            .text("Check LeviLamina DB"),
                    )
                    .child(
                        Button::new()
                            .primary()
                            .small()
                            .on_press(move |_| {
                                let Some(id) = selected_id.peek().clone() else {
                                    status_msg.set("Select a Bedrock instance first.".into());
                                    return;
                                };
                                spawn_in_window(async move {
                                    let picked = rfd::AsyncFileDialog::new()
                                        .add_filter("Bedrock Native Mod", &["mcmod", "zip", "dll"])
                                        .pick_file()
                                        .await;
                                    let Some(file) = picked else { return };
                                    let p = file.path().to_path_buf();
                                    let res = off_ui(async move {
                                        let st = state().map_err(|e| e.to_string())?;
                                        st.bedrock
                                            .import_mod(&id, &p)
                                            .await
                                            .map_err(|e| e.to_string())?;
                                        Ok::<_, String>(st.bedrock.list_mods(&id).unwrap_or_default())
                                    })
                                    .await;
                                    match res {
                                        Ok(list) => {
                                            invalidate_bedrock_instances().await;
                                            mods_list.set(list);
                                            status_msg.set("Imported native mod.".into());
                                        }
                                        Err(e) => status_msg.set(format!("Import mod error: {e}")),
                                    }
                                });
                            })
                            .child(Icon::new(IconType::Plus).size(14.))
                            .text("Import .mcmod / .dll"),
                    ),
            ),
    );

    let compat_text = ll_compat.read().clone();
    if !compat_text.is_empty() {
        native_card = native_card.child(
            label()
                .text(compat_text)
                .font_size(text_size(12.))
                .color(colors::brand()),
        );
    }

    let mods = mods_list.read().clone();
    if mods.is_empty() {
        native_card = native_card.child(
            label()
                .text("No native mods installed in the selected instance.")
                .font_size(text_size(13.))
                .color(colors::fg_secondary()),
        );
    } else {
        for m in mods {
            let folder_toggle = m.folder_name.clone();
            let folder_del = m.folder_name.clone();
            let id_toggle = sel_id.clone().unwrap_or_default();
            let id_del = id_toggle.clone();
            native_card = native_card.child(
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
                                    .text(format!("{}  v{}", m.manifest.name, m.manifest.version))
                                    .font_size(text_size(13.))
                                    .color(colors::fg_primary()),
                            )
                            .child(
                                label()
                                    .text(format!("{}  •  {}", m.manifest.mod_type, m.manifest.entry))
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
                                m.enabled,
                                EventHandler::new(move |_| {
                                    let next = !m.enabled;
                                    let id = id_toggle.clone();
                                    let folder = folder_toggle.clone();
                                    spawn_in_window(async move {
                                        let res = off_ui(async move {
                                            let st = state().map_err(|e| e.to_string())?;
                                            st.bedrock
                                                .toggle_mod(&id, &folder, next)
                                                .map_err(|e| e.to_string())?;
                                            Ok::<_, String>(
                                                st.bedrock.list_mods(&id).unwrap_or_default(),
                                            )
                                        })
                                        .await;
                                        if let Ok(list) = res {
                                            mods_list.set(list);
                                        }
                                    });
                                }),
                            ))
                            .child(
                                Button::new()
                                    .ghost()
                                    .small()
                                    .on_press(move |_| {
                                        let id = id_del.clone();
                                        let folder = folder_del.clone();
                                        spawn_in_window(async move {
                                            let res = off_ui(async move {
                                                let st = state().map_err(|e| e.to_string())?;
                                                st.bedrock
                                                    .remove_mod(&id, &folder)
                                                    .map_err(|e| e.to_string())?;
                                                Ok::<_, String>(
                                                    st.bedrock.list_mods(&id).unwrap_or_default(),
                                                )
                                            })
                                            .await;
                                            if let Ok(list) = res {
                                                invalidate_bedrock_instances().await;
                                                mods_list.set(list);
                                                status_msg.set("Removed mod.".into());
                                            }
                                        });
                                    })
                                    .child(Icon::new(IconType::Trash01).size(14.)),
                            ),
                    ),
            );
        }
    }

    // Lip v4 Package Index Browser (`levimc.org/api/v4/mods/index.json`)
    let mut lip_card = card_box()
        .child(section_title("Lip v4 Package Registry (levimc.org/api/v4/mods)"))
        .child(
            rect()
                .horizontal()
                .spacing(10.)
                .child(
                    TextInput::new(lip_query)
                        .placeholder("Search Lip mods (e.g. LeviLamina, LegacyMoney)...")
                        .width(Size::px(300.)),
                )
                .child(
                    Button::new()
                        .primary()
                        .on_press(move |_| {
                            let q = lip_query.peek().clone();
                            spawn_in_window(async move {
                                status_msg.set("Querying LeviMC Lip v4 index...".into());
                                let res = off_ui(async move {
                                    let st = state().map_err(|e| e.to_string())?;
                                    st.bedrock
                                        .search_lip_catalog(&q)
                                        .await
                                        .map_err(|e| e.to_string())
                                })
                                .await;
                                match res {
                                    Ok(list) => {
                                        status_msg.set(format!("Found {} Lip packages.", list.len()));
                                        lip_results.set(list);
                                    }
                                    Err(e) => status_msg.set(format!("Lip search failed: {e}")),
                                }
                            });
                        })
                        .child(Icon::new(IconType::SearchMd).size(15.))
                        .text("Search Lip Index"),
                ),
        );

    for entry in lip_results.read().iter().take(25) {
        let mod_id = entry.id.clone();
        lip_card = lip_card.child(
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
                                .text(entry.id.clone())
                                .font_size(text_size(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .color(colors::fg_primary()),
                        )
                        .child(
                            label()
                                .text(entry.description.clone())
                                .font_size(text_size(12.))
                                .color(colors::fg_secondary()),
                        ),
                )
                .child(
                    Button::new()
                        .secondary()
                        .small()
                        .on_press(move |_| {
                            let Some(inst_id) = selected_id.peek().clone() else {
                                status_msg.set("Select a Bedrock instance first.".into());
                                return;
                            };
                            let pkg_id = mod_id.clone();
                            spawn_in_window(async move {
                                status_msg.set(format!("Installing Lip package {pkg_id}..."));
                                let res = off_ui(async move {
                                    let st = state().map_err(|e| e.to_string())?;
                                    let pkg = st
                                        .bedrock
                                        .install_lip_package(&inst_id, &pkg_id)
                                        .await
                                        .map_err(|e| e.to_string())?;
                                    let mods = st.bedrock.list_mods(&inst_id).unwrap_or_default();
                                    Ok::<_, String>((pkg.id, pkg.version, mods))
                                })
                                .await;
                                match res {
                                    Ok((pid, ver, mods)) => {
                                        invalidate_bedrock_instances().await;
                                        mods_list.set(mods);
                                        status_msg.set(format!(
                                            "Installed Lip package {pid} v{ver} (recorded in .lip/state.json)."
                                        ));
                                    }
                                    Err(e) => status_msg.set(format!("Lip install failed: {e}")),
                                }
                            });
                        })
                        .child(Icon::new(IconType::Download01).size(14.))
                        .text("Install"),
                ),
        );
    }

    rect()
        .vertical()
        .width(Size::fill())
        .spacing(14.)
        .child(native_card)
        .child(lip_card)
}

fn render_worlds_tab(
    selected_id: State<Option<String>>,
    mut worlds_list: State<Vec<BedrockWorld>>,
    mut editing_nbt_file: State<Option<BedrockNbtLaunch>>,
    mut status_msg: State<String>,
) -> impl IntoElement {
    let mut card = card_box().child(
        rect()
            .horizontal()
            .width(Size::fill())
            .main_align(Alignment::SpaceBetween)
            .cross_align(Alignment::Center)
            .child(section_title("Bedrock Worlds & NBT Editor"))
            .child(
                rect()
                    .horizontal()
                    .spacing(8.)
                    .child(
                        Button::new()
                            .secondary()
                            .small()
                            .on_press(move |_| {
                                editing_nbt_file.set(Some(BedrockNbtLaunch::Picker));
                            })
                            .child(Icon::new(IconType::CodeSnippet02).size(14.))
                            .text("Open World / NBT"),
                    )
                    .child(
                        Button::new()
                            .primary()
                            .small()
                            .on_press(move |_| {
                                let Some(id) = selected_id.peek().clone() else {
                                    status_msg.set("Select a Bedrock instance first.".into());
                                    return;
                                };
                                spawn_in_window(async move {
                                    let picked = rfd::AsyncFileDialog::new()
                                        .add_filter("Bedrock World", &["mcworld", "zip"])
                                        .pick_file()
                                        .await;
                                    let Some(file) = picked else { return };
                                    let p = file.path().to_path_buf();
                                    let res = off_ui(async move {
                                        let st = state().map_err(|e| e.to_string())?;
                                        st.bedrock
                                            .import_world(&id, &p, None)
                                            .await
                                            .map_err(|e| e.to_string())?;
                                        Ok::<_, String>(
                                            st.bedrock
                                                .list_worlds(&id, None)
                                                .await
                                                .unwrap_or_default(),
                                        )
                                    })
                                    .await;
                                    match res {
                                        Ok(w) => {
                                            invalidate_bedrock_instances().await;
                                            worlds_list.set(w);
                                            status_msg.set("Imported .mcworld.".into());
                                        }
                                        Err(e) => {
                                            status_msg.set(format!("World import error: {e}"))
                                        }
                                    }
                                });
                            })
                            .child(Icon::new(IconType::FolderDownload).size(14.))
                            .text("Import .mcworld"),
                    ),
            ),
    );

    let worlds = worlds_list.read().clone();
    if worlds.is_empty() {
        card = card.child(
            label()
                .text("No Bedrock worlds found in this instance.")
                .font_size(text_size(13.))
                .color(colors::fg_secondary()),
        );
    } else {
        for w in worlds {
            let wp_row = w.path.clone();
            let wname_row = w.level_name.clone();
            let wp_edit = w.path.clone();
            let wname_edit = w.level_name.clone();
            let wp_bak = w.path.clone();
            let wname_bak = w.level_name.clone();
            let mode_str = match w.game_type {
                Some(0) => "Survival",
                Some(1) => "Creative",
                Some(2) => "Adventure",
                _ => "Unknown",
            };
            card = card.child(
                rect()
                    .horizontal()
                    .width(Size::fill())
                    .padding(Gaps::new_symmetric(8., 12.))
                    .corner_radius(rounded(8.))
                    .background(colors::component_bg())
                    .main_align(Alignment::SpaceBetween)
                    .cross_align(Alignment::Center)
                    .cursor(CursorIcon::Pointer)
                    .on_press(move |_| {
                        editing_nbt_file.set(Some(BedrockNbtLaunch::World(
                            wp_row.clone(),
                            wname_row.clone(),
                        )));
                    })
                    .child(
                        rect()
                            .vertical()
                            .spacing(2.)
                            .child(
                                label()
                                    .text(w.level_name.clone())
                                    .font_size(text_size(14.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .color(colors::fg_primary()),
                            )
                            .child(
                                label()
                                    .text(format!(
                                        "{mode_str}  •  Seed: {}  •  Cheats: {}",
                                        w.random_seed
                                            .map(|s| s.to_string())
                                            .unwrap_or_else(|| "?".into()),
                                        if w.cheats_enabled { "On" } else { "Off" }
                                    ))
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
                                    .secondary()
                                    .small()
                                    .on_press(move |e: Event<PressEventData>| {
                                        e.stop_propagation();
                                        editing_nbt_file.set(Some(BedrockNbtLaunch::World(
                                            wp_edit.clone(),
                                            wname_edit.clone(),
                                        )));
                                    })
                                    .child(Icon::new(IconType::Pencil01).size(14.))
                                    .text("Edit NBT"),
                            )
                            .child(
                                Button::new()
                                    .secondary()
                                    .small()
                                    .on_press(move |e: Event<PressEventData>| {
                                        e.stop_propagation();
                                        let p = wp_bak.clone();
                                        let n = wname_bak.clone();
                                        spawn_in_window(async move {
                                            let res = off_ui(async move {
                                                let st = state().map_err(|e| e.to_string())?;
                                                st.bedrock
                                                    .backup_world(&p, &n)
                                                    .await
                                                    .map_err(|e| e.to_string())
                                            })
                                            .await;
                                            match res {
                                                Ok(out) => status_msg.set(format!(
                                                    "Backed up world to {}",
                                                    out.display()
                                                )),
                                                Err(e) => {
                                                    status_msg.set(format!("Backup error: {e}"))
                                                }
                                            }
                                        });
                                    })
                                    .text("Backup .mcworld"),
                            ),
                    ),
            );
        }
    }

    rect()
        .vertical()
        .width(Size::fill())
        .spacing(14.)
        .child(card)
}

#[allow(clippy::too_many_arguments)]
fn render_packs_servers_tab(
    selected_id: State<Option<String>>,
    mut packs_list: State<Vec<BedrockPack>>,
    mut servers_list: State<Vec<BedrockServer>>,
    new_srv_name: State<String>,
    new_srv_addr: State<String>,
    new_srv_port: State<String>,
    mut status_msg: State<String>,
) -> impl IntoElement {
    let mut packs_card = card_box().child(
        rect()
            .horizontal()
            .width(Size::fill())
            .main_align(Alignment::SpaceBetween)
            .cross_align(Alignment::Center)
            .child(section_title("Resource, Behavior & Skin Packs (.mcpack / .mcaddon)"))
            .child(
                Button::new()
                    .primary()
                    .small()
                    .on_press(move |_| {
                        let Some(id) = selected_id.peek().clone() else {
                            status_msg.set("Select a Bedrock instance first.".into());
                            return;
                        };
                        spawn_in_window(async move {
                            let picked = rfd::AsyncFileDialog::new()
                                .add_filter("Bedrock Pack", &["mcpack", "mcaddon", "zip"])
                                .pick_file()
                                .await;
                            let Some(file) = picked else { return };
                            let p = file.path().to_path_buf();
                            let res = off_ui(async move {
                                let st = state().map_err(|e| e.to_string())?;
                                let added = st
                                    .bedrock
                                    .import_pack(&id, &p)
                                    .await
                                    .map_err(|e| e.to_string())?;
                                let all = st.bedrock.list_packs(&id).await.unwrap_or_default();
                                Ok::<_, String>((added.len(), all))
                            })
                            .await;
                            match res {
                                Ok((n, all)) => {
                                    packs_list.set(all);
                                    status_msg.set(format!("Imported {n} pack(s)."));
                                }
                                Err(e) => status_msg.set(format!("Pack import error: {e}")),
                            }
                        });
                    })
                    .child(Icon::new(IconType::Plus).size(14.))
                    .text("Import .mcpack / .mcaddon"),
            ),
    );

    let packs = packs_list.read().clone();
    if packs.is_empty() {
        packs_card = packs_card.child(
            label()
                .text("No resource, behavior, or skin packs installed.")
                .font_size(text_size(13.))
                .color(colors::fg_secondary()),
        );
    } else {
        for p in packs {
            packs_card = packs_card.child(
                rect()
                    .horizontal()
                    .width(Size::fill())
                    .padding(Gaps::new_symmetric(6., 12.))
                    .corner_radius(rounded(8.))
                    .background(colors::component_bg())
                    .main_align(Alignment::SpaceBetween)
                    .child(
                        label()
                            .text(format!("{}  v{}", p.name, p.version))
                            .font_size(text_size(13.))
                            .color(colors::fg_primary()),
                    )
                    .child(
                        label()
                            .text(p.kind.label())
                            .font_size(text_size(12.))
                            .color(colors::fg_secondary()),
                    ),
            );
        }
    }

    let mut srv_card = card_box()
        .child(section_title("External Servers (external_servers.txt)"))
        .child(
            rect()
                .horizontal()
                .spacing(10.)
                .child(
                    TextInput::new(new_srv_name)
                        .placeholder("Server Name")
                        .width(Size::px(180.)),
                )
                .child(
                    TextInput::new(new_srv_addr)
                        .placeholder("play.example.net")
                        .width(Size::px(220.)),
                )
                .child(
                    TextInput::new(new_srv_port)
                        .placeholder("19132")
                        .width(Size::px(90.)),
                )
                .child(
                    Button::new()
                        .primary()
                        .on_press(move |_| {
                            let Some(id) = selected_id.peek().clone() else {
                                status_msg.set("Select a Bedrock instance first.".into());
                                return;
                            };
                            let name = new_srv_name.peek().trim().to_string();
                            let addr = new_srv_addr.peek().trim().to_string();
                            let port = new_srv_port.peek().trim().parse::<u16>().unwrap_or(19132);
                            if name.is_empty() || addr.is_empty() {
                                return;
                            }
                            let mut current = servers_list.peek().clone();
                            current.push(BedrockServer {
                                index: (current.len() + 1) as u32,
                                name,
                                address: addr,
                                port,
                                timestamp: chrono::Utc::now().timestamp(),
                            });
                            spawn_in_window(async move {
                                let saved = current.clone();
                                let res = off_ui(async move {
                                    let st = state().map_err(|e| e.to_string())?;
                                    st.bedrock
                                        .save_servers(&id, None, &saved)
                                        .await
                                        .map_err(|e| e.to_string())
                                })
                                .await;
                                match res {
                                    Ok(()) => {
                                        servers_list.set(current);
                                        status_msg.set("Saved external_servers.txt.".into());
                                    }
                                    Err(e) => status_msg.set(format!("Save server error: {e}")),
                                }
                            });
                        })
                        .child(Icon::new(IconType::Plus).size(14.))
                        .text("Add Server"),
                ),
        );

    for s in servers_list.read().iter() {
        srv_card = srv_card.child(
            label()
                .text(format!("{}. {} — {}:{}", s.index, s.name, s.address, s.port))
                .font_size(text_size(13.))
                .color(colors::fg_primary()),
        );
    }

    rect()
        .vertical()
        .width(Size::fill())
        .spacing(14.)
        .child(packs_card)
        .child(srv_card)
}

#[allow(clippy::too_many_arguments)]
fn render_catalog_tab(
    dispatch: Actions,
    mut selected_id: State<Option<String>>,
    catalog_versions: &[BedrockCatalogVersion],
    catalog_loading: bool,
    catalog_err: Option<String>,
    catalog_search: State<String>,
    mut catalog_filter_idx: State<usize>,
    mut status_msg: State<String>,
) -> impl IntoElement {
    let filter_opts = vec![
        "All (GDK + Legacy UWP)".to_string(),
        "GDK Only (LeviLauncher)".to_string(),
        "Legacy UWP / Appx (BedrockLauncher)".to_string(),
    ];
    let cur_filter = *catalog_filter_idx.read();
    let q = catalog_search.read().to_ascii_lowercase();

    let mut card = card_box()
        .child(section_title(
            "Bedrock Version Catalog (LeviLauncher GDK + BedrockLauncher Legacy UWP/FE3)",
        ))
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
                                status_msg.set("Refreshing GDK & Legacy UWP catalogs...".into());
                                invalidate_bedrock_catalog().await;
                            });
                        })
                        .child(Icon::new(IconType::RefreshCw01).size(15.))
                        .text("Refresh Catalog"),
                )
                .child(
                    Dropdown::new(filter_opts[cur_filter].clone(), filter_opts.clone())
                        .width(Size::px(250.))
                        .height(Size::px(36.))
                        .outlined()
                        .on_select(move |i| catalog_filter_idx.set(i)),
                )
                .child(
                    TextInput::new(catalog_search)
                        .placeholder("Filter version (e.g. 1.21, 1.16, 0.15)...")
                        .width(Size::px(220.)),
                ),
        );

    if catalog_versions.is_empty() {
        let note_text = if catalog_loading {
            "Loading GDK & Legacy UWP catalogs...".to_string()
        } else if let Some(err) = catalog_err {
            format!("Failed to load Bedrock catalogs: {err}")
        } else {
            "No Bedrock catalog versions found.".to_string()
        };
        card = card.child(
            label()
                .text(note_text)
                .font_size(text_size(13.))
                .color(colors::fg_secondary()),
        );
    }

    for v in catalog_versions
        .iter()
        .filter(|v| match cur_filter {
            1 => v.package_type == BedrockPackageType::Gdk,
            2 => v.package_type == BedrockPackageType::Uwp,
            _ => true,
        })
        .filter(|v| q.is_empty() || v.version.to_ascii_lowercase().contains(&q))
        .take(60)
    {
        let entry_install = v.clone();
        let ver_install = v.version.clone();

        card = card.child(
            rect()
                .key(v.picker_key())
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
                                .text(format!("{}  [{}]", v.display_name, v.arch))
                                .font_size(text_size(13.))
                                .color(colors::fg_primary()),
                        )
                        .child(
                            label()
                                .text(format!("{}  •  {}", v.source, v.channel.as_str()))
                                .font_size(text_size(11.))
                                .color(colors::fg_secondary()),
                        ),
                )
                .child(
                    Button::new()
                        .primary()
                        .small()
                        .on_press({
                            let dispatch_dl = dispatch.clone();
                            move |_| {
                                let entry = entry_install.clone();
                                let ver = ver_install.clone();
                                let dispatch_dl = dispatch_dl.clone();
                                spawn_in_window(async move {
                                    status_msg.set(format!(
                                        "Downloading, extracting & configuring Bedrock {ver}..."
                                    ));
                                    let events = dispatch_dl.events();
                                    let progress_id = uuid::Uuid::new_v4();
                                    let title = t("oneclient.bedrock.notify.downloading_title")
                                        .to_string();
                                    events.progress(progress_id, format!("{title}: {ver}"), 0, 100);
                                    let progress_cb = make_bedrock_progress_callback(
                                        events.clone(),
                                        progress_id,
                                        dispatch_dl.clone(),
                                        title,
                                    );
                                    let res = off_ui(async move {
                                        let st = state().map_err(|e| e.to_string())?;
                                        let inst = st
                                            .bedrock
                                            .install_catalog_version_with_progress(
                                                &entry,
                                                None,
                                                Some(progress_cb),
                                            )
                                            .await
                                            .map_err(|e| e.to_string())?;
                                        Ok::<_, String>((
                                            inst.id,
                                            inst.meta.name,
                                            inst.meta.game_version,
                                        ))
                                    })
                                    .await;
                                    invalidate_bedrock_store_session().await;
                                    match res {
                                        Ok((id, inst_name, game_ver)) => {
                                            invalidate_bedrock_instances().await;
                                            selected_id.set(Some(id.clone()));
                                            events.finish_progress(
                                                progress_id,
                                                t("oneclient.bedrock.notify.created_title"),
                                                tf(
                                                    "oneclient.bedrock.notify.created_body",
                                                    &[&inst_name, &game_ver],
                                                ),
                                            );
                                            status_msg.set(format!(
                                                "Installed Bedrock instance '{id}' (ready to launch)."
                                            ));
                                        }
                                        Err(e) => {
                                            events.fail_progress(
                                                progress_id,
                                                t("oneclient.bedrock.notify.create_failed"),
                                                e.clone(),
                                            );
                                            status_msg.set(format!("Install failed: {e}"));
                                        }
                                    }
                                });
                            }
                        })
                        .child(Icon::new(IconType::Download01).size(14.))
                        .text("Install as Instance"),
                ),
        );
    }

    card
}

fn render_doctor_import_tab(
    mut selected_id: State<Option<String>>,
    mut doctor_report: State<Option<DiagnosticReport>>,
    external_roots: State<Vec<oneclient_bedrock::importer::DiscoveredBedrockRoot>>,
    mut status_msg: State<String>,
) -> impl IntoElement {
    let mut doc_card = card_box().child(
        rect()
            .horizontal()
            .width(Size::fill())
            .main_align(Alignment::SpaceBetween)
            .cross_align(Alignment::Center)
            .child(section_title(
                "Bedrock Doctor Diagnostics (Windows GDK/UWP, macOS Wine, Linux mcpelauncher)",
            ))
            .child(
                Button::new()
                    .primary()
                    .on_press(move |_| {
                        spawn_in_window(async move {
                            status_msg.set("Running Bedrock environment diagnostics...".into());
                            let report = off_ui(async {
                                let Ok(st) = state() else {
                                    return DiagnosticReport::default();
                                };
                                st.bedrock.doctor(true).await
                            })
                            .await;
                            status_msg.set(format!(
                                "Doctor finished: {} ok, {} warn, {} fail.",
                                report.ok_count(),
                                report.warn_count(),
                                report.fail_count()
                            ));
                            doctor_report.set(Some(report));
                        });
                    })
                    .child(Icon::new(IconType::CheckCircle).size(15.))
                    .text("Run Doctor"),
            ),
    );

    if let Some(report) = doctor_report.read().clone() {
        for chk in report.checks {
            let (badge, color) = match chk.severity {
                CheckSeverity::Ok => ("OK", colors::success()),
                CheckSeverity::Warn => ("WARN", colors::brand()),
                CheckSeverity::Fail => ("FAIL", colors::danger()),
            };
            doc_card = doc_card.child(
                rect()
                    .vertical()
                    .width(Size::fill())
                    .padding(Gaps::new_symmetric(8., 12.))
                    .corner_radius(rounded(8.))
                    .background(colors::component_bg())
                    .spacing(2.)
                    .child(
                        rect()
                            .horizontal()
                            .main_align(Alignment::SpaceBetween)
                            .child(
                                label()
                                    .text(chk.title)
                                    .font_size(text_size(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .color(colors::fg_primary()),
                            )
                            .child(
                                label()
                                    .text(badge)
                                    .font_size(text_size(12.))
                                    .font_weight(FontWeight::BOLD)
                                    .color(color),
                            ),
                    )
                    .child(
                        label()
                            .text(chk.detail)
                            .font_size(text_size(12.))
                            .color(colors::fg_secondary()),
                    )
                    .maybe_child(chk.fix_hint.map(|hint| {
                        label()
                            .text(format!("Hint: {hint}"))
                            .font_size(text_size(11.))
                            .color(colors::brand())
                            .into_element()
                    })),
            );
        }
    }

    let mut imp_card = card_box().child(section_title(
        "Detected External LeviLauncher / BedrockLauncher / mcpelauncher Installations",
    ));
    let roots = external_roots.read().clone();
    if roots.is_empty() {
        imp_card = imp_card.child(
            label()
                .text("No existing LeviLauncher, BedrockLauncher, or mcpelauncher installations detected.")
                .font_size(text_size(13.))
                .color(colors::fg_secondary()),
        );
    } else {
        for r in roots {
            let root_inspect = r.clone();
            let root_import = r.clone();
            imp_card = imp_card.child(
                rect()
                    .horizontal()
                    .width(Size::fill())
                    .padding(Gaps::new_symmetric(8., 12.))
                    .corner_radius(rounded(8.))
                    .background(colors::component_bg())
                    .main_align(Alignment::SpaceBetween)
                    .cross_align(Alignment::Center)
                    .child(
                        label()
                            .text(format!("{}: {}", r.source.label(), r.path.display()))
                            .font_size(text_size(13.))
                            .color(colors::fg_primary()),
                    )
                    .child(
                        rect()
                            .horizontal()
                            .spacing(8.)
                            .child(
                                Button::new()
                                    .secondary()
                                    .small()
                                    .on_press(move |_| {
                                        let root = root_inspect.clone();
                                        let label = root_inspect.source.label();
                                        spawn_in_window(async move {
                                            let res = off_ui(async move {
                                                let st = state().map_err(|e| e.to_string())?;
                                                st.bedrock
                                                    .inspect_external(&root)
                                                    .await
                                                    .map_err(|e| e.to_string())
                                            })
                                            .await;
                                            match res {
                                                Ok(found) => status_msg.set(format!(
                                                    "Found {} instance(s) in {label}.",
                                                    found.len()
                                                )),
                                                Err(e) => {
                                                    status_msg.set(format!("Inspect failed: {e}"))
                                                }
                                            }
                                        });
                                    })
                                    .text("Inspect"),
                            )
                            .child(
                                Button::new()
                                    .primary()
                                    .small()
                                    .on_press(move |_| {
                                        let root = root_import.clone();
                                        let label = root_import.source.label();
                                        spawn_in_window(async move {
                                            status_msg.set(format!(
                                                "Importing instances & saves from {label}..."
                                            ));
                                            let res = off_ui(async move {
                                                let st = state().map_err(|e| e.to_string())?;
                                                let added = st
                                                    .bedrock
                                                    .import_external_root(&root)
                                                    .await
                                                    .map_err(|e| e.to_string())?;
                                                Ok::<_, String>((
                                                    added.len(),
                                                    added.into_iter().next().map(|i| i.id),
                                                ))
                                            })
                                            .await;
                                            match res {
                                                Ok((n, first_id)) => {
                                                    invalidate_bedrock_instances().await;
                                                    if let Some(first) = first_id {
                                                        selected_id.set(Some(first));
                                                    }
                                                    status_msg.set(format!(
                                                        "Imported {n} instance(s) from {label}."
                                                    ));
                                                }
                                                Err(e) => {
                                                    status_msg.set(format!("Import failed: {e}"))
                                                }
                                            }
                                        });
                                    })
                                    .child(Icon::new(IconType::FolderDownload).size(14.))
                                    .text("Import All"),
                            ),
                    ),
            );
        }
    }

    rect()
        .vertical()
        .width(Size::fill())
        .spacing(14.)
        .child(doc_card)
        .child(imp_card)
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
