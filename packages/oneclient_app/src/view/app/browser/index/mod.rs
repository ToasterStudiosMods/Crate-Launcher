use std::time::Duration;

use freya::animation::{
    AnimNum, Ease, Function, OnChange, OnCreation, use_animation_with_dependencies,
};
use freya::prelude::*;
use freya::router::RouterContext;
use oneclient_common::domain::GameLoader;
use oneclient_common::parse_mc_version;
use oneclient_common::search::normalize_query;
use oneclient_content::packages::types::ProjectSummary;
use oneclient_content::packages::types::{SearchSide, SearchSort};
use oneclient_content::packages::{ContentType, ProviderId};
use oneclient_core::VersionMetadata;
use oneclient_core::clusters::Cluster;
use oneclient_core::settings::ViewLayout;

use crate::components::{
    Dropdown, Icon, IconType, ScrollArea, ScrollAreaCtx, Segment, SegmentedControl, TabBar,
    TabItem, TextInput,
};
use crate::hooks::use_cluster;
use crate::hooks::{
    BROWSE_PAGE_SIZE, BrowserUiState, bundle_overrides_map, bundles_with_status_items,
    category_list, cluster_content_items, content_type_for_slug, pick_version_metadata,
    query_error, search_page, search_pending, settled_or_loading, use_browser_compat,
    use_browser_state_store, use_browser_type, use_bundle_overrides, use_bundles_with_status,
    use_cluster_content, use_clusters, use_debounced, use_package_categories, use_package_search,
    use_versions, use_view_state, versions_metadata,
};
use crate::i18n::{t, tf};
use crate::routes::Route;
use crate::theme::{colors, rounded, text_size};
use crate::ui::grid_columns_for_width;
use crate::view::app::cluster::supports_datapacks;
use crate::view::app::clusters::ClusterPickerButton;

use super::{
    EnableButton, EnableVariant, InstallSource, Installed, ModpackVersionPrompt, PackageBanner,
    Thumbnail, WorldInstallPrompt, installed_map, minecraft_choices, preferred_version,
};
use crate::utils::abbreviate_number;

mod cards;
mod override_modal;
mod sidebar;
mod skeletons;
use cards::{empty_state, grid_row, list_row};
use override_modal::OverrideButton;
pub(super) use override_modal::summary as override_summary;
use sidebar::CategorySidebar;
use skeletons::{SkeletonListRow, skeleton_grid_row};

const SCROLLBAR_GUTTER: f32 = 18.;
const CATEGORY_SIDEBAR_W: f32 = 196.;
const PROVIDER_LABELS_W: f32 = 900.;
const WIDE_SEARCH_W: f32 = 780.;
const SEARCH_W: f32 = 260.;
const SEARCH_COMPACT_W: f32 = 170.;
const CARD_H: f32 = 226.;
const BANNER_H: f32 = 74.;
const CARD_ICON: f32 = 46.;
/// How far the package icon drops past the banner into the card body
const CARD_ICON_OVERHANG: f32 = 14.;
const MAX_CARD_W: f32 = 300.;
const LIST_ROW_H: f32 = 78.;
const GRID_SPACING: f32 = 16.;
const LIST_SPACING: f32 = 8.;
const SEARCH_DEBOUNCE_MS: u64 = 250;
const LOAD_MORE_THRESHOLD_PX: f32 = 450.;

fn merge_search_page(
    existing: &mut Vec<ProjectSummary>,
    incoming: Vec<ProjectSummary>,
    page: usize,
    total: usize,
) -> bool {
    if page == 0 {
        existing.clear();
    }
    let incoming_len = incoming.len();
    let mut added = 0usize;
    for item in incoming {
        if !existing
            .iter()
            .any(|prev| prev.provider == item.provider && prev.id == item.id)
        {
            existing.push(item);
            added += 1;
        }
    }
    incoming_len == 0
        || (page > 0 && added == 0)
        || existing.len() >= total
        || (page + 1) * BROWSE_PAGE_SIZE >= total
}

fn sorts() -> [(SearchSort, &'static str); 4] {
    [
        (
            SearchSort::Relevance,
            t("oneclient.browser.index.sort.relevance"),
        ),
        (
            SearchSort::Downloads,
            t("oneclient.browser.index.sort.downloads"),
        ),
        (SearchSort::Newest, t("oneclient.browser.index.sort.newest")),
        (
            SearchSort::Updated,
            t("oneclient.browser.index.sort.updated"),
        ),
    ]
}

fn loaders() -> [(Option<GameLoader>, &'static str); 4] {
    [
        (None, t("oneclient.browser.index.loader.any")),
        (Some(GameLoader::Fabric), "Fabric"),
        (Some(GameLoader::Forge), "Forge"),
        (Some(GameLoader::NeoForge), "NeoForge"),
    ]
}

fn sides() -> [(Option<SearchSide>, &'static str); 3] {
    [
        (None, t("oneclient.browser.index.side.any")),
        (
            Some(SearchSide::Client),
            t("oneclient.browser.index.side.client"),
        ),
        (
            Some(SearchSide::Server),
            t("oneclient.browser.index.side.server"),
        ),
    ]
}

fn browse_types() -> [(&'static str, &'static str); 5] {
    [
        ("mod", t("oneclient.browser.index.type.mods")),
        ("texture", t("oneclient.browser.index.type.textures")),
        ("shader", t("oneclient.browser.index.type.shaders")),
        ("datapack", t("oneclient.browser.index.type.datapacks")),
        ("modpack", t("oneclient.browser.index.type.modpacks")),
    ]
}

const DATAPACK_SLUG: &str = "datapack";
const TEXTURE_SLUG: &str = "texture";
const LOADER_SLUGS: [&str; 2] = ["mod", "shader"];

pub(crate) fn browsable_type(package_type: &str, cluster: &Cluster) -> String {
    if cluster.lacks_mod_loader() {
        let unsupported = LOADER_SLUGS.contains(&package_type)
            || (package_type == DATAPACK_SLUG && !supports_datapacks(&cluster.mc_version));
        return if unsupported {
            TEXTURE_SLUG
        } else {
            package_type
        }
        .to_string();
    }
    if package_type == DATAPACK_SLUG && !supports_datapacks(&cluster.mc_version) {
        browse_types()[0].0.to_string()
    } else {
        package_type.to_string()
    }
}

fn type_title(package_type: &str) -> &'static str {
    browse_types()
        .iter()
        .find(|(slug, _)| *slug == package_type)
        .map_or(t("oneclient.browser.index.type.mods"), |(_, title)| *title)
}

pub(super) fn state_key(cluster_id: i64, package_type: &str, pick_cluster: bool) -> String {
    if pick_cluster && content_type_for_slug(package_type) == ContentType::Modpack {
        package_type.to_string()
    } else {
        format!("{cluster_id}:{package_type}")
    }
}

pub(crate) fn encode_package_id(provider: ProviderId, id: &str) -> String {
    format!("{}:{}", provider as u8, id)
}

#[derive(PartialEq)]
pub struct Browser {
    pub cluster_id: i64,
    pub package_type: String,
    /// Entered from the navbar so the cluster to install into is picked here
    pub pick_cluster: bool,
}

impl Component for Browser {
    fn render(&self) -> impl IntoElement {
        let mut last_type = use_browser_type();
        use_side_effect_with_deps(&self.package_type, move |package_type| {
            last_type.set_if_modified(package_type.clone());
        });

        let redirect = use_cluster(self.cluster_id)
            .filter(Cluster::lacks_mod_loader)
            .map(|c| browsable_type(&self.package_type, &c))
            .filter(|package_type| *package_type != self.package_type)
            .map(|package_type| Route::Browser {
                cluster_id: self.cluster_id,
                package_type,
                pick_cluster: self.pick_cluster,
            });
        use_side_effect_with_deps(&redirect, move |redirect: &Option<Route>| {
            if let Some(route) = redirect.clone() {
                let _ = RouterContext::get().replace(route);
            }
        });

        BrowserBody {
            cluster_id: self.cluster_id,
            package_type: self.package_type.clone(),
            pick_cluster: self.pick_cluster,
            key: DiffKey::None,
        }
        .key((
            self.cluster_id,
            self.package_type.as_str(),
            self.pick_cluster,
        ))
    }
}

#[derive(PartialEq)]
struct BrowserBody {
    cluster_id: i64,
    package_type: String,
    pick_cluster: bool,
    key: DiffKey,
}

impl KeyExt for BrowserBody {
    fn key_mut(&mut self) -> &mut DiffKey {
        &mut self.key
    }
}

impl Component for BrowserBody {
    fn render(&self) -> impl IntoElement {
        let cluster_id = self.cluster_id;
        let package_type = self.package_type.clone();
        let content_type = content_type_for_slug(&package_type);
        let cluster_modpacks = content_type == ContentType::Modpack && !self.pick_cluster;

        let store = use_browser_state_store();
        let state_key = state_key(cluster_id, &package_type, self.pick_cluster);
        let saved = store.peek().get(&state_key).cloned().unwrap_or_default();

        let query = use_state(|| saved.query.clone());
        let mut provider = use_state(|| saved.provider);
        let view_mode = use_view_state(&format!("browser.{package_type}")).layout;
        let compatible_only = use_browser_compat();
        let selected_categories = use_state(|| saved.categories.clone());
        let sort = use_state(|| saved.sort);
        let loader = use_state(|| saved.loader);
        let side = use_state(|| saved.side);
        let search_override = use_state(|| saved.search_override.clone());
        let page = use_state(|| saved.page);
        let mut loaded_items = use_state(|| saved.items.clone());
        let mut loaded_total = use_state(|| saved.total);
        let mut exhausted = use_state(|| saved.exhausted);
        let mut scroll_reset = use_state(|| 0u64);

        {
            let mut store = store;
            let key = state_key.clone();
            use_side_effect(move || {
                let snapshot = BrowserUiState {
                    query: query.read().clone(),
                    provider: *provider.read(),
                    categories: selected_categories.read().clone(),
                    sort: *sort.read(),
                    loader: *loader.read(),
                    side: *side.read(),
                    search_override: search_override.read().clone(),
                    page: *page.read(),
                    items: loaded_items.read().clone(),
                    total: *loaded_total.read(),
                    exhausted: *exhausted.read(),
                };
                store.write().insert(key.clone(), snapshot);
            });
        }

        // Debounce the search query so typing doesn't fire a request per keystroke
        let debounced_query = use_debounced(
            query.read().clone(),
            Duration::from_millis(SEARCH_DEBOUNCE_MS),
        );

        let cluster = use_cluster(cluster_id);
        let compat = *compatible_only.read();
        let cats = selected_categories.read().clone();

        let targets_cluster = content_type != ContentType::Modpack;
        let overridden = search_override.read().clone().filter(|_| targets_cluster);
        let compat_cluster = cluster
            .as_ref()
            .filter(|_| compat && (targets_cluster || cluster_modpacks) && overridden.is_none());
        let game_versions = match &overridden {
            Some(o) => o.version.clone().into_iter().collect(),
            None => compat_cluster
                .map(|c| vec![c.mc_version.clone()])
                .unwrap_or_default(),
        };
        let loader_fixed = overridden.is_some()
            || compat_cluster.is_some_and(|c| {
                content_type == ContentType::Mod || (cluster_modpacks && c.mc_loader.is_modded())
            });
        let loader_filterable =
            matches!(content_type, ContentType::Mod | ContentType::Modpack) && !loader_fixed;
        let picked_loader = (*loader.read()).filter(|_| loader_filterable);
        let loaders = match (&overridden, compat_cluster) {
            (Some(o), _) => o
                .loader
                .filter(|_| content_type == ContentType::Mod)
                .into_iter()
                .collect(),
            (None, Some(c)) if loader_fixed => vec![c.mc_loader],
            _ => picked_loader.into_iter().collect(),
        };
        let curseforge_blocked = loader_fixed && loaders.contains(&GameLoader::Ornithe);
        if curseforge_blocked && *provider.peek() == ProviderId::CurseForge {
            provider.set(ProviderId::Modrinth);
        }
        let provider_id = *provider.read();
        let side_filterable =
            content_type == ContentType::Mod && provider_id == ProviderId::Modrinth;
        let picked_side = (*side.read()).filter(|_| side_filterable);

        let mut page_state = page;
        // Normalised like the search key so a query differing only by a space does not reset the page
        let sort_by = *sort.read();
        let signature = format!(
            "{provider_id:?}|{}|{compat}|{}|{sort_by:?}|{picked_loader:?}|{picked_side:?}|{overridden:?}",
            normalize_query(&debounced_query.read()).to_lowercase(),
            cats.join(",")
        );
        let mut last_signature = use_state(|| signature.clone());
        let mut merged_key =
            use_state(|| (!saved.items.is_empty()).then(|| (signature.clone(), saved.page)));
        if *last_signature.peek() != signature {
            last_signature.set(signature.clone());
            if *page_state.peek() != 0 {
                page_state.set(0);
            }
            loaded_items.set(Vec::new());
            loaded_total.set(0);
            exhausted.set(false);
            merged_key.set(None);
            let next_reset = *scroll_reset.peek() + 1;
            scroll_reset.set(next_reset);
        }

        let search = use_package_search(
            provider_id,
            content_type,
            debounced_query.read().clone(),
            game_versions,
            loaders,
            cats.clone(),
            sort_by,
            picked_side,
            *page.read(),
        );
        let categories_query = use_package_categories(provider_id, content_type);
        let all_categories = category_list(&categories_query);

        let installed = installed_map(
            cluster_content_items(&use_cluster_content(cluster_id, content_type)),
            &bundles_with_status_items(&use_bundles_with_status(cluster_id)),
            &bundle_overrides_map(&use_bundle_overrides(cluster_id)),
        );
        let installed = if matches!(content_type, ContentType::DataPack | ContentType::Modpack) {
            Default::default()
        } else {
            installed
        };

        let current_page = *page.read();
        let pending = search_pending(&search);
        let search_err = query_error(&search);
        let merge_target = (signature.clone(), current_page);
        if let Some(result) = search_page(&search)
            && merged_key.peek().as_ref() != Some(&merge_target)
        {
            let mut items = loaded_items.peek().clone();
            let is_done = merge_search_page(&mut items, result.items, current_page, result.total);
            loaded_items.set(items);
            loaded_total.set(result.total);
            exhausted.set(is_done);
            merged_key.set(Some(merge_target.clone()));
        }

        let packages = loaded_items.read().clone();
        let total = *loaded_total.read();
        let is_exhausted = *exhausted.read();
        let merged_current = merged_key.read().as_ref() == Some(&merge_target);
        let loading_initial = packages.is_empty() && pending;
        let loading_more = !packages.is_empty() && pending;
        let has_more =
            !packages.is_empty() && !is_exhausted && (total == 0 || packages.len() < total);
        let can_load_more = has_more && !pending && search_err.is_none() && merged_current;

        let mode = *view_mode.read();

        let mut grid_width = use_state(|| 0f32);
        let controls_width = use_state(|| 0f32);
        let cols = grid_columns_for_width(
            (*grid_width.read() - SCROLLBAR_GUTTER).max(0.),
            MAX_CARD_W,
            GRID_SPACING,
        );
        let loaded_height = match mode {
            ViewLayout::Grid => packages.len().div_ceil(cols) as f32 * (CARD_H + GRID_SPACING),
            ViewLayout::List => packages.len() as f32 * (LIST_ROW_H + LIST_SPACING),
        };

        let fade_dep = (*scroll_reset.read(), loading_initial, mode);
        let fade = use_animation_with_dependencies(&fade_dep, |conf, _| {
            conf.on_creation(OnCreation::Run);
            conf.on_change(OnChange::Rerun);
            AnimNum::new(0., 1.)
                .time(240)
                .ease(Ease::Out)
                .function(Function::Cubic)
        });
        let fade_opacity = fade.read().value();

        let mut page_next = page;
        let sa = ScrollArea::new()
            .reset_key(*scroll_reset.read())
            .padding(Gaps::new(0., SCROLLBAR_GUTTER, 0., 0.))
            .on_ctx(move |ctx: ScrollAreaCtx| {
                if can_load_more
                    && ctx.viewport_h > 0.
                    && (-ctx.corrected_y + ctx.viewport_h) >= loaded_height - LOAD_MORE_THRESHOLD_PX
                    && *page_next.peek() == current_page
                {
                    page_next.set(current_page + 1);
                }
            });

        let pkg = package_type.clone();
        let ovr = overridden.clone();
        let results = if !packages.is_empty() {
            match mode {
                ViewLayout::Grid => {
                    let rows: Vec<Vec<ProjectSummary>> =
                        packages.chunks(cols).map(|c| c.to_vec()).collect();
                    let skeleton_start = rows.len();
                    let total_rows = rows.len() + usize::from(loading_more);

                    sa.lazy(total_rows, CARD_H, GRID_SPACING, move |i| {
                        if i >= skeleton_start {
                            skeleton_grid_row(cols).into_element()
                        } else {
                            grid_row(
                                rows[i].clone(),
                                cluster_id,
                                &pkg,
                                &installed,
                                cols,
                                cluster_modpacks,
                                ovr.clone(),
                            )
                            .into_element()
                        }
                    })
                }
                ViewLayout::List => {
                    let skeleton_start = packages.len();
                    let total_rows = packages.len() + if loading_more { 2 } else { 0 };
                    let list_packages = packages.clone();

                    sa.lazy(total_rows, LIST_ROW_H, LIST_SPACING, move |i| {
                        if i >= skeleton_start {
                            SkeletonListRow.into_element()
                        } else {
                            list_row(
                                list_packages[i].clone(),
                                cluster_id,
                                &pkg,
                                &installed,
                                cluster_modpacks,
                                ovr.clone(),
                            )
                            .into_element()
                        }
                    })
                }
            }
        } else if loading_initial {
            match mode {
                ViewLayout::Grid => {
                    let rows = BROWSE_PAGE_SIZE.div_ceil(cols);
                    sa.lazy(rows, CARD_H, GRID_SPACING, move |_| {
                        skeleton_grid_row(cols).into_element()
                    })
                }
                ViewLayout::List => sa.lazy(BROWSE_PAGE_SIZE, LIST_ROW_H, LIST_SPACING, |_| {
                    SkeletonListRow.into_element()
                }),
            }
        } else {
            sa.children([empty_state().into_element()])
        }
        .into_element();

        rect()
            .vertical()
            .width(Size::fill())
            .height(Size::fill())
            .overflow(Overflow::Clip)
            .padding(Gaps::new(0., 40., 40., 40.))
            .spacing(18.)
            .child(header(
                &package_type,
                cluster
                    .as_ref()
                    .filter(|_| targets_cluster || cluster_modpacks)
                    .map(|c| {
                        let verb = if cluster_modpacks {
                            t("oneclient.browser.index.target.adding")
                        } else {
                            t("oneclient.browser.index.target.installing")
                        };
                        (verb, c.name.clone())
                    }),
                self.pick_cluster.then(|| ClusterPicker {
                    cluster_id,
                    package_type: package_type.clone(),
                    disabled: !targets_cluster,
                }),
                targets_cluster.then(|| OverrideButton {
                    content_type,
                    search_override,
                    cluster: cluster
                        .as_ref()
                        .map(|c| (c.mc_loader, c.mc_version.clone())),
                }),
                provider,
                curseforge_blocked,
                query,
                controls_width,
            ))
            .child(TypePicker {
                cluster_id,
                package_type: package_type.clone(),
                pick_cluster: self.pick_cluster,
            })
            .child(
                rect()
                    .horizontal()
                    .width(Size::fill())
                    .height(Size::flex(1.0))
                    .spacing(24.)
                    .child(
                        rect()
                            .vertical()
                            .width(Size::px(CATEGORY_SIDEBAR_W))
                            .height(Size::fill())
                            .maybe(!all_categories.is_empty(), |el| {
                                el.child(CategorySidebar {
                                    categories: all_categories,
                                    selected: selected_categories,
                                })
                            }),
                    )
                    .child(
                        rect()
                            .vertical()
                            .content(Content::Flex)
                            .width(Size::flex(1.0))
                            .height(Size::fill())
                            .spacing(12.)
                            .child(results_toolbar(
                                packages.len(),
                                total,
                                loading_initial,
                                sort,
                                loader_filterable.then_some(loader),
                                side_filterable.then_some(side),
                                view_mode,
                            ))
                            .child(
                                rect()
                                    .width(Size::fill())
                                    .height(Size::flex(1.0))
                                    .child(results)
                                    .opacity(fade_opacity)
                                    .on_sized(move |event: Event<SizedEventData>| {
                                        let w = event.data().area.width();
                                        if (w - *grid_width.peek()).abs() > 0.5 {
                                            *grid_width.write() = w;
                                        }
                                    }),
                            ),
                    ),
            )
    }

    fn render_key(&self) -> DiffKey {
        self.key.clone().or(self.default_key())
    }
}

#[allow(clippy::too_many_arguments)]
fn header(
    package_type: &str,
    target: Option<(&'static str, String)>,
    picker: Option<ClusterPicker>,
    override_button: Option<OverrideButton>,
    provider: State<ProviderId>,
    curseforge_blocked: bool,
    query: State<String>,
    mut header_width: State<f32>,
) -> impl IntoElement {
    let measured = *header_width.read();
    let show_provider_labels = measured == 0. || measured >= PROVIDER_LABELS_W;
    let search_width = if measured == 0. || measured >= WIDE_SEARCH_W {
        SEARCH_W
    } else {
        SEARCH_COMPACT_W
    };

    rect()
        .horizontal()
        .width(Size::fill())
        .cross_align(Alignment::End)
        .spacing(12.)
        .content(Content::Flex)
        .on_sized(move |event: Event<SizedEventData>| {
            let w = event.data().area.width();
            if (w - *header_width.peek()).abs() > 0.5 {
                *header_width.write() = w;
            }
        })
        .child(
            rect()
                .vertical()
                .spacing(10.)
                .child(
                    label()
                        .text(tf(
                            "oneclient.browser.index.title",
                            &[&type_title(package_type)],
                        ))
                        .font_size(text_size(32.))
                        .font_weight(FontWeight::BOLD)
                        .color(colors::fg_primary()),
                )
                .child(
                    rect()
                        .horizontal()
                        .cross_align(Alignment::End)
                        .spacing(8.)
                        .maybe_child(match picker {
                            Some(picker) => Some(picker.into_element()),
                            // Without the picker the cluster is fixed so the same pill is read-only
                            None => {
                                target.map(|(verb, name)| target_pill(verb, &name).into_element())
                            }
                        })
                        .maybe_child(override_button),
                ),
        )
        .child(rect().width(Size::flex(1.0)))
        .child(
            SegmentedControl::new(provider)
                .no_tint()
                .segments(ProviderId::REMOTE_PROVIDERS.iter().map(move |provider| {
                    let mut segment = Segment::new(*provider).icon(IconType::from(*provider));
                    if curseforge_blocked && *provider == ProviderId::CurseForge {
                        segment = segment
                            .disabled(true)
                            .tooltip(t("oneclient.browser.index.curseforge_blocked"));
                    }
                    if show_provider_labels {
                        segment.label(provider.to_string())
                    } else {
                        segment
                    }
                }))
                .into_element(),
        )
        .child(
            TextInput::new(query)
                .width(Size::px(search_width))
                .placeholder(t("oneclient.browser.index.search"))
                .leading(
                    Icon::new(IconType::SearchMd)
                        .size(14.)
                        .color(colors::fg_secondary())
                        .into_element(),
                ),
        )
}

/// Reads like the cluster dropdown next to it so a fixed target doesn't look like a missing control
fn target_pill(verb: &'static str, name: &str) -> impl IntoElement {
    rect()
        .horizontal()
        .cross_align(Alignment::Center)
        .height(Size::px(30.))
        .spacing(6.)
        .padding(Gaps::new_symmetric(0., 10.))
        .corner_radius(rounded(6.))
        .background(colors::ghost_overlay())
        .child(
            label()
                .text(verb)
                .font_size(text_size(12.))
                .color(colors::fg_secondary()),
        )
        .child(
            label()
                .text(name.to_string())
                .font_size(text_size(12.))
                .max_lines(1)
                .color(colors::fg_primary()),
        )
}

fn results_toolbar(
    loaded: usize,
    total: usize,
    loading_initial: bool,
    sort: State<SearchSort>,
    loader: Option<State<Option<GameLoader>>>,
    side: Option<State<Option<SearchSide>>>,
    view_mode: State<ViewLayout>,
) -> impl IntoElement {
    let summary = if !loading_initial && total > 0 {
        tf(
            "oneclient.browser.index.summary",
            &[
                &abbreviate_number(loaded as u64),
                &abbreviate_number(total as u64),
            ],
        )
    } else {
        String::new()
    };

    rect()
        .horizontal()
        .width(Size::fill())
        .cross_align(Alignment::Center)
        .spacing(8.)
        .content(Content::Flex)
        .child(
            label()
                .text(summary)
                .font_size(text_size(12.))
                .color(colors::fg_primary().with_a(140)),
        )
        .child(rect().width(Size::flex(1.0)))
        .maybe_child(side.map(|side| SidePicker { side }))
        .maybe_child(loader.map(|loader| LoaderPicker { loader }))
        .child(SortPicker { sort })
        .child(
            SegmentedControl::new(view_mode)
                .equal_width(30.)
                .icon_size(15.)
                .segment(Segment::new(ViewLayout::Grid).icon(IconType::DotsGrid))
                .segment(Segment::new(ViewLayout::List).icon(IconType::LayoutTop)),
        )
}

#[derive(PartialEq)]
struct SortPicker {
    sort: State<SearchSort>,
}

impl Component for SortPicker {
    fn render(&self) -> impl IntoElement {
        let mut sort = self.sort;
        let current = *sort.read();

        let labels: Vec<String> = sorts().iter().map(|(_, l)| (*l).to_string()).collect();
        let selected = sorts()
            .iter()
            .find(|(s, _)| *s == current)
            .map_or(t("oneclient.browser.index.sort.relevance"), |(_, l)| *l);

        Dropdown::new(selected, labels)
            .width(Size::px(132.))
            .height(Size::px(30.))
            .leading(
                Icon::new(IconType::Sliders04)
                    .size(13.)
                    .color(colors::fg_secondary()),
            )
            .on_select(move |idx: usize| {
                if let Some((picked, _)) = sorts().get(idx) {
                    sort.set(*picked);
                }
            })
    }
}

#[derive(PartialEq)]
struct LoaderPicker {
    loader: State<Option<GameLoader>>,
}

impl Component for LoaderPicker {
    fn render(&self) -> impl IntoElement {
        let mut loader = self.loader;
        let current = *loader.read();

        let labels: Vec<String> = loaders().iter().map(|(_, l)| (*l).to_string()).collect();
        let selected = loaders()
            .iter()
            .find(|(l, _)| *l == current)
            .map_or(t("oneclient.browser.index.loader.any"), |(_, l)| *l);

        Dropdown::new(selected, labels)
            .width(Size::px(132.))
            .height(Size::px(30.))
            .on_select(move |idx: usize| {
                if let Some((picked, _)) = loaders().get(idx) {
                    loader.set(*picked);
                }
            })
    }
}

#[derive(PartialEq)]
struct SidePicker {
    side: State<Option<SearchSide>>,
}

impl Component for SidePicker {
    fn render(&self) -> impl IntoElement {
        let mut side = self.side;
        let current = *side.read();

        let labels: Vec<String> = sides().iter().map(|(_, l)| (*l).to_string()).collect();
        let selected = sides()
            .iter()
            .find(|(s, _)| *s == current)
            .map_or(t("oneclient.browser.index.side.any"), |(_, l)| *l);

        Dropdown::new(selected, labels)
            .width(Size::px(132.))
            .height(Size::px(30.))
            .tooltip(t("oneclient.browser.index.side.tooltip"))
            .on_select(move |idx: usize| {
                if let Some((picked, _)) = sides().get(idx) {
                    side.set(*picked);
                }
            })
    }
}

/// Falls back to the bare version while the manifest hasn't arrived or doesn't cover it
fn version_name(metadata: &[VersionMetadata], cluster: &Cluster) -> String {
    if cluster.user_created {
        return format!("{} {}", cluster.mc_version, cluster.mc_loader);
    }
    parse_mc_version(&cluster.mc_version)
        .and_then(|parsed| {
            pick_version_metadata(
                metadata,
                parsed.major,
                parsed.key(),
                Some(cluster.mc_loader),
            )
        })
        .map(|m| m.name)
        .unwrap_or_else(|| cluster.mc_version.clone())
}

#[derive(PartialEq)]
struct TypePicker {
    cluster_id: i64,
    package_type: String,
    pick_cluster: bool,
}

impl Component for TypePicker {
    fn render(&self) -> impl IntoElement {
        let cluster_id = self.cluster_id;
        let pick_cluster = self.pick_cluster;
        let current = self.package_type.as_str();
        let cluster = use_cluster(cluster_id);
        let datapacks = cluster
            .as_ref()
            .is_none_or(|c| supports_datapacks(&c.mc_version));
        let mod_loader = cluster.as_ref().is_none_or(|c| !c.lacks_mod_loader());

        let tabs = browse_types()
            .into_iter()
            .filter(|(slug, _)| datapacks || *slug != DATAPACK_SLUG)
            .filter(|(slug, _)| mod_loader || !LOADER_SLUGS.contains(slug))
            .map(|(slug, title)| {
                let active = slug == current;
                let tab = TabItem::new(title, active);
                if active {
                    return tab;
                }
                let route = Route::Browser {
                    cluster_id,
                    package_type: slug.to_string(),
                    pick_cluster,
                };
                tab.on_press(move |_| {
                    let _ = RouterContext::get().push(route.clone());
                })
            });

        rect()
            .horizontal()
            .width(Size::fill())
            .height(Size::px(38.))
            .cross_align(Alignment::Center)
            .border(
                Border::new()
                    .fill(colors::component_border())
                    .width(BorderWidth {
                        top: 0.,
                        right: 0.,
                        bottom: 1.,
                        left: 0.,
                    }),
            )
            .child(
                TabBar::new()
                    .width(Size::auto())
                    .height(Size::fill())
                    .spacing(22.)
                    .font_size(text_size(13.))
                    .tabs(tabs),
            )
    }
}

/// The choice lives in the route so back and forward keep the cluster being browsed
#[derive(PartialEq)]
struct ClusterPicker {
    cluster_id: i64,
    package_type: String,
    disabled: bool,
}

impl Component for ClusterPicker {
    fn render(&self) -> impl IntoElement {
        let clusters = settled_or_loading(&use_clusters()).unwrap_or_default();
        let metadata = versions_metadata(&use_versions()).unwrap_or_default();
        let selected = clusters
            .iter()
            .find(|c| c.id == self.cluster_id)
            .map(|c| format!("{} · {}", c.name, version_name(&metadata, c)))
            .unwrap_or_else(|| t("oneclient.browser.index.select_version").to_string());

        let package_type = self.package_type.clone();
        let from_key = state_key(self.cluster_id, &package_type, true);
        let mut store = use_browser_state_store();

        rect()
            .margin(Gaps::new(4., 0., 0., 0.))
            .child(ClusterPickerButton {
                label: selected,
                selected: Some(self.cluster_id),
                only: None,
                width: Size::px(240.),
                height: 28.,
                disabled: self.disabled,
                on_pick: (move |cluster: Cluster| {
                    let to_type = browsable_type(&package_type, &cluster);
                    let carried = (to_type == package_type)
                        .then(|| store.peek().get(&from_key).cloned())
                        .flatten();
                    if let Some(saved) = carried {
                        store.write().insert(
                            state_key(cluster.id, &to_type, true),
                            BrowserUiState {
                                page: 0,
                                items: Vec::new(),
                                total: 0,
                                exhausted: false,
                                ..saved
                            },
                        );
                    }
                    let _ = RouterContext::get().replace(Route::Browser {
                        cluster_id: cluster.id,
                        package_type: to_type,
                        pick_cluster: true,
                    });
                })
                .into(),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_summary(provider: ProviderId, id: &str) -> ProjectSummary {
        let now = chrono::Utc::now();
        ProjectSummary {
            id: id.to_string(),
            slug: id.to_string(),
            provider,
            content_type: ContentType::Mod,
            name: id.to_string(),
            summary: String::new(),
            author: "author".to_string(),
            icon_url: None,
            banner_url: None,
            downloads: 0,
            created: now,
            updated: now,
            loaders: Vec::new(),
            game_versions: Vec::new(),
        }
    }

    #[test]
    fn merge_search_page_appends_deduped_items_and_detects_exhaustion() {
        let mut items = vec![sample_summary(ProviderId::Modrinth, "stale")];
        let total = BROWSE_PAGE_SIZE + 5;

        let done_p0 = merge_search_page(
            &mut items,
            vec![
                sample_summary(ProviderId::Modrinth, "a"),
                sample_summary(ProviderId::Modrinth, "b"),
            ],
            0,
            total,
        );
        assert!(!done_p0);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, "a");

        // Overlapping duplicate item should not be appended twice
        let done_p1 = merge_search_page(
            &mut items,
            vec![
                sample_summary(ProviderId::Modrinth, "b"),
                sample_summary(ProviderId::Modrinth, "c"),
                sample_summary(ProviderId::CurseForge, "b"),
            ],
            1,
            total,
        );
        assert!(done_p1);
        let ids: Vec<(&str, ProviderId)> = items
            .iter()
            .map(|p| (p.id.as_str(), p.provider))
            .collect();
        assert_eq!(
            ids,
            vec![
                ("a", ProviderId::Modrinth),
                ("b", ProviderId::Modrinth),
                ("c", ProviderId::Modrinth),
                ("b", ProviderId::CurseForge),
            ]
        );

        // Empty page or no newly added items also signals exhaustion
        let mut more = vec![sample_summary(ProviderId::Modrinth, "only")];
        assert!(merge_search_page(
            &mut more,
            vec![sample_summary(ProviderId::Modrinth, "only")],
            1,
            total * 10
        ));
    }
}
