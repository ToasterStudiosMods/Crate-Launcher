use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use freya::prelude::*;
use oneclient_bedrock::{
    AnvilDimension, NamedTargetEntry, NbtDocument, NbtPathSegment, NbtTag, NbtValue, WorldEdition,
    WorldNbtSession, WorldNbtTarget, WorldSearchHit, format_snbt, parse_snbt,
};

use crate::components::{
    Button, Dropdown, Icon, IconType, LocalImage, OVERLAY_BASE_LEVEL, OverlayPopup, ScrollArea,
    TextInput, toggle_controlled,
};
use crate::hooks::use_dispatch;
use crate::i18n::{t, tf};
use crate::theme::{colors, rounded, text_size};
use crate::ui::border_all_color;

const TREE_ROW_HEIGHT: f32 = 30.;
const TREE_ROW_SPACING: f32 = 2.;
const MAX_UNDO_HISTORY: usize = 50;

const ADDABLE_TAGS: [NbtTag; 12] = [
    NbtTag::String,
    NbtTag::Int,
    NbtTag::Byte,
    NbtTag::Short,
    NbtTag::Long,
    NbtTag::Float,
    NbtTag::Double,
    NbtTag::Compound,
    NbtTag::List,
    NbtTag::ByteArray,
    NbtTag::IntArray,
    NbtTag::LongArray,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlatNbtNode {
    pub path: Vec<NbtPathSegment>,
    pub path_id: String,
    pub depth: usize,
    pub name: String,
    pub tag: NbtTag,
    pub preview: String,
    pub has_children: bool,
    pub is_expanded: bool,
    pub child_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredWorld {
    pub name: String,
    pub path: PathBuf,
    pub edition: WorldEdition,
    pub source_label: String,
    pub icon: Option<PathBuf>,
    pub subtitle: String,
    pub last_modified: u64,
}

fn dir_modified_secs(path: &Path) -> u64 {
    std::fs::metadata(path.join("level.dat"))
        .or_else(|_| std::fs::metadata(path))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub async fn discover_oneclient_worlds() -> Vec<DiscoveredWorld> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();

    if let Ok(st) = crate::launcher::state() {
        if let Ok(clusters) = st.clusters.list().await {
            for cluster in clusters {
                let source_label = cluster.name.clone();
                let c_clone = cluster.clone();
                if let Ok(Ok(worlds)) =
                    tokio::task::spawn_blocking(move || oneclient_core::list_cluster_worlds(&c_clone))
                        .await
                {
                    for w in worlds {
                        let canon = std::fs::canonicalize(&w.path).unwrap_or_else(|_| w.path.clone());
                        if !seen.insert(canon) {
                            continue;
                        }
                        let ts = w.last_played.timestamp().max(0) as u64;
                        let subtitle = crate::ui::fmt_date(w.last_played);
                        out.push(DiscoveredWorld {
                            name: w.folder_name,
                            path: w.path,
                            edition: WorldEdition::Java,
                            source_label: source_label.clone(),
                            icon: w.icon,
                            subtitle,
                            last_modified: ts,
                        });
                    }
                }
            }
        }

        if let Ok(instances) = st.bedrock.list_instances().await {
            for inst in instances {
                let source_label = inst.meta.name.clone();
                if let Ok(worlds) = st.bedrock.list_worlds(&inst.id, None).await {
                    for w in worlds {
                        let canon = std::fs::canonicalize(&w.path).unwrap_or_else(|_| w.path.clone());
                        if !seen.insert(canon) {
                            continue;
                        }
                        let mode = match w.game_type {
                            Some(0) => "Survival",
                            Some(1) => "Creative",
                            Some(2) => "Adventure",
                            Some(3) => "Spectator",
                            _ => "Bedrock",
                        };
                        let cheats = if w.cheats_enabled {
                            "Cheats On"
                        } else {
                            "Cheats Off"
                        };
                        let ts = w
                            .last_played
                            .and_then(|v| u64::try_from(v).ok())
                            .unwrap_or_else(|| dir_modified_secs(&w.path));
                        out.push(DiscoveredWorld {
                            name: w.level_name,
                            path: w.path,
                            edition: WorldEdition::Bedrock,
                            source_label: source_label.clone(),
                            icon: w.icon_path,
                            subtitle: format!("{mode} \u{b7} {cheats}"),
                            last_modified: ts,
                        });
                    }
                }
            }
        }
    }

    if let Some(base) = directories::BaseDirs::new() {
        let mut save_roots = vec![base.home_dir().join(".minecraft").join("saves")];
        let data_saves = base.data_dir().join(".minecraft").join("saves");
        if !save_roots.contains(&data_saves) {
            save_roots.push(data_saves);
        }
        for saves_dir in save_roots {
            if !saves_dir.is_dir() {
                continue;
            }
            if let Ok(rd) = std::fs::read_dir(&saves_dir) {
                for entry in rd.flatten() {
                    let path = entry.path();
                    if !path.is_dir() || !path.join("level.dat").is_file() {
                        continue;
                    }
                    let canon = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
                    if !seen.insert(canon) {
                        continue;
                    }
                    let name = path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("World")
                        .to_string();
                    let icon = path.join("icon.png");
                    let ts = dir_modified_secs(&path);
                    out.push(DiscoveredWorld {
                        name,
                        path,
                        edition: WorldEdition::Java,
                        source_label: ".minecraft".to_string(),
                        icon: icon.is_file().then_some(icon),
                        subtitle: "Local Java save".to_string(),
                        last_modified: ts,
                    });
                }
            }
        }
    }

    out.sort_by(|a, b| {
        b.last_modified
            .cmp(&a.last_modified)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out
}

#[derive(Clone, PartialEq)]
pub struct NbtEditorModal {
    pub file_path: PathBuf,
    pub title: String,
    pub is_world: bool,
    pub start_in_picker: bool,
    pub preset_worlds: Option<Vec<DiscoveredWorld>>,
    pub on_close: EventHandler<()>,
    pub on_saved: Option<EventHandler<()>>,
}

impl NbtEditorModal {
    #[allow(dead_code)]
    pub fn new(
        file_path: impl Into<PathBuf>,
        title: impl Into<String>,
        on_close: impl Into<EventHandler<()>>,
    ) -> Self {
        Self {
            file_path: file_path.into(),
            title: title.into(),
            is_world: false,
            start_in_picker: false,
            preset_worlds: None,
            on_close: on_close.into(),
            on_saved: None,
        }
    }

    pub fn for_world(
        world_dir: impl Into<PathBuf>,
        title: impl Into<String>,
        on_close: impl Into<EventHandler<()>>,
    ) -> Self {
        Self {
            file_path: world_dir.into(),
            title: title.into(),
            is_world: true,
            start_in_picker: false,
            preset_worlds: None,
            on_close: on_close.into(),
            on_saved: None,
        }
    }

    pub fn world_picker(on_close: impl Into<EventHandler<()>>) -> Self {
        Self {
            file_path: PathBuf::new(),
            title: t("oneclient.nbt.picker.title").to_string(),
            is_world: true,
            start_in_picker: true,
            preset_worlds: None,
            on_close: on_close.into(),
            on_saved: None,
        }
    }

    #[allow(dead_code)]
    pub fn with_picker_worlds(mut self, worlds: Vec<DiscoveredWorld>) -> Self {
        self.preset_worlds = Some(worlds);
        self
    }

    pub fn on_saved(mut self, handler: impl Into<EventHandler<()>>) -> Self {
        self.on_saved = Some(handler.into());
        self
    }
}

pub fn format_path_id(path: &[NbtPathSegment]) -> String {
    let mut parts = Vec::with_capacity(path.len());
    for seg in path {
        match seg {
            NbtPathSegment::Key(k) => {
                parts.push(k.replace('\\', "\\\\").replace('/', "\\/"));
            }
            NbtPathSegment::Index(i) => parts.push(format!("[{i}]")),
        }
    }
    parts.join("/")
}

pub fn flatten_nbt_tree(
    root: &BTreeMap<String, NbtValue>,
    expanded: &BTreeSet<String>,
    search: &str,
) -> Vec<FlatNbtNode> {
    let needle = search.trim().to_lowercase();
    let mut out = Vec::new();
    let mut path = Vec::new();
    for (k, v) in root {
        flatten_entry(
            &mut path,
            NbtPathSegment::Key(k.clone()),
            k.clone(),
            v,
            0,
            expanded,
            &needle,
            &mut out,
        );
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn flatten_entry(
    path: &mut Vec<NbtPathSegment>,
    seg: NbtPathSegment,
    name: String,
    val: &NbtValue,
    depth: usize,
    expanded: &BTreeSet<String>,
    needle: &str,
    out: &mut Vec<FlatNbtNode>,
) {
    path.push(seg);
    let path_id = format_path_id(path);
    if !needle.is_empty() && !subtree_matches(&name, &path_id, val, needle) {
        path.pop();
        return;
    }

    let (has_children, child_count) = match val {
        NbtValue::Compound(m) => (!m.is_empty(), m.len()),
        NbtValue::List { items, .. } => (!items.is_empty(), items.len()),
        _ => (false, 0),
    };
    let is_expanded = has_children && (!needle.is_empty() || expanded.contains(&path_id));
    let preview = format_preview(val);

    out.push(FlatNbtNode {
        path: path.clone(),
        path_id,
        depth,
        name,
        tag: val.tag(),
        preview,
        has_children,
        is_expanded,
        child_count,
    });

    if is_expanded {
        match val {
            NbtValue::Compound(m) => {
                for (ck, cv) in m {
                    flatten_entry(
                        path,
                        NbtPathSegment::Key(ck.clone()),
                        ck.clone(),
                        cv,
                        depth + 1,
                        expanded,
                        needle,
                        out,
                    );
                }
            }
            NbtValue::List { items, .. } => {
                for (idx, item) in items.iter().enumerate() {
                    flatten_entry(
                        path,
                        NbtPathSegment::Index(idx),
                        format!("[{idx}]"),
                        item,
                        depth + 1,
                        expanded,
                        needle,
                        out,
                    );
                }
            }
            _ => {}
        }
    }

    path.pop();
}

fn subtree_matches(name: &str, path_id: &str, val: &NbtValue, needle: &str) -> bool {
    if name.to_lowercase().contains(needle)
        || path_id.to_lowercase().contains(needle)
        || format_preview(val).to_lowercase().contains(needle)
    {
        return true;
    }
    match val {
        NbtValue::Compound(m) => m.iter().any(|(ck, cv)| {
            let child_path = format!("{path_id}/{ck}");
            subtree_matches(ck, &child_path, cv, needle)
        }),
        NbtValue::List { items, .. } => items.iter().enumerate().any(|(idx, cv)| {
            let child_name = format!("[{idx}]");
            let child_path = format!("{path_id}/{child_name}");
            subtree_matches(&child_name, &child_path, cv, needle)
        }),
        _ => false,
    }
}

fn format_preview(val: &NbtValue) -> String {
    match val {
        NbtValue::Byte(v) => format!("{v}b"),
        NbtValue::Short(v) => format!("{v}s"),
        NbtValue::Int(v) => v.to_string(),
        NbtValue::Long(v) => format!("{v}L"),
        NbtValue::Float(v) => format!("{v}f"),
        NbtValue::Double(v) => format!("{v}d"),
        NbtValue::ByteArray(v) => format!("[{} bytes]", v.len()),
        NbtValue::String(s) => {
            let single = s.replace('\n', "\\n");
            if single.chars().count() > 72 {
                let truncated: String = single.chars().take(69).collect();
                format!("\"{truncated}...\"")
            } else {
                format!("\"{single}\"")
            }
        }
        NbtValue::List { tag_type, items } => {
            format!("{} items ({})", items.len(), tag_type.label())
        }
        NbtValue::Compound(m) => format!("{} entries", m.len()),
        NbtValue::IntArray(v) => format!("[{} ints]", v.len()),
        NbtValue::LongArray(v) => format!("[{} longs]", v.len()),
    }
}

fn value_to_edit_string(val: &NbtValue) -> Option<String> {
    Some(match val {
        NbtValue::Byte(v) => v.to_string(),
        NbtValue::Short(v) => v.to_string(),
        NbtValue::Int(v) => v.to_string(),
        NbtValue::Long(v) => v.to_string(),
        NbtValue::Float(v) => v.to_string(),
        NbtValue::Double(v) => v.to_string(),
        NbtValue::String(s) => s.clone(),
        NbtValue::ByteArray(v) => v.iter().map(i8::to_string).collect::<Vec<_>>().join(", "),
        NbtValue::IntArray(v) => v.iter().map(i32::to_string).collect::<Vec<_>>().join(", "),
        NbtValue::LongArray(v) => v.iter().map(i64::to_string).collect::<Vec<_>>().join(", "),
        NbtValue::List { .. } | NbtValue::Compound(_) => return None,
    })
}

fn parse_edited_value(tag: NbtTag, raw: &str) -> Result<NbtValue, String> {
    let trimmed = raw.trim();
    match tag {
        NbtTag::End => Err("cannot edit End tag".into()),
        NbtTag::Byte => trimmed
            .parse::<i8>()
            .map(NbtValue::Byte)
            .map_err(|_| t("oneclient.nbt.err.invalid_byte").to_string()),
        NbtTag::Short => trimmed
            .parse::<i16>()
            .map(NbtValue::Short)
            .map_err(|_| t("oneclient.nbt.err.invalid_short").to_string()),
        NbtTag::Int => trimmed
            .parse::<i32>()
            .map(NbtValue::Int)
            .map_err(|_| t("oneclient.nbt.err.invalid_int").to_string()),
        NbtTag::Long => trimmed
            .parse::<i64>()
            .map(NbtValue::Long)
            .map_err(|_| t("oneclient.nbt.err.invalid_long").to_string()),
        NbtTag::Float => trimmed
            .parse::<f32>()
            .map(NbtValue::Float)
            .map_err(|_| t("oneclient.nbt.err.invalid_float").to_string()),
        NbtTag::Double => trimmed
            .parse::<f64>()
            .map(NbtValue::Double)
            .map_err(|_| t("oneclient.nbt.err.invalid_double").to_string()),
        NbtTag::String => Ok(NbtValue::String(raw.to_string())),
        NbtTag::ByteArray => parse_csv(trimmed, str::parse::<i8>)
            .map(NbtValue::ByteArray)
            .map_err(|_| t("oneclient.nbt.err.invalid_array").to_string()),
        NbtTag::IntArray => parse_csv(trimmed, str::parse::<i32>)
            .map(NbtValue::IntArray)
            .map_err(|_| t("oneclient.nbt.err.invalid_array").to_string()),
        NbtTag::LongArray => parse_csv(trimmed, str::parse::<i64>)
            .map(NbtValue::LongArray)
            .map_err(|_| t("oneclient.nbt.err.invalid_array").to_string()),
        NbtTag::Compound | NbtTag::List => {
            Err(t("oneclient.nbt.err.container_not_scalar").to_string())
        }
    }
}

fn parse_csv<T>(
    raw: &str,
    parse_item: fn(&str) -> Result<T, std::num::ParseIntError>,
) -> Result<Vec<T>, ()> {
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    raw.split(',')
        .map(|s| parse_item(s.trim()).map_err(|_| ()))
        .collect()
}

fn collect_all_container_paths(root: &BTreeMap<String, NbtValue>) -> BTreeSet<String> {
    fn walk(
        path: &mut Vec<NbtPathSegment>,
        seg: NbtPathSegment,
        val: &NbtValue,
        out: &mut BTreeSet<String>,
    ) {
        path.push(seg);
        match val {
            NbtValue::Compound(m) if !m.is_empty() => {
                out.insert(format_path_id(path));
                for (k, v) in m {
                    walk(path, NbtPathSegment::Key(k.clone()), v, out);
                }
            }
            NbtValue::List { items, .. } if !items.is_empty() => {
                out.insert(format_path_id(path));
                for (i, item) in items.iter().enumerate() {
                    walk(path, NbtPathSegment::Index(i), item, out);
                }
            }
            _ => {}
        }
        path.pop();
    }

    let mut out = BTreeSet::new();
    let mut path = Vec::new();
    for (k, v) in root {
        walk(&mut path, NbtPathSegment::Key(k.clone()), v, &mut out);
    }
    out
}

fn tag_badge_color(tag: NbtTag) -> Color {
    match tag {
        NbtTag::Compound => colors::brand(),
        NbtTag::List => colors::code_chat(),
        NbtTag::String => colors::success(),
        NbtTag::Byte | NbtTag::Short | NbtTag::Int | NbtTag::Long => colors::code_info(),
        NbtTag::Float | NbtTag::Double => colors::code_warn(),
        NbtTag::ByteArray | NbtTag::IntArray | NbtTag::LongArray => colors::code_debug(),
        NbtTag::End => colors::code_muted(),
    }
}

#[derive(Clone, Copy)]
struct EditorSignals {
    active_path: State<PathBuf>,
    active_title: State<String>,
    active_target: State<Option<WorldNbtTarget>>,
    doc: State<Option<NbtDocument>>,
    load_error: State<Option<String>>,
    dirty: State<bool>,
    confirm_discard: State<bool>,
    expanded: State<BTreeSet<String>>,
    selected_path: State<Option<Vec<NbtPathSegment>>>,
    edit_value: State<String>,
    rename_buf: State<String>,
    status_error: State<Option<String>>,
    undo_stack: State<Vec<NbtDocument>>,
    redo_stack: State<Vec<NbtDocument>>,
    quick_name: State<String>,
    synced_world_name: State<String>,
    quick_time: State<String>,
    quick_spawn_x: State<String>,
    quick_spawn_y: State<String>,
    quick_spawn_z: State<String>,
    quick_health: State<String>,
    quick_food: State<String>,
    quick_xp: State<String>,
    quick_pos_x: State<String>,
    quick_pos_y: State<String>,
    quick_pos_z: State<String>,
}

impl EditorSignals {
    fn sync_quick_fields_from_doc(self, loaded: &NbtDocument) {
        let mut synced_world_name = self.synced_world_name;
        let mut quick_name = self.quick_name;
        let mut quick_time = self.quick_time;
        let mut quick_spawn_x = self.quick_spawn_x;
        let mut quick_spawn_y = self.quick_spawn_y;
        let mut quick_spawn_z = self.quick_spawn_z;
        let mut quick_health = self.quick_health;
        let mut quick_food = self.quick_food;
        let mut quick_xp = self.quick_xp;
        let mut quick_pos_x = self.quick_pos_x;
        let mut quick_pos_y = self.quick_pos_y;
        let mut quick_pos_z = self.quick_pos_z;

        let wname = loaded.world_name().unwrap_or("").to_string();
        synced_world_name.set(wname.clone());
        quick_name.set(wname);
        quick_time.set(loaded.world_time().map(|v| v.to_string()).unwrap_or_default());
        if let Some((sx, sy, sz)) = loaded.spawn_pos() {
            quick_spawn_x.set(sx.to_string());
            quick_spawn_y.set(sy.to_string());
            quick_spawn_z.set(sz.to_string());
        } else {
            quick_spawn_x.set(String::new());
            quick_spawn_y.set(String::new());
            quick_spawn_z.set(String::new());
        }

        quick_health.set(
            loaded
                .player_health()
                .map(|v| format!("{v:.1}"))
                .unwrap_or_default(),
        );
        quick_food.set(loaded.player_food().map(|v| v.to_string()).unwrap_or_default());
        quick_xp.set(
            loaded
                .player_xp_level()
                .map(|v| v.to_string())
                .unwrap_or_default(),
        );
        if let Some((px, py, pz)) = loaded.player_pos() {
            quick_pos_x.set(format!("{px:.2}"));
            quick_pos_y.set(format!("{py:.2}"));
            quick_pos_z.set(format!("{pz:.2}"));
        } else {
            quick_pos_x.set(String::new());
            quick_pos_y.set(String::new());
            quick_pos_z.set(String::new());
        }
    }

    fn apply_loaded_document(self, loaded: NbtDocument, target: Option<WorldNbtTarget>) {
        let mut confirm_discard = self.confirm_discard;
        let mut dirty = self.dirty;
        let mut status_error = self.status_error;
        let mut selected_path = self.selected_path;
        let mut edit_value = self.edit_value;
        let mut rename_buf = self.rename_buf;
        let mut expanded = self.expanded;
        let mut undo_stack = self.undo_stack;
        let mut redo_stack = self.redo_stack;
        let mut active_target = self.active_target;
        let mut doc = self.doc;
        let mut load_error = self.load_error;

        confirm_discard.set(false);
        dirty.set(false);
        status_error.set(None);
        selected_path.set(None);
        edit_value.set(String::new());
        rename_buf.set(String::new());
        undo_stack.set(Vec::new());
        redo_stack.set(Vec::new());
        active_target.set(target);

        let mut init_expanded = BTreeSet::new();
        if loaded.root.contains_key("Data") {
            init_expanded.insert("Data".to_string());
        }
        if loaded.root.contains_key("Records") {
            init_expanded.insert("Records".to_string());
        }
        expanded.set(init_expanded);
        self.sync_quick_fields_from_doc(&loaded);
        doc.set(Some(loaded));
        load_error.set(None);
    }

    fn apply_load_error(self, err: String, target: Option<WorldNbtTarget>) {
        let mut confirm_discard = self.confirm_discard;
        let mut dirty = self.dirty;
        let mut status_error = self.status_error;
        let mut selected_path = self.selected_path;
        let mut edit_value = self.edit_value;
        let mut rename_buf = self.rename_buf;
        let mut undo_stack = self.undo_stack;
        let mut redo_stack = self.redo_stack;
        let mut active_target = self.active_target;
        let mut doc = self.doc;
        let mut load_error = self.load_error;

        confirm_discard.set(false);
        dirty.set(false);
        status_error.set(None);
        selected_path.set(None);
        edit_value.set(String::new());
        rename_buf.set(String::new());
        undo_stack.set(Vec::new());
        redo_stack.set(Vec::new());
        active_target.set(target);
        doc.set(None);
        load_error.set(Some(err));
    }

    fn sync_inspector_from_doc(self) {
        let mut selected_path = self.selected_path;
        let mut edit_value = self.edit_value;
        let mut rename_buf = self.rename_buf;
        let sel = selected_path.peek().clone();
        let doc_guard = self.doc.peek();
        if let (Some(d), Some(path)) = (doc_guard.as_ref(), sel.as_ref()) {
            if let Some(v) = d.get(path) {
                edit_value.set(value_to_edit_string(v).unwrap_or_default());
                if let Some(NbtPathSegment::Key(k)) = path.last() {
                    rename_buf.set(k.clone());
                } else {
                    rename_buf.set(String::new());
                }
                return;
            }
            selected_path.set(None);
        }
        edit_value.set(String::new());
        rename_buf.set(String::new());
    }

    fn mutate<F>(self, f: F) -> Result<(), String>
    where
        F: FnOnce(&mut NbtDocument) -> Result<(), String>,
    {
        let mut doc = self.doc;
        let snapshot = doc.peek().clone();
        let mut res = Ok(());
        doc.with_mut(|mut opt| {
            if let Some(d) = opt.as_mut() {
                res = f(d);
            } else {
                res = Err("No NBT document loaded".into());
            }
        });
        match res {
            Ok(()) => {
                if let Some(prev) = snapshot {
                    let mut undo_stack = self.undo_stack;
                    undo_stack.with_mut(|mut stack| {
                        if stack.len() >= MAX_UNDO_HISTORY {
                            stack.remove(0);
                        }
                        stack.push(prev);
                    });
                    let mut redo_stack = self.redo_stack;
                    redo_stack.set(Vec::new());
                }
                let mut dirty = self.dirty;
                let mut status_error = self.status_error;
                dirty.set(true);
                status_error.set(None);
                if let Some(d) = self.doc.peek().clone() {
                    self.sync_quick_fields_from_doc(&d);
                }
                Ok(())
            }
            Err(e) => {
                let mut status_error = self.status_error;
                status_error.set(Some(e.clone()));
                Err(e)
            }
        }
    }

    fn undo(self) {
        let mut undo_stack = self.undo_stack;
        let mut prev = None;
        undo_stack.with_mut(|mut stack| {
            prev = stack.pop();
        });
        if let Some(prev_doc) = prev {
            if let Some(cur) = self.doc.peek().clone() {
                let mut redo_stack = self.redo_stack;
                redo_stack.with_mut(|mut stack| stack.push(cur));
            }
            let mut doc = self.doc;
            doc.set(Some(prev_doc.clone()));
            let mut dirty = self.dirty;
            dirty.set(true);
            let mut status_error = self.status_error;
            status_error.set(None);
            self.sync_quick_fields_from_doc(&prev_doc);
            self.sync_inspector_from_doc();
        }
    }

    fn redo(self) {
        let mut redo_stack = self.redo_stack;
        let mut next = None;
        redo_stack.with_mut(|mut stack| {
            next = stack.pop();
        });
        if let Some(next_doc) = next {
            if let Some(cur) = self.doc.peek().clone() {
                let mut undo_stack = self.undo_stack;
                undo_stack.with_mut(|mut stack| stack.push(cur));
            }
            let mut doc = self.doc;
            doc.set(Some(next_doc.clone()));
            let mut dirty = self.dirty;
            dirty.set(true);
            let mut status_error = self.status_error;
            status_error.set(None);
            self.sync_quick_fields_from_doc(&next_doc);
            self.sync_inspector_from_doc();
        }
    }
}

#[derive(Clone, Copy)]
struct SessionSignals {
    session: State<Option<Rc<RefCell<WorldNbtSession>>>>,
    world_edition: State<Option<WorldEdition>>,
    players: State<Vec<NamedTargetEntry>>,
    data_entries: State<Vec<NamedTargetEntry>>,
    world_search_query: State<String>,
    world_search_hits: State<Vec<WorldSearchHit>>,
    chunk_dim: State<AnvilDimension>,
    java_entities_layer: State<bool>,
    bedrock_chunk_tag: State<u8>,
    chunk_x_input: State<String>,
    chunk_z_input: State<String>,
    grid_center_x: State<i32>,
    grid_center_z: State<i32>,
}

fn load_world_target(
    editor: EditorSignals,
    sess_opt: &Option<Rc<RefCell<WorldNbtSession>>>,
    target: WorldNbtTarget,
) {
    let loaded = match sess_opt {
        Some(rc) => rc.borrow().load_target(&target),
        None => match &target {
            WorldNbtTarget::LevelDat(p)
            | WorldNbtTarget::JavaFile { path: p, .. }
            | WorldNbtTarget::StandaloneFile(p) => NbtDocument::load(p),
            _ => return,
        },
    };
    match loaded {
        Ok(doc) => editor.apply_loaded_document(doc, Some(target)),
        Err(e) => editor.apply_load_error(e.to_string(), Some(target)),
    }
}

fn open_path_into_studio(
    path: &Path,
    prefer_world: bool,
    editor: EditorSignals,
    sess_sig: SessionSignals,
) {
    let mut world_search_hits = sess_sig.world_search_hits;
    world_search_hits.set(Vec::new());

    if prefer_world || path.is_dir() {
        match WorldNbtSession::open_world(path) {
            Ok(world_sess) => {
                let edition = world_sess.edition;
                let players_list = world_sess.players.clone();
                let data_list = world_sess.data_entries.clone();
                let sample = world_sess
                    .sample_populated_chunk(AnvilDimension::Overworld)
                    .unwrap_or((0, 0));
                let level_target = WorldNbtTarget::LevelDat(world_sess.level_dat_path.clone());
                let initial_res = world_sess.load_target(&level_target);
                let rc = Rc::new(RefCell::new(world_sess));

                let mut session = sess_sig.session;
                let mut world_edition = sess_sig.world_edition;
                let mut players = sess_sig.players;
                let mut data_entries = sess_sig.data_entries;
                let mut chunk_dim = sess_sig.chunk_dim;
                let mut grid_center_x = sess_sig.grid_center_x;
                let mut grid_center_z = sess_sig.grid_center_z;
                let mut chunk_x_input = sess_sig.chunk_x_input;
                let mut chunk_z_input = sess_sig.chunk_z_input;

                session.set(Some(rc));
                world_edition.set(Some(edition));
                players.set(players_list);
                data_entries.set(data_list);
                chunk_dim.set(AnvilDimension::Overworld);
                grid_center_x.set(sample.0);
                grid_center_z.set(sample.1);
                chunk_x_input.set(sample.0.to_string());
                chunk_z_input.set(sample.1.to_string());

                match initial_res {
                    Ok(doc) => editor.apply_loaded_document(doc, Some(level_target)),
                    Err(e) => editor.apply_load_error(e.to_string(), Some(level_target)),
                }
                return;
            }
            Err(e) => {
                let mut session = sess_sig.session;
                let mut world_edition = sess_sig.world_edition;
                let mut players = sess_sig.players;
                let mut data_entries = sess_sig.data_entries;
                session.set(None);
                world_edition.set(None);
                players.set(Vec::new());
                data_entries.set(Vec::new());
                editor.apply_load_error(e.to_string(), None);
                return;
            }
        }
    }

    let mut session = sess_sig.session;
    let mut world_edition = sess_sig.world_edition;
    let mut players = sess_sig.players;
    let mut data_entries = sess_sig.data_entries;
    session.set(None);
    world_edition.set(None);
    players.set(Vec::new());
    data_entries.set(Vec::new());

    let target = WorldNbtTarget::StandaloneFile(path.to_path_buf());
    match NbtDocument::load(path) {
        Ok(doc) => editor.apply_loaded_document(doc, Some(target)),
        Err(e) => editor.apply_load_error(e.to_string(), Some(target)),
    }
}

impl Component for NbtEditorModal {
    fn render(&self) -> impl IntoElement {
        let dispatch = use_dispatch();

        let editor = EditorSignals {
            active_path: use_state(|| self.file_path.clone()),
            active_title: use_state(|| self.title.clone()),
            active_target: use_state(|| Option::<WorldNbtTarget>::None),
            doc: use_state(|| Option::<NbtDocument>::None),
            load_error: use_state(|| Option::<String>::None),
            dirty: use_state(|| false),
            confirm_discard: use_state(|| false),
            expanded: use_state(BTreeSet::<String>::new),
            selected_path: use_state(|| Option::<Vec<NbtPathSegment>>::None),
            edit_value: use_state(String::new),
            rename_buf: use_state(String::new),
            status_error: use_state(|| Option::<String>::None),
            undo_stack: use_state(Vec::<NbtDocument>::new),
            redo_stack: use_state(Vec::<NbtDocument>::new),
            quick_name: use_state(String::new),
            synced_world_name: use_state(String::new),
            quick_time: use_state(String::new),
            quick_spawn_x: use_state(String::new),
            quick_spawn_y: use_state(String::new),
            quick_spawn_z: use_state(String::new),
            quick_health: use_state(String::new),
            quick_food: use_state(String::new),
            quick_xp: use_state(String::new),
            quick_pos_x: use_state(String::new),
            quick_pos_y: use_state(String::new),
            quick_pos_z: use_state(String::new),
        };

        let sess_sig = SessionSignals {
            session: use_state(|| Option::<Rc<RefCell<WorldNbtSession>>>::None),
            world_edition: use_state(|| Option::<WorldEdition>::None),
            players: use_state(Vec::<NamedTargetEntry>::new),
            data_entries: use_state(Vec::<NamedTargetEntry>::new),
            world_search_query: use_state(String::new),
            world_search_hits: use_state(Vec::<WorldSearchHit>::new),
            chunk_dim: use_state(|| AnvilDimension::Overworld),
            java_entities_layer: use_state(|| false),
            bedrock_chunk_tag: use_state(|| 0x31u8),
            chunk_x_input: use_state(|| "0".to_string()),
            chunk_z_input: use_state(|| "0".to_string()),
            grid_center_x: use_state(|| 0i32),
            grid_center_z: use_state(|| 0i32),
        };

        let search = use_state(String::new);
        let mut new_key = use_state(String::new);
        let mut new_tag_idx = use_state(|| 0usize);
        let mut snbt_input = use_state(String::new);

        let mut show_world_picker = use_state(|| self.start_in_picker);
        let mut picker_worlds = use_state(|| self.preset_worlds.clone().unwrap_or_default());
        let mut picker_loading = use_state(|| false);
        let picker_filter = use_state(|| 0usize);
        let picker_search = use_state(String::new);

        let initial_is_world = self.is_world;
        let initial_start_picker = self.start_in_picker;
        use_side_effect_with_deps(
            &(self.file_path.clone(), initial_is_world, initial_start_picker),
            move |(path, is_w, start_picker)| {
                if *start_picker && path.as_os_str().is_empty() {
                    return;
                }
                let mut active_path = editor.active_path;
                active_path.set(path.clone());
                open_path_into_studio(path, *is_w, editor, sess_sig);
            },
        );

        use_side_effect_with_deps(&self.title, move |title| {
            let mut active_title = editor.active_title;
            active_title.set(title.clone());
        });

        let has_preset_worlds = self.preset_worlds.is_some();
        let picker_visible = *show_world_picker.read();
        use_side_effect_with_deps(&picker_visible, move |visible| {
            if *visible && !has_preset_worlds {
                picker_loading.set(true);
                spawn(async move {
                    let found = crate::launcher::off_ui(discover_oneclient_worlds()).await;
                    picker_worlds.set(found);
                    picker_loading.set(false);
                });
            }
        });

        // Keep Quick World Name input synchronized into `doc` without subscription loops.
        use_side_effect(move || {
            let cur = editor.quick_name.read().clone();
            if cur != *editor.synced_world_name.peek() {
                let mut synced = editor.synced_world_name;
                synced.set(cur.clone());
                let should_update = editor
                    .doc
                    .peek()
                    .as_ref()
                    .is_some_and(|d| d.has_world_metadata() && d.world_name() != Some(cur.as_str()));
                if should_update {
                    let _ = editor.mutate(|d| {
                        d.set_world_name(&cur);
                        Ok(())
                    });
                }
            }
        });

        let on_close = self.on_close.clone();
        let close_modal = move || {
            if *editor.dirty.peek() {
                let mut confirm_discard = editor.confirm_discard;
                confirm_discard.set(true);
            } else {
                on_close.call(());
            }
        };

        let cur_doc = editor.doc.read().clone();
        let cur_path = editor.active_path.read().clone();
        let cur_target = editor.active_target.read().clone();
        let cur_session = sess_sig.session.read().clone();
        let cur_edition = *sess_sig.world_edition.read();
        let is_dirty = *editor.dirty.read();
        let cur_selected = editor.selected_path.read().clone();
        let cur_search = search.read().clone();
        let can_undo = !editor.undo_stack.read().is_empty();
        let can_redo = !editor.redo_stack.read().is_empty();

        let rows = cur_doc
            .as_ref()
            .map(|d| flatten_nbt_tree(&d.root, &editor.expanded.read(), &cur_search))
            .unwrap_or_default();

        let selected_val = cur_doc
            .as_ref()
            .zip(cur_selected.as_ref())
            .and_then(|(d, p)| d.get(p).cloned());

        let selected_is_key = matches!(
            cur_selected.as_ref().and_then(|p| p.last()),
            Some(NbtPathSegment::Key(_))
        );
        let selected_is_root_or_compound = cur_selected.is_none()
            || matches!(selected_val.as_ref(), Some(NbtValue::Compound(_)));
        let selected_list_tag = match selected_val.as_ref() {
            Some(NbtValue::List { tag_type, .. }) => Some(*tag_type),
            _ => None,
        };

        let on_close_scrim = {
            let close = close_modal.clone();
            move |_| close()
        };
        let on_close_btn = {
            let close = close_modal.clone();
            move |_| close()
        };
        let on_discard_force = self.on_close.clone();

        let on_saved_cb = self.on_saved.clone();
        let save_doc = {
            let dispatch = dispatch.clone();
            let path = cur_path.clone();
            let target_opt = cur_target.clone();
            let sess_opt = cur_session.clone();
            move |_| {
                let Some(d) = editor.doc.read().clone() else {
                    return;
                };
                let res = match (&sess_opt, &target_opt) {
                    (Some(rc), Some(target)) if !matches!(target, WorldNbtTarget::StandaloneFile(_)) => {
                        rc.borrow_mut().save_target(target, &d)
                    }
                    _ => d.save(&path),
                };
                match res {
                    Ok(()) => {
                        let mut dirty = editor.dirty;
                        let mut confirm_discard = editor.confirm_discard;
                        let mut status_error = editor.status_error;
                        dirty.set(false);
                        confirm_discard.set(false);
                        status_error.set(None);
                        if let Some(cb) = on_saved_cb.as_ref() {
                            cb.call(());
                        }
                        let target_name = target_opt
                            .as_ref()
                            .map(WorldNbtTarget::label)
                            .unwrap_or_else(|| {
                                path.file_name()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("level.dat")
                                    .to_string()
                            });
                        dispatch
                            .notify(t("oneclient.nbt.notify.saved_title"))
                            .body(tf("oneclient.nbt.notify.saved_body", &[&target_name]))
                            .toast_only()
                            .send();
                    }
                    Err(e) => {
                        let mut status_error = editor.status_error;
                        status_error.set(Some(e.to_string()));
                    }
                }
            }
        };

        let toggle_world_picker = move |_| {
            let cur = *show_world_picker.peek();
            show_world_picker.set(!cur);
        };

        let open_other_file = {
            let initial = cur_path.clone();
            move |_| {
                let initial_dir = if initial.is_dir() {
                    Some(initial.clone())
                } else {
                    initial.parent().map(Path::to_path_buf)
                };
                spawn(async move {
                    let mut dialog = rfd::AsyncFileDialog::new()
                        .set_title(t("oneclient.nbt.dialog.open_title"))
                        .add_filter(
                            "Minecraft NBT / Data",
                            &[
                                "dat",
                                "nbt",
                                "mcstructure",
                                "schem",
                                "schematic",
                                "dat_old",
                                "dat_leviold",
                            ],
                        );
                    if let Some(dir) = initial_dir.filter(|p| p.is_dir()) {
                        dialog = dialog.set_directory(dir);
                    }
                    if let Some(file) = dialog.pick_file().await {
                        let p = file.path().to_path_buf();
                        let fname = p
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("NBT File")
                            .to_string();
                        let mut active_path = editor.active_path;
                        let mut active_title = editor.active_title;
                        active_path.set(p.clone());
                        active_title.set(fname);
                        show_world_picker.set(false);
                        open_path_into_studio(&p, false, editor, sess_sig);
                    }
                });
            }
        };

        let reload_doc = {
            let reload_path = cur_path.clone();
            let reload_target = cur_target.clone();
            let sess_opt = cur_session.clone();
            move |_| {
                if let (Some(_), Some(target)) = (&sess_opt, &reload_target) {
                    load_world_target(editor, &sess_opt, target.clone());
                } else {
                    open_path_into_studio(&reload_path, false, editor, sess_sig);
                }
            }
        };

        let tag_labels: Vec<String> = ADDABLE_TAGS
            .iter()
            .map(|tg| tg.label().to_string())
            .collect();
        let clamped_tag_idx = (*new_tag_idx.read()).min(ADDABLE_TAGS.len().saturating_sub(1));
        let selected_new_tag = ADDABLE_TAGS[clamped_tag_idx];

        let picker_active = *show_world_picker.read();
        let has_world_sidebar = cur_session.is_some();
        let modal_w = if picker_active || has_world_sidebar {
            1140.
        } else {
            940.
        };
        let modal_h = if picker_active || has_world_sidebar {
            760.
        } else {
            700.
        };
        let target_pill_label = cur_target
            .as_ref()
            .filter(|_| !picker_active && has_world_sidebar)
            .map(WorldNbtTarget::label);
        let header_title = if picker_active {
            t("oneclient.nbt.picker.title").to_string()
        } else {
            editor.active_title.read().clone()
        };
        let header_subtitle = if picker_active {
            t("oneclient.nbt.picker.subtitle").to_string()
        } else {
            editor.active_path.read().display().to_string()
        };

        OverlayPopup::new()
            .overlay_level(OVERLAY_BASE_LEVEL + 2)
            .on_close(on_close_scrim)
            .child(
                rect()
                    .width(Size::window_percent(100.))
                    .height(Size::window_percent(100.))
                    .center()
                    .child(
                        rect()
                            .vertical()
                            .content(Content::Flex)
                            .overflow(Overflow::Clip)
                            .width(Size::px(modal_w))
                            .max_width(Size::window_percent(96.))
                            .height(Size::px(modal_h))
                            .max_height(Size::window_percent(93.))
                            .padding(Gaps::new_all(16.))
                            .spacing(10.)
                            .corner_radius(rounded(14.))
                            .background(colors::card())
                            .border(border_all_color(1., colors::component_border()))
                            .on_press(|e: Event<PressEventData>| e.stop_propagation())
                            // Header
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
                                                rect()
                                                    .horizontal()
                                                    .width(Size::fill())
                                                    .overflow(Overflow::Clip)
                                                    .cross_align(Alignment::Center)
                                                    .spacing(6.)
                                                    .child(
                                                        Icon::new(IconType::CodeSnippet02)
                                                            .size(18.)
                                                            .color(colors::brand()),
                                                    )
                                                    .child(
                                                        label()
                                                            .text(header_title)
                                                            .font_size(text_size(16.))
                                                            .font_weight(FontWeight::BOLD)
                                                            .max_lines(1)
                                                            .color(colors::fg_primary()),
                                                    )
                                                    .maybe_child((!picker_active).then_some(cur_edition).flatten().map(|ed| {
                                                        pill_badge(
                                                            ed.label(),
                                                            colors::code_chat().with_a(28),
                                                            colors::code_chat(),
                                                        )
                                                    }))
                                                    .maybe_child(target_pill_label.map(|lbl| {
                                                        pill_badge(
                                                            &lbl,
                                                            colors::component_bg(),
                                                            colors::fg_primary(),
                                                        )
                                                    }))
                                                    .maybe_child((!picker_active).then_some(cur_doc.as_ref()).flatten().map(|d| {
                                                        pill_badge(
                                                            d.format.label(),
                                                            colors::component_bg(),
                                                            colors::fg_secondary(),
                                                        )
                                                    }))
                                                    .maybe_child((!picker_active && is_dirty).then(|| {
                                                        pill_badge(
                                                            t("oneclient.nbt.unsaved"),
                                                            colors::brand().with_a(35),
                                                            colors::brand(),
                                                        )
                                                    })),
                                            )
                                            .maybe_child((!header_subtitle.is_empty()).then(|| {
                                                label()
                                                    .text(header_subtitle)
                                                    .font_size(text_size(11.))
                                                    .max_lines(1)
                                                    .color(colors::fg_secondary())
                                            })),
                                    )
                                    .child(
                                        rect()
                                            .horizontal()
                                            .cross_align(Alignment::Center)
                                            .spacing(6.)
                                            .maybe_child((!picker_active || cur_doc.is_some()).then(|| {
                                                Button::new()
                                                    .secondary()
                                                    .small()
                                                    .on_press(toggle_world_picker)
                                                    .child(Icon::new(IconType::Globe01).size(13.))
                                                    .text(if picker_active {
                                                        t("oneclient.common.back")
                                                    } else {
                                                        t("oneclient.nbt.open_world")
                                                    })
                                            }))
                                            .child(
                                                Button::new()
                                                    .secondary()
                                                    .small()
                                                    .on_press(open_other_file)
                                                    .child(Icon::new(IconType::Folder).size(13.))
                                                    .text(t("oneclient.nbt.open_file")),
                                            )
                                            .child(
                                                Button::new()
                                                    .primary()
                                                    .small()
                                                    .enabled(!picker_active && is_dirty && cur_doc.is_some())
                                                    .on_press(save_doc)
                                                    .text(t("oneclient.nbt.save")),
                                            )
                                            .child(
                                                Button::new()
                                                    .ghost()
                                                    .small()
                                                    .on_press(on_close_btn)
                                                    .child(Icon::new(IconType::XClose).size(16.)),
                                            ),
                                    ),
                            )
                            // Discard confirmation banner when closing with unsaved edits
                            .maybe_child((*editor.confirm_discard.read()).then(|| {
                                rect()
                                    .horizontal()
                                    .width(Size::fill())
                                    .cross_align(Alignment::Center)
                                    .main_align(Alignment::SpaceBetween)
                                    .padding(Gaps::new_symmetric(8., 12.))
                                    .corner_radius(rounded(8.))
                                    .background(colors::danger().with_a(28))
                                    .border(border_all_color(1., colors::danger().with_a(120)))
                                    .child(
                                        label()
                                            .text(t("oneclient.nbt.discard.prompt"))
                                            .font_size(text_size(12.))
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
                                                        let mut cd = editor.confirm_discard;
                                                        cd.set(false);
                                                    })
                                                    .text(t("oneclient.nbt.discard.keep")),
                                            )
                                            .child(
                                                Button::new()
                                                    .danger()
                                                    .small()
                                                    .on_press(move |_| on_discard_force.call(()))
                                                    .text(t("oneclient.nbt.discard.confirm")),
                                            ),
                                    )
                            }))
                            // Main body: visual World Picker or World Explorer + NBT Studio split pane
                            .child(if picker_active {
                                render_world_picker(
                                    editor,
                                    sess_sig,
                                    show_world_picker,
                                    picker_worlds,
                                    picker_loading,
                                    picker_filter,
                                    picker_search,
                                    cur_path.clone(),
                                    cur_doc.is_some(),
                                    has_preset_worlds,
                                )
                            } else {
                                rect()
                                    .horizontal()
                                    .width(Size::fill())
                                    .height(Size::flex(1.))
                                    .content(Content::Flex)
                                    .overflow(Overflow::Clip)
                                    .spacing(12.)
                                    .maybe_child(cur_session.as_ref().map(|sess_rc| {
                                        render_world_sidebar(
                                            sess_rc.clone(),
                                            editor,
                                            sess_sig,
                                            cur_target.as_ref(),
                                        )
                                    }))
                                    .child(
                                        rect()
                                            .vertical()
                                            .width(Size::flex(1.))
                                            .height(Size::fill())
                                            .content(Content::Flex)
                                            .overflow(Overflow::Clip)
                                            .spacing(8.)
                                            // Load error banner
                                            .maybe_child(editor.load_error.read().clone().map(
                                                |err| {
                                                    rect()
                                                        .padding(Gaps::new_all(12.))
                                                        .corner_radius(rounded(8.))
                                                        .background(colors::danger().with_a(24))
                                                        .border(border_all_color(
                                                            1.,
                                                            colors::danger().with_a(110),
                                                        ))
                                                        .child(
                                                            label()
                                                                .text(err)
                                                                .font_size(text_size(12.))
                                                                .color(colors::danger()),
                                                        )
                                                },
                                            ))
                                            // Quick World Properties Bar
                                            .maybe_child(
                                                cur_doc
                                                    .as_ref()
                                                    .filter(|d| d.has_world_metadata())
                                                    .map(|d| render_quick_world_bar(d, editor)),
                                            )
                                            // Quick Player Bar
                                            .maybe_child(
                                                cur_doc
                                                    .as_ref()
                                                    .filter(|d| d.is_player_nbt())
                                                    .map(|_| render_quick_player_bar(editor)),
                                            )
                                            // Tree Search + Expand/Collapse + Undo/Redo + Reload
                                            .maybe_child(cur_doc.as_ref().map(|d| {
                                                let all_paths = collect_all_container_paths(&d.root);
                                                rect()
                                                    .horizontal()
                                                    .width(Size::fill())
                                                    .content(Content::Flex)
                                                    .cross_align(Alignment::Center)
                                                    .spacing(6.)
                                                    .child(
                                                        TextInput::new(search)
                                                            .compact()
                                                            .width(Size::flex(1.))
                                                            .height(Size::px(30.))
                                                            .leading(
                                                                Icon::new(IconType::SearchMd)
                                                                    .size(14.)
                                                                    .color(colors::fg_secondary()),
                                                            )
                                                            .placeholder(t(
                                                                "oneclient.nbt.search_placeholder",
                                                            )),
                                                    )
                                                    .child(
                                                        Button::new()
                                                            .secondary()
                                                            .small()
                                                            .tooltip(t("oneclient.nbt.undo"))
                                                            .enabled(can_undo)
                                                            .on_press(move |_| editor.undo())
                                                            .child(
                                                                Icon::new(IconType::ArrowLeft)
                                                                    .size(13.),
                                                            ),
                                                    )
                                                    .child(
                                                        Button::new()
                                                            .secondary()
                                                            .small()
                                                            .tooltip(t("oneclient.nbt.redo"))
                                                            .enabled(can_redo)
                                                            .on_press(move |_| editor.redo())
                                                            .child(
                                                                Icon::new(IconType::ArrowRight)
                                                                    .size(13.),
                                                            ),
                                                    )
                                                    .child(
                                                        Button::new()
                                                            .secondary()
                                                            .small()
                                                            .tooltip(t("oneclient.nbt.reload"))
                                                            .on_press(reload_doc)
                                                            .child(
                                                                Icon::new(IconType::RefreshCw01)
                                                                    .size(13.),
                                                            ),
                                                    )
                                                    .child(
                                                        Button::new()
                                                            .secondary()
                                                            .small()
                                                            .on_press(move |_| {
                                                                let mut exp = editor.expanded;
                                                                exp.set(all_paths.clone());
                                                            })
                                                            .text(t("oneclient.nbt.expand_all")),
                                                    )
                                                    .child(
                                                        Button::new()
                                                            .secondary()
                                                            .small()
                                                            .on_press(move |_| {
                                                                let mut exp = editor.expanded;
                                                                exp.set(BTreeSet::new());
                                                            })
                                                            .text(t("oneclient.nbt.collapse_all")),
                                                    )
                                            }))
                                            // Virtualized NBT tree
                                            .maybe_child(cur_doc.as_ref().map(|_| {
                                                let row_count = rows.len();
                                                rect()
                                                    .vertical()
                                                    .width(Size::fill())
                                                    .height(Size::flex(1.))
                                                    .content(Content::Flex)
                                                    .padding(Gaps::new_all(6.))
                                                    .corner_radius(rounded(10.))
                                                    .background(colors::page_elevated())
                                                    .border(border_all_color(
                                                        1.,
                                                        colors::component_border(),
                                                    ))
                                                    .child(if row_count == 0 {
                                                        rect()
                                                            .width(Size::fill())
                                                            .height(Size::fill())
                                                            .center()
                                                            .child(
                                                                label()
                                                                    .text(t("oneclient.nbt.empty"))
                                                                    .font_size(text_size(13.))
                                                                    .color(colors::fg_secondary()),
                                                            )
                                                            .into_element()
                                                    } else {
                                                        let rows_rc = Rc::new(rows);
                                                        let sel_cur = cur_selected.clone();
                                                        ScrollArea::new()
                                                            .width(Size::fill())
                                                            .height(Size::fill())
                                                            .lazy(
                                                                row_count,
                                                                TREE_ROW_HEIGHT,
                                                                TREE_ROW_SPACING,
                                                                move |idx| {
                                                                    render_tree_row(
                                                                        &rows_rc[idx],
                                                                        sel_cur.as_ref(),
                                                                        editor,
                                                                    )
                                                                },
                                                            )
                                                            .into_element()
                                                    })
                                            }))
                                            // Inspector & mutation footer
                                            .maybe_child(cur_doc.as_ref().map(|d| {
                                                let path_text = cur_selected
                                                    .as_ref()
                                                    .map(|p| format_path_id(p))
                                                    .unwrap_or_else(|| {
                                                        t("oneclient.nbt.root_path").to_string()
                                                    });
                                                let tag_text = selected_val
                                                    .as_ref()
                                                    .map(|v| v.tag().label())
                                                    .unwrap_or("Compound");
                                                let scalar_editable = selected_val
                                                    .as_ref()
                                                    .and_then(value_to_edit_string)
                                                    .is_some();
                                                let selected_byte_val = match selected_val {
                                                    Some(NbtValue::Byte(b)) => Some(b),
                                                    _ => None,
                                                };
                                                let selected_tag =
                                                    selected_val.as_ref().map(NbtValue::tag);
                                                let copy_val = cur_selected
                                                    .as_ref()
                                                    .and_then(|p| d.get(p).cloned())
                                                    .unwrap_or_else(|| {
                                                        NbtValue::Compound(d.root.clone())
                                                    });

                                                let apply_path = cur_selected.clone();
                                                let rename_path = cur_selected.clone();
                                                let duplicate_path = cur_selected.clone();
                                                let delete_path = cur_selected.clone();
                                                let add_parent_path =
                                                    cur_selected.clone().unwrap_or_default();
                                                let append_list_path =
                                                    cur_selected.clone().unwrap_or_default();
                                                let snbt_selected_path = cur_selected.clone();
                                                let copy_dispatch = dispatch.clone();

                                                rect()
                                                    .vertical()
                                                    .width(Size::fill())
                                                    .padding(Gaps::new_all(10.))
                                                    .spacing(7.)
                                                    .corner_radius(rounded(10.))
                                                    .background(colors::page_elevated())
                                                    .border(border_all_color(
                                                        1.,
                                                        colors::component_border(),
                                                    ))
                                                    // Row 1: Path + SNBT Copy + Byte toggle + Duplicate + Delete
                                                    .child(
                                                        rect()
                                                            .horizontal()
                                                            .width(Size::fill())
                                                            .content(Content::Flex)
                                                            .cross_align(Alignment::Center)
                                                            .spacing(6.)
                                                            .child(pill_badge(
                                                                tag_text,
                                                                colors::component_bg(),
                                                                colors::brand(),
                                                            ))
                                                            .child(
                                                                label()
                                                                    .text(path_text)
                                                                    .font_size(text_size(12.))
                                                                    .max_lines(1)
                                                                    .width(Size::flex(1.))
                                                                    .color(colors::fg_primary()),
                                                            )
                                                            .child(
                                                                Button::new()
                                                                    .secondary()
                                                                    .small()
                                                                    .on_press(move |_| {
                                                                        let snbt = format_snbt(
                                                                            &copy_val,
                                                                        );
                                                                        snbt_input.set(snbt.clone());
                                                                        if let Ok(mut cb) =
                                                                            arboard::Clipboard::new()
                                                                        {
                                                                            let _ = cb.set_text(snbt);
                                                                        }
                                                                        copy_dispatch
                                                                            .notify(t(
                                                                                "oneclient.nbt.notify.copied_snbt",
                                                                            ))
                                                                            .icon(IconType::Copy01)
                                                                            .toast_only()
                                                                            .send();
                                                                    })
                                                                    .child(
                                                                        Icon::new(IconType::Copy01)
                                                                            .size(12.),
                                                                    )
                                                                    .text(t("oneclient.nbt.copy_snbt")),
                                                            )
                                                            .maybe_child(selected_byte_val.map(|b| {
                                                                let toggle_path = apply_path.clone();
                                                                Button::new()
                                                                    .secondary()
                                                                    .small()
                                                                    .on_press(move |_| {
                                                                        if let Some(p) =
                                                                            toggle_path.as_ref()
                                                                        {
                                                                            let next_b = if b == 0 {
                                                                                1
                                                                            } else {
                                                                                0
                                                                            };
                                                                            if editor
                                                                                .mutate(|doc| {
                                                                                    doc.set_value(
                                                                                        p,
                                                                                        NbtValue::Byte(
                                                                                            next_b,
                                                                                        ),
                                                                                    )
                                                                                    .map_err(|e| {
                                                                                        e.to_string()
                                                                                    })
                                                                                })
                                                                                .is_ok()
                                                                            {
                                                                                let mut ev =
                                                                                    editor.edit_value;
                                                                                ev.set(
                                                                                    next_b
                                                                                        .to_string(),
                                                                                );
                                                                            }
                                                                        }
                                                                    })
                                                                    .text(if b == 0 {
                                                                        "0 -> 1"
                                                                    } else {
                                                                        "1 -> 0"
                                                                    })
                                                            }))
                                                            .maybe_child(cur_selected.is_some().then(|| {
                                                                Button::new()
                                                                    .secondary()
                                                                    .small()
                                                                    .on_press(move |_| {
                                                                        if let Some(p) =
                                                                            duplicate_path.as_ref()
                                                                        {
                                                                            let mut new_path = None;
                                                                            if editor
                                                                                .mutate(|doc| {
                                                                                    let np = doc
                                                                                        .duplicate_node(
                                                                                            p,
                                                                                        )
                                                                                        .map_err(|e| {
                                                                                            e.to_string()
                                                                                        })?;
                                                                                    new_path =
                                                                                        Some(np);
                                                                                    Ok(())
                                                                                })
                                                                                .is_ok()
                                                                            {
                                                                                if let Some(np) =
                                                                                    new_path
                                                                                {
                                                                                    let mut sel =
                                                                                        editor
                                                                                            .selected_path;
                                                                                    sel.set(Some(np));
                                                                                    editor
                                                                                        .sync_inspector_from_doc();
                                                                                }
                                                                            }
                                                                        }
                                                                    })
                                                                    .text(t("oneclient.nbt.duplicate"))
                                                            }))
                                                            .maybe_child(cur_selected.is_some().then(|| {
                                                                Button::new()
                                                                    .danger()
                                                                    .small()
                                                                    .on_press(move |_| {
                                                                        if let Some(p) =
                                                                            delete_path.as_ref()
                                                                        {
                                                                            if editor
                                                                                .mutate(|doc| {
                                                                                    doc.remove(p)
                                                                                        .map(|_| ())
                                                                                        .map_err(|e| {
                                                                                            e.to_string()
                                                                                        })
                                                                                })
                                                                                .is_ok()
                                                                            {
                                                                                let mut sel = editor
                                                                                    .selected_path;
                                                                                let mut ev =
                                                                                    editor.edit_value;
                                                                                let mut rb =
                                                                                    editor.rename_buf;
                                                                                sel.set(None);
                                                                                ev.set(String::new());
                                                                                rb.set(String::new());
                                                                            }
                                                                        }
                                                                    })
                                                                    .child(
                                                                        Icon::new(IconType::Trash01)
                                                                            .size(13.),
                                                                    )
                                                                    .text(t("oneclient.nbt.delete"))
                                                            })),
                                                    )
                                                    // Scalar/array value editor
                                                    .maybe_child(scalar_editable.then(|| {
                                                        let apply_p = apply_path.clone();
                                                        let tg = selected_tag.unwrap_or(NbtTag::String);
                                                        rect()
                                                            .horizontal()
                                                            .width(Size::fill())
                                                            .content(Content::Flex)
                                                            .cross_align(Alignment::Center)
                                                            .spacing(8.)
                                                            .child(
                                                                TextInput::new(editor.edit_value)
                                                                    .compact()
                                                                    .width(Size::flex(1.))
                                                                    .height(Size::px(30.))
                                                                    .placeholder(t(
                                                                        "oneclient.nbt.value_placeholder",
                                                                    )),
                                                            )
                                                            .child(
                                                                Button::new()
                                                                    .primary()
                                                                    .small()
                                                                    .on_press(move |_| {
                                                                        let Some(p) =
                                                                            apply_p.as_ref()
                                                                        else {
                                                                            return;
                                                                        };
                                                                        let raw = editor
                                                                            .edit_value
                                                                            .read()
                                                                            .clone();
                                                                        match parse_edited_value(
                                                                            tg, &raw,
                                                                        ) {
                                                                            Ok(new_val) => {
                                                                                let _ = editor.mutate(
                                                                                    |doc| {
                                                                                        doc.set_value(
                                                                                            p,
                                                                                            new_val,
                                                                                        )
                                                                                        .map_err(
                                                                                            |e| {
                                                                                                e.to_string()
                                                                                            },
                                                                                        )
                                                                                    },
                                                                                );
                                                                            }
                                                                            Err(err) => {
                                                                                let mut se =
                                                                                    editor
                                                                                        .status_error;
                                                                                se.set(Some(err));
                                                                            }
                                                                        }
                                                                    })
                                                                    .text(t("oneclient.nbt.apply_value")),
                                                            )
                                                    }))
                                                    // Key rename row
                                                    .maybe_child(selected_is_key.then(|| {
                                                        let rp = rename_path.clone();
                                                        rect()
                                                            .horizontal()
                                                            .width(Size::fill())
                                                            .content(Content::Flex)
                                                            .cross_align(Alignment::Center)
                                                            .spacing(8.)
                                                            .child(
                                                                TextInput::new(editor.rename_buf)
                                                                    .compact()
                                                                    .width(Size::flex(1.))
                                                                    .height(Size::px(30.))
                                                                    .placeholder(t(
                                                                        "oneclient.nbt.rename_placeholder",
                                                                    )),
                                                            )
                                                            .child(
                                                                Button::new()
                                                                    .secondary()
                                                                    .small()
                                                                    .on_press(move |_| {
                                                                        let Some(p) = rp.as_ref()
                                                                        else {
                                                                            return;
                                                                        };
                                                                        let Some((
                                                                            NbtPathSegment::Key(
                                                                                old_k,
                                                                            ),
                                                                            parent,
                                                                        )) = p.split_last()
                                                                        else {
                                                                            return;
                                                                        };
                                                                        let nk = editor
                                                                            .rename_buf
                                                                            .read()
                                                                            .trim()
                                                                            .to_string();
                                                                        if editor
                                                                            .mutate(|doc| {
                                                                                doc.rename_key(
                                                                                    parent,
                                                                                    old_k,
                                                                                    nk.clone(),
                                                                                )
                                                                                .map_err(|e| {
                                                                                    e.to_string()
                                                                                })
                                                                            })
                                                                            .is_ok()
                                                                        {
                                                                            let mut next_path =
                                                                                parent.to_vec();
                                                                            next_path.push(
                                                                                NbtPathSegment::Key(
                                                                                    nk,
                                                                                ),
                                                                            );
                                                                            let mut sel =
                                                                                editor
                                                                                    .selected_path;
                                                                            sel.set(Some(next_path));
                                                                        }
                                                                    })
                                                                    .text(t("oneclient.nbt.rename")),
                                                            )
                                                    }))
                                                    // Add child to Compound (or root)
                                                    .maybe_child(selected_is_root_or_compound.then(
                                                        || {
                                                            let parent_p = add_parent_path.clone();
                                                            let tag_opts = tag_labels.clone();
                                                            rect()
                                                                .horizontal()
                                                                .width(Size::fill())
                                                                .content(Content::Flex)
                                                                .cross_align(Alignment::Center)
                                                                .spacing(8.)
                                                                .child(
                                                                    TextInput::new(new_key)
                                                                        .compact()
                                                                        .width(Size::flex(1.))
                                                                        .height(Size::px(30.))
                                                                        .placeholder(t(
                                                                            "oneclient.nbt.new_key_placeholder",
                                                                        )),
                                                                )
                                                                .child(
                                                                    Dropdown::new(
                                                                        selected_new_tag
                                                                            .label()
                                                                            .to_string(),
                                                                        tag_opts,
                                                                    )
                                                                    .width(Size::px(120.))
                                                                    .height(Size::px(28.))
                                                                    .outlined()
                                                                    .on_select(move |idx: usize| {
                                                                        new_tag_idx.set(idx);
                                                                    }),
                                                                )
                                                                .child(
                                                                    Button::new()
                                                                        .secondary()
                                                                        .small()
                                                                        .on_press(move |_| {
                                                                            let key = new_key
                                                                                .read()
                                                                                .trim()
                                                                                .to_string();
                                                                            let val = NbtValue::default_for_tag(
                                                                                selected_new_tag,
                                                                            );
                                                                            if editor
                                                                                .mutate(|doc| {
                                                                                    doc.insert_compound_entry(
                                                                                        &parent_p,
                                                                                        key.clone(),
                                                                                        val.clone(),
                                                                                    )
                                                                                    .map_err(|e| {
                                                                                        e.to_string()
                                                                                    })
                                                                                })
                                                                                .is_ok()
                                                                            {
                                                                                if !parent_p
                                                                                    .is_empty()
                                                                                {
                                                                                    let mut exp = editor
                                                                                        .expanded;
                                                                                    let mut next =
                                                                                        exp.read()
                                                                                            .clone();
                                                                                    next.insert(format_path_id(&parent_p));
                                                                                    exp.set(next);
                                                                                }
                                                                                let mut np =
                                                                                    parent_p.clone();
                                                                                np.push(NbtPathSegment::Key(key.clone()));
                                                                                let mut sel = editor
                                                                                    .selected_path;
                                                                                let mut rb = editor
                                                                                    .rename_buf;
                                                                                let mut ev = editor
                                                                                    .edit_value;
                                                                                sel.set(Some(np));
                                                                                rb.set(key);
                                                                                ev.set(value_to_edit_string(&val).unwrap_or_default());
                                                                                new_key.set(String::new());
                                                                            }
                                                                        })
                                                                        .child(
                                                                            Icon::new(IconType::Plus)
                                                                                .size(13.),
                                                                        )
                                                                        .text(t(
                                                                            "oneclient.nbt.add_tag",
                                                                        )),
                                                                )
                                                        },
                                                    ))
                                                    // Append item to List
                                                    .maybe_child(selected_list_tag.map(|elem_tag| {
                                                        let list_p = append_list_path.clone();
                                                        let tag_opts = tag_labels.clone();
                                                        let effective_tag = if elem_tag == NbtTag::End {
                                                            selected_new_tag
                                                        } else {
                                                            elem_tag
                                                        };
                                                        rect()
                                                            .horizontal()
                                                            .width(Size::fill())
                                                            .cross_align(Alignment::Center)
                                                            .spacing(8.)
                                                            .maybe_child(
                                                                (elem_tag == NbtTag::End).then(|| {
                                                                    Dropdown::new(
                                                                        selected_new_tag
                                                                            .label()
                                                                            .to_string(),
                                                                        tag_opts,
                                                                    )
                                                                    .width(Size::px(120.))
                                                                    .height(Size::px(28.))
                                                                    .outlined()
                                                                    .on_select(move |idx: usize| {
                                                                        new_tag_idx.set(idx);
                                                                    })
                                                                }),
                                                            )
                                                            .child(
                                                                Button::new()
                                                                    .secondary()
                                                                    .small()
                                                                    .on_press(move |_| {
                                                                        let val = NbtValue::default_for_tag(effective_tag);
                                                                        if editor
                                                                            .mutate(|doc| {
                                                                                doc.append_list_item(
                                                                                    &list_p,
                                                                                    val.clone(),
                                                                                )
                                                                                .map_err(|e| {
                                                                                    e.to_string()
                                                                                })
                                                                            })
                                                                            .is_ok()
                                                                        {
                                                                            let mut exp =
                                                                                editor.expanded;
                                                                            let mut next =
                                                                                exp.read().clone();
                                                                            next.insert(
                                                                                format_path_id(&list_p),
                                                                            );
                                                                            exp.set(next);
                                                                        }
                                                                    })
                                                                    .child(
                                                                        Icon::new(IconType::Plus)
                                                                            .size(13.),
                                                                    )
                                                                    .text(t(
                                                                        "oneclient.nbt.append_item",
                                                                    )),
                                                            )
                                                    }))
                                                    // SNBT Clipboard / Paste Insert bar
                                                    .child(
                                                        rect()
                                                            .horizontal()
                                                            .width(Size::fill())
                                                            .content(Content::Flex)
                                                            .cross_align(Alignment::Center)
                                                            .spacing(6.)
                                                            .child(
                                                                TextInput::new(snbt_input)
                                                                    .compact()
                                                                    .width(Size::flex(1.))
                                                                    .height(Size::px(30.))
                                                                    .placeholder(t(
                                                                        "oneclient.nbt.snbt_placeholder",
                                                                    )),
                                                            )
                                                            .child(
                                                                Button::new()
                                                                    .secondary()
                                                                    .small()
                                                                    .on_press(move |_| {
                                                                        match arboard::Clipboard::new()
                                                                            .and_then(|mut cb| cb.get_text())
                                                                        {
                                                                            Ok(txt) => {
                                                                                snbt_input.set(txt);
                                                                                let mut se =
                                                                                    editor
                                                                                        .status_error;
                                                                                se.set(None);
                                                                            }
                                                                            Err(e) => {
                                                                                let mut se =
                                                                                    editor
                                                                                        .status_error;
                                                                                se.set(Some(format!(
                                                                                    "{}: {e}",
                                                                                    t("oneclient.nbt.err.clipboard")
                                                                                )));
                                                                            }
                                                                        }
                                                                    })
                                                                    .child(
                                                                        Icon::new(
                                                                            IconType::ClipboardCheck,
                                                                        )
                                                                        .size(13.),
                                                                    )
                                                                    .text(t(
                                                                        "oneclient.nbt.paste_clipboard",
                                                                    )),
                                                            )
                                                            .child(
                                                                Button::new()
                                                                    .secondary()
                                                                    .small()
                                                                    .on_press(move |_| {
                                                                        let raw = snbt_input
                                                                            .read()
                                                                            .trim()
                                                                            .to_string();
                                                                        match parse_snbt(&raw) {
                                                                            Ok(val) => {
                                                                                let res = insert_snbt_into_selection(
                                                                                    editor,
                                                                                    snbt_selected_path.as_deref(),
                                                                                    selected_list_tag.is_some(),
                                                                                    selected_is_root_or_compound,
                                                                                    new_key.read().trim(),
                                                                                    val,
                                                                                );
                                                                                if res.is_ok() {
                                                                                    snbt_input.set(String::new());
                                                                                }
                                                                            }
                                                                            Err(e) => {
                                                                                let mut se =
                                                                                    editor
                                                                                        .status_error;
                                                                                se.set(Some(e.to_string()));
                                                                            }
                                                                        }
                                                                    })
                                                                    .text(t(
                                                                        "oneclient.nbt.insert_snbt",
                                                                    )),
                                                            ),
                                                    )
                                                    .maybe_child(editor.status_error.read().clone().map(
                                                        |err| {
                                                            label()
                                                                .text(err)
                                                                .font_size(text_size(11.5))
                                                                .color(colors::danger())
                                                        },
                                                    ))
                                            })),
                                    )
                                    .into_element()
                            }),
                    ),
            )
            .into_element()
    }
}

#[allow(clippy::too_many_arguments)]
fn render_world_picker(
    editor: EditorSignals,
    sess_sig: SessionSignals,
    mut show_world_picker: State<bool>,
    mut picker_worlds: State<Vec<DiscoveredWorld>>,
    mut picker_loading: State<bool>,
    mut picker_filter: State<usize>,
    picker_search: State<String>,
    cur_path: PathBuf,
    has_active_doc: bool,
    has_preset_worlds: bool,
) -> Element {
    let filter_idx = *picker_filter.read();
    let needle = picker_search.read().trim().to_lowercase();
    let loading = *picker_loading.read();
    let worlds = picker_worlds.read().clone();

    let filtered: Vec<DiscoveredWorld> = worlds
        .into_iter()
        .filter(|w| match filter_idx {
            1 => w.edition == WorldEdition::Java,
            2 => w.edition == WorldEdition::Bedrock,
            _ => true,
        })
        .filter(|w| {
            needle.is_empty()
                || w.name.to_lowercase().contains(&needle)
                || w.source_label.to_lowercase().contains(&needle)
                || w.subtitle.to_lowercase().contains(&needle)
        })
        .collect();

    let browse_folder = {
        let initial = cur_path;
        move |_| {
            let start_dir = if initial.is_dir() {
                initial.parent().map(Path::to_path_buf)
            } else {
                initial.parent().and_then(Path::parent).map(Path::to_path_buf)
            };
            spawn(async move {
                let mut dialog = rfd::AsyncFileDialog::new()
                    .set_title(t("oneclient.nbt.dialog.open_world_title"));
                if let Some(dir) = start_dir.filter(|p| p.is_dir()) {
                    dialog = dialog.set_directory(dir);
                }
                if let Some(folder) = dialog.pick_folder().await {
                    let p = folder.path().to_path_buf();
                    let wname = p
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Minecraft World")
                        .to_string();
                    let mut active_path = editor.active_path;
                    let mut active_title = editor.active_title;
                    active_path.set(p.clone());
                    active_title.set(wname);
                    show_world_picker.set(false);
                    open_path_into_studio(&p, true, editor, sess_sig);
                }
            });
        }
    };

    let mut controls = rect()
        .horizontal()
        .width(Size::fill())
        .content(Content::Flex)
        .cross_align(Alignment::Center)
        .spacing(8.)
        .child(
            Button::new()
                .small()
                .map_style(filter_idx == 0)
                .on_press(move |_| picker_filter.set(0))
                .text(t("oneclient.nbt.picker.filter.all")),
        )
        .child(
            Button::new()
                .small()
                .map_style(filter_idx == 1)
                .on_press(move |_| picker_filter.set(1))
                .text(t("oneclient.nbt.picker.filter.java")),
        )
        .child(
            Button::new()
                .small()
                .map_style(filter_idx == 2)
                .on_press(move |_| picker_filter.set(2))
                .text(t("oneclient.nbt.picker.filter.bedrock")),
        )
        .child(
            TextInput::new(picker_search)
                .compact()
                .width(Size::flex(1.))
                .height(Size::px(30.))
                .leading(
                    Icon::new(IconType::SearchMd)
                        .size(14.)
                        .color(colors::fg_secondary()),
                )
                .placeholder(t("oneclient.nbt.picker.search")),
        );

    if !has_preset_worlds {
        controls = controls.child(
            Button::new()
                .secondary()
                .small()
                .enabled(!loading)
                .on_press(move |_| {
                    picker_loading.set(true);
                    spawn(async move {
                        let found = crate::launcher::off_ui(discover_oneclient_worlds()).await;
                        picker_worlds.set(found);
                        picker_loading.set(false);
                    });
                })
                .child(Icon::new(IconType::RefreshCw01).size(13.))
                .text(t("oneclient.nbt.picker.refresh")),
        );
    }

    controls = controls
        .child(
            Button::new()
                .secondary()
                .small()
                .on_press(browse_folder)
                .child(Icon::new(IconType::Folder).size(13.))
                .text(t("oneclient.nbt.picker.browse_folder")),
        )
        .maybe_child(has_active_doc.then(|| {
            Button::new()
                .primary()
                .small()
                .on_press(move |_| show_world_picker.set(false))
                .text(t("oneclient.common.back"))
        }));

    let body_content = if loading && filtered.is_empty() {
        rect()
            .width(Size::fill())
            .height(Size::flex(1.))
            .center()
            .child(
                label()
                    .text(t("oneclient.nbt.picker.scanning"))
                    .font_size(text_size(13.))
                    .color(colors::fg_secondary()),
            )
            .into_element()
    } else if filtered.is_empty() {
        rect()
            .vertical()
            .width(Size::fill())
            .height(Size::flex(1.))
            .center()
            .spacing(10.)
            .child(
                Icon::new(IconType::Globe01)
                    .size(32.)
                    .color(colors::fg_secondary()),
            )
            .child(
                label()
                    .text(t("oneclient.nbt.picker.empty.title"))
                    .font_size(text_size(15.))
                    .font_weight(FontWeight::SEMI_BOLD)
                    .color(colors::fg_primary()),
            )
            .child(
                label()
                    .text(t("oneclient.nbt.picker.empty.hint"))
                    .font_size(text_size(12.))
                    .color(colors::fg_secondary()),
            )
            .into_element()
    } else {
        let mut grid = ScrollArea::new()
            .width(Size::fill())
            .height(Size::flex(1.))
            .scrollbar_gutter(true)
            .spacing(10.);
        for chunk in filtered.chunks(2) {
            let left = WorldPickerCard {
                world: chunk[0].clone(),
                on_pick: {
                    let w = chunk[0].clone();
                    EventHandler::new(move |_| {
                        let mut active_path = editor.active_path;
                        let mut active_title = editor.active_title;
                        active_path.set(w.path.clone());
                        active_title.set(w.name.clone());
                        show_world_picker.set(false);
                        open_path_into_studio(&w.path, true, editor, sess_sig);
                    })
                },
            }
            .into_element();
            let right = if let Some(second) = chunk.get(1) {
                let w = second.clone();
                WorldPickerCard {
                    world: second.clone(),
                    on_pick: EventHandler::new(move |_| {
                        let mut active_path = editor.active_path;
                        let mut active_title = editor.active_title;
                        active_path.set(w.path.clone());
                        active_title.set(w.name.clone());
                        show_world_picker.set(false);
                        open_path_into_studio(&w.path, true, editor, sess_sig);
                    }),
                }
                .into_element()
            } else {
                rect().width(Size::flex(1.)).into_element()
            };
            grid = grid.child(
                rect()
                    .horizontal()
                    .width(Size::fill())
                    .content(Content::Flex)
                    .spacing(10.)
                    .child(left)
                    .child(right),
            );
        }
        grid.into_element()
    };

    rect()
        .vertical()
        .width(Size::fill())
        .height(Size::flex(1.))
        .content(Content::Flex)
        .overflow(Overflow::Clip)
        .spacing(10.)
        .child(controls)
        .child(body_content)
        .into_element()
}

trait PickerFilterButtonExt {
    fn map_style(self, active: bool) -> Self;
}

impl PickerFilterButtonExt for Button {
    fn map_style(self, active: bool) -> Self {
        if active {
            self.primary()
        } else {
            self.secondary()
        }
    }
}

#[derive(Clone, PartialEq)]
struct WorldPickerCard {
    world: DiscoveredWorld,
    on_pick: EventHandler<()>,
}

impl Component for WorldPickerCard {
    fn render(&self) -> impl IntoElement {
        let mut hovered = use_state(|| false);
        let hovering = *hovered.read();
        let w = &self.world;
        let on_pick = self.on_pick.clone();
        let (pill_bg, pill_fg) = match w.edition {
            WorldEdition::Java => (colors::code_chat().with_a(28), colors::code_chat()),
            WorldEdition::Bedrock => (colors::brand().with_a(28), colors::brand()),
        };

        let icon = match &w.icon {
            Some(path) if path.is_file() => rect()
                .width(Size::px(48.))
                .height(Size::px(48.))
                .corner_radius(rounded(8.))
                .overflow(Overflow::Clip)
                .background(colors::component_bg())
                .child(LocalImage::new(path.clone(), 64, true).skeleton(true))
                .into_element(),
            _ => rect()
                .width(Size::px(48.))
                .height(Size::px(48.))
                .corner_radius(rounded(8.))
                .background(colors::component_bg())
                .center()
                .child(
                    Icon::new(IconType::Globe01)
                        .size(22.)
                        .color(colors::fg_secondary()),
                )
                .into_element(),
        };

        rect()
            .horizontal()
            .width(Size::flex(1.))
            .height(Size::px(82.))
            .content(Content::Flex)
            .overflow(Overflow::Clip)
            .cross_align(Alignment::Center)
            .spacing(12.)
            .padding(Gaps::new_all(12.))
            .corner_radius(rounded(10.))
            .background(if hovering {
                colors::component_bg_hover()
            } else {
                colors::component_bg()
            })
            .border(border_all_color(
                1.,
                if hovering {
                    colors::component_border_hover()
                } else {
                    colors::component_border()
                },
            ))
            .cursor(CursorIcon::Pointer)
            .on_pointer_enter(move |_| hovered.set(true))
            .on_pointer_leave(move |_| hovered.set(false))
            .on_press(move |_| on_pick.call(()))
            .child(icon)
            .child(
                rect()
                    .vertical()
                    .width(Size::flex(1.))
                    .overflow(Overflow::Clip)
                    .spacing(3.)
                    .child(
                        rect()
                            .horizontal()
                            .width(Size::fill())
                            .content(Content::Flex)
                            .overflow(Overflow::Clip)
                            .cross_align(Alignment::Center)
                            .spacing(6.)
                            .child(
                                rect()
                                    .width(Size::flex(1.))
                                    .overflow(Overflow::Clip)
                                    .child(
                                        label()
                                            .text(w.name.clone())
                                            .font_size(text_size(14.))
                                            .font_weight(FontWeight::SEMI_BOLD)
                                            .max_lines(1)
                                            .text_overflow(TextOverflow::Ellipsis)
                                            .color(colors::fg_primary()),
                                    ),
                            )
                            .child(pill_badge(w.edition.label(), pill_bg, pill_fg)),
                    )
                    .child(
                        label()
                            .text(format!("{} \u{b7} {}", w.source_label, w.subtitle))
                            .font_size(text_size(11.5))
                            .max_lines(1)
                            .text_overflow(TextOverflow::Ellipsis)
                            .color(colors::fg_secondary()),
                    )
                    .child(
                        label()
                            .text(w.path.display().to_string())
                            .font_size(text_size(10.5))
                            .max_lines(1)
                            .text_overflow(TextOverflow::Ellipsis)
                            .color(colors::fg_secondary().with_a(180)),
                    ),
            )
            .into_element()
    }
}

fn pill_badge(text: &str, bg: Color, fg: Color) -> Element {
    rect()
        .padding(Gaps::new_symmetric(2., 8.))
        .corner_radius(rounded(999.))
        .background(bg)
        .border(border_all_color(1., colors::component_border()))
        .child(
            label()
                .text(text.to_string())
                .font_size(text_size(10.5))
                .font_weight(FontWeight::MEDIUM)
                .color(fg),
        )
        .into_element()
}

fn insert_snbt_into_selection(
    editor: EditorSignals,
    sel_path: Option<&[NbtPathSegment]>,
    is_list: bool,
    is_compound_or_root: bool,
    key_hint: &str,
    val: NbtValue,
) -> Result<(), String> {
    if is_list {
        let list_p = sel_path.unwrap_or(&[]).to_vec();
        editor.mutate(|doc| {
            doc.append_list_item(&list_p, val)
                .map_err(|e| e.to_string())
        })?;
        let mut exp = editor.expanded;
        let mut next = exp.read().clone();
        next.insert(format_path_id(&list_p));
        exp.set(next);
        return Ok(());
    }

    if is_compound_or_root {
        let parent_p = sel_path.unwrap_or(&[]).to_vec();
        let base_key = if key_hint.is_empty() {
            "pasted_tag"
        } else {
            key_hint
        };
        let mut chosen_key = base_key.to_string();
        if let Some(d) = editor.doc.peek().as_ref() {
            let existing = if parent_p.is_empty() {
                Some(&d.root)
            } else {
                d.get(&parent_p).and_then(NbtValue::as_compound)
            };
            if let Some(map) = existing {
                let mut n = 2usize;
                while map.contains_key(&chosen_key) {
                    chosen_key = format!("{base_key}_{n}");
                    n += 1;
                }
            }
        }
        let ins_key = chosen_key.clone();
        editor.mutate(|doc| {
            doc.insert_compound_entry(&parent_p, ins_key, val)
                .map_err(|e| e.to_string())
        })?;
        if !parent_p.is_empty() {
            let mut exp = editor.expanded;
            let mut next = exp.read().clone();
            next.insert(format_path_id(&parent_p));
            exp.set(next);
        }
        let mut np = parent_p;
        np.push(NbtPathSegment::Key(chosen_key));
        let mut sel = editor.selected_path;
        sel.set(Some(np));
        editor.sync_inspector_from_doc();
        return Ok(());
    }

    if let Some(p) = sel_path {
        editor.mutate(|doc| doc.set_value(p, val).map_err(|e| e.to_string()))?;
        editor.sync_inspector_from_doc();
        return Ok(());
    }

    Err("Select a target node to insert SNBT".into())
}

fn render_tree_row(
    node: &FlatNbtNode,
    sel_cur: Option<&Vec<NbtPathSegment>>,
    editor: EditorSignals,
) -> Element {
    let is_selected = sel_cur == Some(&node.path);
    let toggle_id = node.path_id.clone();
    let row_path = node.path.clone();
    let row_has_children = node.has_children;
    let row_is_expanded = node.is_expanded;
    let row_name = node.name.clone();
    let row_preview = node.preview.clone();
    let row_tag_label = node.tag.label();
    let tag_color = tag_badge_color(node.tag);
    let row_depth = node.depth;

    rect()
        .horizontal()
        .width(Size::fill())
        .height(Size::px(TREE_ROW_HEIGHT))
        .cross_align(Alignment::Center)
        .padding(Gaps::new(0., 8., 0., 8. + (row_depth as f32 * 16.)))
        .spacing(6.)
        .corner_radius(rounded(6.))
        .background(if is_selected {
            colors::selection_bg()
        } else {
            Color::TRANSPARENT
        })
        .on_press(move |_| {
            let mut se = editor.status_error;
            let mut sel = editor.selected_path;
            se.set(None);
            sel.set(Some(row_path.clone()));
            editor.sync_inspector_from_doc();
            if row_has_children {
                let mut exp = editor.expanded;
                let mut next = exp.read().clone();
                if row_is_expanded {
                    next.remove(&toggle_id);
                } else {
                    next.insert(toggle_id.clone());
                }
                exp.set(next);
            }
        })
        .child(if row_has_children {
            Icon::new(if row_is_expanded {
                IconType::ChevronDown
            } else {
                IconType::ChevronRight
            })
            .size(13.)
            .color(colors::fg_secondary())
            .into_element()
        } else {
            rect().width(Size::px(13.)).height(Size::px(13.)).into_element()
        })
        .child(
            rect()
                .padding(Gaps::new_symmetric(1., 6.))
                .corner_radius(rounded(4.))
                .background(tag_color.with_a(32))
                .child(
                    label()
                        .text(row_tag_label)
                        .font_size(text_size(10.))
                        .font_weight(FontWeight::MEDIUM)
                        .color(tag_color),
                ),
        )
        .child(
            label()
                .text(row_name)
                .font_size(text_size(12.5))
                .font_weight(FontWeight::MEDIUM)
                .color(colors::fg_primary()),
        )
        .child(
            label()
                .text(row_preview)
                .font_size(text_size(12.))
                .max_lines(1)
                .color(colors::fg_secondary()),
        )
        .into_element()
}

fn render_world_sidebar(
    sess_rc: Rc<RefCell<WorldNbtSession>>,
    editor: EditorSignals,
    sess_sig: SessionSignals,
    cur_target: Option<&WorldNbtTarget>,
) -> Element {
    let sess_ref = sess_rc.borrow();
    let edition = sess_ref.edition;
    let level_target = WorldNbtTarget::LevelDat(sess_ref.level_dat_path.clone());
    let cur_dim = *sess_sig.chunk_dim.read();
    let java_entities = *sess_sig.java_entities_layer.read();
    let bedrock_tag = *sess_sig.bedrock_chunk_tag.read();
    let gx = *sess_sig.grid_center_x.read();
    let gz = *sess_sig.grid_center_z.read();

    let hits = sess_sig.world_search_hits.read().clone();
    let players = sess_sig.players.read().clone();
    let data_entries = sess_sig.data_entries.read().clone();

    let is_level_active = matches!(cur_target, Some(WorldNbtTarget::LevelDat(_)));
    let active_chunk_coords = match cur_target {
        Some(WorldNbtTarget::JavaChunk { dim, cx, cz, .. }) if *dim == cur_dim => Some((*cx, *cz)),
        Some(WorldNbtTarget::BedrockDbKey { key, .. }) => {
            oneclient_bedrock::bedrock_db::classify_bedrock_chunk_key(key)
                .filter(|(dim, _, _, _)| *dim == cur_dim)
                .map(|(_, cx, cz, _)| (cx, cz))
        }
        _ => None,
    };

    let sess_opt_for_search = Some(sess_rc.clone());
    let sess_opt_for_level = Some(sess_rc.clone());
    let sess_opt_for_load_chunk = Some(sess_rc.clone());

    let mut chunk_cells_rows = Vec::with_capacity(7);
    for dz in (gz - 3)..=(gz + 3) {
        let mut cells = Vec::with_capacity(7);
        for dx in (gx - 3)..=(gx + 3) {
            let populated = sess_ref.is_chunk_populated(cur_dim, dx, dz);
            let is_active = active_chunk_coords == Some((dx, dz));
            let is_center = dx == gx && dz == gz;
            let bg = if is_active {
                colors::brand().with_a(140)
            } else if populated {
                colors::success().with_a(65)
            } else {
                colors::component_bg()
            };
            let brd = if is_active {
                colors::brand()
            } else if populated {
                colors::success().with_a(135)
            } else {
                colors::component_border()
            };
            let sess_cell = Some(sess_rc.clone());
            cells.push(
                rect()
                    .width(Size::flex(1.))
                    .height(Size::px(22.))
                    .center()
                    .corner_radius(rounded(3.))
                    .background(bg)
                    .border(border_all_color(1., brd))
                    .on_press(move |_| {
                        let mut cx_in = sess_sig.chunk_x_input;
                        let mut cz_in = sess_sig.chunk_z_input;
                        cx_in.set(dx.to_string());
                        cz_in.set(dz.to_string());
                        let target = match edition {
                            WorldEdition::Java => WorldNbtTarget::JavaChunk {
                                dim: cur_dim,
                                cx: dx,
                                cz: dz,
                                entities_layer: java_entities,
                            },
                            WorldEdition::Bedrock => {
                                WorldNbtTarget::bedrock_chunk(cur_dim, dx, dz, bedrock_tag)
                            }
                        };
                        load_world_target(editor, &sess_cell, target);
                    })
                    .child(if is_active || is_center {
                        label()
                            .text(if is_active { "•" } else { "+" })
                            .font_size(text_size(10.))
                            .color(colors::fg_primary())
                            .into_element()
                    } else {
                        rect().into_element()
                    })
                    .into_element(),
            );
        }
        chunk_cells_rows.push(
            rect()
                .horizontal()
                .width(Size::fill())
                .content(Content::Flex)
                .spacing(2.)
                .children(cells)
                .into_element(),
        );
    }
    drop(sess_ref);

    let sess_for_dim = sess_rc.clone();
    let switch_dim = move |dim: AnvilDimension| {
        let mut cd = sess_sig.chunk_dim;
        cd.set(dim);
        if let Some((cx, cz)) = sess_for_dim.borrow().sample_populated_chunk(dim) {
            let mut gcx = sess_sig.grid_center_x;
            let mut gcz = sess_sig.grid_center_z;
            let mut cxi = sess_sig.chunk_x_input;
            let mut czi = sess_sig.chunk_z_input;
            gcx.set(cx);
            gcz.set(cz);
            cxi.set(cx.to_string());
            czi.set(cz.to_string());
        }
    };

    rect()
        .vertical()
        .width(Size::px(272.))
        .height(Size::fill())
        .content(Content::Flex)
        .overflow(Overflow::Clip)
        .padding(Gaps::new_all(10.))
        .spacing(10.)
        .corner_radius(rounded(10.))
        .background(colors::page_elevated())
        .border(border_all_color(1., colors::component_border()))
        .child(
            ScrollArea::new()
                .width(Size::fill())
                .height(Size::flex(1.))
                .scrollbar_gutter(true)
                .child(
                    rect()
                        .vertical()
                        .width(Size::fill())
                        .spacing(12.)
                        // 1. World Search
                        .child(
                            rect()
                                .vertical()
                                .width(Size::fill())
                                .spacing(6.)
                                .child(sidebar_section_header(
                                    IconType::SearchMd,
                                    t("oneclient.nbt.sidebar.world_search"),
                                ))
                                .child(
                                    rect()
                                        .horizontal()
                                        .width(Size::fill())
                                        .content(Content::Flex)
                                        .cross_align(Alignment::Center)
                                        .spacing(4.)
                                        .child(
                                            TextInput::new(sess_sig.world_search_query)
                                                .compact()
                                                .width(Size::flex(1.))
                                                .height(Size::px(30.))
                                                .placeholder(t(
                                                    "oneclient.nbt.sidebar.search_placeholder",
                                                )),
                                        )
                                        .child(
                                            Button::new()
                                                .secondary()
                                                .small()
                                                .on_press(move |_| {
                                                    let q = sess_sig
                                                        .world_search_query
                                                        .read()
                                                        .clone();
                                                    let found = sess_opt_for_search
                                                        .as_ref()
                                                        .map(|rc| rc.borrow().search_world(&q, 50))
                                                        .unwrap_or_default();
                                                    let mut wh = sess_sig.world_search_hits;
                                                    wh.set(found);
                                                })
                                                .text(t("oneclient.nbt.sidebar.search_go")),
                                        ),
                                )
                                .maybe_child((!sess_sig.world_search_query.read().trim().is_empty()).then(|| {
                                    if hits.is_empty() {
                                        label()
                                            .text(t("oneclient.nbt.sidebar.no_hits"))
                                            .font_size(text_size(11.))
                                            .color(colors::fg_secondary())
                                            .into_element()
                                    } else {
                                        let sess_hit_rc = sess_rc.clone();
                                        rect()
                                            .vertical()
                                            .width(Size::fill())
                                            .spacing(3.)
                                            .children(hits.into_iter().take(12).map(|hit| {
                                                let sess_h = Some(sess_hit_rc.clone());
                                                let target_h = hit.target.clone();
                                                let path_h = hit.path.clone();
                                                rect()
                                                    .vertical()
                                                    .width(Size::fill())
                                                    .padding(Gaps::new_symmetric(4., 6.))
                                                    .corner_radius(rounded(6.))
                                                    .background(colors::component_bg())
                                                    .on_press(move |_| {
                                                        load_world_target(
                                                            editor,
                                                            &sess_h,
                                                            target_h.clone(),
                                                        );
                                                        if !path_h.is_empty() {
                                                            let mut exp = editor.expanded;
                                                            let mut next = exp.read().clone();
                                                            for len in 1..path_h.len() {
                                                                next.insert(format_path_id(
                                                                    &path_h[..len],
                                                                ));
                                                            }
                                                            exp.set(next);
                                                            let mut sel = editor.selected_path;
                                                            sel.set(Some(path_h.clone()));
                                                            editor.sync_inspector_from_doc();
                                                        }
                                                    })
                                                    .child(
                                                        label()
                                                            .text(format!(
                                                                "{} — {}",
                                                                hit.target_label, hit.path_display
                                                            ))
                                                            .font_size(text_size(11.))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .max_lines(1)
                                                            .color(colors::fg_primary()),
                                                    )
                                                    .child(
                                                        label()
                                                            .text(hit.preview)
                                                            .font_size(text_size(10.5))
                                                            .max_lines(1)
                                                            .color(colors::fg_secondary()),
                                                    )
                                                    .into_element()
                                            }))
                                            .into_element()
                                    }
                                })),
                        )
                        // 2. World Settings (`level.dat`)
                        .child(
                            rect()
                                .vertical()
                                .width(Size::fill())
                                .spacing(6.)
                                .child(sidebar_section_header(
                                    IconType::File02,
                                    t("oneclient.nbt.sidebar.world_settings"),
                                ))
                                .child(sidebar_nav_item(
                                    "level.dat",
                                    edition.label(),
                                    is_level_active,
                                    move |_| {
                                        load_world_target(
                                            editor,
                                            &sess_opt_for_level,
                                            level_target.clone(),
                                        );
                                    },
                                )),
                        )
                        // 3. Players
                        .child(
                            rect()
                                .vertical()
                                .width(Size::fill())
                                .spacing(6.)
                                .child(sidebar_section_header(
                                    IconType::Users01,
                                    t("oneclient.nbt.sidebar.players"),
                                ))
                                .child(if players.is_empty() {
                                    label()
                                        .text(t("oneclient.nbt.sidebar.no_players"))
                                        .font_size(text_size(11.))
                                        .color(colors::fg_secondary())
                                        .into_element()
                                } else {
                                    let sess_p_rc = sess_rc.clone();
                                    rect()
                                        .vertical()
                                        .width(Size::fill())
                                        .spacing(4.)
                                        .children(players.into_iter().map(|entry| {
                                            let active = cur_target == Some(&entry.target);
                                            let sess_p = Some(sess_p_rc.clone());
                                            let tgt = entry.target.clone();
                                            sidebar_nav_item(
                                                &entry.label,
                                                &entry.subtitle,
                                                active,
                                                move |_| load_world_target(editor, &sess_p, tgt.clone()),
                                            )
                                        }))
                                        .into_element()
                                }),
                        )
                        // 4. Chunk Locator
                        .child(
                            rect()
                                .vertical()
                                .width(Size::fill())
                                .spacing(6.)
                                .child(sidebar_section_header(
                                    IconType::Cube01,
                                    t("oneclient.nbt.sidebar.chunks"),
                                ))
                                // Dimension selector
                                .child(
                                    rect()
                                        .horizontal()
                                        .width(Size::fill())
                                        .content(Content::Flex)
                                        .spacing(4.)
                                        .children(
                                            [
                                                (AnvilDimension::Overworld, "oneclient.nbt.dim.overworld", 1.35),
                                                (AnvilDimension::Nether, "oneclient.nbt.dim.nether", 1.0),
                                                (AnvilDimension::End, "oneclient.nbt.dim.end", 0.75),
                                            ]
                                            .into_iter()
                                            .map(|(dim, key, flex_w)| {
                                                let sd = switch_dim.clone();
                                                let btn = if cur_dim == dim {
                                                    Button::new().primary()
                                                } else {
                                                    Button::new().secondary()
                                                };
                                                btn.small()
                                                    .width(Size::flex(flex_w))
                                                    .on_press(move |_| sd(dim))
                                                    .text(t(key))
                                                    .into_element()
                                            }),
                                        ),
                                )
                                // Layer selector
                                .child(match edition {
                                    WorldEdition::Java => rect()
                                        .horizontal()
                                        .width(Size::fill())
                                        .content(Content::Flex)
                                        .spacing(4.)
                                        .child(
                                            (if !java_entities {
                                                Button::new().primary()
                                            } else {
                                                Button::new().secondary()
                                            })
                                            .small()
                                            .width(Size::flex(1.))
                                            .on_press(move |_| {
                                                let mut jl = sess_sig.java_entities_layer;
                                                jl.set(false);
                                            })
                                            .text(t("oneclient.nbt.sidebar.chunk_terrain")),
                                        )
                                        .child(
                                            (if java_entities {
                                                Button::new().primary()
                                            } else {
                                                Button::new().secondary()
                                            })
                                            .small()
                                            .width(Size::flex(1.))
                                            .on_press(move |_| {
                                                let mut jl = sess_sig.java_entities_layer;
                                                jl.set(true);
                                            })
                                            .text(t("oneclient.nbt.sidebar.chunk_entities")),
                                        )
                                        .into_element(),
                                    WorldEdition::Bedrock => rect()
                                        .horizontal()
                                        .width(Size::fill())
                                        .content(Content::Flex)
                                        .spacing(3.)
                                        .children(
                                            [
                                                (0x31u8, "oneclient.nbt.sidebar.chunk_block_entities"),
                                                (0x32u8, "oneclient.nbt.sidebar.chunk_entities"),
                                                (0x33u8, "oneclient.nbt.sidebar.chunk_pending_ticks"),
                                            ]
                                            .into_iter()
                                            .map(|(tag, key)| {
                                                let btn = if bedrock_tag == tag {
                                                    Button::new().primary()
                                                } else {
                                                    Button::new().secondary()
                                                };
                                                btn.small()
                                                    .width(Size::flex(1.))
                                                    .on_press(move |_| {
                                                        let mut bt = sess_sig.bedrock_chunk_tag;
                                                        bt.set(tag);
                                                    })
                                                    .text(t(key))
                                                    .into_element()
                                            }),
                                        )
                                        .into_element(),
                                })
                                // X / Z inputs + Load button
                                .child(
                                    rect()
                                        .horizontal()
                                        .width(Size::fill())
                                        .content(Content::Flex)
                                        .cross_align(Alignment::Center)
                                        .spacing(4.)
                                        .child(
                                            TextInput::new(sess_sig.chunk_x_input)
                                                .compact()
                                                .width(Size::flex(1.))
                                                .height(Size::px(30.))
                                                .placeholder("X"),
                                        )
                                        .child(
                                            TextInput::new(sess_sig.chunk_z_input)
                                                .compact()
                                                .width(Size::flex(1.))
                                                .height(Size::px(30.))
                                                .placeholder("Z"),
                                        )
                                        .child(
                                            Button::new()
                                                .primary()
                                                .small()
                                                .on_press(move |_| {
                                                    let px = sess_sig
                                                        .chunk_x_input
                                                        .read()
                                                        .trim()
                                                        .parse::<i32>();
                                                    let pz = sess_sig
                                                        .chunk_z_input
                                                        .read()
                                                        .trim()
                                                        .parse::<i32>();
                                                    let (Ok(cx), Ok(cz)) = (px, pz) else {
                                                        let mut se = editor.status_error;
                                                        se.set(Some(
                                                            t("oneclient.nbt.err.invalid_coords")
                                                                .to_string(),
                                                        ));
                                                        return;
                                                    };
                                                    let mut gcx = sess_sig.grid_center_x;
                                                    let mut gcz = sess_sig.grid_center_z;
                                                    gcx.set(cx);
                                                    gcz.set(cz);
                                                    let target = match edition {
                                                        WorldEdition::Java => {
                                                            WorldNbtTarget::JavaChunk {
                                                                dim: cur_dim,
                                                                cx,
                                                                cz,
                                                                entities_layer: java_entities,
                                                            }
                                                        }
                                                        WorldEdition::Bedrock => {
                                                            WorldNbtTarget::bedrock_chunk(
                                                                cur_dim,
                                                                cx,
                                                                cz,
                                                                bedrock_tag,
                                                            )
                                                        }
                                                    };
                                                    load_world_target(
                                                        editor,
                                                        &sess_opt_for_load_chunk,
                                                        target,
                                                    );
                                                })
                                                .text(t("oneclient.nbt.sidebar.chunk_load")),
                                        ),
                                )
                                // Pan controls
                                .child(
                                    rect()
                                        .horizontal()
                                        .width(Size::fill())
                                        .content(Content::Flex)
                                        .cross_align(Alignment::Center)
                                        .spacing(4.)
                                        .child(
                                            Button::new()
                                                .secondary()
                                                .small()
                                                .on_press(move |_| {
                                                    let mut gcx = sess_sig.grid_center_x;
                                                    gcx.set(gx - 5);
                                                })
                                                .text("W"),
                                        )
                                        .child(
                                            Button::new()
                                                .secondary()
                                                .small()
                                                .on_press(move |_| {
                                                    let mut gcz = sess_sig.grid_center_z;
                                                    gcz.set(gz - 5);
                                                })
                                                .text("N"),
                                        )
                                        .child(
                                            label()
                                                .text(format!("({gx}, {gz})"))
                                                .font_size(text_size(11.))
                                                .width(Size::flex(1.))
                                                .text_align(TextAlign::Center)
                                                .color(colors::fg_secondary()),
                                        )
                                        .child(
                                            Button::new()
                                                .secondary()
                                                .small()
                                                .on_press(move |_| {
                                                    let mut gcz = sess_sig.grid_center_z;
                                                    gcz.set(gz + 5);
                                                })
                                                .text("S"),
                                        )
                                        .child(
                                            Button::new()
                                                .secondary()
                                                .small()
                                                .on_press(move |_| {
                                                    let mut gcx = sess_sig.grid_center_x;
                                                    gcx.set(gx + 5);
                                                })
                                                .text("E"),
                                        ),
                                )
                                // 7x7 Chunk Grid
                                .child(
                                    rect()
                                        .vertical()
                                        .width(Size::fill())
                                        .spacing(2.)
                                        .children(chunk_cells_rows),
                                ),
                        )
                        // 5. World Data entries
                        .maybe_child((!data_entries.is_empty()).then(|| {
                            let sess_d_rc = sess_rc.clone();
                            rect()
                                .vertical()
                                .width(Size::fill())
                                .spacing(6.)
                                .child(sidebar_section_header(
                                    IconType::Database01,
                                    t("oneclient.nbt.sidebar.data"),
                                ))
                                .children(data_entries.into_iter().map(|entry| {
                                    let active = cur_target == Some(&entry.target);
                                    let sess_d = Some(sess_d_rc.clone());
                                    let tgt = entry.target.clone();
                                    sidebar_nav_item(
                                        &entry.label,
                                        &entry.subtitle,
                                        active,
                                        move |_| load_world_target(editor, &sess_d, tgt.clone()),
                                    )
                                }))
                        })),
                ),
        )
        .into_element()
}

fn sidebar_section_header(icon: IconType, title: &'static str) -> Element {
    rect()
        .horizontal()
        .cross_align(Alignment::Center)
        .spacing(6.)
        .child(Icon::new(icon).size(13.).color(colors::fg_secondary()))
        .child(
            label()
                .text(title)
                .font_size(text_size(11.5))
                .font_weight(FontWeight::BOLD)
                .color(colors::fg_primary()),
        )
        .into_element()
}

fn sidebar_nav_item(
    title: &str,
    subtitle: &str,
    active: bool,
    on_press: impl FnMut(Event<PressEventData>) + 'static,
) -> Element {
    rect()
        .vertical()
        .width(Size::fill())
        .overflow(Overflow::Clip)
        .padding(Gaps::new_symmetric(5., 8.))
        .corner_radius(rounded(6.))
        .background(if active {
            colors::selection_bg()
        } else {
            colors::component_bg()
        })
        .border(border_all_color(
            1.,
            if active {
                colors::brand()
            } else {
                colors::component_border()
            },
        ))
        .on_press(on_press)
        .child(
            rect()
                .vertical()
                .width(Size::fill())
                .overflow(Overflow::Clip)
                .child(
                    label()
                        .text(title.to_string())
                        .font_size(text_size(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .max_lines(1)
                        .text_overflow(TextOverflow::Ellipsis)
                        .color(colors::fg_primary()),
                )
                .child(
                    label()
                        .text(subtitle.to_string())
                        .font_size(text_size(10.))
                        .max_lines(1)
                        .text_overflow(TextOverflow::Ellipsis)
                        .color(colors::fg_secondary()),
                ),
        )
        .into_element()
}

fn render_quick_world_bar(d: &NbtDocument, editor: EditorSignals) -> Element {
    let gamemodes = vec![
        t("oneclient.nbt.gamemode.survival").to_string(),
        t("oneclient.nbt.gamemode.creative").to_string(),
        t("oneclient.nbt.gamemode.adventure").to_string(),
        t("oneclient.nbt.gamemode.spectator").to_string(),
    ];
    let gm_idx = d.gamemode().unwrap_or(0).clamp(0, 3) as usize;

    let difficulties = vec![
        t("oneclient.nbt.difficulty.peaceful").to_string(),
        t("oneclient.nbt.difficulty.easy").to_string(),
        t("oneclient.nbt.difficulty.normal").to_string(),
        t("oneclient.nbt.difficulty.hard").to_string(),
    ];
    let diff_idx = d.difficulty().unwrap_or(2).clamp(0, 3) as usize;
    let cheats_on = d.cheats_enabled().unwrap_or(false);
    let hardcore_on = d.hardcore().unwrap_or(false);
    let raining_on = d.is_raining().unwrap_or(false);
    let seed = d.world_seed();

    rect()
        .vertical()
        .width(Size::fill())
        .overflow(Overflow::Clip)
        .padding(Gaps::new_symmetric(8., 10.))
        .spacing(8.)
        .corner_radius(rounded(10.))
        .background(colors::page_elevated())
        .border(border_all_color(1., colors::component_border()))
        // Row 1: Name, Gamemode, Difficulty, World Time
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .content(Content::Flex)
                .cross_align(Alignment::End)
                .spacing(8.)
                .child(
                    rect()
                        .vertical()
                        .width(Size::flex(1.))
                        .spacing(2.)
                        .child(
                            label()
                                .text(t("oneclient.nbt.world_name"))
                                .font_size(text_size(11.))
                                .color(colors::fg_secondary()),
                        )
                        .child(
                            TextInput::new(editor.quick_name)
                                .compact()
                                .width(Size::fill())
                                .height(Size::px(28.)),
                        ),
                )
                .child(
                    rect()
                        .vertical()
                        .spacing(2.)
                        .child(
                            label()
                                .text(t("oneclient.nbt.gamemode"))
                                .font_size(text_size(11.))
                                .color(colors::fg_secondary()),
                        )
                        .child(
                            Dropdown::new(gamemodes[gm_idx].clone(), gamemodes)
                                .width(Size::px(108.))
                                .height(Size::px(28.))
                                .outlined()
                                .on_select(move |idx: usize| {
                                    let _ = editor.mutate(|doc| {
                                        doc.set_gamemode(idx as i32);
                                        Ok(())
                                    });
                                }),
                        ),
                )
                .child(
                    rect()
                        .vertical()
                        .spacing(2.)
                        .child(
                            label()
                                .text(t("oneclient.nbt.difficulty"))
                                .font_size(text_size(11.))
                                .color(colors::fg_secondary()),
                        )
                        .child(
                            Dropdown::new(difficulties[diff_idx].clone(), difficulties)
                                .width(Size::px(102.))
                                .height(Size::px(28.))
                                .outlined()
                                .on_select(move |idx: usize| {
                                    let _ = editor.mutate(|doc| {
                                        doc.set_difficulty(idx as i32);
                                        Ok(())
                                    });
                                }),
                        ),
                )
                .child(
                    rect()
                        .vertical()
                        .spacing(2.)
                        .child(
                            label()
                                .text(t("oneclient.nbt.time"))
                                .font_size(text_size(11.))
                                .color(colors::fg_secondary()),
                        )
                        .child(
                            rect()
                                .horizontal()
                                .cross_align(Alignment::Center)
                                .spacing(4.)
                                .child(
                                    TextInput::new(editor.quick_time)
                                        .compact()
                                        .width(Size::px(76.))
                                        .height(Size::px(28.)),
                                )
                                .child(
                                    Button::new()
                                        .secondary()
                                        .small()
                                        .on_press(move |_| {
                                            match editor.quick_time.read().trim().parse::<i64>() {
                                                Ok(tval) => {
                                                    let _ = editor.mutate(|doc| {
                                                        doc.set_world_time(tval);
                                                        Ok(())
                                                    });
                                                }
                                                Err(_) => {
                                                    let mut se = editor.status_error;
                                                    se.set(Some(
                                                        t("oneclient.nbt.err.invalid_long")
                                                            .to_string(),
                                                    ));
                                                }
                                            }
                                        })
                                        .text(t("oneclient.nbt.apply_value")),
                                ),
                        ),
                ),
        )
        // Row 2: Spawn X/Y/Z, Toggles
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .content(Content::Flex)
                .cross_align(Alignment::Center)
                .main_align(Alignment::SpaceBetween)
                .spacing(8.)
                .child(
                    rect()
                        .horizontal()
                        .cross_align(Alignment::Center)
                        .spacing(4.)
                        .child(
                            label()
                                .text(t("oneclient.nbt.spawn"))
                                .font_size(text_size(11.))
                                .color(colors::fg_secondary()),
                        )
                        .child(
                            TextInput::new(editor.quick_spawn_x)
                                .compact()
                                .width(Size::px(40.))
                                .height(Size::px(28.)),
                        )
                        .child(
                            TextInput::new(editor.quick_spawn_y)
                                .compact()
                                .width(Size::px(40.))
                                .height(Size::px(28.)),
                        )
                        .child(
                            TextInput::new(editor.quick_spawn_z)
                                .compact()
                                .width(Size::px(40.))
                                .height(Size::px(28.)),
                        )
                        .child(
                            Button::new()
                                .secondary()
                                .small()
                                .on_press(move |_| {
                                    let px = editor.quick_spawn_x.read().trim().parse::<i32>();
                                    let py = editor.quick_spawn_y.read().trim().parse::<i32>();
                                    let pz = editor.quick_spawn_z.read().trim().parse::<i32>();
                                    if let (Ok(x), Ok(y), Ok(z)) = (px, py, pz) {
                                        let _ = editor.mutate(|doc| {
                                            doc.set_spawn_pos(x, y, z);
                                            Ok(())
                                        });
                                    } else {
                                        let mut se = editor.status_error;
                                        se.set(Some(t("oneclient.nbt.err.invalid_int").to_string()));
                                    }
                                })
                                .text(t("oneclient.nbt.apply_value")),
                        ),
                )
                .child(
                    rect()
                        .horizontal()
                        .cross_align(Alignment::Center)
                        .spacing(8.)
                        .child(quick_toggle(t("oneclient.nbt.cheats"), cheats_on, move |_| {
                            let _ = editor.mutate(|doc| {
                                let cur = doc.cheats_enabled().unwrap_or(false);
                                doc.set_cheats_enabled(!cur);
                                Ok(())
                            });
                        }))
                        .child(quick_toggle(t("oneclient.nbt.hardcore"), hardcore_on, move |_| {
                            let _ = editor.mutate(|doc| {
                                let cur = doc.hardcore().unwrap_or(false);
                                doc.set_hardcore(!cur);
                                Ok(())
                            });
                        }))
                        .child(quick_toggle(t("oneclient.nbt.raining"), raining_on, move |_| {
                            let _ = editor.mutate(|doc| {
                                let cur = doc.is_raining().unwrap_or(false);
                                doc.set_raining(!cur);
                                Ok(())
                            });
                        })),
                ),
        )
        .maybe_child(seed.map(|s| {
            rect()
                .horizontal()
                .width(Size::fill())
                .spacing(6.)
                .cross_align(Alignment::Center)
                .child(
                    label()
                        .text(t("oneclient.nbt.seed"))
                        .font_size(text_size(11.))
                        .color(colors::fg_secondary()),
                )
                .child(
                    label()
                        .text(s.to_string())
                        .font_size(text_size(11.5))
                        .color(colors::fg_primary()),
                )
        }))
        .into_element()
}

fn quick_toggle(
    label_text: &'static str,
    checked: bool,
    on_toggle: impl FnMut(()) + 'static,
) -> Element {
    rect()
        .horizontal()
        .cross_align(Alignment::Center)
        .spacing(4.)
        .child(
            label()
                .text(label_text)
                .font_size(text_size(11.))
                .color(colors::fg_secondary()),
        )
        .child(toggle_controlled(checked, EventHandler::new(on_toggle)))
        .into_element()
}

fn render_quick_player_bar(editor: EditorSignals) -> Element {
    rect()
        .horizontal()
        .width(Size::fill())
        .content(Content::Flex)
        .overflow(Overflow::Clip)
        .cross_align(Alignment::End)
        .padding(Gaps::new_symmetric(8., 10.))
        .spacing(8.)
        .corner_radius(rounded(10.))
        .background(colors::page_elevated())
        .border(border_all_color(1., colors::component_border()))
        .child(
            rect()
                .vertical()
                .spacing(2.)
                .child(
                    label()
                        .text(t("oneclient.nbt.player.health"))
                        .font_size(text_size(11.))
                        .color(colors::fg_secondary()),
                )
                .child(
                    TextInput::new(editor.quick_health)
                        .compact()
                        .width(Size::px(58.))
                        .height(Size::px(28.)),
                ),
        )
        .child(
            rect()
                .vertical()
                .spacing(2.)
                .child(
                    label()
                        .text(t("oneclient.nbt.player.food"))
                        .font_size(text_size(11.))
                        .color(colors::fg_secondary()),
                )
                .child(
                    TextInput::new(editor.quick_food)
                        .compact()
                        .width(Size::px(52.))
                        .height(Size::px(28.)),
                ),
        )
        .child(
            rect()
                .vertical()
                .spacing(2.)
                .child(
                    label()
                        .text(t("oneclient.nbt.player.xp"))
                        .font_size(text_size(11.))
                        .color(colors::fg_secondary()),
                )
                .child(
                    TextInput::new(editor.quick_xp)
                        .compact()
                        .width(Size::px(58.))
                        .height(Size::px(28.)),
                ),
        )
        .child(
            rect()
                .vertical()
                .width(Size::flex(1.))
                .spacing(2.)
                .child(
                    label()
                        .text(t("oneclient.nbt.player.pos"))
                        .font_size(text_size(11.))
                        .color(colors::fg_secondary()),
                )
                .child(
                    rect()
                        .horizontal()
                        .width(Size::fill())
                        .content(Content::Flex)
                        .spacing(4.)
                        .child(
                            TextInput::new(editor.quick_pos_x)
                                .compact()
                                .width(Size::flex(1.))
                                .height(Size::px(28.)),
                        )
                        .child(
                            TextInput::new(editor.quick_pos_y)
                                .compact()
                                .width(Size::flex(1.))
                                .height(Size::px(28.)),
                        )
                        .child(
                            TextInput::new(editor.quick_pos_z)
                                .compact()
                                .width(Size::flex(1.))
                                .height(Size::px(28.)),
                        ),
                ),
        )
        .child(
            Button::new()
                .secondary()
                .small()
                .on_press(move |_| {
                    let hp_s = editor.quick_health.read().trim().to_string();
                    let food_s = editor.quick_food.read().trim().to_string();
                    let xp_s = editor.quick_xp.read().trim().to_string();
                    let px_s = editor.quick_pos_x.read().trim().to_string();
                    let py_s = editor.quick_pos_y.read().trim().to_string();
                    let pz_s = editor.quick_pos_z.read().trim().to_string();

                    let hp_opt = if hp_s.is_empty() {
                        Ok(None)
                    } else {
                        hp_s.parse::<f32>().map(Some).map_err(|_| ())
                    };
                    let food_opt = if food_s.is_empty() {
                        Ok(None)
                    } else {
                        food_s.parse::<i32>().map(Some).map_err(|_| ())
                    };
                    let xp_opt = if xp_s.is_empty() {
                        Ok(None)
                    } else {
                        xp_s.parse::<i32>().map(Some).map_err(|_| ())
                    };
                    let pos_opt = if px_s.is_empty() && py_s.is_empty() && pz_s.is_empty() {
                        Ok(None)
                    } else {
                        match (
                            px_s.parse::<f64>(),
                            py_s.parse::<f64>(),
                            pz_s.parse::<f64>(),
                        ) {
                            (Ok(x), Ok(y), Ok(z)) => Ok(Some((x, y, z))),
                            _ => Err(()),
                        }
                    };

                    if let (Ok(hp), Ok(food), Ok(xp), Ok(pos)) =
                        (hp_opt, food_opt, xp_opt, pos_opt)
                    {
                        let _ = editor.mutate(|doc| {
                            if let Some(v) = hp {
                                doc.set_player_health(v);
                            }
                            if let Some(v) = food {
                                doc.set_player_food(v);
                            }
                            if let Some(v) = xp {
                                doc.set_player_xp_level(v);
                            }
                            if let Some((x, y, z)) = pos {
                                doc.set_player_pos(x, y, z);
                            }
                            Ok(())
                        });
                    } else {
                        let mut se = editor.status_error;
                        se.set(Some(t("oneclient.nbt.err.invalid_number").to_string()));
                    }
                })
                .text(t("oneclient.nbt.apply_value")),
        )
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flatten_nbt_tree_respects_expansion_and_search_filter() {
        let root = BTreeMap::from([
            (
                "Data".to_string(),
                NbtValue::Compound(BTreeMap::from([
                    ("LevelName".to_string(), NbtValue::String("Hub".into())),
                    (
                        "Player".to_string(),
                        NbtValue::Compound(BTreeMap::from([
                            ("XpLevel".to_string(), NbtValue::Int(42)),
                            ("Health".to_string(), NbtValue::Float(20.0)),
                        ])),
                    ),
                ])),
            ),
            ("Version".to_string(), NbtValue::Int(19133)),
        ]);

        // Collapsed: only top-level keys visible
        let collapsed = flatten_nbt_tree(&root, &BTreeSet::new(), "");
        assert_eq!(collapsed.len(), 2);
        assert_eq!(collapsed[0].path_id, "Data");
        assert!(!collapsed[0].is_expanded);

        // Expanded Data only: LevelName & Player shown, Player collapsed
        let mut expanded = BTreeSet::from(["Data".to_string()]);
        let mid = flatten_nbt_tree(&root, &expanded, "");
        assert_eq!(
            mid.iter().map(|n| n.path_id.as_str()).collect::<Vec<_>>(),
            vec!["Data", "Data/LevelName", "Data/Player", "Version"]
        );

        // Search auto-expands ancestors containing matching descendant
        expanded.clear();
        let filtered = flatten_nbt_tree(&root, &expanded, "xplevel");
        assert_eq!(
            filtered
                .iter()
                .map(|n| n.path_id.as_str())
                .collect::<Vec<_>>(),
            vec!["Data", "Data/Player", "Data/Player/XpLevel"]
        );
    }

    fn copy_dir_recursive_sync(src: &Path, dst: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dst)?;
        for entry in std::fs::read_dir(src)? {
            let entry = entry?;
            let p = entry.path();
            let target = dst.join(entry.file_name());
            if p.is_dir() {
                copy_dir_recursive_sync(&p, &target)?;
            } else if p.is_file() {
                std::fs::copy(&p, &target)?;
            }
        }
        Ok(())
    }

    fn build_synthetic_java26_world(dir: &Path) {
        use oneclient_bedrock::{NbtFormat, write_anvil_chunk};
        std::fs::create_dir_all(dir.join("dimensions/minecraft/overworld/region")).unwrap();
        std::fs::create_dir_all(dir.join("players/data")).unwrap();
        std::fs::create_dir_all(dir.join("data/minecraft")).unwrap();

        let level = NbtDocument {
            format: NbtFormat::JavaGzipBigEndian,
            root_name: String::new(),
            root: BTreeMap::from([(
                "Data".into(),
                NbtValue::Compound(BTreeMap::from([
                    ("DataVersion".into(), NbtValue::Int(5023)),
                    ("LevelName".into(), NbtValue::String("Studio Java World".into())),
                    ("GameType".into(), NbtValue::Int(0)),
                    ("Time".into(), NbtValue::Long(12500)),
                    ("RandomSeed".into(), NbtValue::Long(6893698818262833898)),
                    ("allowCommands".into(), NbtValue::Byte(1)),
                    (
                        "difficulty_settings".into(),
                        NbtValue::Compound(BTreeMap::from([
                            ("difficulty".into(), NbtValue::String("normal".into())),
                            ("hardcore".into(), NbtValue::Byte(0)),
                        ])),
                    ),
                    (
                        "spawn".into(),
                        NbtValue::Compound(BTreeMap::from([(
                            "pos".into(),
                            NbtValue::IntArray(vec![16, 72, -12]),
                        )])),
                    ),
                ])),
            )]),
        };
        level.save(&dir.join("level.dat")).unwrap();

        let player = NbtDocument {
            format: NbtFormat::JavaGzipBigEndian,
            root_name: String::new(),
            root: BTreeMap::from([
                ("Health".into(), NbtValue::Float(18.5)),
                ("foodLevel".into(), NbtValue::Int(19)),
                ("XpLevel".into(), NbtValue::Int(42)),
                (
                    "Pos".into(),
                    NbtValue::List {
                        tag_type: NbtTag::Double,
                        items: vec![
                            NbtValue::Double(16.5),
                            NbtValue::Double(72.0),
                            NbtValue::Double(-12.5),
                        ],
                    },
                ),
            ]),
        };
        player
            .save(&dir.join("players/data/9c13867b-1e28-474e-a336-f37fe790600d.dat"))
            .unwrap();

        let weather = NbtDocument {
            format: NbtFormat::JavaGzipBigEndian,
            root_name: String::new(),
            root: BTreeMap::from([
                ("DataVersion".into(), NbtValue::Int(5023)),
                (
                    "data".into(),
                    NbtValue::Compound(BTreeMap::from([
                        ("raining".into(), NbtValue::Byte(0)),
                        ("rain_time".into(), NbtValue::Int(24000)),
                    ])),
                ),
            ]),
        };
        weather.save(&dir.join("data/minecraft/weather.dat")).unwrap();

        let chunk = NbtDocument {
            format: NbtFormat::JavaRawBigEndian,
            root_name: String::new(),
            root: BTreeMap::from([
                ("DataVersion".into(), NbtValue::Int(5023)),
                ("xPos".into(), NbtValue::Int(0)),
                ("zPos".into(), NbtValue::Int(0)),
                ("Status".into(), NbtValue::String("minecraft:full".into())),
            ]),
        };
        write_anvil_chunk(dir, AnvilDimension::Overworld, 0, 0, false, &chunk).unwrap();
        write_anvil_chunk(dir, AnvilDimension::Overworld, 1, 0, false, &chunk).unwrap();
    }

    fn build_synthetic_bedrock_world(dir: &Path) {
        use oneclient_bedrock::{
            BedrockLevelDb, NbtFormat, encode_bedrock_chunk_key, serialize_multi_compound_le,
        };
        std::fs::create_dir_all(dir.join("db")).unwrap();

        let level = NbtDocument {
            format: NbtFormat::BedrockLevelDat { storage_version: 10 },
            root_name: String::new(),
            root: BTreeMap::from([
                ("LevelName".into(), NbtValue::String("Bedrock Test World".into())),
                ("GameType".into(), NbtValue::Int(1)),
                ("Difficulty".into(), NbtValue::Int(2)),
                ("Time".into(), NbtValue::Long(6000)),
                ("RandomSeed".into(), NbtValue::Long(-42424242)),
                ("commandsEnabled".into(), NbtValue::Byte(1)),
                ("SpawnX".into(), NbtValue::Int(0)),
                ("SpawnY".into(), NbtValue::Int(64)),
                ("SpawnZ".into(), NbtValue::Int(0)),
            ]),
        };
        level.save(&dir.join("level.dat")).unwrap();

        let mut db = BedrockLevelDb::open(&dir.join("db")).unwrap();
        let local_player = NbtDocument {
            format: NbtFormat::BedrockRawLittleEndian,
            root_name: String::new(),
            root: BTreeMap::from([
                ("PlayerLevel".into(), NbtValue::Int(30)),
                (
                    "Pos".into(),
                    NbtValue::List {
                        tag_type: NbtTag::Float,
                        items: vec![
                            NbtValue::Float(10.0),
                            NbtValue::Float(65.0),
                            NbtValue::Float(-8.0),
                        ],
                    },
                ),
            ]),
        };
        db.put_and_persist(b"~local_player".to_vec(), local_player.serialize().unwrap())
            .unwrap();

        let scoreboard = NbtDocument {
            format: NbtFormat::BedrockRawLittleEndian,
            root_name: String::new(),
            root: BTreeMap::from([("DisplayObjectives".into(), NbtValue::Int(0))]),
        };
        db.put_and_persist(b"scoreboard".to_vec(), scoreboard.serialize().unwrap())
            .unwrap();

        let block_ent = BTreeMap::from([
            ("id".into(), NbtValue::String("Chest".into())),
            ("x".into(), NbtValue::Int(4)),
            ("y".into(), NbtValue::Int(64)),
            ("z".into(), NbtValue::Int(4)),
        ]);
        let be_bytes = serialize_multi_compound_le(&[block_ent]).unwrap();
        db.put_and_persist(
            encode_bedrock_chunk_key(AnvilDimension::Overworld, 0, 0, 0x31),
            be_bytes,
        )
        .unwrap();
    }

    fn setup_test_runner(
        size: (f32, f32),
        theme_name: &str,
        make_body: impl Fn() -> Element + 'static,
    ) -> freya_testing::TestingRunner {
        use std::borrow::Cow;
        use std::collections::HashMap;
        use freya_testing::TestingRunner;
        use tokio::sync::mpsc;

        use crate::components::{TooltipHost, use_provide_tooltips};
        use crate::hooks::{
            Actions, ActiveClusterState, use_provide_actions, use_provide_active_cluster,
            use_provide_overlay_claims, use_provide_station,
        };
        use crate::state::AppState;
        use crate::theme;

        crate::translations::init(None);
        theme::set_scale_factor(1.0);
        theme::colors::apply(theme_name, None);

        let body_rc = Rc::new(make_body);
        let app = move || {
            let station = use_provide_station(AppState::default);
            let actions = use_hook(move || {
                let (pump, _) = mpsc::unbounded_channel();
                let (events, _) = oneclient_events::EventBus::channel();
                let actions = Actions::new(station, pump, events);
                GlobalContexts::get().insert_context(actions.clone());
                actions
            });
            use_provide_actions(&actions);
            let active_cluster = use_state(|| None);
            use_provide_active_cluster(ActiveClusterState(active_cluster));
            use_provide_overlay_claims();
            use_provide_tooltips();

            rect()
                .width(Size::fill())
                .height(Size::fill())
                .font_family(theme::font())
                .font_size(theme::text_size(16.))
                .background(colors::page())
                .color(colors::fg_primary())
                .child((body_rc)())
                .child(TooltipHost)
        };

        let (mut test, ()) = TestingRunner::new(
            app,
            Size2D::new(size.0, size.1),
            |_| {},
            1.0,
        );
        let loaded_fonts = theme::load_fonts();
        let font_map: HashMap<&str, &[u8]> = loaded_fonts
            .iter()
            .map(|(name, bytes)| (name.as_ref(), bytes.as_ref()))
            .collect();
        test.set_fonts(font_map);
        test.set_default_fonts(&[Cow::Borrowed(theme::DEFAULT_FONT)]);
        test.poll_n(std::time::Duration::from_millis(30), 8);
        test
    }

    fn find_label_center(
        test: &freya_testing::TestingRunner,
        needle: &str,
    ) -> Option<CursorPoint> {
        test.find(|node, element| {
            let lbl = Label::try_downcast(element)?;
            if lbl.text.as_ref().contains(needle) {
                let area = node.layout().area;
                Some(CursorPoint::new(
                    (area.origin.x + area.size.width * 0.5) as f64,
                    (area.origin.y + area.size.height * 0.5) as f64,
                ))
            } else {
                None
            }
        })
    }

    fn find_exact_label_center(
        test: &freya_testing::TestingRunner,
        exact: &str,
    ) -> Option<CursorPoint> {
        test.find(|node, element| {
            let lbl = Label::try_downcast(element)?;
            if lbl.text.as_ref() == exact {
                let area = node.layout().area;
                Some(CursorPoint::new(
                    (area.origin.x + area.size.width * 0.5) as f64,
                    (area.origin.y + area.size.height * 0.5) as f64,
                ))
            } else {
                None
            }
        })
    }

    #[test]
    fn gui_world_studio_and_bedrock_screenshots_and_interactions() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let _rt_guard = rt.enter();
        let shot_dir = std::env::var_os("ONECLIENT_SCREENSHOT_DIR").map(PathBuf::from);
        if let Some(ref d) = shot_dir {
            std::fs::create_dir_all(d).unwrap();
        }
        let save_shot = |runner: &mut freya_testing::TestingRunner, name: &str| {
            if let Some(ref d) = shot_dir {
                runner.render_to_file(d.join(name));
            }
        };

        let tmp = std::env::temp_dir().join(format!("oc_gui_nbt_{}", uuid::Uuid::new_v4()));
        let java_dir = tmp.join("java_world");
        let real_save = PathBuf::from(
            "/home/toasterstudios/.local/share/Polyfrost/OneClient-dev/.minecraft/saves/New World",
        );
        if shot_dir.is_some() && real_save.is_dir() {
            copy_dir_recursive_sync(&real_save, &java_dir).unwrap();
        } else {
            build_synthetic_java26_world(&java_dir);
        }

        let bedrock_dir = tmp.join("bedrock_world");
        build_synthetic_bedrock_world(&bedrock_dir);

        // 1. Java World Studio (Dark, 1280x800) + interactions
        {
            let wd = java_dir.clone();
            let mut test = setup_test_runner((1280., 800.), "dark", move || {
                NbtEditorModal::for_world(&wd, "Java World Studio", |_| {}).into_element()
            });
            assert!(
                find_label_center(&test, "Data").is_some(),
                "Java world root Data node should mount in NBT Studio"
            );
            assert!(
                find_label_center(&test, "level.dat").is_some(),
                "level.dat entry should appear in sidebar"
            );
            let save_pt = find_label_center(&test, t("oneclient.nbt.save"))
                .expect("Save button should be mounted");
            assert!(
                save_pt.x > 0. && save_pt.x < 1280. && save_pt.y > 0. && save_pt.y < 140.,
                "Header Save button must stay visible inside modal header, got {save_pt:?}"
            );
            let copy_pt = find_label_center(&test, t("oneclient.nbt.copy_snbt"))
                .expect("Copy SNBT button should be mounted");
            assert!(
                copy_pt.x > 0. && copy_pt.x < 1280.,
                "Inspector Copy SNBT button must fit inside viewport, got {copy_pt:?}"
            );
            save_shot(&mut test, "01_nbt_java_world_dark_1280x800.png");

            // Click player entry in sidebar -> loads player NBT + Quick Player Bar
            let player_pt = find_label_center(&test, "9c13867b").expect("player should be listed");
            test.click_cursor(player_pt);
            test.poll_n(std::time::Duration::from_millis(20), 3);
            assert!(
                find_label_center(&test, t("oneclient.nbt.player.xp")).is_some(),
                "clicking player should reveal Quick Player Bar"
            );
            if let Some(xp_pt) = find_label_center(&test, "XpLevel") {
                test.click_cursor(xp_pt);
                test.poll_n(std::time::Duration::from_millis(20), 2);
            }
            save_shot(&mut test, "03_nbt_java_player_and_inspector_1280x800.png");

            // Click Load chunk button for Overworld (0,0)
            let load_pt = find_label_center(&test, t("oneclient.nbt.sidebar.chunk_load"))
                .expect("Chunk Load button should exist");
            assert!(
                load_pt.x > 0. && load_pt.x < 380.,
                "Chunk Load button must sit inside left sidebar, got {load_pt:?}"
            );
            test.click_cursor(load_pt);
            test.poll_n(std::time::Duration::from_millis(20), 3);
            assert!(
                find_label_center(&test, "xPos").is_some()
                    && find_label_center(&test, "Status").is_some(),
                "loading Overworld (0,0) chunk should display chunk xPos & Status tags"
            );
            save_shot(&mut test, "04_nbt_java_chunk_loaded_1280x800.png");
        }

        // 2. Java World Studio Compact Viewport (1024x700)
        {
            let wd = java_dir.clone();
            let mut test = setup_test_runner((1024., 700.), "dark", move || {
                NbtEditorModal::for_world(&wd, "Java World Studio", |_| {}).into_element()
            });
            let save_pt = find_label_center(&test, t("oneclient.nbt.save"))
                .expect("Save button should fit at 1024x700");
            assert!(
                save_pt.x > 0. && save_pt.x < 1024.,
                "Compact header Save button overflowed viewport: {save_pt:?}"
            );
            save_shot(&mut test, "02_nbt_java_world_compact_1024x700.png");
        }

        // 3. Bedrock LevelDB World Studio (Dark, 1280x800)
        {
            let bd = bedrock_dir.clone();
            let mut test = setup_test_runner((1280., 800.), "dark", move || {
                NbtEditorModal::for_world(&bd, "Bedrock World Studio", |_| {}).into_element()
            });
            assert!(
                find_label_center(&test, "Bedrock LevelDB").is_some(),
                "Bedrock edition pill should appear"
            );
            assert!(
                find_label_center(&test, "~local_player").is_some(),
                "Bedrock ~local_player should be listed"
            );
            save_shot(&mut test, "05_nbt_bedrock_world_dark_1280x800.png");
        }

        // 4. Light Theme Check (1280x800)
        {
            let bd = bedrock_dir.clone();
            let mut test = setup_test_runner((1280., 800.), "light", move || {
                NbtEditorModal::for_world(&bd, "Bedrock World Studio", |_| {}).into_element()
            });
            save_shot(&mut test, "06_nbt_light_theme_1280x800.png");
        }

        // 5. BedrockSidebar (400x800) & BedrockHub (1280x800)
        {
            use oneclient_bedrock::{
                BedrockChannel, BedrockInstance, BedrockPackageType, BedrockVersionMeta,
            };
            let inst = BedrockInstance {
                id: "bedrock-1-21-120".into(),
                path: tmp.join("bedrock_inst"),
                meta: BedrockVersionMeta {
                    name: "Bedrock Survival".into(),
                    game_version: "1.21.120.4".into(),
                    channel: BedrockChannel::Release,
                    package_type: BedrockPackageType::Gdk,
                    ..Default::default()
                },
                has_executable: false,
                world_count: 2,
                mod_count: 1,
            };
            let mut test_sb = setup_test_runner((400., 800.), "dark", move || {
                rect()
                    .width(Size::fill())
                    .height(Size::fill())
                    .padding(Gaps::new_all(12.))
                    .child(crate::view::app::clusters::BedrockSidebar {
                        instance: inst.clone(),
                        width: 360.,
                    })
                    .into_element()
            });
            assert!(
                find_label_center(
                    &test_sb,
                    t("oneclient.clusters.page.bedrock.download_game_files"),
                )
                .is_some(),
                "BedrockSidebar should show Download Game Files button"
            );
            if cfg!(target_os = "linux") {
                assert!(
                    find_label_center(
                        &test_sb,
                        t("oneclient.clusters.page.bedrock.ms_store_signin"),
                    )
                    .is_some(),
                    "BedrockSidebar should show MS Store Sign In button on Linux when unsigned"
                );
            }
            save_shot(&mut test_sb, "07_bedrock_sidebar_dark_400x800.png");

            let mut test_hub = setup_test_runner((1280., 800.), "dark", || {
                crate::view::app::BedrockHub.into_element()
            });
            assert!(
                find_label_center(&test_hub, "Bedrock Edition").is_some(),
                "BedrockHub should mount"
            );
            save_shot(&mut test_hub, "08_bedrock_hub_dark_1280x800.png");

            // 6. Universal World Picker -> click a world card -> opens immediately in NBT Studio
            let picker_worlds = vec![
                DiscoveredWorld {
                    name: "New World".into(),
                    path: java_dir.clone(),
                    edition: WorldEdition::Java,
                    source_label: "26.3 Fabric".into(),
                    icon: None,
                    subtitle: "Today".into(),
                    last_modified: 200,
                },
                DiscoveredWorld {
                    name: "My Bedrock World".into(),
                    path: bedrock_dir.clone(),
                    edition: WorldEdition::Bedrock,
                    source_label: "Bedrock Survival".into(),
                    icon: None,
                    subtitle: "Survival · Cheats Off".into(),
                    last_modified: 100,
                },
            ];
            let mut test_picker = setup_test_runner((1280., 800.), "dark", move || {
                NbtEditorModal::world_picker(|_| {})
                    .with_picker_worlds(picker_worlds.clone())
                    .into_element()
            });
            assert!(
                find_label_center(&test_picker, t("oneclient.nbt.picker.title")).is_some(),
                "World picker title should appear"
            );
            let card_pt = find_label_center(&test_picker, "New World")
                .expect("Java world card should appear in World Picker");
            assert!(
                find_label_center(&test_picker, "My Bedrock World").is_some(),
                "Bedrock world card should appear in World Picker"
            );
            save_shot(&mut test_picker, "09_world_picker_dark_1280x800.png");

            test_picker.click_cursor(card_pt);
            test_picker.poll_n(std::time::Duration::from_millis(20), 4);
            assert!(
                find_label_center(&test_picker, "Data").is_some()
                    && find_label_center(&test_picker, "level.dat").is_some(),
                "Clicking a world card in World Picker should open that world immediately"
            );

            // 7. CreateInstanceModal full click-through for Bedrock 1.16.0.2 (UWP) & 1.21.120.4 (GDK)
            let gdk_1_21_120_4 = oneclient_bedrock::BedrockCatalogVersion {
                version: "1.21.120.4".into(),
                display_name: "1.21.120.4".into(),
                channel: BedrockChannel::Release,
                package_type: BedrockPackageType::Gdk,
                arch: "x64".into(),
                update_id: "00000000-0000-0000-0000-000000000000".into(),
                urls: vec!["https://assets1.xboxlive.com/Z/1234/Minecraft.msixvc".into()],
                md5: None,
                timestamp: None,
                source: "Xbox Live GDK".into(),
            };
            let uwp_1_16_0_2 = oneclient_bedrock::BedrockCatalogVersion {
                version: "1.16.0.2".into(),
                display_name: "1.16.0.2 (UWP / Appx)".into(),
                channel: BedrockChannel::Release,
                package_type: BedrockPackageType::Uwp,
                arch: "x64".into(),
                update_id: "8ecef46e-e8be-473c-bfe3-db35ef3c173d".into(),
                urls: Vec::new(),
                md5: None,
                timestamp: None,
                source: "BedrockLauncher UWP DB".into(),
            };
            let mut test_wizard = setup_test_runner((1280., 800.), "dark", move || {
                crate::view::app::CreateInstanceModal::new(|_| {})
                    .with_test_bedrock_catalog(vec![
                        gdk_1_21_120_4.clone(),
                        uwp_1_16_0_2.clone(),
                    ])
                    .into_element()
            });

            // Pick Bedrock Edition on Type step and advance to Version step
            let bedrock_type_pt = find_exact_label_center(
                &test_wizard,
                t("oneclient.clusters.instance.steps.type.bedrock.title"),
            )
            .expect("Bedrock Edition card should appear on Type step");
            test_wizard.click_cursor(bedrock_type_pt);
            test_wizard.poll_n(std::time::Duration::from_millis(20), 4);
            let next_pt = find_exact_label_center(&test_wizard, t("oneclient.common.next"))
                .expect("Next button should be clickable");
            test_wizard.click_cursor(next_pt);
            test_wizard.poll_n(std::time::Duration::from_millis(20), 6);
            assert!(
                find_label_center(
                    &test_wizard,
                    t("oneclient.clusters.instance.copy.bedrock.version.title"),
                )
                .is_some(),
                "Should advance to Bedrock Version step"
            );

            // All formats is the default on all platforms so 1.16.0.2 is immediately visible
            assert!(
                find_exact_label_center(
                    &test_wizard,
                    t("oneclient.clusters.instance.model.bedrock.package.all"),
                )
                .is_some(),
                "Package filter dropdown trigger should default to All formats"
            );

            // Select 1.16.0.2 and verify rail updates without crashing
            let v116_pt = find_exact_label_center(&test_wizard, "1.16.0.2")
                .expect("Bedrock 1.16.0.2 row should be visible");
            test_wizard.click_cursor(v116_pt);
            test_wizard.poll_n(std::time::Duration::from_millis(20), 4);
            assert!(
                find_label_center(&test_wizard, "Bedrock \u{b7} 1.16.0.2 \u{b7} Release").is_some(),
                "Rail should show selected Bedrock 1.16.0.2 version"
            );

            // Advance to Customize step (previously triggered Freya hook panic)
            let next_pt2 = find_exact_label_center(&test_wizard, t("oneclient.common.next"))
                .expect("Next button on Version step should appear");
            test_wizard.click_cursor(next_pt2);
            test_wizard.poll_n(std::time::Duration::from_millis(20), 6);
            assert!(
                find_label_center(
                    &test_wizard,
                    t("oneclient.clusters.instance.steps.bedrock.method.download.title"),
                )
                .is_some(),
                "1.16.0.2 Customize step should render cleanly without crashing"
            );
            #[cfg(target_os = "linux")]
            assert!(
                find_label_center(
                    &test_wizard,
                    t("oneclient.clusters.instance.steps.bedrock.uwp_linux.title"),
                )
                .is_some(),
                "Linux 1.16.0.2 Customize step should show UWP compatibility card"
            );
            save_shot(
                &mut test_wizard,
                "11_bedrock_1_16_0_2_customize_dark_1280x800.png",
            );

            // Go Back to Version step (tests reverse transition hook consistency)
            let back_pt = find_exact_label_center(&test_wizard, t("oneclient.common.back"))
                .expect("Back button on Customize step should appear");
            test_wizard.click_cursor(back_pt);
            test_wizard.poll_n(std::time::Duration::from_millis(20), 6);
            assert!(
                find_label_center(
                    &test_wizard,
                    t("oneclient.clusters.instance.copy.bedrock.version.title"),
                )
                .is_some(),
                "Back navigation should return cleanly to Version step"
            );

            // Pick 1.21.120.4 (GDK) and advance to Customize step
            let v121_pt = find_exact_label_center(&test_wizard, "1.21.120.4")
                .expect("Bedrock 1.21.120.4 row should be visible");
            test_wizard.click_cursor(v121_pt);
            test_wizard.poll_n(std::time::Duration::from_millis(20), 4);
            let next_pt3 = find_exact_label_center(&test_wizard, t("oneclient.common.next"))
                .expect("Next button should advance to GDK Customize step");
            test_wizard.click_cursor(next_pt3);
            test_wizard.poll_n(std::time::Duration::from_millis(20), 6);
            assert!(
                find_label_center(
                    &test_wizard,
                    t("oneclient.clusters.instance.steps.bedrock.method.download.title"),
                )
                .is_some(),
                "GDK Customize step should render Download card"
            );
            #[cfg(target_os = "linux")]
            assert!(
                find_label_center(
                    &test_wizard,
                    t("oneclient.clusters.instance.steps.bedrock.store.required_title"),
                )
                .is_some()
                    || find_label_center(
                        &test_wizard,
                        t("oneclient.clusters.instance.steps.bedrock.store.connected_title"),
                    )
                    .is_some(),
                "Linux GDK Customize step should render Microsoft Store account card"
            );
            save_shot(&mut test_wizard, "10_bedrock_create_wizard_dark_1280x800.png");

            // 8. BedrockSidebar (400x800) with 1.16.0.2 UWP instance
            let inst_uwp = BedrockInstance {
                id: "bedrock-1-16-0-2".into(),
                path: tmp.join("bedrock_uwp_inst"),
                meta: BedrockVersionMeta {
                    name: "Bedrock 1.16.0.2".into(),
                    game_version: "1.16.0.2".into(),
                    channel: BedrockChannel::Release,
                    package_type: BedrockPackageType::Uwp,
                    use_legacy_uwp_symlink: true,
                    legacy_uwp_manifest_compat: true,
                    ..Default::default()
                },
                has_executable: false,
                world_count: 0,
                mod_count: 0,
            };
            let mut test_sb_uwp = setup_test_runner((400., 800.), "dark", move || {
                rect()
                    .width(Size::fill())
                    .height(Size::fill())
                    .padding(Gaps::new_all(12.))
                    .child(crate::view::app::clusters::BedrockSidebar {
                        instance: inst_uwp.clone(),
                        width: 360.,
                    })
                    .into_element()
            });
            assert!(
                find_exact_label_center(&test_sb_uwp, "1.16.0.2").is_some()
                    && find_exact_label_center(&test_sb_uwp, "UWP / Appx").is_some(),
                "BedrockSidebar should display 1.16.0.2 UWP metadata"
            );
            #[cfg(target_os = "linux")]
            assert!(
                find_label_center(
                    &test_sb_uwp,
                    t("oneclient.clusters.page.bedrock.ms_store_signin"),
                )
                .is_none(),
                "Linux BedrockSidebar should not show GDK MS Store Sign In for UWP 1.16.0.2"
            );
            save_shot(
                &mut test_sb_uwp,
                "12_bedrock_1_16_0_2_sidebar_dark_400x800.png",
            );
        }

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
