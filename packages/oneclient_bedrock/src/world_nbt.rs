//! Unified World & NBT Session abstracting over:
//! - **Java Edition** worlds (`level.dat`, `playerdata/*.dat`, `data/*.dat`, Anvil `.mca` chunks & entities)
//! - **Bedrock Edition** worlds (`level.dat`, pure-Rust `db/` LevelDB players, block entities, entities,
//!   pending ticks, scoreboards, portals, maps)
//! - **Standalone** NBT files (`.dat`, `.nbt`, `.mcstructure`, `.schem`, `.schematic`).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::anvil::{
    AnvilDimension, list_all_populated_java_chunks, read_anvil_chunk, write_anvil_chunk,
};
use crate::bedrock_db::{
    BedrockLevelDb, BedrockNamedDbKey, encode_bedrock_chunk_key, list_named_db_keys,
    list_populated_bedrock_chunks,
};
use crate::nbt::{
    NbtDocument, NbtFormat, NbtPathSegment, NbtTag, NbtValue, parse_multi_compound_le,
    serialize_multi_compound_le,
};
use crate::{BedrockError, BedrockResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorldEdition {
    Java,
    Bedrock,
}

impl WorldEdition {
    pub fn label(self) -> &'static str {
        match self {
            Self::Java => "Java Anvil",
            Self::Bedrock => "Bedrock LevelDB",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorldNbtTarget {
    LevelDat(PathBuf),
    JavaFile {
        path: PathBuf,
        label: String,
    },
    JavaChunk {
        dim: AnvilDimension,
        cx: i32,
        cz: i32,
        entities_layer: bool,
    },
    BedrockDbKey {
        key: Vec<u8>,
        label: String,
        multi_compound: bool,
    },
    StandaloneFile(PathBuf),
}

impl WorldNbtTarget {
    pub fn bedrock_chunk(dim: AnvilDimension, cx: i32, cz: i32, tag: u8) -> Self {
        let kind = match tag {
            0x31 => "BlockEntities",
            0x32 => "Entities",
            0x33 => "PendingTicks",
            _ => "ChunkData",
        };
        Self::BedrockDbKey {
            key: encode_bedrock_chunk_key(dim, cx, cz, tag),
            label: format!("{} ({cx}, {cz}) {kind}", dim.label()),
            multi_compound: true,
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::LevelDat(_) => "level.dat".into(),
            Self::JavaFile { label, .. } => label.clone(),
            Self::JavaChunk {
                dim,
                cx,
                cz,
                entities_layer,
            } => format!(
                "{} ({cx}, {cz}) {}",
                dim.label(),
                if *entities_layer { "Entities" } else { "Chunk" }
            ),
            Self::BedrockDbKey { label, .. } => label.clone(),
            Self::StandaloneFile(p) => p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("NBT File")
                .to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedTargetEntry {
    pub target: WorldNbtTarget,
    pub label: String,
    pub subtitle: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldSearchHit {
    pub target: WorldNbtTarget,
    pub target_label: String,
    pub path: Vec<NbtPathSegment>,
    pub path_display: String,
    pub preview: String,
}

pub struct WorldNbtSession {
    pub world_dir: PathBuf,
    pub edition: WorldEdition,
    pub level_dat_path: PathBuf,
    pub players: Vec<NamedTargetEntry>,
    pub data_entries: Vec<NamedTargetEntry>,
    pub java_chunks_overworld: HashSet<(i32, i32)>,
    pub java_chunks_nether: HashSet<(i32, i32)>,
    pub java_chunks_end: HashSet<(i32, i32)>,
    pub bedrock_chunks_overworld: BTreeSet<(i32, i32)>,
    pub bedrock_chunks_nether: BTreeSet<(i32, i32)>,
    pub bedrock_chunks_end: BTreeSet<(i32, i32)>,
    bedrock_db: Option<BedrockLevelDb>,
}

impl WorldNbtSession {
    pub fn open_world(world_dir: &Path) -> BedrockResult<Self> {
        if !world_dir.is_dir() {
            return Err(BedrockError::NotFound(format!(
                "world directory {} not found",
                world_dir.display()
            )));
        }

        let level_dat_path = world_dir.join("level.dat");
        let db_dir = world_dir.join("db");
        let region_dir = world_dir.join("region");
        let dimensions_dir = world_dir.join("dimensions");

        let is_bedrock = if db_dir.is_dir() {
            true
        } else if region_dir.is_dir() || dimensions_dir.is_dir() {
            false
        } else if let Ok(doc) = NbtDocument::load(&level_dat_path) {
            doc.format.is_bedrock()
        } else {
            return Err(BedrockError::InvalidFormat(format!(
                "could not detect Java or Bedrock world inside {}",
                world_dir.display()
            )));
        };

        if is_bedrock {
            let db = if db_dir.is_dir() {
                Some(BedrockLevelDb::open(&db_dir)?)
            } else {
                None
            };
            let mut players = Vec::new();
            let mut data_entries = Vec::new();
            let mut bedrock_chunks_overworld = BTreeSet::new();
            let mut bedrock_chunks_nether = BTreeSet::new();
            let mut bedrock_chunks_end = BTreeSet::new();

            if let Some(ref db_ref) = db {
                for BedrockNamedDbKey {
                    key,
                    label,
                    is_player,
                    multi_compound,
                } in list_named_db_keys(db_ref)
                {
                    let entry = NamedTargetEntry {
                        target: WorldNbtTarget::BedrockDbKey {
                            key,
                            label: label.clone(),
                            multi_compound,
                        },
                        subtitle: if is_player { "LevelDB Player" } else { "LevelDB Key" }.into(),
                        label,
                    };
                    if is_player {
                        players.push(entry);
                    } else {
                        data_entries.push(entry);
                    }
                }
                bedrock_chunks_overworld =
                    list_populated_bedrock_chunks(db_ref, AnvilDimension::Overworld);
                bedrock_chunks_nether =
                    list_populated_bedrock_chunks(db_ref, AnvilDimension::Nether);
                bedrock_chunks_end = list_populated_bedrock_chunks(db_ref, AnvilDimension::End);
            }

            Ok(Self {
                world_dir: world_dir.to_path_buf(),
                edition: WorldEdition::Bedrock,
                level_dat_path,
                players,
                data_entries,
                java_chunks_overworld: HashSet::new(),
                java_chunks_nether: HashSet::new(),
                java_chunks_end: HashSet::new(),
                bedrock_chunks_overworld,
                bedrock_chunks_nether,
                bedrock_chunks_end,
                bedrock_db: db,
            })
        } else {
            let mut players = Vec::new();
            for (rel_dir, sub_label) in [
                ("playerdata", "playerdata/*.dat"),
                ("players/data", "players/data/*.dat"),
            ] {
                if let Ok(rd) = std::fs::read_dir(world_dir.join(rel_dir)) {
                    for entry in rd.flatten() {
                        let p = entry.path();
                        if p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("dat") {
                            let stem = p
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("player")
                                .to_string();
                            players.push(NamedTargetEntry {
                                target: WorldNbtTarget::JavaFile {
                                    path: p,
                                    label: format!("{rel_dir}/{stem}.dat"),
                                },
                                label: stem,
                                subtitle: sub_label.into(),
                            });
                        }
                    }
                }
            }
            players.sort_by(|a, b| a.label.cmp(&b.label));

            let mut data_entries = Vec::new();
            for (sub, label_prefix) in [
                ("data", "data"),
                ("DIM-1/data", "DIM-1"),
                ("DIM1/data", "DIM1"),
                ("dimensions/minecraft/overworld/data", "overworld/data"),
                ("dimensions/minecraft/the_nether/data", "nether/data"),
                ("dimensions/minecraft/the_end/data", "end/data"),
            ] {
                collect_java_data_dat_files(
                    &world_dir.join(sub),
                    label_prefix,
                    3,
                    &mut data_entries,
                );
            }
            data_entries.sort_by(|a, b| a.label.cmp(&b.label));

            let java_chunks_overworld =
                list_all_populated_java_chunks(world_dir, AnvilDimension::Overworld, false);
            let java_chunks_nether =
                list_all_populated_java_chunks(world_dir, AnvilDimension::Nether, false);
            let java_chunks_end =
                list_all_populated_java_chunks(world_dir, AnvilDimension::End, false);

            Ok(Self {
                world_dir: world_dir.to_path_buf(),
                edition: WorldEdition::Java,
                level_dat_path,
                players,
                data_entries,
                java_chunks_overworld,
                java_chunks_nether,
                java_chunks_end,
                bedrock_chunks_overworld: BTreeSet::new(),
                bedrock_chunks_nether: BTreeSet::new(),
                bedrock_chunks_end: BTreeSet::new(),
                bedrock_db: None,
            })
        }
    }

    pub fn is_chunk_populated(&self, dim: AnvilDimension, cx: i32, cz: i32) -> bool {
        match self.edition {
            WorldEdition::Java => match dim {
                AnvilDimension::Overworld => self.java_chunks_overworld.contains(&(cx, cz)),
                AnvilDimension::Nether => self.java_chunks_nether.contains(&(cx, cz)),
                AnvilDimension::End => self.java_chunks_end.contains(&(cx, cz)),
            },
            WorldEdition::Bedrock => match dim {
                AnvilDimension::Overworld => self.bedrock_chunks_overworld.contains(&(cx, cz)),
                AnvilDimension::Nether => self.bedrock_chunks_nether.contains(&(cx, cz)),
                AnvilDimension::End => self.bedrock_chunks_end.contains(&(cx, cz)),
            },
        }
    }

    pub fn sample_populated_chunk(&self, dim: AnvilDimension) -> Option<(i32, i32)> {
        match self.edition {
            WorldEdition::Java => match dim {
                AnvilDimension::Overworld => self.java_chunks_overworld.iter().copied().next(),
                AnvilDimension::Nether => self.java_chunks_nether.iter().copied().next(),
                AnvilDimension::End => self.java_chunks_end.iter().copied().next(),
            },
            WorldEdition::Bedrock => match dim {
                AnvilDimension::Overworld => self.bedrock_chunks_overworld.iter().copied().next(),
                AnvilDimension::Nether => self.bedrock_chunks_nether.iter().copied().next(),
                AnvilDimension::End => self.bedrock_chunks_end.iter().copied().next(),
            },
        }
    }

    pub fn load_target(&self, target: &WorldNbtTarget) -> BedrockResult<NbtDocument> {
        match target {
            WorldNbtTarget::LevelDat(p)
            | WorldNbtTarget::JavaFile { path: p, .. }
            | WorldNbtTarget::StandaloneFile(p) => NbtDocument::load(p),
            WorldNbtTarget::JavaChunk {
                dim,
                cx,
                cz,
                entities_layer,
            } => read_anvil_chunk(&self.world_dir, *dim, *cx, *cz, *entities_layer),
            WorldNbtTarget::BedrockDbKey {
                key,
                label,
                multi_compound,
            } => {
                let db = self.bedrock_db.as_ref().ok_or_else(|| {
                    BedrockError::NotFound("Bedrock LevelDB database not loaded".into())
                })?;
                let raw = db.get(key).ok_or_else(|| {
                    BedrockError::NotFound(format!("LevelDB record '{label}' has no NBT data"))
                })?;
                if *multi_compound {
                    let entries = parse_multi_compound_le(raw)?;
                    let items = entries.into_iter().map(NbtValue::Compound).collect();
                    Ok(NbtDocument {
                        format: NbtFormat::BedrockRawLittleEndian,
                        root_name: String::new(),
                        root: BTreeMap::from([(
                            "Records".into(),
                            NbtValue::List {
                                tag_type: NbtTag::Compound,
                                items,
                            },
                        )]),
                    })
                } else {
                    NbtDocument::parse_auto(raw)
                }
            }
        }
    }

    pub fn save_target(&mut self, target: &WorldNbtTarget, doc: &NbtDocument) -> BedrockResult<()> {
        match target {
            WorldNbtTarget::LevelDat(p)
            | WorldNbtTarget::JavaFile { path: p, .. }
            | WorldNbtTarget::StandaloneFile(p) => doc.save(p),
            WorldNbtTarget::JavaChunk {
                dim,
                cx,
                cz,
                entities_layer,
            } => write_anvil_chunk(&self.world_dir, *dim, *cx, *cz, *entities_layer, doc),
            WorldNbtTarget::BedrockDbKey {
                key,
                multi_compound,
                ..
            } => {
                let db = self.bedrock_db.as_mut().ok_or_else(|| {
                    BedrockError::NotFound("Bedrock LevelDB database not loaded".into())
                })?;
                let encoded = if *multi_compound {
                    let Some(NbtValue::List { items, .. }) = doc.root.get("Records") else {
                        return Err(BedrockError::Nbt(
                            "Bedrock multi-compound chunk record requires root 'Records' list".into(),
                        ));
                    };
                    let mut maps = Vec::with_capacity(items.len());
                    for item in items {
                        let Some(c) = item.as_compound() else {
                            return Err(BedrockError::Nbt(
                                "'Records' items must be NBT Compounds".into(),
                            ));
                        };
                        maps.push(c.clone());
                    }
                    serialize_multi_compound_le(&maps)?
                } else {
                    doc.serialize()?
                };
                db.put_and_persist(key.clone(), encoded)
            }
        }
    }

    pub fn search_world(&self, query: &str, max_hits: usize) -> Vec<WorldSearchHit> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() || max_hits == 0 {
            return Vec::new();
        }

        let mut targets = Vec::new();
        if self.level_dat_path.is_file() {
            targets.push(WorldNbtTarget::LevelDat(self.level_dat_path.clone()));
        }
        for p in &self.players {
            targets.push(p.target.clone());
        }
        for d in &self.data_entries {
            targets.push(d.target.clone());
        }

        let mut hits = Vec::new();
        for target in targets {
            if hits.len() >= max_hits {
                break;
            }
            if let Ok(doc) = self.load_target(&target) {
                let tlabel = target.label();
                let mut cur_path = Vec::new();
                search_compound(
                    &target,
                    &tlabel,
                    &doc.root,
                    &mut cur_path,
                    &needle,
                    max_hits,
                    &mut hits,
                );
            }
        }
        hits
    }
}

fn search_compound(
    target: &WorldNbtTarget,
    target_label: &str,
    map: &BTreeMap<String, NbtValue>,
    path: &mut Vec<NbtPathSegment>,
    needle: &str,
    max_hits: usize,
    hits: &mut Vec<WorldSearchHit>,
) {
    for (k, v) in map {
        if hits.len() >= max_hits {
            return;
        }
        path.push(NbtPathSegment::Key(k.clone()));
        search_node(target, target_label, k, v, path, needle, max_hits, hits);
        path.pop();
    }
}

#[allow(clippy::too_many_arguments)]
fn search_node(
    target: &WorldNbtTarget,
    target_label: &str,
    name: &str,
    val: &NbtValue,
    path: &mut Vec<NbtPathSegment>,
    needle: &str,
    max_hits: usize,
    hits: &mut Vec<WorldSearchHit>,
) {
    if hits.len() >= max_hits {
        return;
    }
    let val_str = short_val_preview(val);
    if name.to_lowercase().contains(needle) || val_str.to_lowercase().contains(needle) {
        hits.push(WorldSearchHit {
            target: target.clone(),
            target_label: target_label.to_string(),
            path: path.clone(),
            path_display: format_simple_path(path),
            preview: val_str,
        });
    }
    match val {
        NbtValue::Compound(m) => {
            search_compound(target, target_label, m, path, needle, max_hits, hits)
        }
        NbtValue::List { items, .. } => {
            for (idx, item) in items.iter().enumerate() {
                if hits.len() >= max_hits {
                    break;
                }
                path.push(NbtPathSegment::Index(idx));
                let item_name = format!("[{idx}]");
                search_node(
                    target,
                    target_label,
                    &item_name,
                    item,
                    path,
                    needle,
                    max_hits,
                    hits,
                );
                path.pop();
            }
        }
        _ => {}
    }
}

fn short_val_preview(val: &NbtValue) -> String {
    match val {
        NbtValue::Byte(v) => format!("{v}b"),
        NbtValue::Short(v) => format!("{v}s"),
        NbtValue::Int(v) => v.to_string(),
        NbtValue::Long(v) => format!("{v}L"),
        NbtValue::Float(v) => format!("{v}f"),
        NbtValue::Double(v) => format!("{v}d"),
        NbtValue::String(s) => format!("\"{s}\""),
        NbtValue::Compound(m) => format!("{{{}}}", m.len()),
        NbtValue::List { items, .. } => format!("[{}]", items.len()),
        NbtValue::ByteArray(a) => format!("[{} bytes]", a.len()),
        NbtValue::IntArray(a) => format!("[{} ints]", a.len()),
        NbtValue::LongArray(a) => format!("[{} longs]", a.len()),
    }
}

fn collect_java_data_dat_files(
    dir: &Path,
    label_prefix: &str,
    depth: usize,
    out: &mut Vec<NamedTargetEntry>,
) {
    if depth == 0 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        let fname = p
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("data")
            .to_string();
        if p.is_dir() {
            let nested_prefix = format!("{label_prefix}/{fname}");
            collect_java_data_dat_files(&p, &nested_prefix, depth - 1, out);
        } else if p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("dat") {
            let label = format!("{label_prefix}/{fname}");
            out.push(NamedTargetEntry {
                target: WorldNbtTarget::JavaFile {
                    path: p,
                    label: label.clone(),
                },
                label,
                subtitle: "World Data".into(),
            });
        }
    }
}

fn format_simple_path(path: &[NbtPathSegment]) -> String {
    path.iter()
        .map(|seg| match seg {
            NbtPathSegment::Key(k) => k.clone(),
            NbtPathSegment::Index(i) => format!("[{i}]"),
        })
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anvil::write_anvil_chunk;

    #[test]
    fn java_world_session_discovers_level_players_chunks_and_searches() {
        let tmp = std::env::temp_dir().join(format!("oc_jworld_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(tmp.join("region")).unwrap();
        std::fs::create_dir_all(tmp.join("playerdata")).unwrap();
        std::fs::create_dir_all(tmp.join("data")).unwrap();

        let level = NbtDocument {
            format: NbtFormat::JavaGzipBigEndian,
            root_name: String::new(),
            root: BTreeMap::from([(
                "Data".into(),
                NbtValue::Compound(BTreeMap::from([
                    ("LevelName".into(), NbtValue::String("Test Java".into())),
                    ("GameType".into(), NbtValue::Int(1)),
                ])),
            )]),
        };
        level.save(&tmp.join("level.dat")).unwrap();

        let player = NbtDocument {
            format: NbtFormat::JavaGzipBigEndian,
            root_name: String::new(),
            root: BTreeMap::from([
                ("XpLevel".into(), NbtValue::Int(77)),
                ("Health".into(), NbtValue::Float(18.0)),
            ]),
        };
        player
            .save(&tmp.join("playerdata/00000000-0000-0000-0000-000000000001.dat"))
            .unwrap();

        let chunk = NbtDocument {
            format: NbtFormat::JavaRawBigEndian,
            root_name: String::new(),
            root: BTreeMap::from([("DataVersion".into(), NbtValue::Int(4000))]),
        };
        write_anvil_chunk(&tmp, AnvilDimension::Overworld, 1, 2, false, &chunk).unwrap();

        let session = WorldNbtSession::open_world(&tmp).unwrap();
        assert_eq!(session.edition, WorldEdition::Java);
        assert_eq!(session.players.len(), 1);
        assert!(session.is_chunk_populated(AnvilDimension::Overworld, 1, 2));

        let hits = session.search_world("77", 20);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].path_display, "XpLevel");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn java_26x_world_session_discovers_dimensions_players_and_modern_metadata() {
        let tmp = std::env::temp_dir().join(format!("oc_jworld26_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(tmp.join("dimensions/minecraft/overworld/region")).unwrap();
        std::fs::create_dir_all(tmp.join("players/data")).unwrap();
        std::fs::create_dir_all(tmp.join("data/minecraft")).unwrap();

        let mut level = NbtDocument {
            format: NbtFormat::JavaGzipBigEndian,
            root_name: String::new(),
            root: BTreeMap::from([(
                "Data".into(),
                NbtValue::Compound(BTreeMap::from([
                    ("LevelName".into(), NbtValue::String("Modern 26.3".into())),
                    ("GameType".into(), NbtValue::Int(0)),
                    (
                        "difficulty_settings".into(),
                        NbtValue::Compound(BTreeMap::from([
                            ("difficulty".into(), NbtValue::String("peaceful".into())),
                            ("hardcore".into(), NbtValue::Byte(0)),
                        ])),
                    ),
                    (
                        "spawn".into(),
                        NbtValue::Compound(BTreeMap::from([(
                            "pos".into(),
                            NbtValue::IntArray(vec![12, 80, -4]),
                        )])),
                    ),
                ])),
            )]),
        };
        assert_eq!(level.difficulty(), Some(0));
        assert_eq!(level.hardcore(), Some(false));
        assert_eq!(level.spawn_pos(), Some((12, 80, -4)));
        level.set_difficulty(3);
        level.set_hardcore(true);
        level.set_spawn_pos(100, 64, 200);
        assert_eq!(level.difficulty(), Some(3));
        assert_eq!(level.hardcore(), Some(true));
        assert_eq!(level.spawn_pos(), Some((100, 64, 200)));
        level.save(&tmp.join("level.dat")).unwrap();

        let player = NbtDocument {
            format: NbtFormat::JavaGzipBigEndian,
            root_name: String::new(),
            root: BTreeMap::from([("XpLevel".into(), NbtValue::Int(15))]),
        };
        player
            .save(&tmp.join("players/data/9c13867b-1e28-474e-a336-f37fe790600d.dat"))
            .unwrap();

        let weather = NbtDocument {
            format: NbtFormat::JavaGzipBigEndian,
            root_name: String::new(),
            root: BTreeMap::from([("DataVersion".into(), NbtValue::Int(5023))]),
        };
        weather.save(&tmp.join("data/minecraft/weather.dat")).unwrap();

        let chunk = NbtDocument {
            format: NbtFormat::JavaRawBigEndian,
            root_name: String::new(),
            root: BTreeMap::from([("DataVersion".into(), NbtValue::Int(5023))]),
        };
        write_anvil_chunk(&tmp, AnvilDimension::Overworld, 2, -1, false, &chunk).unwrap();
        assert!(
            tmp.join("dimensions/minecraft/overworld/region/r.0.-1.mca")
                .is_file()
        );

        let session = WorldNbtSession::open_world(&tmp).unwrap();
        assert_eq!(session.edition, WorldEdition::Java);
        assert_eq!(session.players.len(), 1);
        assert_eq!(session.data_entries.len(), 1);
        assert_eq!(session.data_entries[0].label, "data/minecraft/weather.dat");
        assert!(session.is_chunk_populated(AnvilDimension::Overworld, 2, -1));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
