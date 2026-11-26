//! Cross-edition NBT engine supporting both:
//! - **Bedrock Edition**: `level.dat` (8-byte LE header + Little-Endian NBT) and raw LE `.mcstructure` / `.nbt`
//! - **Java Edition**: GZip-compressed (`0x1f 0x8b`), Zlib-compressed (`0x78`), and uncompressed Big-Endian NBT
//!   (`level.dat`, `playerdata/*.dat`, `servers.dat`, `raids.dat`, `.nbt`, `.schem`).

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use byteorder::{BigEndian, ByteOrder, LittleEndian, ReadBytesExt, WriteBytesExt};
use flate2::Compression;
use flate2::read::{GzDecoder, ZlibDecoder};
use flate2::write::{GzEncoder, ZlibEncoder};
use serde::{Deserialize, Serialize};

use crate::{BedrockError, BedrockResult};

const MAX_NBT_DEPTH: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum NbtTag {
    End = 0,
    Byte = 1,
    Short = 2,
    Int = 3,
    Long = 4,
    Float = 5,
    Double = 6,
    ByteArray = 7,
    String = 8,
    List = 9,
    Compound = 10,
    IntArray = 11,
    LongArray = 12,
}

impl NbtTag {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::End),
            1 => Some(Self::Byte),
            2 => Some(Self::Short),
            3 => Some(Self::Int),
            4 => Some(Self::Long),
            5 => Some(Self::Float),
            6 => Some(Self::Double),
            7 => Some(Self::ByteArray),
            8 => Some(Self::String),
            9 => Some(Self::List),
            10 => Some(Self::Compound),
            11 => Some(Self::IntArray),
            12 => Some(Self::LongArray),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::End => "End",
            Self::Byte => "Byte",
            Self::Short => "Short",
            Self::Int => "Int",
            Self::Long => "Long",
            Self::Float => "Float",
            Self::Double => "Double",
            Self::ByteArray => "ByteArray",
            Self::String => "String",
            Self::List => "List",
            Self::Compound => "Compound",
            Self::IntArray => "IntArray",
            Self::LongArray => "LongArray",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum NbtValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<i8>),
    String(String),
    List {
        tag_type: NbtTag,
        items: Vec<NbtValue>,
    },
    Compound(BTreeMap<String, NbtValue>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

impl NbtValue {
    pub fn tag(&self) -> NbtTag {
        match self {
            Self::Byte(_) => NbtTag::Byte,
            Self::Short(_) => NbtTag::Short,
            Self::Int(_) => NbtTag::Int,
            Self::Long(_) => NbtTag::Long,
            Self::Float(_) => NbtTag::Float,
            Self::Double(_) => NbtTag::Double,
            Self::ByteArray(_) => NbtTag::ByteArray,
            Self::String(_) => NbtTag::String,
            Self::List { .. } => NbtTag::List,
            Self::Compound(_) => NbtTag::Compound,
            Self::IntArray(_) => NbtTag::IntArray,
            Self::LongArray(_) => NbtTag::LongArray,
        }
    }

    pub fn default_for_tag(tag: NbtTag) -> Self {
        match tag {
            NbtTag::End | NbtTag::Byte => Self::Byte(0),
            NbtTag::Short => Self::Short(0),
            NbtTag::Int => Self::Int(0),
            NbtTag::Long => Self::Long(0),
            NbtTag::Float => Self::Float(0.0),
            NbtTag::Double => Self::Double(0.0),
            NbtTag::ByteArray => Self::ByteArray(Vec::new()),
            NbtTag::String => Self::String(String::new()),
            NbtTag::List => Self::List {
                tag_type: NbtTag::End,
                items: Vec::new(),
            },
            NbtTag::Compound => Self::Compound(BTreeMap::new()),
            NbtTag::IntArray => Self::IntArray(Vec::new()),
            NbtTag::LongArray => Self::LongArray(Vec::new()),
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_i32(&self) -> Option<i32> {
        match self {
            Self::Byte(v) => Some(i32::from(*v)),
            Self::Short(v) => Some(i32::from(*v)),
            Self::Int(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Byte(v) => Some(i64::from(*v)),
            Self::Short(v) => Some(i64::from(*v)),
            Self::Int(v) => Some(i64::from(*v)),
            Self::Long(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Byte(v) => Some(*v != 0),
            Self::Int(v) => Some(*v != 0),
            _ => None,
        }
    }

    pub fn as_compound(&self) -> Option<&BTreeMap<String, NbtValue>> {
        match self {
            Self::Compound(m) => Some(m),
            _ => None,
        }
    }

    pub fn as_compound_mut(&mut self) -> Option<&mut BTreeMap<String, NbtValue>> {
        match self {
            Self::Compound(m) => Some(m),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NbtFormat {
    BedrockLevelDat { storage_version: i32 },
    BedrockRawLittleEndian,
    JavaGzipBigEndian,
    JavaZlibBigEndian,
    JavaRawBigEndian,
}

impl NbtFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::BedrockLevelDat { .. } => "Bedrock level.dat (Little-Endian)",
            Self::BedrockRawLittleEndian => "Bedrock Little-Endian NBT",
            Self::JavaGzipBigEndian => "Java GZip NBT (Big-Endian)",
            Self::JavaZlibBigEndian => "Java Zlib NBT (Big-Endian)",
            Self::JavaRawBigEndian => "Java Big-Endian NBT",
        }
    }

    pub fn is_bedrock(self) -> bool {
        matches!(
            self,
            Self::BedrockLevelDat { .. } | Self::BedrockRawLittleEndian
        )
    }

    pub fn is_java(self) -> bool {
        !self.is_bedrock()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NbtPathSegment {
    Key(String),
    Index(usize),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NbtDocument {
    pub format: NbtFormat,
    pub root_name: String,
    pub root: BTreeMap<String, NbtValue>,
}

impl NbtDocument {
    pub fn load(path: &Path) -> BedrockResult<Self> {
        let bytes = std::fs::read(path)?;
        Self::parse_auto(&bytes)
    }

    pub fn save(&self, path: &Path) -> BedrockResult<()> {
        if path.exists() {
            let bak = match self.format {
                NbtFormat::BedrockLevelDat { .. }
                    if path.file_name().and_then(|s| s.to_str()) == Some("level.dat") =>
                {
                    path.with_file_name("level.dat_leviold")
                }
                _ => {
                    let fname = path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("nbt");
                    path.with_file_name(format!("{fname}.bak"))
                }
            };
            if !bak.exists() && path != bak {
                let _ = std::fs::copy(path, &bak);
            }
        }
        let encoded = self.serialize()?;
        std::fs::write(path, encoded)?;
        Ok(())
    }

    pub fn parse_auto(bytes: &[u8]) -> BedrockResult<Self> {
        // 1. GZip (Java level.dat, playerdata/*.dat, .nbt, raids.dat)
        if bytes.len() >= 2 && bytes[0] == 0x1f && bytes[1] == 0x8b {
            let mut dec = GzDecoder::new(bytes);
            let mut plain = Vec::new();
            dec.read_to_end(&mut plain)
                .map_err(|e| BedrockError::Nbt(format!("GZip NBT decompression failed: {e}")))?;
            let (root_name, root) = read_nbt_root_exact::<BigEndian>(&plain)?;
            return Ok(Self {
                format: NbtFormat::JavaGzipBigEndian,
                root_name,
                root,
            });
        }

        // 2. Zlib (chunk / schematic NBT)
        if bytes.len() >= 2 && bytes[0] == 0x78 && matches!(bytes[1], 0x01 | 0x5e | 0x9c | 0xda) {
            let mut dec = ZlibDecoder::new(bytes);
            let mut plain = Vec::new();
            if dec.read_to_end(&mut plain).is_ok() {
                if let Ok((root_name, root)) = read_nbt_root_exact::<BigEndian>(&plain) {
                    return Ok(Self {
                        format: NbtFormat::JavaZlibBigEndian,
                        root_name,
                        root,
                    });
                }
            }
        }

        // 3. Bedrock level.dat (8-byte LE header: storage_version + payload_len)
        if bytes.len() >= 10 {
            let storage_version = LittleEndian::read_i32(&bytes[0..4]);
            let payload_len = LittleEndian::read_u32(&bytes[4..8]) as usize;
            if storage_version > 0
                && payload_len > 0
                && bytes.len() >= 8 + payload_len
                && bytes[8] == NbtTag::Compound as u8
            {
                let payload = &bytes[8..8 + payload_len];
                if let Ok((root_name, root)) = read_nbt_root_exact::<LittleEndian>(payload) {
                    return Ok(Self {
                        format: NbtFormat::BedrockLevelDat { storage_version },
                        root_name,
                        root,
                    });
                }
            }
        }

        // 4. Raw uncompressed NBT (try Big-Endian Java first, then Little-Endian Bedrock)
        if bytes.first() == Some(&(NbtTag::Compound as u8)) {
            if let Ok((root_name, root)) = read_nbt_root_exact::<BigEndian>(bytes) {
                return Ok(Self {
                    format: NbtFormat::JavaRawBigEndian,
                    root_name,
                    root,
                });
            }
            if let Ok((root_name, root)) = read_nbt_root_exact::<LittleEndian>(bytes) {
                return Ok(Self {
                    format: NbtFormat::BedrockRawLittleEndian,
                    root_name,
                    root,
                });
            }
        }

        Err(BedrockError::Nbt(
            "unrecognized NBT format (expected Java GZip/Zlib/BE or Bedrock level.dat/LE NBT)"
                .into(),
        ))
    }

    pub fn serialize(&self) -> BedrockResult<Vec<u8>> {
        match self.format {
            NbtFormat::BedrockLevelDat { storage_version } => {
                let mut payload = Vec::new();
                write_nbt_root::<LittleEndian>(&mut payload, &self.root_name, &self.root)?;
                let mut out = Vec::with_capacity(8 + payload.len());
                out.write_i32::<LittleEndian>(storage_version)?;
                out.write_u32::<LittleEndian>(payload.len() as u32)?;
                out.extend_from_slice(&payload);
                Ok(out)
            }
            NbtFormat::BedrockRawLittleEndian => {
                let mut out = Vec::new();
                write_nbt_root::<LittleEndian>(&mut out, &self.root_name, &self.root)?;
                Ok(out)
            }
            NbtFormat::JavaGzipBigEndian => {
                let mut plain = Vec::new();
                write_nbt_root::<BigEndian>(&mut plain, &self.root_name, &self.root)?;
                let mut enc = GzEncoder::new(Vec::new(), Compression::default());
                enc.write_all(&plain)?;
                enc.finish().map_err(Into::into)
            }
            NbtFormat::JavaZlibBigEndian => {
                let mut plain = Vec::new();
                write_nbt_root::<BigEndian>(&mut plain, &self.root_name, &self.root)?;
                let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
                enc.write_all(&plain)?;
                enc.finish().map_err(Into::into)
            }
            NbtFormat::JavaRawBigEndian => {
                let mut out = Vec::new();
                write_nbt_root::<BigEndian>(&mut out, &self.root_name, &self.root)?;
                Ok(out)
            }
        }
    }

    pub fn get(&self, path: &[NbtPathSegment]) -> Option<&NbtValue> {
        let (first, rest) = path.split_first()?;
        let NbtPathSegment::Key(k) = first else {
            return None;
        };
        let mut cur = self.root.get(k)?;
        for seg in rest {
            cur = match (cur, seg) {
                (NbtValue::Compound(map), NbtPathSegment::Key(k)) => map.get(k)?,
                (NbtValue::List { items, .. }, NbtPathSegment::Index(idx)) => items.get(*idx)?,
                _ => return None,
            };
        }
        Some(cur)
    }

    pub fn get_mut(&mut self, path: &[NbtPathSegment]) -> Option<&mut NbtValue> {
        let (first, rest) = path.split_first()?;
        let NbtPathSegment::Key(k) = first else {
            return None;
        };
        let mut cur = self.root.get_mut(k)?;
        for seg in rest {
            cur = match (cur, seg) {
                (NbtValue::Compound(map), NbtPathSegment::Key(k)) => map.get_mut(k)?,
                (NbtValue::List { items, .. }, NbtPathSegment::Index(idx)) => items.get_mut(*idx)?,
                _ => return None,
            };
        }
        Some(cur)
    }

    pub fn set_value(&mut self, path: &[NbtPathSegment], value: NbtValue) -> BedrockResult<()> {
        let Some((last, parent)) = path.split_last() else {
            return Err(BedrockError::Nbt("cannot replace NBT root directly".into()));
        };
        match last {
            NbtPathSegment::Key(key) => {
                let map = self.compound_mut(parent)?;
                map.insert(key.clone(), value);
                Ok(())
            }
            NbtPathSegment::Index(idx) => {
                let Some(NbtValue::List { tag_type, items }) = self.get_mut(parent) else {
                    return Err(BedrockError::Nbt("target parent is not an NBT List".into()));
                };
                if *idx >= items.len() {
                    return Err(BedrockError::Nbt(format!(
                        "list index {idx} out of bounds (len {})",
                        items.len()
                    )));
                }
                if *tag_type != value.tag() {
                    if items.len() == 1 {
                        *tag_type = value.tag();
                    } else {
                        return Err(BedrockError::Nbt(format!(
                            "list element type mismatch: expected {}, got {}",
                            tag_type.label(),
                            value.tag().label()
                        )));
                    }
                }
                items[*idx] = value;
                Ok(())
            }
        }
    }

    pub fn insert_compound_entry(
        &mut self,
        parent_path: &[NbtPathSegment],
        key: String,
        value: NbtValue,
    ) -> BedrockResult<()> {
        let key = key.trim().to_string();
        if key.is_empty() {
            return Err(BedrockError::Nbt("tag name cannot be empty".into()));
        }
        let map = self.compound_mut(parent_path)?;
        if map.contains_key(&key) {
            return Err(BedrockError::Nbt(format!(
                "compound already contains key '{key}'"
            )));
        }
        map.insert(key, value);
        Ok(())
    }

    pub fn append_list_item(
        &mut self,
        list_path: &[NbtPathSegment],
        value: NbtValue,
    ) -> BedrockResult<()> {
        let Some(NbtValue::List { tag_type, items }) = self.get_mut(list_path) else {
            return Err(BedrockError::Nbt("target node is not an NBT List".into()));
        };
        if items.is_empty() || *tag_type == NbtTag::End {
            *tag_type = value.tag();
        } else if *tag_type != value.tag() {
            return Err(BedrockError::Nbt(format!(
                "list only accepts {} elements (got {})",
                tag_type.label(),
                value.tag().label()
            )));
        }
        items.push(value);
        Ok(())
    }

    pub fn rename_key(
        &mut self,
        parent_path: &[NbtPathSegment],
        old_key: &str,
        new_key: String,
    ) -> BedrockResult<()> {
        let new_key = new_key.trim().to_string();
        if new_key.is_empty() {
            return Err(BedrockError::Nbt("tag name cannot be empty".into()));
        }
        if old_key == new_key {
            return Ok(());
        }
        let map = self.compound_mut(parent_path)?;
        if map.contains_key(&new_key) {
            return Err(BedrockError::Nbt(format!(
                "compound already contains key '{new_key}'"
            )));
        }
        let val = map
            .remove(old_key)
            .ok_or_else(|| BedrockError::Nbt(format!("key '{old_key}' not found")))?;
        map.insert(new_key, val);
        Ok(())
    }

    pub fn remove(&mut self, path: &[NbtPathSegment]) -> BedrockResult<NbtValue> {
        let Some((last, parent)) = path.split_last() else {
            return Err(BedrockError::Nbt("cannot delete NBT root".into()));
        };
        match last {
            NbtPathSegment::Key(key) => {
                let map = self.compound_mut(parent)?;
                map.remove(key)
                    .ok_or_else(|| BedrockError::Nbt(format!("key '{key}' not found")))
            }
            NbtPathSegment::Index(idx) => {
                let Some(NbtValue::List { tag_type, items }) = self.get_mut(parent) else {
                    return Err(BedrockError::Nbt("target parent is not an NBT List".into()));
                };
                if *idx >= items.len() {
                    return Err(BedrockError::Nbt(format!("list index {idx} out of bounds")));
                }
                let removed = items.remove(*idx);
                if items.is_empty() {
                    *tag_type = NbtTag::End;
                }
                Ok(removed)
            }
        }
    }

    fn compound_mut(
        &mut self,
        path: &[NbtPathSegment],
    ) -> BedrockResult<&mut BTreeMap<String, NbtValue>> {
        if path.is_empty() {
            return Ok(&mut self.root);
        }
        self.get_mut(path)
            .and_then(NbtValue::as_compound_mut)
            .ok_or_else(|| BedrockError::Nbt("target parent is not an NBT Compound".into()))
    }

    // -------------------------------------------------------------------------
    // World metadata helpers (transparently handles Java `root["Data"]` & Bedrock `root`)
    // -------------------------------------------------------------------------

    fn world_compound(&self) -> Option<&BTreeMap<String, NbtValue>> {
        if !self.root.contains_key("LevelName") {
            if let Some(data) = self.root.get("Data").and_then(NbtValue::as_compound) {
                return Some(data);
            }
        }
        Some(&self.root)
    }

    fn world_compound_mut(&mut self) -> &mut BTreeMap<String, NbtValue> {
        let use_data = !self.root.contains_key("LevelName")
            && matches!(self.root.get("Data"), Some(NbtValue::Compound(_)));
        if use_data {
            match self.root.get_mut("Data") {
                Some(NbtValue::Compound(data)) => data,
                _ => unreachable!(),
            }
        } else {
            &mut self.root
        }
    }

    pub fn has_world_metadata(&self) -> bool {
        let Some(c) = self.world_compound() else {
            return false;
        };
        c.contains_key("LevelName") || c.contains_key("GameType") || c.contains_key("Difficulty")
    }

    pub fn world_name(&self) -> Option<&str> {
        self.world_compound()?
            .get("LevelName")
            .and_then(NbtValue::as_str)
    }

    pub fn set_world_name(&mut self, name: &str) {
        self.world_compound_mut()
            .insert("LevelName".into(), NbtValue::String(name.to_string()));
    }

    pub fn gamemode(&self) -> Option<i32> {
        self.world_compound()?
            .get("GameType")
            .and_then(NbtValue::as_i32)
    }

    pub fn set_gamemode(&mut self, mode: i32) {
        self.world_compound_mut()
            .insert("GameType".into(), NbtValue::Int(mode));
    }

    pub fn difficulty(&self) -> Option<i32> {
        let c = self.world_compound()?;
        if let Some(v) = c.get("Difficulty").and_then(NbtValue::as_i32) {
            return Some(v);
        }
        let raw = c
            .get("difficulty_settings")
            .and_then(NbtValue::as_compound)?
            .get("difficulty")
            .and_then(NbtValue::as_str)?;
        match raw.to_ascii_lowercase().as_str() {
            "peaceful" => Some(0),
            "easy" => Some(1),
            "normal" => Some(2),
            "hard" => Some(3),
            _ => None,
        }
    }

    pub fn set_difficulty(&mut self, diff: i32) {
        let is_java = self.format.is_java();
        let c = self.world_compound_mut();
        if let Some(NbtValue::Compound(ds)) = c.get_mut("difficulty_settings") {
            let name = match diff.clamp(0, 3) {
                0 => "peaceful",
                1 => "easy",
                2 => "normal",
                _ => "hard",
            };
            ds.insert("difficulty".into(), NbtValue::String(name.to_string()));
            if !c.contains_key("Difficulty") {
                return;
            }
        }
        let preserve_byte = matches!(c.get("Difficulty"), Some(NbtValue::Byte(_)))
            || (c.get("Difficulty").is_none() && is_java);
        if preserve_byte {
            c.insert("Difficulty".into(), NbtValue::Byte(diff as i8));
        } else {
            c.insert("Difficulty".into(), NbtValue::Int(diff));
        }
    }

    pub fn cheats_enabled(&self) -> Option<bool> {
        let c = self.world_compound()?;
        c.get("commandsEnabled")
            .or_else(|| c.get("allowCommands"))
            .and_then(NbtValue::as_bool)
    }

    pub fn set_cheats_enabled(&mut self, enabled: bool) {
        let is_java = self.format.is_java();
        let c = self.world_compound_mut();
        let key = if c.contains_key("allowCommands") || (is_java && !c.contains_key("commandsEnabled")) {
            "allowCommands"
        } else {
            "commandsEnabled"
        };
        c.insert(key.into(), NbtValue::Byte(i8::from(enabled)));
    }

    pub fn world_seed(&self) -> Option<i64> {
        let c = self.world_compound()?;
        c.get("RandomSeed")
            .and_then(NbtValue::as_i64)
            .or_else(|| {
                c.get("WorldGenSettings")
                    .and_then(NbtValue::as_compound)
                    .and_then(|wg| wg.get("seed"))
                    .and_then(NbtValue::as_i64)
            })
    }

    pub fn world_time(&self) -> Option<i64> {
        self.world_compound()?
            .get("Time")
            .and_then(NbtValue::as_i64)
    }

    pub fn set_world_time(&mut self, time: i64) {
        self.world_compound_mut()
            .insert("Time".into(), NbtValue::Long(time));
    }

    pub fn is_raining(&self) -> Option<bool> {
        let c = self.world_compound()?;
        if let Some(v) = c.get("raining").and_then(NbtValue::as_bool) {
            return Some(v);
        }
        match c.get("rainLevel") {
            Some(NbtValue::Float(f)) => Some(*f > 0.0),
            Some(NbtValue::Double(d)) => Some(*d > 0.0),
            _ => None,
        }
    }

    pub fn set_raining(&mut self, raining: bool) {
        let is_java = self.format.is_java();
        let c = self.world_compound_mut();
        if is_java || c.contains_key("raining") {
            c.insert("raining".into(), NbtValue::Byte(i8::from(raining)));
            c.insert(
                "rainTime".into(),
                NbtValue::Int(if raining { 24000 } else { 0 }),
            );
        } else {
            c.insert(
                "rainLevel".into(),
                NbtValue::Float(if raining { 1.0 } else { 0.0 }),
            );
            c.insert(
                "rainTime".into(),
                NbtValue::Int(if raining { 24000 } else { 0 }),
            );
        }
    }

    pub fn hardcore(&self) -> Option<bool> {
        let c = self.world_compound()?;
        c.get("hardcore")
            .or_else(|| c.get("IsHardcore"))
            .or_else(|| {
                c.get("difficulty_settings")
                    .and_then(NbtValue::as_compound)
                    .and_then(|ds| ds.get("hardcore"))
            })
            .and_then(NbtValue::as_bool)
    }

    pub fn set_hardcore(&mut self, hardcore: bool) {
        let is_java = self.format.is_java();
        let c = self.world_compound_mut();
        if let Some(NbtValue::Compound(ds)) = c.get_mut("difficulty_settings") {
            ds.insert("hardcore".into(), NbtValue::Byte(i8::from(hardcore)));
            if !c.contains_key("hardcore") && !c.contains_key("IsHardcore") {
                return;
            }
        }
        let key = if is_java || c.contains_key("hardcore") {
            "hardcore"
        } else {
            "IsHardcore"
        };
        c.insert(key.into(), NbtValue::Byte(i8::from(hardcore)));
    }

    pub fn spawn_pos(&self) -> Option<(i32, i32, i32)> {
        let c = self.world_compound()?;
        if let (Some(x), Some(y), Some(z)) = (
            c.get("SpawnX").and_then(NbtValue::as_i32),
            c.get("SpawnY").and_then(NbtValue::as_i32),
            c.get("SpawnZ").and_then(NbtValue::as_i32),
        ) {
            return Some((x, y, z));
        }
        let pos = c
            .get("spawn")
            .and_then(NbtValue::as_compound)?
            .get("pos")?;
        if let NbtValue::IntArray(arr) = pos {
            if arr.len() >= 3 {
                return Some((arr[0], arr[1], arr[2]));
            }
        }
        None
    }

    pub fn set_spawn_pos(&mut self, x: i32, y: i32, z: i32) {
        let c = self.world_compound_mut();
        if let Some(NbtValue::Compound(sp)) = c.get_mut("spawn") {
            sp.insert("pos".into(), NbtValue::IntArray(vec![x, y, z]));
            if !c.contains_key("SpawnX") {
                return;
            }
        }
        c.insert("SpawnX".into(), NbtValue::Int(x));
        c.insert("SpawnY".into(), NbtValue::Int(y));
        c.insert("SpawnZ".into(), NbtValue::Int(z));
    }

    fn player_compound(&self) -> Option<&BTreeMap<String, NbtValue>> {
        if let Some(player) = self
            .root
            .get("Data")
            .and_then(NbtValue::as_compound)
            .and_then(|d| d.get("Player"))
            .and_then(NbtValue::as_compound)
        {
            return Some(player);
        }
        Some(&self.root)
    }

    fn player_compound_mut(&mut self) -> &mut BTreeMap<String, NbtValue> {
        let has_nested = self
            .root
            .get("Data")
            .and_then(NbtValue::as_compound)
            .and_then(|d| d.get("Player"))
            .and_then(NbtValue::as_compound)
            .is_some();
        if has_nested {
            match self.root.get_mut("Data") {
                Some(NbtValue::Compound(data)) => match data.get_mut("Player") {
                    Some(NbtValue::Compound(p)) => p,
                    _ => unreachable!(),
                },
                _ => unreachable!(),
            }
        } else {
            &mut self.root
        }
    }

    pub fn is_player_nbt(&self) -> bool {
        let Some(p) = self.player_compound() else {
            return false;
        };
        ((p.contains_key("Health") || p.contains_key("Attributes")) && p.contains_key("Pos"))
            || p.contains_key("XpLevel")
            || p.contains_key("PlayerLevel")
    }

    pub fn player_health(&self) -> Option<f32> {
        let p = self.player_compound()?;
        if let Some(val) = p.get("Health") {
            return match val {
                NbtValue::Float(f) => Some(*f),
                NbtValue::Double(d) => Some(*d as f32),
                NbtValue::Int(i) => Some(*i as f32),
                _ => None,
            };
        }
        bedrock_attribute_current(p, "minecraft:health")
    }

    pub fn set_player_health(&mut self, hp: f32) {
        let p = self.player_compound_mut();
        if p.contains_key("Health") || !set_bedrock_attribute_current(p, "minecraft:health", hp) {
            p.insert("Health".into(), NbtValue::Float(hp));
        }
    }

    pub fn player_food(&self) -> Option<i32> {
        let p = self.player_compound()?;
        if let Some(val) = p.get("foodLevel").and_then(NbtValue::as_i32) {
            return Some(val);
        }
        bedrock_attribute_current(p, "minecraft:player.hunger").map(|v| v.round() as i32)
    }

    pub fn set_player_food(&mut self, food: i32) {
        let p = self.player_compound_mut();
        if p.contains_key("foodLevel")
            || !set_bedrock_attribute_current(p, "minecraft:player.hunger", food as f32)
        {
            p.insert("foodLevel".into(), NbtValue::Int(food));
        }
    }

    pub fn player_xp_level(&self) -> Option<i32> {
        let p = self.player_compound()?;
        p.get("XpLevel")
            .or_else(|| p.get("PlayerLevel"))
            .and_then(NbtValue::as_i32)
    }

    pub fn set_player_xp_level(&mut self, level: i32) {
        let is_java = self.format.is_java();
        let p = self.player_compound_mut();
        let key = if p.contains_key("XpLevel") || (is_java && !p.contains_key("PlayerLevel")) {
            "XpLevel"
        } else {
            "PlayerLevel"
        };
        p.insert(key.into(), NbtValue::Int(level));
    }

    pub fn player_pos(&self) -> Option<(f64, f64, f64)> {
        let p = self.player_compound()?;
        let NbtValue::List { items, .. } = p.get("Pos")? else {
            return None;
        };
        if items.len() < 3 {
            return None;
        }
        let read_coord = |v: &NbtValue| match v {
            NbtValue::Double(d) => Some(*d),
            NbtValue::Float(f) => Some(f64::from(*f)),
            _ => None,
        };
        Some((
            read_coord(&items[0])?,
            read_coord(&items[1])?,
            read_coord(&items[2])?,
        ))
    }

    pub fn set_player_pos(&mut self, x: f64, y: f64, z: f64) {
        let use_float = self.format.is_bedrock()
            || matches!(
                self.player_compound().and_then(|p| p.get("Pos")),
                Some(NbtValue::List {
                    tag_type: NbtTag::Float,
                    ..
                })
            );
        let p = self.player_compound_mut();
        if use_float {
            p.insert(
                "Pos".into(),
                NbtValue::List {
                    tag_type: NbtTag::Float,
                    items: vec![
                        NbtValue::Float(x as f32),
                        NbtValue::Float(y as f32),
                        NbtValue::Float(z as f32),
                    ],
                },
            );
        } else {
            p.insert(
                "Pos".into(),
                NbtValue::List {
                    tag_type: NbtTag::Double,
                    items: vec![
                        NbtValue::Double(x),
                        NbtValue::Double(y),
                        NbtValue::Double(z),
                    ],
                },
            );
        }
    }

    pub fn duplicate_node(&mut self, path: &[NbtPathSegment]) -> BedrockResult<Vec<NbtPathSegment>> {
        let Some((last, parent)) = path.split_last() else {
            return Err(BedrockError::Nbt("cannot duplicate NBT root".into()));
        };
        match last {
            NbtPathSegment::Key(key) => {
                let map = self.compound_mut(parent)?;
                let cloned = map
                    .get(key)
                    .cloned()
                    .ok_or_else(|| BedrockError::Nbt(format!("key '{key}' not found")))?;
                let mut candidate = format!("{key}_copy");
                let mut n = 2usize;
                while map.contains_key(&candidate) {
                    candidate = format!("{key}_copy{n}");
                    n += 1;
                }
                map.insert(candidate.clone(), cloned);
                let mut out = parent.to_vec();
                out.push(NbtPathSegment::Key(candidate));
                Ok(out)
            }
            NbtPathSegment::Index(idx) => {
                let Some(NbtValue::List { items, .. }) = self.get_mut(parent) else {
                    return Err(BedrockError::Nbt("target parent is not an NBT List".into()));
                };
                if *idx >= items.len() {
                    return Err(BedrockError::Nbt(format!("list index {idx} out of bounds")));
                }
                let cloned = items[*idx].clone();
                let insert_idx = idx + 1;
                items.insert(insert_idx, cloned);
                let mut out = parent.to_vec();
                out.push(NbtPathSegment::Index(insert_idx));
                Ok(out)
            }
        }
    }
}

fn bedrock_attribute_current(map: &BTreeMap<String, NbtValue>, attr_name: &str) -> Option<f32> {
    let NbtValue::List { items, .. } = map.get("Attributes")? else {
        return None;
    };
    for item in items {
        let Some(c) = item.as_compound() else {
            continue;
        };
        if c.get("Name").and_then(NbtValue::as_str) == Some(attr_name) {
            if let Some(NbtValue::Float(f)) = c.get("Current") {
                return Some(*f);
            }
        }
    }
    None
}

fn set_bedrock_attribute_current(
    map: &mut BTreeMap<String, NbtValue>,
    attr_name: &str,
    value: f32,
) -> bool {
    let Some(NbtValue::List { items, .. }) = map.get_mut("Attributes") else {
        return false;
    };
    for item in items {
        let Some(c) = item.as_compound_mut() else {
            continue;
        };
        if c.get("Name").and_then(NbtValue::as_str) == Some(attr_name) {
            c.insert("Current".into(), NbtValue::Float(value));
            return true;
        }
    }
    false
}

/// Parses concatenated Little-Endian root NBT compounds (used in Bedrock LevelDB `0x31`/`0x32`/`0x33` chunk records).
pub fn parse_multi_compound_le(bytes: &[u8]) -> BedrockResult<Vec<BTreeMap<String, NbtValue>>> {
    let mut cursor = Cursor::new(bytes);
    let mut out = Vec::new();
    while (cursor.position() as usize) < bytes.len() {
        let tag_byte = cursor.read_u8()?;
        let tag = NbtTag::from_u8(tag_byte)
            .ok_or_else(|| BedrockError::Nbt(format!("invalid NBT tag {tag_byte}")))?;
        if tag != NbtTag::Compound {
            return Err(BedrockError::Nbt("expected TAG_Compound in Bedrock multi-NBT".into()));
        }
        let _name = read_nbt_string::<LittleEndian>(&mut cursor)?;
        let NbtValue::Compound(map) = read_nbt_payload::<LittleEndian>(&mut cursor, NbtTag::Compound, 0)? else {
            unreachable!();
        };
        out.push(map);
    }
    Ok(out)
}

/// Serializes concatenated Little-Endian root NBT compounds (`""` root name).
pub fn serialize_multi_compound_le(entries: &[BTreeMap<String, NbtValue>]) -> BedrockResult<Vec<u8>> {
    let mut out = Vec::new();
    for map in entries {
        write_nbt_root::<LittleEndian>(&mut out, "", map)?;
    }
    Ok(out)
}

/// Bedrock `level.dat` container (8-byte LE header + Little-Endian NBT compound).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LevelDat {
    pub storage_version: i32,
    pub root_name: String,
    pub root: BTreeMap<String, NbtValue>,
}

impl LevelDat {
    pub async fn load(path: &Path) -> BedrockResult<Self> {
        let bytes = tokio::fs::read(path).await?;
        Self::from_bytes(&bytes)
    }

    pub async fn save(&self, path: &Path) -> BedrockResult<()> {
        if path.exists() {
            let bak = path.with_file_name("level.dat_leviold");
            if !bak.exists() {
                let _ = tokio::fs::copy(path, &bak).await;
            }
        }
        tokio::fs::write(path, self.to_bytes()?).await?;
        Ok(())
    }

    pub fn from_bytes(bytes: &[u8]) -> BedrockResult<Self> {
        if bytes.len() < 10 {
            return Err(BedrockError::Nbt("level.dat too short".into()));
        }
        let storage_version = LittleEndian::read_i32(&bytes[0..4]);
        let payload_len = LittleEndian::read_u32(&bytes[4..8]) as usize;
        if bytes.len() < 8 + payload_len {
            return Err(BedrockError::Nbt(format!(
                "level.dat truncated: declared {payload_len} bytes, file has {}",
                bytes.len() - 8
            )));
        }
        let (root_name, root) = read_nbt_root_exact::<LittleEndian>(&bytes[8..8 + payload_len])?;
        Ok(Self {
            storage_version,
            root_name,
            root,
        })
    }

    pub fn to_bytes(&self) -> BedrockResult<Vec<u8>> {
        NbtDocument {
            format: NbtFormat::BedrockLevelDat {
                storage_version: self.storage_version,
            },
            root_name: self.root_name.clone(),
            root: self.root.clone(),
        }
        .serialize()
    }

    pub fn level_name(&self) -> Option<&str> {
        self.root.get("LevelName").and_then(NbtValue::as_str)
    }

    pub fn set_level_name(&mut self, name: &str) {
        self.root
            .insert("LevelName".into(), NbtValue::String(name.to_string()));
    }

    pub fn world_name(&self) -> Option<&str> {
        self.level_name()
    }

    pub fn set_world_name(&mut self, name: &str) {
        self.set_level_name(name);
    }

    pub fn game_type(&self) -> Option<i32> {
        self.root.get("GameType").and_then(NbtValue::as_i32)
    }

    pub fn set_game_type(&mut self, mode: i32) {
        self.root.insert("GameType".into(), NbtValue::Int(mode));
    }

    pub fn gamemode(&self) -> Option<i32> {
        self.game_type()
    }

    pub fn set_gamemode(&mut self, mode: i32) {
        self.set_game_type(mode);
    }

    pub fn cheats_enabled(&self) -> bool {
        self.root
            .get("commandsEnabled")
            .and_then(NbtValue::as_bool)
            .unwrap_or(false)
    }

    pub fn set_cheats_enabled(&mut self, enabled: bool) {
        self.root
            .insert("commandsEnabled".into(), NbtValue::Byte(i8::from(enabled)));
    }

    pub fn difficulty(&self) -> Option<i32> {
        self.root.get("Difficulty").and_then(NbtValue::as_i32)
    }

    pub fn set_difficulty(&mut self, diff: i32) {
        self.root.insert("Difficulty".into(), NbtValue::Int(diff));
    }

    pub fn random_seed(&self) -> Option<i64> {
        self.root.get("RandomSeed").and_then(NbtValue::as_i64)
    }

    pub fn last_played(&self) -> Option<i64> {
        self.root
            .get("LastPlayed")
            .or_else(|| self.root.get("lastPlayed"))
            .and_then(NbtValue::as_i64)
    }
}

fn read_nbt_root_exact<E: ByteOrder>(
    bytes: &[u8],
) -> BedrockResult<(String, BTreeMap<String, NbtValue>)> {
    let mut cursor = Cursor::new(bytes);
    let root_tag = NbtTag::from_u8(cursor.read_u8()?)
        .ok_or_else(|| BedrockError::Nbt("invalid root tag".into()))?;
    if root_tag != NbtTag::Compound {
        return Err(BedrockError::Nbt("NBT root must be Compound (tag 10)".into()));
    }
    let root_name = read_nbt_string::<E>(&mut cursor)?;
    let NbtValue::Compound(root) = read_nbt_payload::<E>(&mut cursor, NbtTag::Compound, 0)? else {
        unreachable!();
    };
    if cursor.position() as usize != bytes.len() {
        return Err(BedrockError::Nbt(format!(
            "trailing bytes after NBT root ({} of {} bytes consumed)",
            cursor.position(),
            bytes.len()
        )));
    }
    Ok((root_name, root))
}

fn write_nbt_root<E: ByteOrder>(
    out: &mut Vec<u8>,
    root_name: &str,
    root: &BTreeMap<String, NbtValue>,
) -> BedrockResult<()> {
    out.write_u8(NbtTag::Compound as u8)?;
    write_nbt_string::<E>(out, root_name)?;
    write_nbt_compound_body::<E>(out, root)
}

fn remaining_bytes(cursor: &Cursor<&[u8]>) -> usize {
    cursor
        .get_ref()
        .len()
        .saturating_sub(cursor.position() as usize)
}

fn checked_count(cursor: &Cursor<&[u8]>, len: i32, min_item_bytes: usize) -> BedrockResult<usize> {
    if len < 0 {
        return Err(BedrockError::Nbt(format!("negative NBT length {len}")));
    }
    let count = len as usize;
    let needed = count.saturating_mul(min_item_bytes);
    if needed > remaining_bytes(cursor) {
        return Err(BedrockError::Nbt(format!(
            "NBT array/list length {count} exceeds remaining {} bytes",
            remaining_bytes(cursor)
        )));
    }
    Ok(count)
}

fn read_nbt_string<E: ByteOrder>(cursor: &mut Cursor<&[u8]>) -> BedrockResult<String> {
    let len = cursor.read_u16::<E>()? as usize;
    if len > remaining_bytes(cursor) {
        return Err(BedrockError::Nbt(format!(
            "NBT string length {len} exceeds remaining {} bytes",
            remaining_bytes(cursor)
        )));
    }
    let mut buf = vec![0u8; len];
    cursor.read_exact(&mut buf)?;
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

fn write_nbt_string<E: ByteOrder>(w: &mut impl Write, s: &str) -> BedrockResult<()> {
    let b = s.as_bytes();
    let len = u16::try_from(b.len())
        .map_err(|_| BedrockError::Nbt(format!("NBT string too long ({} bytes)", b.len())))?;
    w.write_u16::<E>(len)?;
    w.write_all(b)?;
    Ok(())
}

fn read_nbt_payload<E: ByteOrder>(
    cursor: &mut Cursor<&[u8]>,
    tag: NbtTag,
    depth: usize,
) -> BedrockResult<NbtValue> {
    if depth > MAX_NBT_DEPTH {
        return Err(BedrockError::Nbt("NBT nesting exceeds max depth".into()));
    }
    Ok(match tag {
        NbtTag::End => return Err(BedrockError::Nbt("unexpected TAG_End payload".into())),
        NbtTag::Byte => NbtValue::Byte(cursor.read_i8()?),
        NbtTag::Short => NbtValue::Short(cursor.read_i16::<E>()?),
        NbtTag::Int => NbtValue::Int(cursor.read_i32::<E>()?),
        NbtTag::Long => NbtValue::Long(cursor.read_i64::<E>()?),
        NbtTag::Float => NbtValue::Float(cursor.read_f32::<E>()?),
        NbtTag::Double => NbtValue::Double(cursor.read_f64::<E>()?),
        NbtTag::ByteArray => {
            let raw_len = cursor.read_i32::<E>()?;
            let len = checked_count(cursor, raw_len, 1)?;
            let mut out = Vec::with_capacity(len);
            for _ in 0..len {
                out.push(cursor.read_i8()?);
            }
            NbtValue::ByteArray(out)
        }
        NbtTag::String => NbtValue::String(read_nbt_string::<E>(cursor)?),
        NbtTag::List => {
            let elem_tag = NbtTag::from_u8(cursor.read_u8()?)
                .ok_or_else(|| BedrockError::Nbt("invalid list tag".into()))?;
            let min_bytes = if elem_tag == NbtTag::End { 0 } else { 1 };
            let raw_len = cursor.read_i32::<E>()?;
            let len = checked_count(cursor, raw_len, min_bytes)?;
            let mut items = Vec::with_capacity(len);
            for _ in 0..len {
                items.push(read_nbt_payload::<E>(cursor, elem_tag, depth + 1)?);
            }
            NbtValue::List {
                tag_type: elem_tag,
                items,
            }
        }
        NbtTag::Compound => {
            let mut map = BTreeMap::new();
            loop {
                let child_tag_id = cursor.read_u8()?;
                if child_tag_id == 0 {
                    break;
                }
                let child_tag = NbtTag::from_u8(child_tag_id)
                    .ok_or_else(|| BedrockError::Nbt(format!("unknown tag {child_tag_id}")))?;
                let name = read_nbt_string::<E>(cursor)?;
                let val = read_nbt_payload::<E>(cursor, child_tag, depth + 1)?;
                map.insert(name, val);
            }
            NbtValue::Compound(map)
        }
        NbtTag::IntArray => {
            let raw_len = cursor.read_i32::<E>()?;
            let len = checked_count(cursor, raw_len, 4)?;
            let mut out = Vec::with_capacity(len);
            for _ in 0..len {
                out.push(cursor.read_i32::<E>()?);
            }
            NbtValue::IntArray(out)
        }
        NbtTag::LongArray => {
            let raw_len = cursor.read_i32::<E>()?;
            let len = checked_count(cursor, raw_len, 8)?;
            let mut out = Vec::with_capacity(len);
            for _ in 0..len {
                out.push(cursor.read_i64::<E>()?);
            }
            NbtValue::LongArray(out)
        }
    })
}

fn write_nbt_compound_body<E: ByteOrder>(
    w: &mut impl Write,
    map: &BTreeMap<String, NbtValue>,
) -> BedrockResult<()> {
    for (k, v) in map {
        w.write_u8(v.tag() as u8)?;
        write_nbt_string::<E>(w, k)?;
        write_nbt_payload::<E>(w, v)?;
    }
    w.write_u8(0)?;
    Ok(())
}

fn write_nbt_payload<E: ByteOrder>(w: &mut impl Write, val: &NbtValue) -> BedrockResult<()> {
    match val {
        NbtValue::Byte(v) => w.write_i8(*v)?,
        NbtValue::Short(v) => w.write_i16::<E>(*v)?,
        NbtValue::Int(v) => w.write_i32::<E>(*v)?,
        NbtValue::Long(v) => w.write_i64::<E>(*v)?,
        NbtValue::Float(v) => w.write_f32::<E>(*v)?,
        NbtValue::Double(v) => w.write_f64::<E>(*v)?,
        NbtValue::ByteArray(v) => {
            w.write_i32::<E>(v.len() as i32)?;
            for &b in v {
                w.write_i8(b)?;
            }
        }
        NbtValue::String(s) => write_nbt_string::<E>(w, s)?,
        NbtValue::List { tag_type, items } => {
            let effective_tag = items.first().map(NbtValue::tag).unwrap_or(*tag_type);
            w.write_u8(effective_tag as u8)?;
            w.write_i32::<E>(items.len() as i32)?;
            for item in items {
                write_nbt_payload::<E>(w, item)?;
            }
        }
        NbtValue::Compound(map) => write_nbt_compound_body::<E>(w, map)?,
        NbtValue::IntArray(v) => {
            w.write_i32::<E>(v.len() as i32)?;
            for &n in v {
                w.write_i32::<E>(n)?;
            }
        }
        NbtValue::LongArray(v) => {
            w.write_i32::<E>(v.len() as i32)?;
            for &n in v {
                w.write_i64::<E>(n)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_world_tree() -> BTreeMap<String, NbtValue> {
        let mut root = BTreeMap::new();
        root.insert("LevelName".into(), NbtValue::String("My World".into()));
        root.insert("GameType".into(), NbtValue::Int(1));
        root.insert("Difficulty".into(), NbtValue::Int(2));
        root.insert("commandsEnabled".into(), NbtValue::Byte(1));
        root.insert(
            "abilities".into(),
            NbtValue::Compound(BTreeMap::from([("flying".into(), NbtValue::Byte(1))])),
        );
        root
    }

    #[test]
    fn roundtrips_bedrock_level_dat() {
        let mut dat = LevelDat {
            storage_version: 10,
            root_name: String::new(),
            root: sample_world_tree(),
        };

        let bytes = dat.to_bytes().unwrap();
        let mut parsed = LevelDat::from_bytes(&bytes).unwrap();
        assert_eq!(parsed.world_name(), Some("My World"));
        assert_eq!(parsed.gamemode(), Some(1));
        assert!(parsed.cheats_enabled());
        parsed.set_world_name("Edited");
        dat.set_cheats_enabled(false);
        assert_eq!(parsed.world_name(), Some("Edited"));
        assert!(!dat.cheats_enabled());
    }

    #[test]
    fn roundtrips_java_gzip_uncompressed_and_zlib_nbt() {
        let data = BTreeMap::from([
            ("LevelName".into(), NbtValue::String("Java World".into())),
            ("GameType".into(), NbtValue::Int(0)),
            ("Difficulty".into(), NbtValue::Byte(2)),
            ("allowCommands".into(), NbtValue::Byte(1)),
            ("RandomSeed".into(), NbtValue::Long(12345678901234)),
            (
                "Pos".into(),
                NbtValue::List {
                    tag_type: NbtTag::Double,
                    items: vec![
                        NbtValue::Double(12.5),
                        NbtValue::Double(64.0),
                        NbtValue::Double(-8.25),
                    ],
                },
            ),
            ("Colors".into(), NbtValue::IntArray(vec![1, 2, 3])),
        ]);
        let java_root = BTreeMap::from([("Data".into(), NbtValue::Compound(data))]);

        for fmt in [
            NbtFormat::JavaGzipBigEndian,
            NbtFormat::JavaZlibBigEndian,
            NbtFormat::JavaRawBigEndian,
        ] {
            let doc = NbtDocument {
                format: fmt,
                root_name: String::new(),
                root: java_root.clone(),
            };
            let encoded = doc.serialize().unwrap();
            let decoded = NbtDocument::parse_auto(&encoded).unwrap();
            assert_eq!(decoded.format, fmt);
            assert_eq!(decoded.world_name(), Some("Java World"));
            assert_eq!(decoded.gamemode(), Some(0));
            assert_eq!(decoded.difficulty(), Some(2));
            assert_eq!(decoded.cheats_enabled(), Some(true));
            assert_eq!(decoded.world_seed(), Some(12345678901234));
        }
    }

    #[test]
    fn auto_detects_bedrock_level_dat_and_raw_little_endian() {
        let level = NbtDocument {
            format: NbtFormat::BedrockLevelDat { storage_version: 10 },
            root_name: String::new(),
            root: sample_world_tree(),
        };
        let level_bytes = level.serialize().unwrap();
        let parsed_level = NbtDocument::parse_auto(&level_bytes).unwrap();
        assert_eq!(
            parsed_level.format,
            NbtFormat::BedrockLevelDat { storage_version: 10 }
        );
        assert_eq!(parsed_level.world_name(), Some("My World"));

        let raw_le = NbtDocument {
            format: NbtFormat::BedrockRawLittleEndian,
            root_name: String::new(),
            root: BTreeMap::from([
                ("format_version".into(), NbtValue::Int(1)),
                ("size".into(), NbtValue::IntArray(vec![16, 16, 16])),
                ("structure_world_origin".into(), NbtValue::IntArray(vec![0, -64, 0])),
            ]),
        };
        let raw_bytes = raw_le.serialize().unwrap();
        let parsed_raw = NbtDocument::parse_auto(&raw_bytes).unwrap();
        assert_eq!(parsed_raw.format, NbtFormat::BedrockRawLittleEndian);
        assert_eq!(parsed_raw, raw_le);
    }

    #[test]
    fn nbt_document_tree_mutations_work() {
        let mut doc = NbtDocument {
            format: NbtFormat::JavaGzipBigEndian,
            root_name: String::new(),
            root: sample_world_tree(),
        };

        let abilities = [NbtPathSegment::Key("abilities".into())];
        doc.insert_compound_entry(&abilities, "walkSpeed".into(), NbtValue::Float(0.1))
            .unwrap();
        doc.insert_compound_entry(
            &[],
            "Tags".into(),
            NbtValue::List {
                tag_type: NbtTag::End,
                items: Vec::new(),
            },
        )
        .unwrap();

        let tags_path = [NbtPathSegment::Key("Tags".into())];
        doc.append_list_item(&tags_path, NbtValue::String("one".into()))
            .unwrap();
        doc.append_list_item(&tags_path, NbtValue::String("two".into()))
            .unwrap();
        assert!(doc
            .append_list_item(&tags_path, NbtValue::Int(9))
            .is_err());

        let item0 = [
            NbtPathSegment::Key("Tags".into()),
            NbtPathSegment::Index(0),
        ];
        doc.set_value(&item0, NbtValue::String("updated".into()))
            .unwrap();
        assert_eq!(doc.get(&item0).and_then(NbtValue::as_str), Some("updated"));

        doc.rename_key(&abilities, "walkSpeed", "flySpeed".into())
            .unwrap();
        assert!(doc
            .get(&[
                NbtPathSegment::Key("abilities".into()),
                NbtPathSegment::Key("flySpeed".into()),
            ])
            .is_some());

        doc.remove(&item0).unwrap();
        assert_eq!(
            doc.get(&tags_path),
            Some(&NbtValue::List {
                tag_type: NbtTag::String,
                items: vec![NbtValue::String("two".into())],
            })
        );
    }
}
