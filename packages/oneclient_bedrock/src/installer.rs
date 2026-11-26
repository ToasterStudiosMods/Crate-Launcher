//! Package installers and extractors for all Bedrock distribution formats:
//! - Windows GDK `.msixvc` / XVD v3 binary header inspector (`LeviLauncher/internal/nativeinstall`)
//! - Windows UWP `.appx` / `.msix` / `.appxbundle` / `.msixbundle` extractor with
//!   `AppxBundleManifest.xml` arch selection (`x64 > x86 > neutral`), `AppxSignature.p7x` omission,
//!   and automatic legacy Xbox Auth Public Key patching (`LeviLauncher/internal/uwp/extract.go`)
//! - Linux/macOS `mcpelauncher` Android `.apk` / split-APK extractor (`mcpelauncher-extract`).

use std::path::{Path, PathBuf};

use byteorder::{ByteOrder, LittleEndian};
use futures_util::io::AsyncReadExt;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::meta::find_windows_executable;
use crate::peeditor::{AuthKeyPatchStatus, patch_legacy_xbox_auth_key};
use crate::{BedrockError, BedrockResult};

/// Development Key ID (`33ec8436-5a0e-4f0d-b1ce-3f29c3955039`) uses LeviLauncher's known static key.
pub const XVD_DEV_KEY_ID: &str = "33ec8436-5a0e-4f0d-b1ce-3f29c3955039";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MsixvcHeaderInfo {
    pub format_version: u32,
    pub xvd_type: u32,
    pub content_id: String,
    pub drive_len: u64,
    pub mutable_len: u32,
    pub user_data_len: u32,
    pub xvc_len: u32,
    pub root_sha256_hex: String,
    pub is_segmented_msixvc: bool,
}

/// Inspects an XVD v3 / `.msixvc` file header directly in pure Rust (`LeviLauncher/internal/nativeinstall`).
pub fn inspect_msixvc_header(path: &Path) -> BedrockResult<MsixvcHeaderInfo> {
    use std::io::Read as _;
    let mut file = std::fs::File::open(path)?;
    let mut hdr = [0u8; 0x300];
    file.read_exact(&mut hdr).map_err(|e| {
        BedrockError::InvalidFormat(format!("file too small to be XVD/MSIXVC header: {e}"))
    })?;

    if &hdr[0x200..0x208] != b"msft-xvd" {
        return Err(BedrockError::InvalidFormat(
            "invalid MSIXVC header: missing 'msft-xvd' magic at 0x200".into(),
        ));
    }

    let xvd_type = LittleEndian::read_u32(&hdr[0x208..0x20c]);
    let format_version = LittleEndian::read_u32(&hdr[0x20c..0x210]);
    let drive_len = LittleEndian::read_u64(&hdr[0x218..0x220]);

    let mut vduid_bytes = [0u8; 16];
    vduid_bytes.copy_from_slice(&hdr[0x220..0x230]);
    let content_id = Uuid::from_bytes_le(vduid_bytes).to_string();

    let mut root_sha256_hex = String::with_capacity(64);
    for b in &hdr[0x240..0x260] {
        use std::fmt::Write as _;
        let _ = write!(&mut root_sha256_hex, "{b:02x}");
    }

    let mutable_len = LittleEndian::read_u32(&hdr[0x288..0x28c]);
    let user_data_len = LittleEndian::read_u32(&hdr[0x28c..0x290]);
    let xvc_len = LittleEndian::read_u32(&hdr[0x290..0x294]);

    Ok(MsixvcHeaderInfo {
        format_version,
        xvd_type,
        content_id,
        drive_len,
        mutable_len,
        user_data_len,
        xvc_len,
        root_sha256_hex,
        is_segmented_msixvc: format_version == 3 && xvd_type == 65,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UwpExtractResult {
    pub destination: PathBuf,
    pub selected_architecture: String,
    pub executable: Option<PathBuf>,
    pub auth_key_status: Option<AuthKeyPatchStatus>,
}

/// Extracts a UWP `.appx`, `.msix`, `.appxbundle`, or `.msixbundle` into `dest_dir`.
///
/// Mirrors `LeviLauncher/internal/uwp/extract.go`:
/// - For bundles, parses `AppxMetadata/AppxBundleManifest.xml`, skips `Type="resource"` packages,
///   and picks best architecture (`x64 > x86 > neutral`).
/// - Omits `AppxSignature.p7x` so the directory can be registered in loose Developer Mode.
/// - Automatically applies the legacy 158-byte Xbox Auth Public Key patch to the extracted `.exe`.
pub async fn extract_uwp_package(
    package_path: &Path,
    dest_dir: &Path,
) -> BedrockResult<UwpExtractResult> {
    tokio::fs::create_dir_all(dest_dir).await?;
    #[allow(deprecated)]
    let reader = async_zip::tokio::read::fs::ZipFileReader::new(package_path)
        .await
        .map_err(|e| BedrockError::Zip(format!("opening UWP package: {e}")))?;

    // Check if this is an AppxBundle / MsixBundle
    let bundle_manifest_idx = reader.file().entries().iter().enumerate().find_map(|(i, e)| {
        e.filename()
            .as_str()
            .ok()
            .filter(|n| n.replace('\\', "/").eq_ignore_ascii_case("AppxMetadata/AppxBundleManifest.xml"))
            .map(|_| i)
    });

    let selected_arch = if let Some(idx) = bundle_manifest_idx {
        let manifest_bytes = read_entry(&reader, idx).await?;
        let manifest_xml = String::from_utf8_lossy(&manifest_bytes);
        let (inner_file, arch) = select_bundle_app_package(&manifest_xml)?;
        let inner_idx = reader
            .file()
            .entries()
            .iter()
            .enumerate()
            .find_map(|(i, e)| {
                e.filename()
                    .as_str()
                    .ok()
                    .filter(|n| n.replace('\\', "/").eq_ignore_ascii_case(&inner_file))
                    .map(|_| i)
            })
            .ok_or_else(|| {
                BedrockError::InvalidFormat(format!(
                    "bundle entry '{inner_file}' missing from archive"
                ))
            })?;

        let inner_bytes = read_entry(&reader, inner_idx).await?;
        let tmp_inner = dest_dir.join(".tmp_inner_uwp.appx");
        tokio::fs::write(&tmp_inner, &inner_bytes).await?;
        let res = extract_single_appx(&tmp_inner, dest_dir).await;
        let _ = tokio::fs::remove_file(&tmp_inner).await;
        res?;
        arch
    } else {
        extract_single_appx(package_path, dest_dir).await?;
        "x64".to_string()
    };

    let executable = find_windows_executable(dest_dir);
    let auth_key_status = if let Some(exe) = &executable {
        let meta_dir = dest_dir.join(".levilauncher");
        Some(patch_legacy_xbox_auth_key(exe, Some(&meta_dir))?)
    } else {
        None
    };

    Ok(UwpExtractResult {
        destination: dest_dir.to_path_buf(),
        selected_architecture: selected_arch,
        executable,
        auth_key_status,
    })
}

async fn extract_single_appx(appx_path: &Path, dest_dir: &Path) -> BedrockResult<()> {
    #[allow(deprecated)]
    let reader = async_zip::tokio::read::fs::ZipFileReader::new(appx_path)
        .await
        .map_err(|e| BedrockError::Zip(format!("opening appx: {e}")))?;

    let count = reader.file().entries().len();
    for idx in 0..count {
        let raw_name = match reader.file().entries()[idx].filename().as_str() {
            Ok(s) => s.replace('\\', "/"),
            Err(_) => continue,
        };
        if raw_name.ends_with('/') {
            continue;
        }
        // Omit signature & blockmap for loose Developer Mode registration
        let lower = raw_name.to_ascii_lowercase();
        if lower == "appxsignature.p7x" || lower == "[content_types].xml" || lower == "appxblockmap.xml" {
            continue;
        }
        let decoded = percent_encoding::percent_decode_str(&raw_name)
            .decode_utf8_lossy()
            .into_owned();
        let Some(target) = safe_join(dest_dir, &decoded) else {
            continue;
        };
        if let Some(parent) = target.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let bytes = read_entry(&reader, idx).await?;
        tokio::fs::write(&target, &bytes).await?;
    }
    Ok(())
}

/// Parses `AppxBundleManifest.xml` `<Package>` elements, rejects `Type="resource"`,
/// and picks best architecture priority (`x64 > x86 > neutral > arm64`).
fn select_bundle_app_package(xml: &str) -> BedrockResult<(String, String)> {
    let re = regex::Regex::new(r#"(?s)<Package\b([^>]+)/?>"#)
        .map_err(|e| BedrockError::InvalidFormat(e.to_string()))?;
    let mut candidates: Vec<(u8, String, String)> = Vec::new();
    for cap in re.captures_iter(xml) {
        let attrs = &cap[1];
        let pkg_type = xml_attr(attrs, "Type").unwrap_or_default();
        if !pkg_type.eq_ignore_ascii_case("application") {
            continue;
        }
        let Some(filename) = xml_attr(attrs, "FileName") else {
            continue;
        };
        let arch = xml_attr(attrs, "Architecture").unwrap_or_else(|| "neutral".to_string());
        let prio = match arch.to_ascii_lowercase().as_str() {
            "x64" => 0,
            "x86" => 1,
            "neutral" => 2,
            "arm64" => 3,
            _ => 4,
        };
        candidates.push((prio, filename, arch));
    }
    candidates.sort_by_key(|(p, _, _)| *p);
    candidates
        .into_iter()
        .next()
        .map(|(_, f, a)| (f, a))
        .ok_or_else(|| {
            BedrockError::InvalidFormat(
                "no application package found in AppxBundleManifest.xml (resource-only bundle?)".into(),
            )
        })
}

fn xml_attr(attrs: &str, name: &str) -> Option<String> {
    let pat = format!(r#"{name}\s*=\s*"([^"]*)""#);
    let re = regex::Regex::new(&pat).ok()?;
    re.captures(attrs).map(|c| c[1].to_string())
}

// =============================================================================
// Linux / macOS `mcpelauncher` Android APK Extractor (`mcpelauncher-extract`)
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApkExtractResult {
    pub destination: PathBuf,
    pub detected_abis: Vec<String>,
}

/// Extracts one or more Android `.apk` files (base + split APKs) into `dest_dir`
/// using the exact filter rules from `minecraft-linux/mcpelauncher-extract`:
/// - `assets/*` -> `<dest>/assets/*`
/// - `res/raw/*` -> `<dest>/assets/*`
/// - `res/drawable-xxxhdpi-v4/icon.png` -> `<dest>/assets/icon.png`
/// - `lib/*` -> `<dest>/lib/*`
/// - `AndroidManifest.xml` -> `<dest>/AndroidManifest.xml`
pub async fn extract_android_apk(
    apk_paths: &[PathBuf],
    dest_dir: &Path,
) -> BedrockResult<ApkExtractResult> {
    tokio::fs::create_dir_all(dest_dir).await?;
    let nested_dir = dest_dir.join(".tmp_nested_apks");
    let mut nested_apks = Vec::new();

    for apk in apk_paths {
        let mut found = extract_apk_archive(apk, dest_dir, Some(&nested_dir)).await?;
        nested_apks.append(&mut found);
    }

    for nested in &nested_apks {
        let _ = extract_apk_archive(nested, dest_dir, None).await?;
    }
    if nested_dir.exists() {
        let _ = tokio::fs::remove_dir_all(&nested_dir).await;
    }

    let mut detected_abis = Vec::new();
    let lib_dir = dest_dir.join("lib");
    if lib_dir.is_dir() {
        for abi in ["x86_64", "arm64-v8a", "x86", "armeabi-v7a"] {
            if lib_dir.join(abi).join("libminecraftpe.so").is_file() {
                detected_abis.push(abi.to_string());
            }
        }
    }
    if detected_abis.is_empty() {
        return Err(BedrockError::InvalidFormat(
            "extracted APK does not contain lib/<abi>/libminecraftpe.so".into(),
        ));
    }

    Ok(ApkExtractResult {
        destination: dest_dir.to_path_buf(),
        detected_abis,
    })
}

async fn extract_apk_archive(
    apk: &Path,
    dest_dir: &Path,
    nested_dir: Option<&Path>,
) -> BedrockResult<Vec<PathBuf>> {
    #[allow(deprecated)]
    let reader = async_zip::tokio::read::fs::ZipFileReader::new(apk)
        .await
        .map_err(|e| BedrockError::Zip(format!("opening APK {}: {e}", apk.display())))?;

    let mut nested_apks = Vec::new();
    let count = reader.file().entries().len();
    for idx in 0..count {
        let raw = match reader.file().entries()[idx].filename().as_str() {
            Ok(s) => s.replace('\\', "/"),
            Err(_) => continue,
        };
        if raw.ends_with('/') {
            continue;
        }
        if raw.to_ascii_lowercase().ends_with(".apk") {
            if let Some(tmp_root) = nested_dir {
                let Some(tmp_path) = safe_join(tmp_root, &raw) else {
                    continue;
                };
                if let Some(parent) = tmp_path.parent() {
                    tokio::fs::create_dir_all(parent).await?;
                }
                let bytes = read_entry(&reader, idx).await?;
                tokio::fs::write(&tmp_path, &bytes).await?;
                nested_apks.push(tmp_path);
            }
            continue;
        }

        let mapped = if raw.starts_with("assets/")
            || raw.starts_with("lib/")
            || raw == "AndroidManifest.xml"
        {
            raw.clone()
        } else if let Some(rest) = raw.strip_prefix("res/raw/") {
            format!("assets/{rest}")
        } else if raw == "res/drawable-xxxhdpi-v4/icon.png" {
            "assets/icon.png".to_string()
        } else {
            continue;
        };

        let Some(target) = safe_join(dest_dir, &mapped) else {
            continue;
        };
        if let Some(parent) = target.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let bytes = read_entry(&reader, idx).await?;
        tokio::fs::write(&target, &bytes).await?;
    }

    Ok(nested_apks)
}

#[allow(deprecated)]
async fn read_entry(
    reader: &async_zip::tokio::read::fs::ZipFileReader,
    idx: usize,
) -> BedrockResult<Vec<u8>> {
    let mut r = reader
        .reader_with_entry(idx)
        .await
        .map_err(|e| BedrockError::Zip(e.to_string()))?;
    let mut buf = Vec::new();
    r.read_to_end(&mut buf).await?;
    Ok(buf)
}

fn safe_join(base: &Path, rel: &str) -> Option<PathBuf> {
    let mut out = base.to_path_buf();
    for comp in Path::new(rel).components() {
        match comp {
            std::path::Component::Normal(p) => out.push(p),
            std::path::Component::CurDir => {}
            _ => return None,
        }
    }
    Some(out)
}
