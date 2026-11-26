//! Bedrock version catalogs & downloaders:
//! - LeviLauncher GDK Historical DB + mirrors (`gh-proxy.org`, `gh.bibk.top`)
//! - Live Xbox Store GDK package lookup (`packagespc.xboxlive.com/GetBasePackage/<contentId>`)
//! - BedrockLauncher GDK Links DB (`gdk.urls.min.json`) & UWP Community DB (`versions.php?type=json`)
//! - BedrockLauncher Windows Update **FE3 SOAP 1.2** (`GetConfig`, `GetCookie`, `SyncUpdates`,
//!   `GetExtendedUpdateInfo2`) for downloading historical/legacy UWP `.appx` / `.msixbundle` packages
//! - Linux `mcpelauncher-versiondb` client
//! - Resumable HTTP downloader with `?filename=` stripping and MD5/SHA-1/SHA-256 verification.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use md5::Digest as _;
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::Sha256;
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

use crate::gdk_linux::{XodusProgressCallback, XodusProgressEvent};
use crate::meta::{BedrockChannel, BedrockPackageType, decode_uwp_version};
use crate::{BedrockError, BedrockResult};

// --- LeviLauncher GDK Catalog URLs ---
pub const LEVI_GDK_HISTORICAL_DB_URL: &str =
    "https://raw.githubusercontent.com/LiteLDev/minecraft-windows-gdk-version-db/refs/heads/main/historical_versions.json";
pub const LEVI_GITHUB_MIRRORS: &[&str] = &["", "https://gh-proxy.org/", "https://gh.bibk.top/"];
pub const XBOX_GDK_RELEASE_CONTENT_ID: &str = "7792d9ce-355a-493c-afbd-768f4a77c3b0";
pub const XBOX_GDK_PREVIEW_CONTENT_ID: &str = "98bd2335-9b01-4e4c-bd05-ccc01614078b";

// --- BedrockLauncher UWP & GDK Community DB URLs ---
pub const BEDROCK_LAUNCHER_UWP_DB_URL: &str = "https://www.raythnetwork.co.uk/versions.php?type=json";
pub const BEDROCK_LAUNCHER_GDK_LINKS_URL: &str = "https://www.raythnetwork.co.uk/gdk.urls.min.json";

// --- Linux mcpelauncher Version DB ---
pub const MCPELAUNCHER_VERSIONDB_BASE: &str =
    "https://raw.githubusercontent.com/minecraft-linux/mcpelauncher-versiondb/master";

// --- Windows Update FE3 SOAP Endpoints & Category IDs ---
pub const FE3_PRIMARY_URL: &str =
    "https://fe3.delivery.mp.microsoft.com/ClientWebService/client.asmx";
pub const FE3_SECURED_URL: &str =
    "https://fe3.delivery.mp.microsoft.com/ClientWebService/client.asmx/secured";
pub const FE3_CATEGORY_RELEASE_BETA: &str = "d25480ca-36aa-46e6-b76b-39608d49558c";
pub const FE3_CATEGORY_PREVIEW: &str = "188f32fc-5eaa-45a8-9f78-7dde4322d131";
const FE3_USER_AGENT: &str = "Windows-Update-Agent/10.0.10011.16384 Client-Protocol/1.81";
const MS_ROOT_CA_2011_DER: &[u8] = include_bytes!("../assets/MicRooCerAut2011.der");

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BedrockCatalogVersion {
    pub version: String,
    pub display_name: String,
    pub channel: BedrockChannel,
    pub package_type: BedrockPackageType,
    pub arch: String,
    /// UpdateIdentity UUID (for UWP FE3) or deterministic MD5 UUID (for GDK)
    pub update_id: String,
    pub urls: Vec<String>,
    pub md5: Option<String>,
    pub timestamp: Option<i64>,
    pub source: String,
}

impl BedrockCatalogVersion {
    pub fn picker_key(&self) -> String {
        format!(
            "{}|{}|{}|{}",
            canonical_version_str(&self.version),
            self.channel.as_str(),
            self.package_type.as_str(),
            self.arch.to_ascii_lowercase()
        )
    }

    pub fn is_downloadable(&self) -> bool {
        !self.urls.is_empty()
            || (self.package_type == BedrockPackageType::Uwp && !self.update_id.is_empty())
    }
}

/// Normalizes zero-padded numeric segments (e.g. `"1.21.120.04"` -> `"1.21.120.4"`).
pub fn canonical_version_str(raw: &str) -> String {
    let trimmed = raw
        .trim()
        .trim_start_matches("Release ")
        .trim_start_matches("Preview ")
        .trim_start_matches("Beta ");
    let mut parts = Vec::new();
    for seg in trimmed.split('.') {
        let seg_t = seg.trim();
        if !seg_t.is_empty() && seg_t.chars().all(|c| c.is_ascii_digit()) {
            let num = seg_t.parse::<u32>().unwrap_or(0);
            parts.push(num.to_string());
        } else if !seg_t.is_empty() {
            parts.push(seg_t.to_string());
        }
    }
    if parts.is_empty() {
        trimmed.to_string()
    } else {
        parts.join(".")
    }
}

// =============================================================================
// Windows Update FE3 SOAP 1.2 Client (`BedrockLauncher.UpdateProcessor`)
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fe3Cookie {
    pub encrypted_data: String,
    pub expiration: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fe3FileLocation {
    pub url: String,
    pub file_digest_base64: Option<String>,
}

#[derive(Debug, Clone)]
pub struct WuProtocolClient {
    http: reqwest::Client,
}

impl Default for WuProtocolClient {
    fn default() -> Self {
        Self::new()
    }
}

impl WuProtocolClient {
    pub fn new() -> Self {
        let mut builder = reqwest::Client::builder().user_agent(FE3_USER_AGENT);
        if let Ok(cert) = reqwest::Certificate::from_der(MS_ROOT_CA_2011_DER) {
            builder = builder.add_root_certificate(cert);
        }
        let http = builder.build().unwrap_or_default();
        Self { http }
    }

    pub async fn get_config(&self) -> BedrockResult<String> {
        let body = "<GetConfig xmlns=\"http://www.microsoft.com/SoftwareDistribution/Server/ClientWebService\"><protocolVersion>1.81</protocolVersion></GetConfig>";
        let xml = self.soap_post(FE3_PRIMARY_URL, "GetConfig", body, None).await?;
        extract_xml_tag(&xml, "LastChange")
            .ok_or_else(|| BedrockError::Soap("missing LastChange in GetConfig response".into()))
    }

    pub async fn get_cookie(&self, last_change: &str) -> BedrockResult<Fe3Cookie> {
        let now = chrono::Utc::now().to_rfc3339();
        let body = format!(
            "<GetCookie xmlns=\"http://www.microsoft.com/SoftwareDistribution/Server/ClientWebService\">\
             <lastChange>{last_change}</lastChange>\
             <currentTime>{now}</currentTime>\
             <protocolVersion>1.81</protocolVersion>\
             </GetCookie>"
        );
        let xml = self.soap_post(FE3_PRIMARY_URL, "GetCookie", &body, None).await?;
        let encrypted_data = extract_xml_tag(&xml, "EncryptedData")
            .ok_or_else(|| BedrockError::Soap("missing EncryptedData in GetCookie".into()))?;
        let expiration = extract_xml_tag(&xml, "Expiration")
            .ok_or_else(|| BedrockError::Soap("missing Expiration in GetCookie".into()))?;
        Ok(Fe3Cookie {
            encrypted_data,
            expiration,
        })
    }

    /// Queries FE3 `SyncUpdates` for Release/Beta or Preview category updates.
    pub async fn sync_updates(
        &self,
        cookie: &Fe3Cookie,
        channel: BedrockChannel,
        msa_wu_token: Option<&str>,
    ) -> BedrockResult<String> {
        let category_id = match channel {
            BedrockChannel::Preview => FE3_CATEGORY_PREVIEW,
            BedrockChannel::Release | BedrockChannel::Beta => FE3_CATEGORY_RELEASE_BETA,
        };
        let body = format!(
            "<SyncUpdates xmlns=\"http://www.microsoft.com/SoftwareDistribution/Server/ClientWebService\">\
             <cookie><Expiration>{}</Expiration><EncryptedData>{}</EncryptedData></cookie>\
             <parameters>\
               <ExpressQuery>false</ExpressQuery>\
               <InstalledNonLeafUpdateIDs><int>1</int><int>2</int><int>3</int><int>11</int><int>19</int></InstalledNonLeafUpdateIDs>\
               <SkipSoftwareSync>false</SkipSoftwareSync>\
               <NeedTwoGroupOutOfScopeUpdates>true</NeedTwoGroupOutOfScopeUpdates>\
               <FilterAppCategoryIds><CategoryIdentifier><Id>{category_id}</Id></CategoryIdentifier></FilterAppCategoryIds>\
               <TreatAppCategoryIdsAsInstalled>true</TreatAppCategoryIdsAsInstalled>\
               <AlsoPerformRegularSync>false</AlsoPerformRegularSync>\
               <ExtendedUpdateInfoParameters><XmlUpdateFragmentTypes><XmlUpdateFragmentType>Extended</XmlUpdateFragmentType><XmlUpdateFragmentType>LocalizedProperties</XmlUpdateFragmentType></XmlUpdateFragmentTypes><Locales><string>en-US</string><string>en</string></Locales></ExtendedUpdateInfoParameters>\
               <ProductsParameters><SyncCurrentVersionOnly>false</SyncCurrentVersionOnly>\
               <DeviceAttributes>E:BranchReadinessLevel=CBB&amp;OSArchitecture=AMD64&amp;DeviceFamily=Windows.Desktop</DeviceAttributes>\
               <CallerAttributes>E:Interactive=1&amp;IsSeeker=1&amp;Acquisition=1&amp;SheddingAware=1&amp;Id=Acquisition%3BMicrosoft.WindowsStore_8wekyb3d8bbwe&amp;</CallerAttributes>\
               <Products/></ProductsParameters>\
             </parameters>\
             </SyncUpdates>",
            cookie.expiration, cookie.encrypted_data
        );
        self.soap_post(FE3_PRIMARY_URL, "SyncUpdates", &body, msa_wu_token)
            .await
    }

    /// Resolves direct Microsoft CDN download URLs (`tlu.dl.delivery.mp.microsoft.com`)
    /// for a historical UWP `UpdateID` via `GetExtendedUpdateInfo2`.
    pub async fn get_download_url(
        &self,
        update_id: &str,
        revision: u32,
        msa_wu_token: Option<&str>,
    ) -> BedrockResult<Vec<Fe3FileLocation>> {
        let body = format!(
            "<GetExtendedUpdateInfo2 xmlns=\"http://www.microsoft.com/SoftwareDistribution/Server/ClientWebService\">\
             <protocolVersion>1.81</protocolVersion>\
             <updateIDs><UpdateIdentity><UpdateID>{update_id}</UpdateID><RevisionNumber>{revision}</RevisionNumber></UpdateIdentity></updateIDs>\
             <infoTypes><XmlUpdateFragmentType>FileUrl</XmlUpdateFragmentType></infoTypes>\
             <deviceAttributes>E:BranchReadinessLevel=CBB&amp;OSArchitecture=AMD64&amp;DeviceFamily=Windows.Desktop</deviceAttributes>\
             </GetExtendedUpdateInfo2>"
        );
        let endpoint = if msa_wu_token.is_some() {
            FE3_SECURED_URL
        } else {
            FE3_PRIMARY_URL
        };
        let xml = self
            .soap_post(endpoint, "GetExtendedUpdateInfo2", &body, msa_wu_token)
            .await?;

        let mut locs = Vec::new();
        let re = regex::Regex::new(r"(?s)<FileLocation>(.*?)</FileLocation>")
            .map_err(|e| BedrockError::Soap(e.to_string()))?;
        for cap in re.captures_iter(&xml) {
            let block = &cap[1];
            if let Some(url) = extract_xml_tag(block, "Url") {
                let decoded_url = url.replace("&amp;", "&");
                let digest = extract_xml_tag(block, "FileDigest");
                locs.push(Fe3FileLocation {
                    url: decoded_url,
                    file_digest_base64: digest,
                });
            }
        }
        // Prefer Microsoft Store CDN (`tlu.dl.delivery.mp.microsoft.com`) first
        locs.sort_by_key(|l| !l.url.contains("tlu.dl.delivery.mp.microsoft.com"));
        if locs.is_empty() {
            return Err(BedrockError::Soap(format!(
                "no FileLocation URLs returned for UpdateID {update_id}"
            )));
        }
        Ok(locs)
    }

    async fn soap_post(
        &self,
        url: &str,
        operation: &str,
        body_xml: &str,
        msa_wu_token: Option<&str>,
    ) -> BedrockResult<String> {
        let envelope = build_soap_envelope(url, operation, body_xml, msa_wu_token);
        let resp = self
            .http
            .post(url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .body(envelope)
            .send()
            .await?
            .error_for_status()?;
        Ok(resp.text().await?)
    }
}

pub fn build_soap_envelope(
    to_url: &str,
    operation: &str,
    body_xml: &str,
    msa_wu_token: Option<&str>,
) -> String {
    let created = chrono::Utc::now().to_rfc3339();
    let expires = (chrono::Utc::now() + chrono::Duration::minutes(5)).to_rfc3339();
    let msg_id = Uuid::new_v4();
    let msa_ticket = match msa_wu_token {
        Some(tok) if !tok.is_empty() => format!(
            "<TicketType Name=\"MSA\" Version=\"1.0\" Policy=\"MBI_SSL\"><User>{tok}</User></TicketType>"
        ),
        _ => String::new(),
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
         <s:Envelope xmlns:a=\"http://www.w3.org/2005/08/addressing\" xmlns:s=\"http://www.w3.org/2003/05/soap-envelope\">\
         <s:Header>\
           <a:Action s:mustUnderstand=\"1\">http://www.microsoft.com/SoftwareDistribution/Server/ClientWebService/{operation}</a:Action>\
           <a:MessageID>urn:uuid:{msg_id}</a:MessageID>\
           <a:To s:mustUnderstand=\"1\">{to_url}</a:To>\
           <o:Security s:mustUnderstand=\"1\" xmlns:o=\"http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd\">\
             <u:Timestamp u:Id=\"_0\" xmlns:u=\"http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd\">\
               <u:Created>{created}</u:Created>\
               <u:Expires>{expires}</u:Expires>\
             </u:Timestamp>\
             <t:WindowsUpdateTicketsToken u:id=\"ClientMSA\" xmlns:t=\"http://schemas.microsoft.com/msus/2014/10/WindowsUpdateAuthorization\" xmlns:u=\"http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd\">\
               {msa_ticket}\
               <TicketType Name=\"AAD\" Version=\"1.0\" Policy=\"MBI_SSL\"/>\
             </t:WindowsUpdateTicketsToken>\
           </o:Security>\
         </s:Header>\
         <s:Body>{body_xml}</s:Body>\
         </s:Envelope>"
    )
}

fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some(xml[start..end].trim().to_string())
}

// =============================================================================
// Unified Bedrock Catalog Client (GDK + Legacy UWP + Linux VersionDB)
// =============================================================================

#[derive(Debug, Deserialize)]
struct LeviGdkDb {
    #[serde(rename = "releaseVersions", default)]
    release_versions: Vec<LeviGdkEntry>,
    #[serde(rename = "previewVersions", default)]
    preview_versions: Vec<LeviGdkEntry>,
}

#[derive(Debug, Deserialize)]
struct LeviGdkEntry {
    version: String,
    #[serde(default)]
    urls: Vec<String>,
    #[serde(default)]
    timestamp: Option<i64>,
    #[serde(default)]
    md5: Option<String>,
}

#[derive(Debug, Deserialize)]
struct XboxBasePackageResponse {
    #[serde(rename = "PackageFound", default)]
    package_found: bool,
    #[serde(rename = "PackageFiles", default)]
    package_files: Vec<XboxPackageFile>,
}

#[derive(Debug, Deserialize)]
struct XboxPackageFile {
    #[serde(rename = "FileName", default)]
    file_name: String,
    #[serde(rename = "CdnRootPaths", default)]
    cdn_root_paths: Vec<String>,
    #[serde(rename = "RelativeUrl", default)]
    relative_url: String,
}

#[derive(Debug, Clone)]
pub struct BedrockCatalogClient {
    http: reqwest::Client,
    wu: WuProtocolClient,
}

impl Default for BedrockCatalogClient {
    fn default() -> Self {
        Self::new()
    }
}

impl BedrockCatalogClient {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .user_agent("OneClient-BedrockEngine/1.0")
            .build()
            .unwrap_or_default();
        Self {
            http,
            wu: WuProtocolClient::new(),
        }
    }

    pub fn wu_client(&self) -> &WuProtocolClient {
        &self.wu
    }

    /// Fetches LeviLauncher's historical GDK version database (with automatic mirror fallback).
    pub async fn fetch_levi_gdk_catalog(&self) -> BedrockResult<Vec<BedrockCatalogVersion>> {
        let mut last_err = None;
        for mirror in LEVI_GITHUB_MIRRORS {
            let url = format!("{mirror}{LEVI_GDK_HISTORICAL_DB_URL}");
            match self.http.get(&url).send().await {
                Ok(resp) if resp.status().is_success() => {
                    let db: LeviGdkDb = resp.json().await?;
                    let mut out = Vec::new();
                    for (channel, list) in [
                        (BedrockChannel::Release, db.release_versions),
                        (BedrockChannel::Preview, db.preview_versions),
                    ] {
                        for e in list {
                            let clean_ver = canonical_version_str(&e.version);
                            let update_id = gdk_deterministic_uuid(channel, &clean_ver, "x64");
                            out.push(BedrockCatalogVersion {
                                version: clean_ver,
                                display_name: e.version,
                                channel,
                                package_type: BedrockPackageType::Gdk,
                                arch: "x64".to_string(),
                                update_id,
                                urls: e.urls,
                                md5: e.md5,
                                timestamp: e.timestamp,
                                source: "LeviLauncher GDK DB".to_string(),
                            });
                        }
                    }
                    return Ok(out);
                }
                Ok(resp) => last_err = Some(format!("HTTP {}", resp.status())),
                Err(err) => last_err = Some(err.to_string()),
            }
        }
        Err(BedrockError::InvalidFormat(format!(
            "failed to fetch LeviLauncher GDK catalog: {}",
            last_err.unwrap_or_default()
        )))
    }

    /// Queries live Xbox Store base package endpoint (`packagespc.xboxlive.com/GetBasePackage/<id>`).
    pub async fn fetch_live_xbox_gdk(
        &self,
        channel: BedrockChannel,
        xbox_auth_header: &str,
    ) -> BedrockResult<Vec<BedrockCatalogVersion>> {
        let content_id = match channel {
            BedrockChannel::Preview => XBOX_GDK_PREVIEW_CONTENT_ID,
            BedrockChannel::Release | BedrockChannel::Beta => XBOX_GDK_RELEASE_CONTENT_ID,
        };
        let url = format!("https://packagespc.xboxlive.com/GetBasePackage/{content_id}");
        let resp: XboxBasePackageResponse = self
            .http
            .get(&url)
            .header("Authorization", xbox_auth_header)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        if !resp.package_found {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for f in resp.package_files {
            if !f.file_name.to_ascii_lowercase().ends_with(".msixvc") {
                continue;
            }
            let raw_ver = f
                .file_name
                .split('_')
                .nth(1)
                .unwrap_or("latest");
            let ver = decode_uwp_version(raw_ver);
            let urls: Vec<String> = f
                .cdn_root_paths
                .iter()
                .map(|root| {
                    format!(
                        "{}/{}?filename={}",
                        root.trim_end_matches('/'),
                        f.relative_url.trim_start_matches('/'),
                        f.file_name
                    )
                })
                .collect();
            out.push(BedrockCatalogVersion {
                version: ver.clone(),
                display_name: format!("{} {ver} (Live Xbox)", channel.as_str()),
                channel,
                package_type: BedrockPackageType::Gdk,
                arch: "x64".to_string(),
                update_id: gdk_deterministic_uuid(channel, &ver, "x64"),
                urls,
                md5: None,
                timestamp: Some(chrono::Utc::now().timestamp()),
                source: "Xbox Live Store".to_string(),
            });
        }
        Ok(out)
    }

    /// Fetches BedrockLauncher's historical UWP/Appx version DB (`versions.php?type=json`),
    /// supporting versions all the way back to pre-1.0 Windows 10 Edition.
    pub async fn fetch_legacy_uwp_catalog(&self) -> BedrockResult<Vec<BedrockCatalogVersion>> {
        let rows: Vec<serde_json::Value> = self
            .http
            .get(BEDROCK_LAUNCHER_UWP_DB_URL)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let mut out = Vec::new();
        for row in rows {
            let Some(arr) = row.as_array() else {
                continue;
            };
            let version = arr.first().and_then(|v| v.as_str()).unwrap_or_default();
            let update_id = arr.get(1).and_then(|v| v.as_str()).unwrap_or_default();
            let vtype = arr
                .get(2)
                .and_then(|v| v.as_i64().or_else(|| v.as_str()?.parse::<i64>().ok()))
                .unwrap_or(0);
            let arch = arr
                .get(3)
                .and_then(|v| v.as_str())
                .unwrap_or("x64")
                .to_string();
            let ptype = arr
                .get(4)
                .and_then(|v| v.as_i64().or_else(|| v.as_str()?.parse::<i64>().ok()))
                .unwrap_or(0);
            if version.is_empty() || update_id.is_empty() {
                continue;
            }
            let channel = match vtype {
                1 => BedrockChannel::Beta,
                2 => BedrockChannel::Preview,
                _ => BedrockChannel::Release,
            };
            let package_type = if ptype == 1 {
                BedrockPackageType::Gdk
            } else {
                BedrockPackageType::Uwp
            };
            let urls: Vec<String> = arr
                .get(6)
                .and_then(|v| v.as_array())
                .map(|u| {
                    u.iter()
                        .filter_map(|x| x.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();

            out.push(BedrockCatalogVersion {
                version: version.to_string(),
                display_name: format!("{} ({})", version, package_type.label()),
                channel,
                package_type,
                arch,
                update_id: update_id.to_string(),
                urls,
                md5: None,
                timestamp: None,
                source: "BedrockLauncher UWP DB".to_string(),
            });
        }
        Ok(out)
    }

    /// Fetches BedrockLauncher's GDK Links DB (`gdk.urls.min.json`).
    pub async fn fetch_bedrock_launcher_gdk_links(&self) -> BedrockResult<Vec<BedrockCatalogVersion>> {
        let root: BTreeMap<String, BTreeMap<String, serde_json::Value>> = self
            .http
            .get(BEDROCK_LAUNCHER_GDK_LINKS_URL)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let mut out = Vec::new();
        for (chan_key, versions) in root {
            let channel = match chan_key.to_ascii_lowercase().as_str() {
                "preview" => BedrockChannel::Preview,
                "beta" => BedrockChannel::Beta,
                _ => BedrockChannel::Release,
            };
            for (ver, val) in versions {
                let urls: Vec<String> = if let Some(arr) = val.as_array() {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(str::to_string))
                        .collect()
                } else if let Some(obj) = val.as_object() {
                    obj.values()
                        .flat_map(|v| {
                            v.as_array()
                                .into_iter()
                                .flatten()
                                .filter_map(|x| x.as_str().map(str::to_string))
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                if urls.is_empty() {
                    continue;
                }
                out.push(BedrockCatalogVersion {
                    version: ver.clone(),
                    display_name: format!("{} {ver} (GDK)", chan_key),
                    channel,
                    package_type: BedrockPackageType::Gdk,
                    arch: "x64".to_string(),
                    update_id: gdk_deterministic_uuid(channel, &ver, "x64"),
                    urls,
                    md5: None,
                    timestamp: None,
                    source: "BedrockLauncher GDKLinks".to_string(),
                });
            }
        }
        Ok(out)
    }

    /// Resumable HTTP downloader matching LeviLauncher's `msixvc.go` conventions:
    /// strips `?filename=` before GET, resumes via `Range: bytes=<len>-`, and optionally verifies MD5/SHA-1/SHA-256.
    pub async fn download_resumable(
        &self,
        raw_url: &str,
        dest_dir: &Path,
        expected_md5: Option<&str>,
    ) -> BedrockResult<PathBuf> {
        self.download_resumable_with_progress(raw_url, dest_dir, expected_md5, None)
            .await
    }

    /// Resumable HTTP downloader that also emits throttled `XodusProgressEvent::Download` updates.
    pub async fn download_resumable_with_progress(
        &self,
        raw_url: &str,
        dest_dir: &Path,
        expected_md5: Option<&str>,
        progress: Option<&XodusProgressCallback>,
    ) -> BedrockResult<PathBuf> {
        tokio::fs::create_dir_all(dest_dir).await?;
        let (clean_url, filename) = parse_download_url(raw_url);
        let dest = dest_dir.join(&filename);
        let part = dest_dir.join(format!("{filename}.part"));

        let existing_len = tokio::fs::metadata(&part).await.map(|m| m.len()).unwrap_or(0);
        let mut req = self.http.get(&clean_url);
        if existing_len > 0 {
            req = req.header("Range", format!("bytes={existing_len}-"));
        }
        let resp = req.send().await?.error_for_status()?;
        let header_filename = (!has_known_package_extension(&filename))
            .then(|| {
                resp.headers()
                    .get(reqwest::header::CONTENT_DISPOSITION)
                    .and_then(|v| v.to_str().ok())
                    .and_then(parse_content_disposition_filename)
            })
            .flatten();
        let final_dest = header_filename
            .as_deref()
            .map(|name| dest_dir.join(name))
            .unwrap_or_else(|| dest.clone());
        let append = resp.status() == reqwest::StatusCode::PARTIAL_CONTENT && existing_len > 0;
        let content_len = resp.content_length().unwrap_or(0);
        let total_len = if append {
            existing_len.saturating_add(content_len)
        } else {
            content_len
        };
        let label = final_dest
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&filename)
            .to_string();

        let mut file = if append {
            tokio::fs::OpenOptions::new()
                .append(true)
                .open(&part)
                .await?
        } else {
            tokio::fs::File::create(&part).await?
        };

        let mut done_bytes = if append { existing_len } else { 0 };
        let mut last_emit = Instant::now() - Duration::from_secs(1);
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            file.write_all(&chunk).await?;
            done_bytes = done_bytes.saturating_add(chunk.len() as u64);
            if let Some(cb) = progress
                && last_emit.elapsed() >= Duration::from_millis(150)
            {
                last_emit = Instant::now();
                cb(XodusProgressEvent::Download {
                    done_bytes,
                    total_bytes: total_len.max(done_bytes).max(1),
                    label: label.clone(),
                });
            }
        }
        file.flush().await?;
        drop(file);
        if let Some(cb) = progress
            && done_bytes > 0
        {
            cb(XodusProgressEvent::Download {
                done_bytes,
                total_bytes: total_len.max(done_bytes).max(1),
                label,
            });
        }

        if let Some(exp) = expected_md5.filter(|s| !s.is_empty()) {
            let bytes = tokio::fs::read(&part).await?;
            let actual = hex_lower(&md5::Md5::digest(&bytes));
            if !actual.eq_ignore_ascii_case(exp) {
                return Err(BedrockError::InvalidFormat(format!(
                    "MD5 mismatch for {filename}: expected {exp}, got {actual}"
                )));
            }
        }

        tokio::fs::rename(&part, &final_dest).await?;
        Ok(final_dest)
    }
}

fn has_known_package_extension(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [
        ".appx",
        ".msix",
        ".appxbundle",
        ".msixbundle",
        ".msixvc",
        ".apk",
        ".xapk",
        ".apkm",
    ]
    .iter()
    .any(|ext| lower.ends_with(ext))
}

pub fn parse_content_disposition_filename(header: &str) -> Option<String> {
    for part in header.split(';') {
        let trimmed = part.trim();
        if let Some((key, val)) = trimmed.split_once('=') {
            if key.trim().eq_ignore_ascii_case("filename") {
                let raw = val.trim().trim_matches('"').trim_matches('\'').trim();
                let clean = sanitize_filename::sanitize(raw);
                if !clean.is_empty() {
                    return Some(clean);
                }
            }
        }
    }
    None
}

pub fn gdk_deterministic_uuid(channel: BedrockChannel, version: &str, arch: &str) -> String {
    let key = format!("gdk:{}:{}:{}", channel.as_str(), version, arch);
    let digest = md5::Md5::digest(key.as_bytes());
    let mut b = [0u8; 16];
    b.copy_from_slice(&digest);
    Uuid::from_bytes(b).to_string()
}

pub fn parse_download_url(raw_url: &str) -> (String, String) {
    if let Ok(mut parsed) = url::Url::parse(raw_url) {
        let explicit_name = parsed
            .query_pairs()
            .find(|(k, _)| k == "filename")
            .map(|(_, v)| v.into_owned());
        if explicit_name.is_some() {
            let remaining: Vec<(String, String)> = parsed
                .query_pairs()
                .filter(|(k, _)| k != "filename")
                .map(|(k, v)| (k.into_owned(), v.into_owned()))
                .collect();
            if remaining.is_empty() {
                parsed.set_query(None);
            } else {
                let mut qp = parsed.query_pairs_mut();
                qp.clear();
                for (k, v) in remaining {
                    qp.append_pair(&k, &v);
                }
            }
        }
        let fallback = parsed
            .path_segments()
            .and_then(|mut s| s.next_back())
            .filter(|s| !s.is_empty())
            .unwrap_or("minecraft_bedrock.msixvc")
            .to_string();
        let name = sanitize_filename::sanitize(explicit_name.unwrap_or(fallback));
        return (parsed.to_string(), name);
    }
    (raw_url.to_string(), "minecraft_bedrock.bin".to_string())
}

pub fn verify_base64_digest(bytes: &[u8], expected_b64: &str) -> bool {
    use base64::Engine as _;
    let Ok(expected) = base64::engine::general_purpose::STANDARD.decode(expected_b64.trim()) else {
        return false;
    };
    match expected.len() {
        20 => Sha1::digest(bytes).as_slice() == expected.as_slice(),
        32 => Sha256::digest(bytes).as_slice() == expected.as_slice(),
        _ => false,
    }
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_fe3_soap_envelope_and_parses_filename() {
        let env = build_soap_envelope(
            FE3_PRIMARY_URL,
            "GetExtendedUpdateInfo2",
            "<GetExtendedUpdateInfo2/>",
            None,
        );
        assert!(env.contains("ClientWebService/GetExtendedUpdateInfo2"));
        assert!(env.contains("WindowsUpdateTicketsToken"));
        assert!(env.contains("TicketType Name=\"AAD\""));

        let (clean, name) = parse_download_url(
            "https://assets1.xboxlive.com/path/file.bin?filename=Minecraft_1.21.msixvc&foo=1",
        );
        assert_eq!(name, "Minecraft_1.21.msixvc");
        assert!(!clean.contains("filename="));
        assert!(clean.contains("foo=1"));

        assert!(reqwest::Certificate::from_der(MS_ROOT_CA_2011_DER).is_ok());
        assert_eq!(
            parse_content_disposition_filename(
                "attachment; filename=Microsoft.MinecraftUWP_1.16.2.0_x64__8wekyb3d8bbwe.Appx"
            ),
            Some("Microsoft.MinecraftUWP_1.16.2.0_x64__8wekyb3d8bbwe.Appx".into())
        );
    }
}
