//! Java Edition Anvil (`.mca`) region reader and writer.
//!
//! Supports Overworld (`region/` & `entities/`), Nether (`DIM-1/`), and The End (`DIM1/`),
//! preserving unedited chunks and writing atomic sector-repacked updates with a one-time `.mca.bak`.

use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use byteorder::{BigEndian, ReadBytesExt, WriteBytesExt};
use flate2::Compression;
use flate2::read::{GzDecoder, ZlibDecoder};
use flate2::write::ZlibEncoder;
use serde::{Deserialize, Serialize};

use crate::nbt::{NbtDocument, NbtFormat};
use crate::{BedrockError, BedrockResult};

const SECTOR_BYTES: usize = 4096;
const CHUNK_COUNT: usize = 1024;
const HEADER_BYTES: usize = SECTOR_BYTES * 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AnvilDimension {
    Overworld,
    Nether,
    End,
}

impl AnvilDimension {
    pub fn label(self) -> &'static str {
        match self {
            Self::Overworld => "Overworld",
            Self::Nether => "Nether",
            Self::End => "The End",
        }
    }

    pub fn bedrock_dim_id(self) -> Option<i32> {
        match self {
            Self::Overworld => None,
            Self::Nether => Some(1),
            Self::End => Some(2),
        }
    }

    pub fn modern_dim_subdir(self) -> &'static str {
        match self {
            Self::Overworld => "overworld",
            Self::Nether => "the_nether",
            Self::End => "the_end",
        }
    }

    pub fn java_region_dir(self, world_dir: &Path, entities_layer: bool) -> PathBuf {
        let leaf = if entities_layer { "entities" } else { "region" };
        let modern = world_dir
            .join("dimensions")
            .join("minecraft")
            .join(self.modern_dim_subdir())
            .join(leaf);
        let legacy = match self {
            Self::Overworld => world_dir.join(leaf),
            Self::Nether => world_dir.join("DIM-1").join(leaf),
            Self::End => world_dir.join("DIM1").join(leaf),
        };
        if modern.is_dir() || (!legacy.is_dir() && world_dir.join("dimensions").is_dir()) {
            modern
        } else {
            legacy
        }
    }

    pub fn java_region_dirs(self, world_dir: &Path, entities_layer: bool) -> Vec<PathBuf> {
        let leaf = if entities_layer { "entities" } else { "region" };
        let modern = world_dir
            .join("dimensions")
            .join("minecraft")
            .join(self.modern_dim_subdir())
            .join(leaf);
        let legacy = match self {
            Self::Overworld => world_dir.join(leaf),
            Self::Nether => world_dir.join("DIM-1").join(leaf),
            Self::End => world_dir.join("DIM1").join(leaf),
        };
        let mut out = Vec::new();
        if modern.is_dir() {
            out.push(modern);
        }
        if legacy.is_dir() {
            out.push(legacy);
        }
        out
    }
}

pub fn mca_path_for_chunk(
    world_dir: &Path,
    dim: AnvilDimension,
    cx: i32,
    cz: i32,
    entities_layer: bool,
) -> PathBuf {
    let rx = cx.div_euclid(32);
    let rz = cz.div_euclid(32);
    let fname = format!("r.{rx}.{rz}.mca");
    for dir in dim.java_region_dirs(world_dir, entities_layer) {
        let candidate = dir.join(&fname);
        if candidate.is_file() {
            return candidate;
        }
    }
    dim.java_region_dir(world_dir, entities_layer).join(fname)
}

pub fn parse_mca_filename(name: &str) -> Option<(i32, i32)> {
    let rest = name.strip_prefix("r.")?.strip_suffix(".mca")?;
    let (rx, rz) = rest.split_once('.')?;
    Some((rx.parse().ok()?, rz.parse().ok()?))
}

pub fn list_java_regions(
    world_dir: &Path,
    dim: AnvilDimension,
    entities_layer: bool,
) -> Vec<(i32, i32, PathBuf)> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for dir in dim.java_region_dirs(world_dir, entities_layer) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                if let Some((rx, rz)) = parse_mca_filename(name) {
                    if seen.insert((rx, rz)) {
                        out.push((rx, rz, p));
                    }
                }
            }
        }
    }
    out.sort_by_key(|(rx, rz, _)| (*rz, *rx));
    out
}

pub fn list_region_chunks(mca_path: &Path) -> BedrockResult<Vec<(i32, i32)>> {
    let Some(fname) = mca_path.file_name().and_then(|s| s.to_str()) else {
        return Ok(Vec::new());
    };
    let Some((rx, rz)) = parse_mca_filename(fname) else {
        return Ok(Vec::new());
    };
    let mut f = std::fs::File::open(mca_path)?;
    let mut loc = [0u8; SECTOR_BYTES];
    let n = f.read(&mut loc)?;
    if n < SECTOR_BYTES {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for idx in 0..CHUNK_COUNT {
        let off = idx * 4;
        let sector = ((loc[off] as usize) << 16)
            | ((loc[off + 1] as usize) << 8)
            | (loc[off + 2] as usize);
        let count = loc[off + 3] as usize;
        if sector >= 2 && count > 0 {
            let lx = (idx % 32) as i32;
            let lz = (idx / 32) as i32;
            out.push((rx * 32 + lx, rz * 32 + lz));
        }
    }
    Ok(out)
}

pub fn list_all_populated_java_chunks(
    world_dir: &Path,
    dim: AnvilDimension,
    entities_layer: bool,
) -> HashSet<(i32, i32)> {
    let mut out = HashSet::new();
    for (_, _, path) in list_java_regions(world_dir, dim, entities_layer) {
        if let Ok(coords) = list_region_chunks(&path) {
            out.extend(coords);
        }
    }
    out
}

pub fn read_anvil_chunk(
    world_dir: &Path,
    dim: AnvilDimension,
    cx: i32,
    cz: i32,
    entities_layer: bool,
) -> BedrockResult<NbtDocument> {
    let path = mca_path_for_chunk(world_dir, dim, cx, cz, entities_layer);
    if !path.is_file() {
        return Err(BedrockError::NotFound(format!(
            "region file {} does not exist",
            path.display()
        )));
    }
    let bytes = std::fs::read(&path)?;
    if bytes.len() < HEADER_BYTES {
        return Err(BedrockError::InvalidFormat("MCA file shorter than 8KB header".into()));
    }

    let lx = cx.rem_euclid(32) as usize;
    let lz = cz.rem_euclid(32) as usize;
    let idx = lx + lz * 32;
    let off = idx * 4;
    let sector = ((bytes[off] as usize) << 16)
        | ((bytes[off + 1] as usize) << 8)
        | (bytes[off + 2] as usize);
    let sector_count = bytes[off + 3] as usize;
    if sector < 2 || sector_count == 0 {
        return Err(BedrockError::NotFound(format!(
            "chunk ({cx}, {cz}) is empty / not generated in {}",
            dim.label()
        )));
    }

    let byte_off = sector * SECTOR_BYTES;
    if byte_off + 5 > bytes.len() {
        return Err(BedrockError::InvalidFormat("MCA chunk offset past EOF".into()));
    }
    let mut cur = std::io::Cursor::new(&bytes[byte_off..]);
    let length = cur.read_u32::<BigEndian>()? as usize;
    let compression = cur.read_u8()?;
    if length <= 1 || byte_off + 4 + length > bytes.len() {
        return Err(BedrockError::InvalidFormat("MCA chunk length out of bounds".into()));
    }
    let compressed = &bytes[byte_off + 5..byte_off + 4 + length];
    let plain = match compression {
        1 => {
            let mut dec = GzDecoder::new(compressed);
            let mut out = Vec::new();
            dec.read_to_end(&mut out)
                .map_err(|e| BedrockError::Nbt(format!("MCA gzip chunk decode failed: {e}")))?;
            out
        }
        2 => {
            let mut dec = ZlibDecoder::new(compressed);
            let mut out = Vec::new();
            dec.read_to_end(&mut out)
                .map_err(|e| BedrockError::Nbt(format!("MCA zlib chunk decode failed: {e}")))?;
            out
        }
        3 => compressed.to_vec(),
        other => {
            return Err(BedrockError::InvalidFormat(format!(
                "unsupported MCA chunk compression type {other}"
            )));
        }
    };

    NbtDocument::parse_auto(&plain)
}

pub fn write_anvil_chunk(
    world_dir: &Path,
    dim: AnvilDimension,
    cx: i32,
    cz: i32,
    entities_layer: bool,
    doc: &NbtDocument,
) -> BedrockResult<()> {
    let path = mca_path_for_chunk(world_dir, dim, cx, cz, entities_layer);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    // Serialize document to uncompressed Big-Endian NBT and Zlib-compress with MCA type 2.
    let raw_doc = NbtDocument {
        format: NbtFormat::JavaRawBigEndian,
        root_name: doc.root_name.clone(),
        root: doc.root.clone(),
    };
    let nbt_bytes = raw_doc.serialize()?;
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
    enc.write_all(&nbt_bytes)?;
    let zlib_payload = enc.finish()?;

    let mut slots: Vec<Option<(u32, Vec<u8>)>> = vec![None; CHUNK_COUNT];
    if path.is_file() {
        let bak = path.with_file_name(format!(
            "{}.bak",
            path.file_name().and_then(|s| s.to_str()).unwrap_or("r.mca")
        ));
        if !bak.exists() {
            let _ = std::fs::copy(&path, &bak);
        }

        let existing = std::fs::read(&path)?;
        if existing.len() >= HEADER_BYTES {
            for idx in 0..CHUNK_COUNT {
                let off = idx * 4;
                let sector = ((existing[off] as usize) << 16)
                    | ((existing[off + 1] as usize) << 8)
                    | (existing[off + 2] as usize);
                let count = existing[off + 3] as usize;
                let ts = (&existing[SECTOR_BYTES + off..SECTOR_BYTES + off + 4])
                    .read_u32::<BigEndian>()
                    .unwrap_or(0);
                if sector >= 2 && count > 0 {
                    let byte_off = sector * SECTOR_BYTES;
                    if byte_off + 5 <= existing.len() {
                        let len = (&existing[byte_off..byte_off + 4])
                            .read_u32::<BigEndian>()
                            .unwrap_or(0) as usize;
                        if len > 1 && byte_off + 4 + len <= existing.len() {
                            // Store complete [compression_byte + payload] slice verbatim
                            slots[idx] = Some((ts, existing[byte_off + 4..byte_off + 4 + len].to_vec()));
                        }
                    }
                }
            }
        }
    }

    let lx = cx.rem_euclid(32) as usize;
    let lz = cz.rem_euclid(32) as usize;
    let target_idx = lx + lz * 32;
    let mut target_body = Vec::with_capacity(1 + zlib_payload.len());
    target_body.push(2u8); // Zlib
    target_body.extend_from_slice(&zlib_payload);
    let now_ts = chrono::Utc::now().timestamp().max(0) as u32;
    slots[target_idx] = Some((now_ts, target_body));

    // Repack contiguous 4KB sectors starting at sector 2
    let mut header = vec![0u8; HEADER_BYTES];
    let mut body = Vec::new();
    let mut next_sector: usize = 2;

    for (idx, slot) in slots.into_iter().enumerate() {
        let Some((ts, payload_with_comp)) = slot else {
            continue;
        };
        let chunk_len = payload_with_comp.len() as u32;
        let total_chunk_bytes = 4 + payload_with_comp.len();
        let sectors_needed = total_chunk_bytes.div_ceil(SECTOR_BYTES);
        if sectors_needed == 0 || sectors_needed > 255 {
            return Err(BedrockError::InvalidFormat(format!(
                "chunk slot {idx} exceeds max 255 sectors"
            )));
        }

        let loc_off = idx * 4;
        header[loc_off] = ((next_sector >> 16) & 0xff) as u8;
        header[loc_off + 1] = ((next_sector >> 8) & 0xff) as u8;
        header[loc_off + 2] = (next_sector & 0xff) as u8;
        header[loc_off + 3] = sectors_needed as u8;

        (&mut header[SECTOR_BYTES + loc_off..SECTOR_BYTES + loc_off + 4])
            .write_u32::<BigEndian>(ts)?;

        body.write_u32::<BigEndian>(chunk_len)?;
        body.extend_from_slice(&payload_with_comp);
        let pad = sectors_needed * SECTOR_BYTES - total_chunk_bytes;
        if pad > 0 {
            body.resize(body.len() + pad, 0);
        }
        next_sector += sectors_needed;
    }

    let tmp_path = path.with_extension("mca.tmp");
    {
        let mut out = std::fs::File::create(&tmp_path)?;
        out.write_all(&header)?;
        out.write_all(&body)?;
        out.sync_all()?;
    }
    std::fs::rename(&tmp_path, &path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nbt::NbtValue;
    use std::collections::BTreeMap;

    #[test]
    fn anvil_mca_read_edit_write_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("oc_anvil_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(tmp.join("region")).unwrap();

        let doc = NbtDocument {
            format: NbtFormat::JavaRawBigEndian,
            root_name: String::new(),
            root: BTreeMap::from([
                ("DataVersion".into(), NbtValue::Int(3953)),
                ("xPos".into(), NbtValue::Int(35)),
                ("zPos".into(), NbtValue::Int(-2)),
                ("Status".into(), NbtValue::String("minecraft:full".into())),
            ]),
        };

        write_anvil_chunk(&tmp, AnvilDimension::Overworld, 35, -2, false, &doc).unwrap();
        let populated = list_all_populated_java_chunks(&tmp, AnvilDimension::Overworld, false);
        assert!(populated.contains(&(35, -2)));

        let mut loaded = read_anvil_chunk(&tmp, AnvilDimension::Overworld, 35, -2, false).unwrap();
        assert_eq!(loaded.root.get("DataVersion"), Some(&NbtValue::Int(3953)));
        loaded.root.insert("Status".into(), NbtValue::String("edited".into()));
        write_anvil_chunk(&tmp, AnvilDimension::Overworld, 35, -2, false, &loaded).unwrap();

        let reloaded = read_anvil_chunk(&tmp, AnvilDimension::Overworld, 35, -2, false).unwrap();
        assert_eq!(reloaded.root.get("Status"), Some(&NbtValue::String("edited".into())));
        assert!(tmp.join("region/r.1.-1.mca.bak").is_file());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
