//! Pure-Rust Mojang Minecraft: Bedrock Edition LevelDB (`db/`) reader & WAL writer.
//!
//! Implements:
//! - LevelDB log/WAL record framing (`32768`-byte blocks, `FULL`/`FIRST`/`MIDDLE`/`LAST`, masked CRC32C)
//! - `CURRENT` + `MANIFEST-*` `VersionEdit` replay to resolve active `.ldb`/`.sst` files and `log_number`
//! - LevelDB SSTable reader supporting uncompressed (`0`), Snappy (`1`), Zlib (`2`), and Mojang ZlibRaw (`4`)
//! - Atomic WAL `WriteBatch` append (`put_and_persist`) with one-time `.bak` safety backup
//! - Mojang Bedrock chunk & named NBT key classifiers (`~local_player`, `player_server_*`, `0x31`/`0x32`/`0x33`, etc.).

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use flate2::read::{DeflateDecoder, ZlibDecoder};

use crate::anvil::AnvilDimension;
use crate::{BedrockError, BedrockResult};

const WAL_BLOCK_SIZE: usize = 32768;
const SST_MAGIC: u64 = 0xdb4775248b80fb57;
const SST_FOOTER_LEN: usize = 48;

const CRC32C_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut crc = i as u32;
        let mut j = 0;
        while j < 8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0x82f63b78;
            } else {
                crc >>= 1;
            }
            j += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};

pub fn crc32c_extend(init: u32, data: &[u8]) -> u32 {
    let mut crc = !init;
    for &b in data {
        crc = (crc >> 8) ^ CRC32C_TABLE[((crc as u8) ^ b) as usize];
    }
    !crc
}

pub fn mask_crc32c(crc: u32) -> u32 {
    ((crc >> 15) | (crc << 17)).wrapping_add(0xa282ead8)
}

#[derive(Debug, Clone)]
pub struct BedrockLevelDb {
    pub db_dir: PathBuf,
    entries: BTreeMap<Vec<u8>, Vec<u8>>,
    active_log_path: PathBuf,
    max_seq: u64,
    backed_up_logs: BTreeSet<PathBuf>,
}

impl BedrockLevelDb {
    pub fn open(db_dir: &Path) -> BedrockResult<Self> {
        if !db_dir.is_dir() {
            return Err(BedrockError::NotFound(format!(
                "Bedrock LevelDB directory {} not found",
                db_dir.display()
            )));
        }

        let (live_tables, log_number, manifest_seq) = load_manifest_state(db_dir)?;

        // Map of user_key -> (seq_num, Option<value>) where None is a tombstone
        let mut latest: BTreeMap<Vec<u8>, (u64, Option<Vec<u8>>)> = BTreeMap::new();
        let mut max_seq = manifest_seq;

        let sst_files = resolve_sst_files(db_dir, live_tables.as_ref());
        for sst_path in sst_files {
            if let Ok(raw) = std::fs::read(&sst_path) {
                if let Ok(items) = read_sstable(&raw) {
                    for (key, seq, val) in items {
                        max_seq = max_seq.max(seq);
                        match latest.get(&key) {
                            Some((prev_seq, _)) if *prev_seq >= seq => {}
                            _ => {
                                latest.insert(key, (seq, val));
                            }
                        }
                    }
                }
            }
        }

        // Collect all `.log` files sorted numerically; replay logs >= log_number
        let logs = list_numbered_files(db_dir, "log");
        let min_log = log_number.unwrap_or(0);
        for (num, path) in &logs {
            if *num < min_log {
                continue;
            }
            if let Ok(raw) = std::fs::read(path) {
                if let Ok(records) = read_log_records(&raw) {
                    for rec in records {
                        replay_write_batch(&rec, &mut latest, &mut max_seq);
                    }
                }
            }
        }

        let entries = latest
            .into_iter()
            .filter_map(|(k, (_, v))| v.map(|bytes| (k, bytes)))
            .collect();

        let active_log_path = logs
            .iter()
            .rev()
            .find(|(num, _)| *num >= min_log)
            .or_else(|| logs.last())
            .map(|(_, p)| p.clone())
            .unwrap_or_else(|| {
                let n = log_number.unwrap_or(1);
                db_dir.join(format!("{n:06}.log"))
            });

        Ok(Self {
            db_dir: db_dir.to_path_buf(),
            entries,
            active_log_path,
            max_seq,
            backed_up_logs: BTreeSet::new(),
        })
    }

    pub fn get(&self, key: &[u8]) -> Option<&[u8]> {
        self.entries.get(key).map(Vec::as_slice)
    }

    pub fn keys(&self) -> impl Iterator<Item = &[u8]> {
        self.entries.keys().map(Vec::as_slice)
    }

    pub fn put_and_persist(&mut self, key: Vec<u8>, value: Vec<u8>) -> BedrockResult<()> {
        if self.active_log_path.is_file() && !self.backed_up_logs.contains(&self.active_log_path) {
            let bak = self.active_log_path.with_file_name(format!(
                "{}.bak",
                self.active_log_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("db.log")
            ));
            if !bak.exists() {
                let _ = std::fs::copy(&self.active_log_path, &bak);
            }
            self.backed_up_logs.insert(self.active_log_path.clone());
        }

        let next_seq = self.max_seq + 1;
        let mut batch = Vec::with_capacity(12 + 1 + 10 + key.len() + value.len());
        batch.write_u64::<LittleEndian>(next_seq)?;
        batch.write_u32::<LittleEndian>(1)?; // 1 record
        batch.push(0x01); // kTypeValue
        write_varint_slice(&mut batch, &key);
        write_varint_slice(&mut batch, &value);

        append_log_record(&self.active_log_path, &batch)?;
        self.max_seq = next_seq;
        self.entries.insert(key, value);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BedrockNamedDbKey {
    pub key: Vec<u8>,
    pub label: String,
    pub is_player: bool,
    pub multi_compound: bool,
}

pub fn list_named_db_keys(db: &BedrockLevelDb) -> Vec<BedrockNamedDbKey> {
    let mut out = Vec::new();
    for raw_key in db.keys() {
        if classify_bedrock_chunk_key(raw_key).is_some() {
            continue;
        }
        if raw_key.starts_with(b"digp") || raw_key.starts_with(b"actorprefix") {
            let Ok(text) = std::str::from_utf8(raw_key) else {
                continue;
            };
            if text.starts_with("actorprefix") {
                if let Some(val) = db.get(raw_key) {
                    if val.first() == Some(&10) {
                        out.push(BedrockNamedDbKey {
                            key: raw_key.to_vec(),
                            label: text.to_string(),
                            is_player: false,
                            multi_compound: false,
                        });
                    }
                }
            }
            continue;
        }
        let Ok(name) = std::str::from_utf8(raw_key) else {
            continue;
        };
        if !name.chars().all(|c| c.is_ascii_graphic() || c == ' ') || name.is_empty() {
            continue;
        }
        let Some(val) = db.get(raw_key) else {
            continue;
        };
        if val.first() != Some(&10) {
            continue;
        }
        let is_player = name == "~local_player" || name.starts_with("player_server_") || name.starts_with("player_");
        out.push(BedrockNamedDbKey {
            key: raw_key.to_vec(),
            label: name.to_string(),
            is_player,
            multi_compound: false,
        });
    }
    out.sort_by(|a, b| b.is_player.cmp(&a.is_player).then_with(|| a.label.cmp(&b.label)));
    out
}

/// Parses Bedrock chunk NBT keys:
/// - Overworld (9 bytes): `(cx: i32 LE, cz: i32 LE, tag: u8)`
/// - Nether/End (13 bytes): `(cx: i32 LE, cz: i32 LE, dim: i32 LE, tag: u8)`
/// Relevant NBT tags: `0x31` (49 BlockEntities), `0x32` (50 LegacyEntities), `0x33` (51 PendingTicks).
pub fn classify_bedrock_chunk_key(key: &[u8]) -> Option<(AnvilDimension, i32, i32, u8)> {
    match key.len() {
        9 => {
            let tag = key[8];
            if !matches!(tag, 0x31 | 0x32 | 0x33) {
                return None;
            }
            let cx = (&key[0..4]).read_i32::<LittleEndian>().ok()?;
            let cz = (&key[4..8]).read_i32::<LittleEndian>().ok()?;
            Some((AnvilDimension::Overworld, cx, cz, tag))
        }
        13 => {
            let tag = key[12];
            if !matches!(tag, 0x31 | 0x32 | 0x33) {
                return None;
            }
            let cx = (&key[0..4]).read_i32::<LittleEndian>().ok()?;
            let cz = (&key[4..8]).read_i32::<LittleEndian>().ok()?;
            let dim_id = (&key[8..12]).read_i32::<LittleEndian>().ok()?;
            let dim = match dim_id {
                1 => AnvilDimension::Nether,
                2 => AnvilDimension::End,
                _ => return None,
            };
            Some((dim, cx, cz, tag))
        }
        _ => None,
    }
}

pub fn encode_bedrock_chunk_key(dim: AnvilDimension, cx: i32, cz: i32, tag: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(13);
    let _ = out.write_i32::<LittleEndian>(cx);
    let _ = out.write_i32::<LittleEndian>(cz);
    if let Some(dim_id) = dim.bedrock_dim_id() {
        let _ = out.write_i32::<LittleEndian>(dim_id);
    }
    out.push(tag);
    out
}

pub fn list_populated_bedrock_chunks(
    db: &BedrockLevelDb,
    dim: AnvilDimension,
) -> BTreeSet<(i32, i32)> {
    let mut set = BTreeSet::new();
    for raw_key in db.keys() {
        // Also notice chunk Presence via tag 0x2c (Version) / 0x2f (SubChunkPrefix) / 0x31 / 0x32!
        if let Some((k_dim, cx, cz, _)) = classify_bedrock_chunk_key(raw_key) {
            if k_dim == dim {
                set.insert((cx, cz));
            }
        } else if let Some((k_dim, cx, cz)) = classify_any_bedrock_chunk_presence(raw_key) {
            if k_dim == dim {
                set.insert((cx, cz));
            }
        }
    }
    set
}

fn classify_any_bedrock_chunk_presence(key: &[u8]) -> Option<(AnvilDimension, i32, i32)> {
    if key.len() == 9 && matches!(key[8], 0x2c | 0x76 | 0x2d | 0x2f) {
        let cx = (&key[0..4]).read_i32::<LittleEndian>().ok()?;
        let cz = (&key[4..8]).read_i32::<LittleEndian>().ok()?;
        return Some((AnvilDimension::Overworld, cx, cz));
    }
    if key.len() == 13 && matches!(key[12], 0x2c | 0x76 | 0x2d | 0x2f) {
        let cx = (&key[0..4]).read_i32::<LittleEndian>().ok()?;
        let cz = (&key[4..8]).read_i32::<LittleEndian>().ok()?;
        let dim = match (&key[8..12]).read_i32::<LittleEndian>().ok()? {
            1 => AnvilDimension::Nether,
            2 => AnvilDimension::End,
            _ => return None,
        };
        return Some((dim, cx, cz));
    }
    None
}

fn load_manifest_state(db_dir: &Path) -> BedrockResult<(Option<BTreeSet<u64>>, Option<u64>, u64)> {
    let current_path = db_dir.join("CURRENT");
    let manifest_name = if current_path.is_file() {
        std::fs::read_to_string(&current_path)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    } else {
        None
    };

    let manifest_path = manifest_name
        .map(|n| db_dir.join(n))
        .filter(|p| p.is_file());

    let Some(mpath) = manifest_path else {
        return Ok((None, None, 0));
    };

    let bytes = std::fs::read(&mpath)?;
    let records = read_log_records(&bytes)?;
    let mut live_files: BTreeSet<u64> = BTreeSet::new();
    let mut log_number: Option<u64> = None;
    let mut last_seq: u64 = 0;

    for rec in records {
        let mut pos = 0usize;
        while pos < rec.len() {
            let Some((tag, p1)) = read_varint32(&rec, pos) else {
                break;
            };
            pos = p1;
            match tag {
                1 => {
                    let Some((_, p2)) = read_varint_slice(&rec, pos) else { break };
                    pos = p2;
                }
                2 => {
                    let Some((v, p2)) = read_varint64(&rec, pos) else { break };
                    log_number = Some(v);
                    pos = p2;
                }
                3 | 9 => {
                    let Some((_, p2)) = read_varint64(&rec, pos) else { break };
                    pos = p2;
                }
                4 => {
                    let Some((v, p2)) = read_varint64(&rec, pos) else { break };
                    last_seq = v;
                    pos = p2;
                }
                5 => {
                    let Some((_, p2)) = read_varint32(&rec, pos) else { break };
                    let Some((_, p3)) = read_varint_slice(&rec, p2) else { break };
                    pos = p3;
                }
                6 => {
                    let Some((_, p2)) = read_varint32(&rec, pos) else { break };
                    let Some((fnum, p3)) = read_varint64(&rec, p2) else { break };
                    live_files.remove(&fnum);
                    pos = p3;
                }
                7 => {
                    let Some((_, p2)) = read_varint32(&rec, pos) else { break };
                    let Some((fnum, p3)) = read_varint64(&rec, p2) else { break };
                    let Some((_, p4)) = read_varint64(&rec, p3) else { break };
                    let Some((_, p5)) = read_varint_slice(&rec, p4) else { break };
                    let Some((_, p6)) = read_varint_slice(&rec, p5) else { break };
                    live_files.insert(fnum);
                    pos = p6;
                }
                _ => break,
            }
        }
    }

    Ok((Some(live_files), log_number, last_seq))
}

fn resolve_sst_files(db_dir: &Path, live_nums: Option<&BTreeSet<u64>>) -> Vec<PathBuf> {
    if let Some(nums) = live_nums {
        let mut out = Vec::new();
        for &n in nums {
            let ldb = db_dir.join(format!("{n:06}.ldb"));
            let sst = db_dir.join(format!("{n:06}.sst"));
            if ldb.is_file() {
                out.push(ldb);
            } else if sst.is_file() {
                out.push(sst);
            }
        }
        if !out.is_empty() {
            return out;
        }
    }
    let mut all = list_numbered_files(db_dir, "ldb");
    all.extend(list_numbered_files(db_dir, "sst"));
    all.sort_by_key(|(n, _)| *n);
    all.into_iter().map(|(_, p)| p).collect()
}

fn list_numbered_files(dir: &Path, ext: &str) -> Vec<(u64, PathBuf)> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in rd.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        if p.extension().and_then(|s| s.to_str()) == Some(ext) {
            if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                if let Ok(num) = stem.parse::<u64>() {
                    out.push((num, p));
                }
            }
        }
    }
    out.sort_by_key(|(n, _)| *n);
    out
}

fn read_log_records(data: &[u8]) -> BedrockResult<Vec<Vec<u8>>> {
    let mut out = Vec::new();
    let mut current: Vec<u8> = Vec::new();
    let mut pos = 0usize;

    while pos < data.len() {
        let in_block = pos % WAL_BLOCK_SIZE;
        let rem_block = WAL_BLOCK_SIZE - in_block;
        if rem_block < 7 {
            pos += rem_block;
            continue;
        }
        if pos + 7 > data.len() {
            break;
        }
        let len = u16::from_le_bytes([data[pos + 4], data[pos + 5]]) as usize;
        let rec_type = data[pos + 6];
        if rec_type == 0 {
            // Padding or preallocated zeros
            pos += rem_block;
            continue;
        }
        if pos + 7 + len > data.len() {
            break;
        }
        let payload = &data[pos + 7..pos + 7 + len];
        pos += 7 + len;

        match rec_type {
            1 => {
                // FULL
                current.clear();
                out.push(payload.to_vec());
            }
            2 => {
                // FIRST
                current.clear();
                current.extend_from_slice(payload);
            }
            3 => {
                // MIDDLE
                current.extend_from_slice(payload);
            }
            4 => {
                // LAST
                current.extend_from_slice(payload);
                out.push(std::mem::take(&mut current));
            }
            _ => break,
        }
    }

    Ok(out)
}

fn append_log_record(log_path: &Path, payload: &[u8]) -> BedrockResult<()> {
    let existing_len = std::fs::metadata(log_path).map(|m| m.len() as usize).unwrap_or(0);
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)?;

    let mut in_block = existing_len % WAL_BLOCK_SIZE;
    let mut offset = 0usize;
    let mut first = true;

    while offset < payload.len() || first {
        let avail = WAL_BLOCK_SIZE - in_block;
        if avail < 7 {
            file.write_all(&vec![0u8; avail])?;
            in_block = 0;
        }
        let avail = WAL_BLOCK_SIZE - in_block;
        let max_frag = avail - 7;
        let frag_len = (payload.len() - offset).min(max_frag);
        let is_last = offset + frag_len == payload.len();
        let rec_type: u8 = match (first, is_last) {
            (true, true) => 1,
            (true, false) => 2,
            (false, false) => 3,
            (false, true) => 4,
        };
        let frag = &payload[offset..offset + frag_len];
        let mut crc = crc32c_extend(0, &[rec_type]);
        crc = crc32c_extend(crc, frag);
        let masked = mask_crc32c(crc);

        file.write_u32::<LittleEndian>(masked)?;
        file.write_u16::<LittleEndian>(frag_len as u16)?;
        file.write_u8(rec_type)?;
        file.write_all(frag)?;

        offset += frag_len;
        in_block = (in_block + 7 + frag_len) % WAL_BLOCK_SIZE;
        first = false;
        if is_last {
            break;
        }
    }
    file.flush()?;
    Ok(())
}

fn replay_write_batch(
    batch: &[u8],
    latest: &mut BTreeMap<Vec<u8>, (u64, Option<Vec<u8>>)>,
    max_seq: &mut u64,
) {
    if batch.len() < 12 {
        return;
    }
    let mut cur = std::io::Cursor::new(batch);
    let Ok(base_seq) = cur.read_u64::<LittleEndian>() else {
        return;
    };
    let Ok(count) = cur.read_u32::<LittleEndian>() else {
        return;
    };
    let mut pos = 12usize;
    for i in 0..count {
        if pos >= batch.len() {
            break;
        }
        let kind = batch[pos];
        pos += 1;
        let seq = base_seq + u64::from(i);
        *max_seq = (*max_seq).max(seq);

        let Some((key, p1)) = read_varint_slice(batch, pos) else {
            break;
        };
        pos = p1;
        let val = match kind {
            0x01 => {
                let Some((v, p2)) = read_varint_slice(batch, pos) else {
                    break;
                };
                pos = p2;
                Some(v.to_vec())
            }
            0x00 => None,
            _ => break,
        };

        let key_vec = key.to_vec();
        match latest.get(&key_vec) {
            Some((prev_seq, _)) if *prev_seq >= seq => {}
            _ => {
                latest.insert(key_vec, (seq, val));
            }
        }
    }
}

type SstableEntry = (Vec<u8>, u64, Option<Vec<u8>>);

fn read_sstable(raw: &[u8]) -> BedrockResult<Vec<SstableEntry>> {
    if raw.len() < SST_FOOTER_LEN {
        return Err(BedrockError::InvalidFormat("SSTable shorter than 48-byte footer".into()));
    }
    let footer = &raw[raw.len() - SST_FOOTER_LEN..];
    let magic = (&footer[40..48]).read_u64::<LittleEndian>()?;
    if magic != SST_MAGIC {
        return Err(BedrockError::InvalidFormat("invalid LevelDB SSTable magic".into()));
    }
    let (_, p1) = read_block_handle(footer, 0)
        .ok_or_else(|| BedrockError::InvalidFormat("bad metaindex handle".into()))?;
    let (index_handle, _) = read_block_handle(footer, p1)
        .ok_or_else(|| BedrockError::InvalidFormat("bad index handle".into()))?;

    let index_bytes = read_and_decode_block(raw, index_handle)?;
    let index_entries = parse_block_entries(&index_bytes)?;

    let mut out = Vec::new();
    for (_sep_key, handle_bytes) in index_entries {
        let Some((data_handle, _)) = read_block_handle(&handle_bytes, 0) else {
            continue;
        };
        let Ok(block_bytes) = read_and_decode_block(raw, data_handle) else {
            continue;
        };
        let Ok(kv_list) = parse_block_entries(&block_bytes) else {
            continue;
        };
        for (internal_key, val) in kv_list {
            if internal_key.len() < 8 {
                continue;
            }
            let split = internal_key.len() - 8;
            let user_key = internal_key[..split].to_vec();
            let trailer = (&internal_key[split..]).read_u64::<LittleEndian>().unwrap_or(0);
            let value_type = (trailer & 0xff) as u8;
            let seq = trailer >> 8;
            match value_type {
                0x01 => out.push((user_key, seq, Some(val))),
                0x00 => out.push((user_key, seq, None)),
                _ => {}
            }
        }
    }
    Ok(out)
}

fn read_block_handle(buf: &[u8], pos: usize) -> Option<((usize, usize), usize)> {
    let (offset, p1) = read_varint64(buf, pos)?;
    let (size, p2) = read_varint64(buf, p1)?;
    Some(((offset as usize, size as usize), p2))
}

fn read_and_decode_block(raw: &[u8], (offset, size): (usize, usize)) -> BedrockResult<Vec<u8>> {
    if offset.saturating_add(size).saturating_add(5) > raw.len() {
        return Err(BedrockError::InvalidFormat("SSTable block out of bounds".into()));
    }
    let slice = &raw[offset..offset + size];
    let comp_type = raw[offset + size];
    match comp_type {
        0 => Ok(slice.to_vec()),
        1 => snappy_decompress(slice),
        2 => {
            let mut dec = ZlibDecoder::new(slice);
            let mut out = Vec::new();
            dec.read_to_end(&mut out)
                .map_err(|e| BedrockError::InvalidFormat(format!("SST zlib block failed: {e}")))?;
            Ok(out)
        }
        4 => {
            // Mojang Bedrock uses raw RFC-1951 deflate without zlib header!
            let mut dec = DeflateDecoder::new(slice);
            let mut out = Vec::new();
            dec.read_to_end(&mut out).map_err(|e| {
                BedrockError::InvalidFormat(format!("SST ZlibRaw block failed: {e}"))
            })?;
            Ok(out)
        }
        other => Err(BedrockError::InvalidFormat(format!(
            "unsupported LevelDB SSTable compression {other}"
        ))),
    }
}

fn parse_block_entries(block: &[u8]) -> BedrockResult<Vec<(Vec<u8>, Vec<u8>)>> {
    if block.len() < 4 {
        return Ok(Vec::new());
    }
    let num_restarts = (&block[block.len() - 4..]).read_u32::<LittleEndian>()? as usize;
    let footer_bytes = 4 + num_restarts.saturating_mul(4);
    if footer_bytes > block.len() {
        return Err(BedrockError::InvalidFormat("SSTable block restarts exceed block size".into()));
    }
    let limit = block.len() - footer_bytes;

    let mut out = Vec::new();
    let mut prev_key: Vec<u8> = Vec::new();
    let mut pos = 0usize;
    while pos < limit {
        let Some((shared, p1)) = read_varint32(block, pos) else { break };
        let Some((non_shared, p2)) = read_varint32(block, p1) else { break };
        let Some((val_len, p3)) = read_varint32(block, p2) else { break };
        let shared = shared as usize;
        let non_shared = non_shared as usize;
        let val_len = val_len as usize;
        if shared > prev_key.len() || p3 + non_shared + val_len > limit {
            break;
        }
        let mut key = Vec::with_capacity(shared + non_shared);
        key.extend_from_slice(&prev_key[..shared]);
        key.extend_from_slice(&block[p3..p3 + non_shared]);
        let val = block[p3 + non_shared..p3 + non_shared + val_len].to_vec();
        prev_key = key.clone();
        out.push((key, val));
        pos = p3 + non_shared + val_len;
    }
    Ok(out)
}

pub fn snappy_decompress(src: &[u8]) -> BedrockResult<Vec<u8>> {
    let (uncomp_len, mut pos) = read_varint32(src, 0)
        .ok_or_else(|| BedrockError::InvalidFormat("truncated snappy header".into()))?;
    let mut out = Vec::with_capacity((uncomp_len as usize).min(16 * 1024 * 1024));

    while pos < src.len() {
        let tag = src[pos];
        pos += 1;
        match tag & 0x03 {
            0 => {
                let len_bits = (tag >> 2) as usize;
                let lit_len = if len_bits < 60 {
                    len_bits + 1
                } else {
                    let extra = len_bits - 59;
                    if pos + extra > src.len() {
                        return Err(BedrockError::InvalidFormat("truncated snappy literal len".into()));
                    }
                    let mut n = 0usize;
                    for i in 0..extra {
                        n |= (src[pos + i] as usize) << (8 * i);
                    }
                    pos += extra;
                    n + 1
                };
                if pos + lit_len > src.len() {
                    return Err(BedrockError::InvalidFormat("truncated snappy literal".into()));
                }
                out.extend_from_slice(&src[pos..pos + lit_len]);
                pos += lit_len;
            }
            1 => {
                if pos >= src.len() {
                    return Err(BedrockError::InvalidFormat("truncated snappy copy1".into()));
                }
                let copy_len = 4 + (((tag >> 2) & 0x07) as usize);
                let offset = (((tag as usize) & 0xe0) << 3) | (src[pos] as usize);
                pos += 1;
                snappy_copy(&mut out, offset, copy_len)?;
            }
            2 => {
                if pos + 2 > src.len() {
                    return Err(BedrockError::InvalidFormat("truncated snappy copy2".into()));
                }
                let copy_len = ((tag >> 2) as usize) + 1;
                let offset = u16::from_le_bytes([src[pos], src[pos + 1]]) as usize;
                pos += 2;
                snappy_copy(&mut out, offset, copy_len)?;
            }
            3 => {
                if pos + 4 > src.len() {
                    return Err(BedrockError::InvalidFormat("truncated snappy copy4".into()));
                }
                let copy_len = ((tag >> 2) as usize) + 1;
                let offset =
                    u32::from_le_bytes([src[pos], src[pos + 1], src[pos + 2], src[pos + 3]])
                        as usize;
                pos += 4;
                snappy_copy(&mut out, offset, copy_len)?;
            }
            _ => unreachable!(),
        }
    }
    Ok(out)
}

fn snappy_copy(out: &mut Vec<u8>, offset: usize, len: usize) -> BedrockResult<()> {
    if offset == 0 || offset > out.len() {
        return Err(BedrockError::InvalidFormat("invalid snappy backreference offset".into()));
    }
    for _ in 0..len {
        let b = out[out.len() - offset];
        out.push(b);
    }
    Ok(())
}

fn read_varint32(buf: &[u8], mut pos: usize) -> Option<(u32, usize)> {
    let mut res = 0u32;
    let mut shift = 0u32;
    while pos < buf.len() && shift < 35 {
        let b = buf[pos];
        pos += 1;
        res |= u32::from(b & 0x7f) << shift;
        if b < 0x80 {
            return Some((res, pos));
        }
        shift += 7;
    }
    None
}

fn read_varint64(buf: &[u8], mut pos: usize) -> Option<(u64, usize)> {
    let mut res = 0u64;
    let mut shift = 0u32;
    while pos < buf.len() && shift < 70 {
        let b = buf[pos];
        pos += 1;
        res |= u64::from(b & 0x7f) << shift;
        if b < 0x80 {
            return Some((res, pos));
        }
        shift += 7;
    }
    None
}

fn read_varint_slice(buf: &[u8], pos: usize) -> Option<(&[u8], usize)> {
    let (len, p1) = read_varint32(buf, pos)?;
    let len = len as usize;
    if p1 + len > buf.len() {
        return None;
    }
    Some((&buf[p1..p1 + len], p1 + len))
}

fn write_varint32(out: &mut Vec<u8>, mut v: u32) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

#[cfg(test)]
fn write_varint64(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn write_varint_slice(out: &mut Vec<u8>, slice: &[u8]) {
    write_varint32(out, slice.len() as u32);
    out.extend_from_slice(slice);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nbt::{NbtDocument, NbtFormat, NbtValue, serialize_multi_compound_le};
    use flate2::Compression;
    use flate2::write::DeflateEncoder;

    fn build_zlibraw_sstable(entries: Vec<(&[u8], u64, &[u8])>) -> Vec<u8> {
        // Build single data block
        let mut block = Vec::new();
        for (user_key, seq, val) in &entries {
            let mut ikey = user_key.to_vec();
            ikey.write_u64::<LittleEndian>((seq << 8) | 1).unwrap();
            write_varint32(&mut block, 0);
            write_varint32(&mut block, ikey.len() as u32);
            write_varint32(&mut block, val.len() as u32);
            block.extend_from_slice(&ikey);
            block.extend_from_slice(val);
        }
        block.write_u32::<LittleEndian>(0).unwrap(); // offset 0
        block.write_u32::<LittleEndian>(1).unwrap(); // 1 restart

        let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&block).unwrap();
        let comp_data = enc.finish().unwrap();
        let data_size = comp_data.len() as u64;

        let mut sst = Vec::new();
        sst.extend_from_slice(&comp_data);
        sst.push(4); // ZlibRaw!
        sst.write_u32::<LittleEndian>(0).unwrap();

        // Index block pointing last internal key to (0, data_size)
        let last_user_key = entries.last().unwrap().0;
        let mut last_ikey = last_user_key.to_vec();
        last_ikey.write_u64::<LittleEndian>((entries.last().unwrap().1 << 8) | 1).unwrap();
        let mut handle_val = Vec::new();
        write_varint64(&mut handle_val, 0);
        write_varint64(&mut handle_val, data_size);

        let mut idx_block = Vec::new();
        write_varint32(&mut idx_block, 0);
        write_varint32(&mut idx_block, last_ikey.len() as u32);
        write_varint32(&mut idx_block, handle_val.len() as u32);
        idx_block.extend_from_slice(&last_ikey);
        idx_block.extend_from_slice(&handle_val);
        idx_block.write_u32::<LittleEndian>(0).unwrap();
        idx_block.write_u32::<LittleEndian>(1).unwrap();

        let idx_off = sst.len() as u64;
        let idx_size = idx_block.len() as u64;
        sst.extend_from_slice(&idx_block);
        sst.push(0); // Uncompressed
        sst.write_u32::<LittleEndian>(0).unwrap();

        // 48-byte footer
        let mut footer = vec![0u8; 40];
        let mut fh = Vec::new();
        write_varint64(&mut fh, 0);
        write_varint64(&mut fh, 0);
        write_varint64(&mut fh, idx_off);
        write_varint64(&mut fh, idx_size);
        footer[..fh.len()].copy_from_slice(&fh);
        sst.extend_from_slice(&footer);
        sst.write_u64::<LittleEndian>(SST_MAGIC).unwrap();
        sst
    }

    #[test]
    fn bedrock_leveldb_reads_zlibraw_sstable_and_persists_wal_edits() {
        let tmp = std::env::temp_dir().join(format!("oc_bdb_{}", uuid::Uuid::new_v4()));
        let db_dir = tmp.join("db");
        std::fs::create_dir_all(&db_dir).unwrap();

        let player_doc = NbtDocument {
            format: NbtFormat::BedrockRawLittleEndian,
            root_name: String::new(),
            root: BTreeMap::from([("PlayerLevel".into(), NbtValue::Int(17))]),
        };
        let player_bytes = player_doc.serialize().unwrap();
        let chunk_be = serialize_multi_compound_le(&[BTreeMap::from([
            ("id".into(), NbtValue::String("Chest".into())),
            ("x".into(), NbtValue::Int(4)),
        ])])
        .unwrap();
        let chunk_key = encode_bedrock_chunk_key(AnvilDimension::Overworld, 0, 0, 0x31);

        let sst = build_zlibraw_sstable(vec![
            (&chunk_key, 1, &chunk_be),
            (b"~local_player", 2, &player_bytes),
        ]);
        std::fs::write(db_dir.join("000001.ldb"), sst).unwrap();

        // MANIFEST-000002 referencing file 1 and log 3
        let mut edit = Vec::new();
        edit.push(2);
        write_varint64(&mut edit, 3); // log_number = 3
        edit.push(4);
        write_varint64(&mut edit, 2); // last_seq = 2
        edit.push(7); // new_file
        write_varint32(&mut edit, 0);
        write_varint64(&mut edit, 1);
        write_varint64(&mut edit, 100);
        write_varint_slice(&mut edit, b"a");
        write_varint_slice(&mut edit, b"z");
        let manifest_path = db_dir.join("MANIFEST-000002");
        append_log_record(&manifest_path, &edit).unwrap();
        std::fs::write(db_dir.join("CURRENT"), "MANIFEST-000002\n").unwrap();
        std::fs::write(db_dir.join("000003.log"), &[]).unwrap();

        let mut db = BedrockLevelDb::open(&db_dir).unwrap();
        let loaded_player = NbtDocument::parse_auto(db.get(b"~local_player").unwrap()).unwrap();
        assert_eq!(loaded_player.player_xp_level(), Some(17));
        assert!(list_populated_bedrock_chunks(&db, AnvilDimension::Overworld).contains(&(0, 0)));

        // Persist updated player level to WAL
        let mut updated = loaded_player.clone();
        updated.set_player_xp_level(99);
        db.put_and_persist(b"~local_player".to_vec(), updated.serialize().unwrap())
            .unwrap();

        let reopened = BedrockLevelDb::open(&db_dir).unwrap();
        let check = NbtDocument::parse_auto(reopened.get(b"~local_player").unwrap()).unwrap();
        assert_eq!(check.player_xp_level(), Some(99));
        assert!(db_dir.join("000003.log.bak").is_file());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
