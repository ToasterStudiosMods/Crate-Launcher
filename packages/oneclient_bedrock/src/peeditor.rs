//! Pure-Rust PE32/PE32+ binary editor, legacy Xbox auth public key patcher,
//! and BedrockLauncher `gamelaunchhelper.dll` backup/swap/restore engine.
//!
//! Mirrors:
//! - `LeviLauncher/internal/peeditor/{importpatch.go, rebuild.go, subsystem.go}`
//! - `LeviLauncher/internal/uwp/auth_key.go`
//! - `BedrockLauncher/Handlers/GdkLaunchHelperDeployment.cs`

use std::path::Path;

use byteorder::{ByteOrder, LittleEndian};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{BedrockError, BedrockResult};

pub const IMAGE_FILE_MACHINE_I386: u16 = 0x014c;
pub const IMAGE_FILE_MACHINE_AMD64: u16 = 0x8664;
pub const IMAGE_FILE_MACHINE_ARM64: u16 = 0xaa64;

pub const PE32_MAGIC: u16 = 0x010b;
pub const PE32PLUS_MAGIC: u16 = 0x020b;

pub const IMAGE_SUBSYSTEM_WINDOWS_GUI: u16 = 2;
pub const IMAGE_SUBSYSTEM_WINDOWS_CUI: u16 = 3;

const IMAGE_SCN_CNT_INITIALIZED_DATA: u32 = 0x0000_0040;
const IMAGE_SCN_MEM_READ: u32 = 0x4000_0000;
const IMAGE_SCN_MEM_WRITE: u32 = 0x8000_0000;

/// Legacy Xbox Live auth public key embedded in older UWP Minecraft executables (158 bytes).
const OLD_XBOX_AUTH_KEY: &[u8] = b"MHYwEAYHKoZIzj0CAQYFK4EEACIDYgAE8ELkixyLcwlZryUQcu1TvPOmI2B7vX83ndnWRUaXm74wFfa5f/lwQNTfrLVHa2PmenpGI6JhIMUJaWZrjmMj90NoKNFSNBuKdm8rYiXsfaz3K36x/1U26HpG0ZxK/V1V";
/// Current Xbox Live auth public key (158 bytes, exact same length for in-place binary replacement).
const NEW_XBOX_AUTH_KEY: &[u8] = b"MHYwEAYHKoZIzj0CAQYFK4EEACIDYgAECRXueJeTDqNRRgJi/vlRufByu/2G0i2Ebt6YMar5QX/R0DIIyrJMcUpruK4QveTfJSTp3Shlq4Gk34cD/4GUWwkv0DVuzeuB+tXija7HBxii03NHDbPAD0AKnLr2wdAp";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PeArch {
    X64,
    X86,
    Arm64,
    Unknown(u16),
}

/// Inspects the PE COFF Machine header of a Windows `.exe` / `.dll`.
pub fn inspect_pe_arch(path: &Path) -> BedrockResult<PeArch> {
    let data = std::fs::read(path)?;
    let (_, coff_off) = locate_pe_headers(&data)?;
    let machine = LittleEndian::read_u16(&data[coff_off..coff_off + 2]);
    Ok(match machine {
        IMAGE_FILE_MACHINE_AMD64 => PeArch::X64,
        IMAGE_FILE_MACHINE_I386 => PeArch::X86,
        IMAGE_FILE_MACHINE_ARM64 => PeArch::Arm64,
        other => PeArch::Unknown(other),
    })
}

/// Toggles the PE OptionalHeader Subsystem (`opt + 68`) between GUI (2) and CUI/Console (3),
/// and updates the PE checksum (`opt + 64`). Works for both PE32 and PE32+.
pub fn set_pe_subsystem(path: &Path, enable_console: bool) -> BedrockResult<bool> {
    let mut data = std::fs::read(path)?;
    let (opt_off, _) = locate_pe_headers(&data)?;
    let magic = LittleEndian::read_u16(&data[opt_off..opt_off + 2]);
    if magic != PE32_MAGIC && magic != PE32PLUS_MAGIC {
        return Err(BedrockError::Pe(format!("unsupported PE magic: 0x{magic:04x}")));
    }
    let subsys_off = opt_off + 68;
    if subsys_off + 2 > data.len() {
        return Err(BedrockError::Pe("truncated PE optional header".into()));
    }
    let desired = if enable_console {
        IMAGE_SUBSYSTEM_WINDOWS_CUI
    } else {
        IMAGE_SUBSYSTEM_WINDOWS_GUI
    };
    let current = LittleEndian::read_u16(&data[subsys_off..subsys_off + 2]);
    if current == desired {
        return Ok(false);
    }
    LittleEndian::write_u16(&mut data[subsys_off..subsys_off + 2], desired);
    write_pe_checksum(&mut data, opt_off);
    std::fs::write(path, &data)?;
    Ok(true)
}

#[derive(Debug, Clone)]
struct SectionHeader {
    raw_hdr: [u8; 40],
    vsize: u32,
    vaddr: u32,
    raw_size: u32,
    raw_ptr: u32,
}

/// Idempotently patches a PE32+ (x64) executable's Import Table to import `func_name`
/// from `dll_name` (e.g. `LeviLauncher.dll` / `LeviLauncherEntry`, or `PreLoader.dll`),
/// preserving existing import descriptors, trailing overlay/Authenticode data, and PE checksum.
///
/// Mirrors `LeviLauncher/internal/peeditor/{importpatch.go, rebuild.go}`.
pub fn patch_import_table(
    path: &Path,
    dll_name: &str,
    func_name: &str,
) -> BedrockResult<bool> {
    let data = std::fs::read(path)?;
    let patched = patch_import_table_bytes(&data, dll_name, func_name)?;
    if let Some(new_bytes) = patched {
        std::fs::write(path, new_bytes)?;
        Ok(true)
    } else {
        Ok(false)
    }
}

pub fn patch_import_table_bytes(
    data: &[u8],
    dll_name: &str,
    func_name: &str,
) -> BedrockResult<Option<Vec<u8>>> {
    let (opt_off, coff_off) = locate_pe_headers(data)?;
    let machine = LittleEndian::read_u16(&data[coff_off..coff_off + 2]);
    if machine != IMAGE_FILE_MACHINE_AMD64 {
        return Err(BedrockError::Pe(format!(
            "PE import patching requires x64 (0x8664), found 0x{machine:04x}"
        )));
    }
    let num_sections = LittleEndian::read_u16(&data[coff_off + 2..coff_off + 4]) as usize;
    let opt_size = LittleEndian::read_u16(&data[coff_off + 16..coff_off + 18]) as usize;
    let magic = LittleEndian::read_u16(&data[opt_off..opt_off + 2]);
    if magic != PE32PLUS_MAGIC {
        return Err(BedrockError::Pe("executable is not PE32+ (0x020b)".into()));
    }

    let sec_align = LittleEndian::read_u32(&data[opt_off + 32..opt_off + 36]).max(0x1000);
    let file_align = LittleEndian::read_u32(&data[opt_off + 36..opt_off + 40]).max(0x200);
    let size_of_image = LittleEndian::read_u32(&data[opt_off + 56..opt_off + 60]);
    let old_size_of_headers = LittleEndian::read_u32(&data[opt_off + 60..opt_off + 64]);
    let num_rva = LittleEndian::read_u32(&data[opt_off + 108..opt_off + 112]) as usize;
    let dd_off = opt_off + 112;
    if num_rva < 2 || dd_off + 16 > data.len() {
        return Err(BedrockError::Pe("missing PE DataDirectory[1] (Import)".into()));
    }

    let import_rva = LittleEndian::read_u32(&data[dd_off + 8..dd_off + 12]);
    let sec_table_off = opt_off + opt_size;

    let mut sections = Vec::with_capacity(num_sections);
    for i in 0..num_sections {
        let off = sec_table_off + i * 40;
        if off + 40 > data.len() {
            return Err(BedrockError::Pe("truncated section table".into()));
        }
        let mut raw_hdr = [0u8; 40];
        raw_hdr.copy_from_slice(&data[off..off + 40]);
        sections.push(SectionHeader {
            raw_hdr,
            vsize: LittleEndian::read_u32(&raw_hdr[8..12]),
            vaddr: LittleEndian::read_u32(&raw_hdr[12..16]),
            raw_size: LittleEndian::read_u32(&raw_hdr[16..20]),
            raw_ptr: LittleEndian::read_u32(&raw_hdr[20..24]),
        });
    }

    // Walk existing IMAGE_IMPORT_DESCRIPTORs (20 bytes each)
    let mut existing_descriptors: Vec<[u8; 20]> = Vec::new();
    if import_rva != 0 {
        if let Some(mut desc_off) = rva_to_offset(&sections, import_rva) {
            while desc_off + 20 <= data.len() {
                let mut desc = [0u8; 20];
                desc.copy_from_slice(&data[desc_off..desc_off + 20]);
                if desc.iter().all(|&b| b == 0) {
                    break;
                }
                let name_rva = LittleEndian::read_u32(&desc[12..16]);
                if let Some(name_off) = rva_to_offset(&sections, name_rva) {
                    if let Some(existing_dll) = read_cstr(data, name_off) {
                        if existing_dll.eq_ignore_ascii_case(dll_name) {
                            // Idempotent: already imports this DLL
                            return Ok(None);
                        }
                    }
                }
                existing_descriptors.push(desc);
                desc_off += 20;
            }
        }
    }

    // Compute new virtual address for appended import section
    let max_va_end = sections
        .iter()
        .map(|s| s.vaddr.saturating_add(s.vsize.max(s.raw_size)))
        .max()
        .unwrap_or(0)
        .max(size_of_image);
    let new_va = align_up(max_va_end, sec_align);

    // Build payload:
    // [existing descriptors (n*20)] [new desc (20)] [null desc (20)] [pad8]
    // [ILT: u64(newVA+hintOff), 0] [IAT: u64(newVA+hintOff), 0]
    // [u16(0) + funcName + \0 (even)] [dllName + \0 (even)]
    let desc_table_size = (existing_descriptors.len() + 2) * 20;
    let ilt_off = align_up(desc_table_size as u32, 8);
    let iat_off = ilt_off + 16;
    let hint_off = iat_off + 16;

    let mut hint_name = Vec::new();
    hint_name.extend_from_slice(&[0u8, 0u8]); // Hint = 0
    hint_name.extend_from_slice(func_name.as_bytes());
    hint_name.push(0);
    if hint_name.len() % 2 != 0 {
        hint_name.push(0);
    }

    let dll_name_off = hint_off + hint_name.len() as u32;
    let mut dll_bytes = dll_name.as_bytes().to_vec();
    dll_bytes.push(0);
    if dll_bytes.len() % 2 != 0 {
        dll_bytes.push(0);
    }

    let payload_vsize = dll_name_off + dll_bytes.len() as u32;
    let payload_raw_size = align_up(payload_vsize, file_align);
    let mut payload = vec![0u8; payload_raw_size as usize];

    let mut pos = 0usize;
    for desc in &existing_descriptors {
        payload[pos..pos + 20].copy_from_slice(desc);
        pos += 20;
    }
    // New IMAGE_IMPORT_DESCRIPTOR
    LittleEndian::write_u32(&mut payload[pos..pos + 4], new_va + ilt_off); // OriginalFirstThunk
    LittleEndian::write_u32(&mut payload[pos + 4..pos + 8], 0); // TimeDateStamp
    LittleEndian::write_u32(&mut payload[pos + 8..pos + 12], 0); // ForwarderChain
    LittleEndian::write_u32(&mut payload[pos + 12..pos + 16], new_va + dll_name_off); // Name
    LittleEndian::write_u32(&mut payload[pos + 16..pos + 20], new_va + iat_off); // FirstThunk
    // Null descriptor already zeroed

    let thunk_val = (new_va + hint_off) as u64;
    LittleEndian::write_u64(
        &mut payload[ilt_off as usize..ilt_off as usize + 8],
        thunk_val,
    );
    LittleEndian::write_u64(
        &mut payload[iat_off as usize..iat_off as usize + 8],
        thunk_val,
    );
    payload[hint_off as usize..hint_off as usize + hint_name.len()].copy_from_slice(&hint_name);
    payload[dll_name_off as usize..dll_name_off as usize + dll_bytes.len()]
        .copy_from_slice(&dll_bytes);

    // Rebuild PE layout: grow SizeOfHeaders if needed for the new 40-byte section header
    let needed_headers_end = sec_table_off + (num_sections + 1) * 40;
    let new_size_of_headers = align_up(
        (needed_headers_end as u32).max(old_size_of_headers),
        file_align,
    );
    let header_shift = new_size_of_headers.saturating_sub(old_size_of_headers);

    // Find end of last raw section so we can preserve any trailing overlay / Authenticode cert
    let old_sections_end = sections
        .iter()
        .map(|s| s.raw_ptr.saturating_add(s.raw_size))
        .max()
        .unwrap_or(old_size_of_headers) as usize;
    let overlay = if old_sections_end < data.len() {
        &data[old_sections_end..]
    } else {
        &[]
    };

    let mut out = Vec::with_capacity(data.len() + payload.len() + header_shift as usize + 64);
    out.resize(new_size_of_headers as usize, 0);
    let copy_hdr_len = (sec_table_off + num_sections * 40).min(data.len());
    out[..copy_hdr_len].copy_from_slice(&data[..copy_hdr_len]);

    // Write existing sections, updating PointerToRawData if header grew
    let mut updated_sections = sections.clone();
    for s in &mut updated_sections {
        if s.raw_size == 0 {
            continue;
        }
        let src_start = s.raw_ptr as usize;
        let src_end = (src_start + s.raw_size as usize).min(data.len());
        let dst_ptr = align_up(out.len() as u32, file_align);
        out.resize(dst_ptr as usize, 0);
        out.extend_from_slice(&data[src_start..src_end]);
        let padded_end = align_up(out.len() as u32, file_align);
        out.resize(padded_end as usize, 0);
        s.raw_ptr = dst_ptr;
        LittleEndian::write_u32(&mut s.raw_hdr[20..24], dst_ptr);
    }

    // Append new `.levi` import section
    let new_sec_raw_ptr = align_up(out.len() as u32, file_align);
    out.resize(new_sec_raw_ptr as usize, 0);
    out.extend_from_slice(&payload);

    let mut new_hdr = [0u8; 40];
    new_hdr[..5].copy_from_slice(b".levi");
    LittleEndian::write_u32(&mut new_hdr[8..12], payload_vsize);
    LittleEndian::write_u32(&mut new_hdr[12..16], new_va);
    LittleEndian::write_u32(&mut new_hdr[16..20], payload_raw_size);
    LittleEndian::write_u32(&mut new_hdr[20..24], new_sec_raw_ptr);
    LittleEndian::write_u32(
        &mut new_hdr[36..40],
        IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_READ | IMAGE_SCN_MEM_WRITE,
    );

    // Append preserved overlay (preserving mod-8 alignment for Authenticode certificates)
    let new_overlay_off = if !overlay.is_empty() {
        let aligned = align_up(out.len() as u32, 8);
        out.resize(aligned as usize, 0);
        out.extend_from_slice(overlay);
        Some(aligned)
    } else {
        None
    };

    // Write back updated section headers + new section header
    for (i, s) in updated_sections.iter().enumerate() {
        let off = sec_table_off + i * 40;
        out[off..off + 40].copy_from_slice(&s.raw_hdr);
    }
    let new_hdr_off = sec_table_off + num_sections * 40;
    out[new_hdr_off..new_hdr_off + 40].copy_from_slice(&new_hdr);

    // Update COFF NumberOfSections
    LittleEndian::write_u16(&mut out[coff_off + 2..coff_off + 4], (num_sections + 1) as u16);

    // Relocate COFF PointerToSymbolTable if present
    let sym_ptr = LittleEndian::read_u32(&out[coff_off + 8..coff_off + 12]);
    if sym_ptr != 0 && sym_ptr >= old_sections_end as u32 {
        if let Some(ov) = new_overlay_off {
            let delta = sym_ptr - old_sections_end as u32;
            LittleEndian::write_u32(&mut out[coff_off + 8..coff_off + 12], ov + delta);
        }
    }

    // Update OptionalHeader SizeOfImage & SizeOfHeaders
    let new_size_of_image = align_up(new_va + payload_vsize, sec_align);
    LittleEndian::write_u32(&mut out[opt_off + 56..opt_off + 60], new_size_of_image);
    LittleEndian::write_u32(&mut out[opt_off + 60..opt_off + 64], new_size_of_headers);

    // Update DataDirectory[1] (Import Table)
    LittleEndian::write_u32(&mut out[dd_off + 8..dd_off + 12], new_va);
    LittleEndian::write_u32(&mut out[dd_off + 12..dd_off + 16], desc_table_size as u32);

    // Relocate DataDirectory[4] (Security / Authenticode table uses file offset, not RVA)
    if num_rva > 4 {
        let sec_dir_off = dd_off + 4 * 8;
        let cert_file_off = LittleEndian::read_u32(&out[sec_dir_off..sec_dir_off + 4]);
        if cert_file_off != 0 && cert_file_off >= old_sections_end as u32 {
            if let Some(ov) = new_overlay_off {
                let delta = cert_file_off - old_sections_end as u32;
                LittleEndian::write_u32(&mut out[sec_dir_off..sec_dir_off + 4], ov + delta);
            }
        }
    }

    // Zero DataDirectory[11] (Bound Import) so Windows loader always resolves our new imports
    if num_rva > 11 {
        let bound_off = dd_off + 11 * 8;
        if bound_off + 8 <= out.len() {
            out[bound_off..bound_off + 8].fill(0);
        }
    }

    // Recompute PE checksum
    write_pe_checksum(&mut out, opt_off);

    Ok(Some(out))
}

/// Legacy Xbox Live auth public key patch (`LeviLauncher/internal/uwp/auth_key.go`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuthKeyPatchStatus {
    Patched,
    AlreadyCurrent,
    NotApplicable,
}

pub fn patch_legacy_xbox_auth_key(
    exe_path: &Path,
    meta_dir: Option<&Path>,
) -> BedrockResult<AuthKeyPatchStatus> {
    let mut data = std::fs::read(exe_path)?;
    let status = if find_subslice(&data, NEW_XBOX_AUTH_KEY).is_some() {
        AuthKeyPatchStatus::AlreadyCurrent
    } else {
        let mut count = 0usize;
        let mut start = 0usize;
        while let Some(rel) = find_subslice(&data[start..], OLD_XBOX_AUTH_KEY) {
            let pos = start + rel;
            data[pos..pos + OLD_XBOX_AUTH_KEY.len()].copy_from_slice(NEW_XBOX_AUTH_KEY);
            start = pos + NEW_XBOX_AUTH_KEY.len();
            count += 1;
        }
        if count > 0 {
            std::fs::write(exe_path, &data)?;
            AuthKeyPatchStatus::Patched
        } else {
            AuthKeyPatchStatus::NotApplicable
        }
    };

    if let Some(dir) = meta_dir {
        let _ = std::fs::create_dir_all(dir);
        let marker = match status {
            AuthKeyPatchStatus::Patched => "patched\n",
            AuthKeyPatchStatus::AlreadyCurrent => "already-current\n",
            AuthKeyPatchStatus::NotApplicable => "not-applicable\n",
        };
        let _ = std::fs::write(dir.join("xbox-auth-key-v1"), marker);
    }

    Ok(status)
}

// =============================================================================
// BedrockLauncher `gamelaunchhelper.dll` Backup / Swap / Restore
// =============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameLaunchHelperStatus {
    Deployed { sha256: String },
    AlreadyDeployed { sha256: String },
    Restored,
    NothingToRestore,
}

/// Backs up original `gamelaunchhelper.dll` -> `gamelaunchhelper.dll.original` (if not yet backed up),
/// atomically swaps in `custom_dll_path`, and verifies SHA-256 (`GdkLaunchHelperDeployment.cs`).
pub fn deploy_gamelaunchhelper_dll(
    install_dir: &Path,
    custom_dll_path: &Path,
) -> BedrockResult<GameLaunchHelperStatus> {
    let target = install_dir.join("gamelaunchhelper.dll");
    let backup = install_dir.join("gamelaunchhelper.dll.original");
    let tmp = install_dir.join("gamelaunchhelper.dll.bedrocklauncher.tmp");

    let custom_bytes = std::fs::read(custom_dll_path)?;
    let expected_sha = sha256_hex(&custom_bytes);

    if target.is_file() {
        let current_bytes = std::fs::read(&target)?;
        if sha256_hex(&current_bytes) == expected_sha {
            return Ok(GameLaunchHelperStatus::AlreadyDeployed {
                sha256: expected_sha,
            });
        }
        if !backup.exists() {
            std::fs::copy(&target, &backup)?;
        }
    }

    std::fs::write(&tmp, &custom_bytes)?;
    std::fs::rename(&tmp, &target)?;

    let verified = sha256_hex(&std::fs::read(&target)?);
    if verified != expected_sha {
        return Err(BedrockError::Pe(format!(
            "gamelaunchhelper.dll SHA-256 verification failed: expected {expected_sha}, got {verified}"
        )));
    }
    Ok(GameLaunchHelperStatus::Deployed {
        sha256: expected_sha,
    })
}

/// Restores `gamelaunchhelper.dll.original` back over `gamelaunchhelper.dll` before Windows
/// removes or updates a GDK package.
pub fn restore_gamelaunchhelper_dll(install_dir: &Path) -> BedrockResult<GameLaunchHelperStatus> {
    let target = install_dir.join("gamelaunchhelper.dll");
    let backup = install_dir.join("gamelaunchhelper.dll.original");
    let tmp = install_dir.join("gamelaunchhelper.dll.bedrocklauncher.tmp");

    if tmp.exists() {
        let _ = std::fs::remove_file(&tmp);
    }
    if backup.is_file() {
        std::fs::rename(&backup, &target)?;
        Ok(GameLaunchHelperStatus::Restored)
    } else {
        Ok(GameLaunchHelperStatus::NothingToRestore)
    }
}

// =============================================================================
// Helpers
// =============================================================================

fn locate_pe_headers(data: &[u8]) -> BedrockResult<(usize, usize)> {
    if data.len() < 0x40 || &data[0..2] != b"MZ" {
        return Err(BedrockError::Pe("not a PE executable (missing MZ)".into()));
    }
    let pe_off = LittleEndian::read_u32(&data[0x3c..0x40]) as usize;
    if pe_off + 24 > data.len() || &data[pe_off..pe_off + 4] != b"PE\0\0" {
        return Err(BedrockError::Pe("missing PE\\0\\0 signature".into()));
    }
    let coff_off = pe_off + 4;
    let opt_off = coff_off + 20;
    if opt_off + 2 > data.len() {
        return Err(BedrockError::Pe("truncated PE headers".into()));
    }
    Ok((opt_off, coff_off))
}

fn rva_to_offset(sections: &[SectionHeader], rva: u32) -> Option<usize> {
    for s in sections {
        let span = s.vsize.max(s.raw_size);
        if rva >= s.vaddr && rva < s.vaddr.saturating_add(span) {
            return Some((s.raw_ptr + (rva - s.vaddr)) as usize);
        }
    }
    None
}

fn read_cstr(data: &[u8], off: usize) -> Option<String> {
    let slice = data.get(off..)?;
    let end = slice.iter().position(|&b| b == 0)?;
    Some(String::from_utf8_lossy(&slice[..end]).into_owned())
}

fn align_up(value: u32, align: u32) -> u32 {
    if align <= 1 {
        value
    } else {
        (value.saturating_add(align - 1) / align) * align
    }
}

fn write_pe_checksum(data: &mut [u8], opt_off: usize) {
    let cksum_off = opt_off + 64;
    if cksum_off + 4 > data.len() {
        return;
    }
    LittleEndian::write_u32(&mut data[cksum_off..cksum_off + 4], 0);
    let mut sum: u64 = 0;
    let mut i = 0;
    while i < data.len() {
        let word = if i + 1 < data.len() {
            LittleEndian::read_u16(&data[i..i + 2]) as u64
        } else {
            data[i] as u64
        };
        sum += word;
        sum = (sum & 0xffff) + (sum >> 16);
        i += 2;
    }
    sum = (sum & 0xffff) + (sum >> 16);
    let final_cksum = (sum as u32).wrapping_add(data.len() as u32);
    LittleEndian::write_u32(&mut data[cksum_off..cksum_off + 4], final_cksum);
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut s = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_minimal_pe64() -> Vec<u8> {
        let mut pe = vec![0u8; 0x400];
        pe[0..2].copy_from_slice(b"MZ");
        LittleEndian::write_u32(&mut pe[0x3c..0x40], 0x80);
        pe[0x80..0x84].copy_from_slice(b"PE\0\0");
        let coff = 0x84;
        LittleEndian::write_u16(&mut pe[coff..coff + 2], IMAGE_FILE_MACHINE_AMD64);
        LittleEndian::write_u16(&mut pe[coff + 2..coff + 4], 1); // 1 section
        LittleEndian::write_u16(&mut pe[coff + 16..coff + 18], 0xF0); // OptionalHeader size
        let opt = coff + 20;
        LittleEndian::write_u16(&mut pe[opt..opt + 2], PE32PLUS_MAGIC);
        LittleEndian::write_u32(&mut pe[opt + 32..opt + 36], 0x1000); // SectionAlignment
        LittleEndian::write_u32(&mut pe[opt + 36..opt + 40], 0x200); // FileAlignment
        LittleEndian::write_u32(&mut pe[opt + 56..opt + 60], 0x2000); // SizeOfImage
        LittleEndian::write_u32(&mut pe[opt + 60..opt + 64], 0x200); // SizeOfHeaders
        LittleEndian::write_u16(&mut pe[opt + 68..opt + 70], IMAGE_SUBSYSTEM_WINDOWS_GUI);
        LittleEndian::write_u32(&mut pe[opt + 108..opt + 112], 16); // NumberOfRvaAndSizes

        let sec = opt + 0xF0;
        pe[sec..sec + 5].copy_from_slice(b".text");
        LittleEndian::write_u32(&mut pe[sec + 8..sec + 12], 0x100);
        LittleEndian::write_u32(&mut pe[sec + 12..sec + 16], 0x1000);
        LittleEndian::write_u32(&mut pe[sec + 16..sec + 20], 0x200);
        LittleEndian::write_u32(&mut pe[sec + 20..sec + 24], 0x200);
        pe
    }

    #[test]
    fn patches_pe64_import_table_idempotently() {
        let pe = build_minimal_pe64();
        let patched = patch_import_table_bytes(&pe, "LeviLauncher.dll", "LeviLauncherEntry")
            .unwrap()
            .expect("should patch first time");
        // Second call must be idempotent (returns None)
        let second = patch_import_table_bytes(&patched, "LeviLauncher.dll", "LeviLauncherEntry")
            .unwrap();
        assert!(second.is_none());
    }

    #[test]
    fn patches_legacy_xbox_auth_key() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("Minecraft.Windows.exe");
        let mut blob = b"prefix...".to_vec();
        blob.extend_from_slice(OLD_XBOX_AUTH_KEY);
        blob.extend_from_slice(b"...suffix");
        std::fs::write(&exe, &blob).unwrap();

        let status = patch_legacy_xbox_auth_key(&exe, Some(dir.path())).unwrap();
        assert_eq!(status, AuthKeyPatchStatus::Patched);
        let status2 = patch_legacy_xbox_auth_key(&exe, Some(dir.path())).unwrap();
        assert_eq!(status2, AuthKeyPatchStatus::AlreadyCurrent);
    }
}
