//! Cross-platform Bedrock Edition deployment, manifest patching, and launching:
//! - **Windows**:
//!   - Loose GDK execution (PE32+ `LeviLauncher.dll` import patch + GUI/CUI subsystem toggle + `-Editor true`)
//!   - Registered GDK mode (`AppXManifest.xml` generation, `Add-AppxPackage -Register`, protocol URI launch,
//!     BedrockLauncher `gamelaunchhelper.dll` swap & pre-uninstall restore)
//!   - UWP FullTrust registration (`CustomCapability.SCCD`, `uap10:TrustLevel="mediumIL"`, `rescap:runFullTrust`,
//!     byte-for-byte manifest restore, HRESULT error decoding)
//!   - Legacy UWP backwards compatibility (`pre-1.19.70.2` BedrockLauncher symlink save redirection +
//!     `com.mojang.default` backup + AppContainer SID ACL grants + `MinecraftManifestPatcher` EntryPoint normalization)
//! - **macOS**:
//!   - LeviLauncher Wine / GDK runner (Sikarugir & CrossOver detection, clean Wine env, D3DMetal / WineD3D,
//!     `msync` / `esync`, `XGR_MODS=0`, `LEVI_WINE_INPUT_FIX=1`, `ServiceInstall.idt` patcher for `GameInputRedistService`)
//! - **Linux**:
//!   - `mcpelauncher-client` / `mcpelauncher-client32` / Flatpak `io.mrarm.mcpelauncher` detection,
//!     ABI matching (`x86_64`, `arm64-v8a`, `x86`, `armeabi-v7a`), `-dg`, `-dd`, `-dc`, `-ww`, `-wh`, `-tp`, `-fes`.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};

use crate::meta::{
    BedrockPackageType, BedrockVersionMeta, WineRuntimeKind, WineSyncMode,
    find_windows_executable,
};
use crate::peeditor::restore_gamelaunchhelper_dll;
#[cfg(target_os = "windows")]
use crate::peeditor::{PeArch, inspect_pe_arch, patch_import_table, set_pe_subsystem};
use crate::{BedrockError, BedrockResult};

/// Mapped Windows UWP / Appx deployment HRESULTs (`LeviLauncher/internal/uwp/deploy_windows.go`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UwpHresultError {
    pub code: &'static str,
    pub hresult: &'static str,
    pub hint: &'static str,
}

pub fn decode_uwp_hresult(stderr: &str) -> Option<UwpHresultError> {
    let lower = stderr.to_ascii_lowercase();
    let table = [
        (
            "0x80073cf3",
            "ERR_UWP_DEPENDENCY",
            "Missing UWP framework dependency (VCLibs / DirectX / Gaming Runtime). Run Doctor to install.",
        ),
        (
            "0x80073cfd",
            "ERR_UWP_SYSTEM_VERSION",
            "Windows OS build is older than required by this package's TargetDeviceFamily.",
        ),
        (
            "0x80073cff",
            "ERR_UWP_DEVELOPER_MODE",
            "Windows Developer Mode is disabled. Enable Settings -> System -> For developers -> Developer Mode.",
        ),
        (
            "0x80073d01",
            "ERR_UWP_DEVELOPER_MODE",
            "Sideloading/Developer Mode permission denied. Enable Windows Developer Mode.",
        ),
        (
            "0x80073d02",
            "ERR_GAME_ALREADY_RUNNING",
            "Minecraft is currently running and locks the package. Stop the running instance first.",
        ),
        (
            "0x80073cfb",
            "ERR_UWP_PACKAGE_CONFLICT",
            "Another package with the same identity is already installed. Unregister/remove with PreserveApplicationData.",
        ),
        (
            "0x80073d06",
            "ERR_UWP_PACKAGE_CONFLICT",
            "A higher version of this UWP package is already registered. Remove the existing package first.",
        ),
    ];
    for (hr, code, hint) in table {
        if lower.contains(hr) {
            return Some(UwpHresultError {
                code,
                hresult: hr,
                hint,
            });
        }
    }
    None
}

/// CustomCapability.SCCD XML written temporarily during FullTrust UWP registration (`full_trust.go`).
pub const CUSTOM_CAPABILITY_SCCD: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<CustomCapabilityDescriptor xmlns="http://schemas.microsoft.com/appx/2018/sccd" xmlns:s="http://schemas.microsoft.com/appx/2018/sccd">
  <CustomCapabilities>
    <CustomCapability Name="Microsoft.coreAppActivation_8wekyb3d8bbwe"/>
  </CustomCapabilities>
  <AuthorizedEntities AllowAny="true"/>
  <Catalog>FFFF</Catalog>
</CustomCapabilityDescriptor>
"#;

/// Patches `AppxManifest.xml` in-memory to add LeviLauncher FullTrust activation
/// (`uap10:TrustLevel="mediumIL"`, `rescap:Capability Name="runFullTrust"`, and `uap4:CustomCapability`).
pub fn patch_appx_manifest_full_trust(manifest_xml: &str) -> String {
    let mut xml = manifest_xml.to_string();
    if !xml.contains("xmlns:uap10=") {
        xml = xml.replacen(
            "<Package ",
            "<Package xmlns:uap10=\"http://schemas.microsoft.com/appx/manifest/uap/windows10/10\" ",
            1,
        );
    }
    if !xml.contains("xmlns:rescap=") {
        xml = xml.replacen(
            "<Package ",
            "<Package xmlns:rescap=\"http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities\" ",
            1,
        );
    }
    if !xml.contains("xmlns:uap4=") {
        xml = xml.replacen(
            "<Package ",
            "<Package xmlns:uap4=\"http://schemas.microsoft.com/appx/manifest/uap/windows10/4\" ",
            1,
        );
    }
    if !xml.contains("uap10:TrustLevel=") {
        xml = xml.replacen(
            "<Application ",
            "<Application uap10:TrustLevel=\"mediumIL\" ",
            1,
        );
    }
    if !xml.contains("runFullTrust") {
        xml = xml.replacen(
            "</Capabilities>",
            "  <rescap:Capability Name=\"runFullTrust\"/>\n    <uap4:CustomCapability Name=\"Microsoft.coreAppActivation_8wekyb3d8bbwe\"/>\n  </Capabilities>",
            1,
        );
    }
    xml
}

/// Normalizes a legacy UWP `AppxManifest.xml` (`BedrockLauncher`'s `MinecraftManifestPatcher.cs`):
/// rewrites `GameLaunchHelper.exe`/`GDKLaunchShim.exe` -> `Minecraft.Windows.exe`,
/// sets `EntryPoint="Minecraft_Win10.App"`, and strips restricted capabilities for loose sideloading.
pub fn normalize_legacy_uwp_manifest(manifest_xml: &str) -> String {
    let mut xml = manifest_xml
        .replace("GameLaunchHelper.exe", "Minecraft.Windows.exe")
        .replace("GDKLaunchShim.exe", "Minecraft.Windows.exe");
    if let Ok(re_ep) = regex::Regex::new(r#"EntryPoint\s*=\s*"[^"]*""#) {
        xml = re_ep
            .replace(&xml, r#"EntryPoint="Minecraft_Win10.App""#)
            .into_owned();
    }
    if let Ok(re_rescap) = regex::Regex::new(r#"(?s)<rescap:Capability[^>]*/>\s*"#) {
        xml = re_rescap.replace_all(&xml, "").into_owned();
    }
    if let Ok(re_ext) = regex::Regex::new(
        r#"(?s)<desktop6:Extension[^>]*Category="windows\.customInstall"[^>]*>.*?</desktop6:Extension>\s*"#,
    ) {
        xml = re_ext.replace_all(&xml, "").into_owned();
    }
    xml
}

/// Patches a Windows Installer `ServiceInstall.idt` TSV file (from `GameInputRedist.msi`)
/// setting `StartType = "4"` (`SERVICE_DISABLED`) for `GameInputRedistService`,
/// fixing the macOS Sikarugir Wine 11.0 boot hang (`LeviLauncher/internal/gameinput/service_table_darwin.go`).
pub fn patch_gameinput_service_install_idt(idt_text: &str) -> (String, bool) {
    let mut lines: Vec<String> = idt_text.lines().map(str::to_string).collect();
    if lines.len() <= 3 {
        return (idt_text.to_string(), false);
    }
    let headers: Vec<&str> = lines[0].split('\t').collect();
    let name_col = headers.iter().position(|&h| h == "Name");
    let start_col = headers.iter().position(|&h| h == "StartType");
    let (Some(nc), Some(sc)) = (name_col, start_col) else {
        return (idt_text.to_string(), false);
    };

    let mut changed = false;
    for line in lines.iter_mut().skip(3) {
        let mut cols: Vec<String> = line.split('\t').map(str::to_string).collect();
        if cols.get(nc).map(String::as_str) == Some("GameInputRedistService") {
            if let Some(cell) = cols.get_mut(sc) {
                if cell != "4" {
                    *cell = "4".to_string();
                    *line = cols.join("\t");
                    changed = true;
                }
            }
        }
    }
    let mut result = lines.join("\r\n");
    if !result.ends_with("\r\n") {
        result.push_str("\r\n");
    }
    (result, changed)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BedrockLaunchCommand {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub working_dir: PathBuf,
    pub env: BTreeMap<String, String>,
    pub backend_label: String,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchOutcome {
    pub pid: Option<u32>,
    pub backend: String,
    pub notes: Vec<String>,
}

/// Prepares and builds the exact OS-appropriate launch command for a Bedrock instance:
/// - **Windows**: GDK loose / GDK registered / UWP FullTrust / UWP legacy pre-1.19.70.2
/// - **macOS**: Sikarugir / CrossOver Wine + D3DMetal / WineD3D
/// - **Linux**: `mcpelauncher-client` / `mcpelauncher-client32` / Flatpak
pub fn build_launch_command(
    instance_dir: &Path,
    meta: &BedrockVersionMeta,
) -> BedrockResult<BedrockLaunchCommand> {
    let inferred_root = instance_dir
        .parent()
        .and_then(Path::parent)
        .unwrap_or(instance_dir);
    build_launch_command_with_root(inferred_root, instance_dir, meta)
}

pub fn build_launch_command_with_root(
    data_root: &Path,
    instance_dir: &Path,
    meta: &BedrockVersionMeta,
) -> BedrockResult<BedrockLaunchCommand> {
    if cfg!(target_os = "windows") {
        build_windows_launch(instance_dir, meta)
    } else if cfg!(target_os = "macos") {
        build_macos_wine_launch(instance_dir, meta)
    } else {
        match meta.package_type {
            BedrockPackageType::Gdk | BedrockPackageType::Uwp => {
                build_linux_wine_launch(data_root, instance_dir, meta)
            }
            BedrockPackageType::ApkLinux => build_linux_mcpelauncher_launch(instance_dir, meta),
        }
    }
}

/// Executes the built launch command (spawning the game process and verifying it doesn't fail immediately).
pub async fn launch_instance(
    instance_dir: &Path,
    meta: &BedrockVersionMeta,
) -> BedrockResult<LaunchOutcome> {
    let inferred_root = instance_dir
        .parent()
        .and_then(Path::parent)
        .unwrap_or(instance_dir);
    launch_instance_with_root(inferred_root, instance_dir, meta).await
}

const MAX_SESSION_LOG_LINES: usize = 20_000;

#[derive(Debug, Clone)]
pub struct BedrockSessionSnapshot {
    pub instance_id: String,
    pub instance_name: String,
    pub backend: String,
    pub pid: Option<u32>,
    pub running: bool,
    pub exit_code: Option<i32>,
    pub log_path: PathBuf,
    pub lines: Vec<String>,
    pub revision: u64,
}

#[derive(Debug, Clone)]
struct BedrockLiveSession {
    snapshot: BedrockSessionSnapshot,
    prefix_dir: Option<PathBuf>,
    wineserver: Option<PathBuf>,
}

fn live_sessions() -> &'static Mutex<HashMap<String, BedrockLiveSession>> {
    static SESSIONS: OnceLock<Mutex<HashMap<String, BedrockLiveSession>>> = OnceLock::new();
    SESSIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn begin_bedrock_session(instance_id: &str, instance_name: &str, log_path: PathBuf) {
    let Ok(mut map) = live_sessions().lock() else {
        return;
    };
    let prev_rev = map.get(instance_id).map(|s| s.snapshot.revision).unwrap_or(0);
    map.insert(
        instance_id.to_string(),
        BedrockLiveSession {
            snapshot: BedrockSessionSnapshot {
                instance_id: instance_id.to_string(),
                instance_name: instance_name.to_string(),
                backend: String::new(),
                pid: None,
                running: true,
                exit_code: None,
                log_path,
                lines: vec![format!("[launcher] Preparing {instance_name}...")],
                revision: prev_rev + 1,
            },
            prefix_dir: None,
            wineserver: None,
        },
    );
}

pub fn append_bedrock_session_line(instance_id: &str, line: impl Into<String>) {
    let raw = line.into();
    let trimmed = raw.trim_end_matches(&['\r', '\n'][..]);
    if trimmed.is_empty() {
        return;
    }
    let Ok(mut map) = live_sessions().lock() else {
        return;
    };
    let Some(entry) = map.get_mut(instance_id) else {
        return;
    };
    if entry.snapshot.lines.len() >= MAX_SESSION_LOG_LINES {
        let drop_n = entry.snapshot.lines.len() - MAX_SESSION_LOG_LINES + 1;
        entry.snapshot.lines.drain(..drop_n);
    }
    entry.snapshot.lines.push(trimmed.to_string());
    entry.snapshot.revision = entry.snapshot.revision.saturating_add(1);
}

pub fn set_bedrock_session_started(
    instance_id: &str,
    backend: &str,
    pid: Option<u32>,
    prefix_dir: Option<PathBuf>,
    wineserver: Option<PathBuf>,
) {
    let Ok(mut map) = live_sessions().lock() else {
        return;
    };
    let Some(entry) = map.get_mut(instance_id) else {
        return;
    };
    entry.snapshot.backend = backend.to_string();
    entry.snapshot.pid = pid;
    entry.prefix_dir = prefix_dir;
    entry.wineserver = wineserver;
    entry.snapshot.revision = entry.snapshot.revision.saturating_add(1);
}

pub fn finish_bedrock_session(instance_id: &str, exit_code: Option<i32>) {
    let Ok(mut map) = live_sessions().lock() else {
        return;
    };
    let Some(entry) = map.get_mut(instance_id) else {
        return;
    };
    if !entry.snapshot.running {
        return;
    }
    entry.snapshot.running = false;
    entry.snapshot.exit_code = exit_code;
    let msg = match exit_code {
        Some(code) => format!("[launcher] Process exited (code {code})."),
        None => "[launcher] Process stopped.".to_string(),
    };
    entry.snapshot.lines.push(msg);
    entry.snapshot.revision = entry.snapshot.revision.saturating_add(1);
}

pub fn bedrock_session_snapshot(instance_id: &str) -> Option<BedrockSessionSnapshot> {
    live_sessions()
        .lock()
        .ok()
        .and_then(|map| map.get(instance_id).map(|s| s.snapshot.clone()))
}

pub async fn stop_bedrock_instance(instance_id: &str) -> BedrockResult<bool> {
    let target = live_sessions().lock().ok().and_then(|map| {
        map.get(instance_id).map(|s| {
            (
                s.snapshot.running,
                s.snapshot.pid,
                s.prefix_dir.clone(),
                s.wineserver.clone(),
            )
        })
    });
    let Some((running, pid, prefix_dir, wineserver)) = target else {
        return Ok(false);
    };
    if !running {
        return Ok(false);
    }

    append_bedrock_session_line(instance_id, "[launcher] Stop requested by user.");
    #[cfg(unix)]
    if let Some(pid) = pid {
        unsafe {
            libc::kill(pid as libc::pid_t, libc::SIGTERM);
        }
    }
    #[cfg(target_os = "windows")]
    if let Some(pid) = pid {
        let _ = tokio::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .output()
            .await;
    }
    #[cfg(unix)]
    if let (Some(ws), Some(pfx)) = (wineserver, prefix_dir) {
        let _ = tokio::process::Command::new(ws)
            .arg("-k")
            .env("WINEPREFIX", pfx)
            .output()
            .await;
    }
    #[cfg(not(unix))]
    let _ = (prefix_dir, wineserver);

    finish_bedrock_session(instance_id, None);
    Ok(true)
}

pub async fn launch_instance_with_root(
    data_root: &Path,
    instance_dir: &Path,
    meta: &BedrockVersionMeta,
) -> BedrockResult<LaunchOutcome> {
    let instance_id = instance_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_string();
    launch_instance_with_options(data_root, instance_dir, &instance_id, meta, &BTreeMap::new(), None)
        .await
}

pub async fn launch_instance_with_options(
    data_root: &Path,
    instance_dir: &Path,
    instance_id: &str,
    meta: &BedrockVersionMeta,
    extra_env: &BTreeMap<String, String>,
    broker: Option<crate::uwp_auth::UwpAuthBrokerHandle>,
) -> BedrockResult<LaunchOutcome> {
    // On Windows, apply PE32+ patches & legacy UWP symlink redirection before spawning
    #[cfg(target_os = "windows")]
    prepare_windows_prelaunch(instance_dir, meta).await?;

    let mut plan = build_launch_command_with_root(data_root, instance_dir, meta)?;
    for (k, v) in extra_env {
        plan.env.insert(k.clone(), v.clone());
    }
    spawn_and_verify(instance_id, data_root, &plan, broker).await
}

async fn spawn_and_verify(
    instance_id: &str,
    data_root: &Path,
    plan: &BedrockLaunchCommand,
    broker: Option<crate::uwp_auth::UwpAuthBrokerHandle>,
) -> BedrockResult<LaunchOutcome> {
    use std::process::Stdio;
    use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncSeekExt as _, AsyncWriteExt as _, BufReader};

    let log_dir = plan.working_dir.join(".levilauncher");
    let _ = std::fs::create_dir_all(&log_dir);
    let log_path = log_dir.join("last-launch.log");
    let shim_log_path = log_dir.join("uwp-shim.log");
    let has_shim_log = plan.env.contains_key("MC_UWP_LOG_PATH");
    if has_shim_log {
        let _ = std::fs::File::create(&shim_log_path);
    }

    let log_file = tokio::fs::File::create(&log_path)
        .await
        .ok()
        .map(|f| std::sync::Arc::new(tokio::sync::Mutex::new(f)));

    if let Some(ref f) = log_file
        && let Some(snap) = bedrock_session_snapshot(instance_id)
    {
        let mut guard = f.lock().await;
        for line in snap.lines {
            let _ = guard.write_all(format!("{line}\n").as_bytes()).await;
        }
    }

    let header_lines = [
        format!("[launcher] Backend: {}", plan.backend_label),
        format!("[launcher] Working dir: {}", plan.working_dir.display()),
        format!(
            "[launcher] Command: {} {}",
            plan.program.display(),
            plan.args.join(" ")
        ),
    ];
    for line in &header_lines {
        if let Some(ref f) = log_file {
            let mut guard = f.lock().await;
            let _ = guard.write_all(format!("{line}\n").as_bytes()).await;
        }
        append_bedrock_session_line(instance_id, line.clone());
    }

    let mut cmd = tokio::process::Command::new(&plan.program);
    cmd.args(&plan.args)
        .current_dir(&plan.working_dir)
        .envs(&plan.env)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd.spawn().map_err(|e| BedrockError::Platform {
        code: "ERR_SPAWN_FAILED".into(),
        message: format!("failed to start {}: {e}", plan.program.display()),
    })?;
    let pid = child.id();
    let prefix_dir = plan.env.get("WINEPREFIX").map(PathBuf::from);
    let wineserver = crate::gdk_linux::find_gdk_proton(data_root)
        .and_then(|p| crate::uwp_linux::find_wineserver_binary(&p));
    set_bedrock_session_started(instance_id, &plan.backend_label, pid, prefix_dir, wineserver);

    async fn drain_stream<R: tokio::io::AsyncRead + Unpin>(
        stream: Option<R>,
        tag: &'static str,
        instance_id: String,
        log: Option<std::sync::Arc<tokio::sync::Mutex<tokio::fs::File>>>,
    ) -> String {
        const MAX_TAIL_BYTES: usize = 64 * 1024;
        let Some(s) = stream else {
            return String::new();
        };
        let mut reader = BufReader::new(s);
        let mut line = Vec::new();
        let mut tail = String::new();
        while let Ok(n) = reader.read_until(b'\n', &mut line).await {
            if n == 0 {
                break;
            }
            let text = String::from_utf8_lossy(&line);
            let formatted = format!("[{tag}] {}", text.trim_end_matches(&['\r', '\n'][..]));
            append_bedrock_session_line(&instance_id, formatted.clone());
            if let Some(ref f) = log {
                let mut guard = f.lock().await;
                let _ = guard.write_all(format!("{formatted}\n").as_bytes()).await;
            }
            tail.push_str(&text);
            if tail.len() > MAX_TAIL_BYTES {
                let mut cut = tail.len() - MAX_TAIL_BYTES;
                while cut < tail.len() && !tail.is_char_boundary(cut) {
                    cut += 1;
                }
                tail.drain(..cut);
            }
            line.clear();
        }
        tail.trim().to_string()
    }

    async fn tail_shim_log(
        shim_path: PathBuf,
        instance_id: String,
        log: Option<std::sync::Arc<tokio::sync::Mutex<tokio::fs::File>>>,
        mut stop_rx: tokio::sync::watch::Receiver<bool>,
    ) {
        let mut offset = 0u64;
        let mut pending = Vec::<u8>::new();
        let mut final_pass = false;
        loop {
            if let Ok(mut f) = tokio::fs::File::open(&shim_path).await {
                if let Ok(meta) = f.metadata().await
                    && meta.len() < offset
                {
                    offset = 0;
                    pending.clear();
                }
                if f.seek(std::io::SeekFrom::Start(offset)).await.is_ok() {
                    let mut chunk = Vec::new();
                    if let Ok(n) = f.read_to_end(&mut chunk).await
                        && n > 0
                    {
                        offset = offset.saturating_add(n as u64);
                        pending.extend_from_slice(&chunk);
                        while let Some(pos) = pending.iter().position(|&b| b == b'\n') {
                            let raw_line: Vec<u8> = pending.drain(..=pos).collect();
                            let line_text = String::from_utf8_lossy(&raw_line)
                                .trim_end_matches(&['\r', '\n'][..])
                                .to_string();
                            if !line_text.is_empty() {
                                append_bedrock_session_line(&instance_id, line_text.clone());
                                if let Some(ref lf) = log {
                                    let mut guard = lf.lock().await;
                                    let _ = guard
                                        .write_all(format!("{line_text}\n").as_bytes())
                                        .await;
                                }
                            }
                        }
                    }
                }
            }
            if final_pass {
                if !pending.is_empty() {
                    let rem = String::from_utf8_lossy(&pending)
                        .trim_end_matches(&['\r', '\n'][..])
                        .to_string();
                    pending.clear();
                    if !rem.is_empty() {
                        append_bedrock_session_line(&instance_id, rem.clone());
                        if let Some(ref lf) = log {
                            let mut guard = lf.lock().await;
                            let _ = guard.write_all(format!("{rem}\n").as_bytes()).await;
                        }
                    }
                }
                break;
            }
            if *stop_rx.borrow() {
                final_pass = true;
                continue;
            }
            tokio::select! {
                _ = stop_rx.changed() => {
                    final_pass = true;
                }
                _ = tokio::time::sleep(std::time::Duration::from_millis(150)) => {}
            }
        }
    }

    let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
    let drain_out = tokio::spawn(drain_stream(
        child.stdout.take(),
        "stdout",
        instance_id.to_string(),
        log_file.clone(),
    ));
    let drain_err = tokio::spawn(drain_stream(
        child.stderr.take(),
        "stderr",
        instance_id.to_string(),
        log_file.clone(),
    ));
    let shim_tailer = has_shim_log.then(|| {
        tokio::spawn(tail_shim_log(
            shim_log_path,
            instance_id.to_string(),
            log_file.clone(),
            stop_rx,
        ))
    });

    tokio::select! {
        status_res = child.wait() => {
            let _ = stop_tx.send(true);
            let err_text = drain_err.await.unwrap_or_default();
            let out_text = drain_out.await.unwrap_or_default();
            if let Some(t) = shim_tailer {
                let _ = t.await;
            }
            drop(broker);
            let status = status_res.map_err(|e| {
                finish_bedrock_session(instance_id, Some(1));
                BedrockError::Platform {
                    code: "ERR_LAUNCH_FAILED".into(),
                    message: format!("failed waiting for {}: {e}", plan.program.display()),
                }
            })?;
            finish_bedrock_session(instance_id, status.code());
            if !status.success() {
                let detail = if !err_text.is_empty() {
                    err_text
                } else if !out_text.is_empty() {
                    out_text
                } else {
                    format!("process exited immediately with status {status}")
                };
                return Err(BedrockError::Platform {
                    code: "ERR_LAUNCH_FAILED".into(),
                    message: format!(
                        "{} exited immediately ({status}): {detail}",
                        plan.program.display()
                    ),
                });
            }
            Ok(LaunchOutcome {
                pid,
                backend: plan.backend_label.clone(),
                notes: plan.notes.clone(),
            })
        }
        _ = tokio::time::sleep(std::time::Duration::from_millis(650)) => {
            let id_owned = instance_id.to_string();
            tokio::spawn(async move {
                let status = child.wait().await.ok();
                let _ = stop_tx.send(true);
                let _ = drain_out.await;
                let _ = drain_err.await;
                if let Some(t) = shim_tailer {
                    let _ = t.await;
                }
                drop(broker);
                finish_bedrock_session(&id_owned, status.and_then(|s| s.code()));
            });
            Ok(LaunchOutcome {
                pid,
                backend: plan.backend_label.clone(),
                notes: plan.notes.clone(),
            })
        }
    }
}

fn build_windows_launch(
    instance_dir: &Path,
    meta: &BedrockVersionMeta,
) -> BedrockResult<BedrockLaunchCommand> {
    let mut env = meta.parsed_env_vars();
    let mut notes = Vec::new();

    match meta.package_type {
        BedrockPackageType::Gdk => {
            if meta.registered {
                let uri = if meta.enable_editor_mode && meta.supports_editor_mode() {
                    format!("{}://creator/?Editor=true", meta.channel.protocol_scheme())
                } else {
                    format!("{}://", meta.channel.protocol_scheme())
                };
                notes.push(format!("Launching registered GDK package via {uri}"));
                Ok(BedrockLaunchCommand {
                    program: PathBuf::from("cmd.exe"),
                    args: vec!["/C".into(), "start".into(), "".into(), uri],
                    working_dir: instance_dir.to_path_buf(),
                    env,
                    backend_label: "Windows GDK (Registered)".into(),
                    notes,
                })
            } else {
                let exe = find_windows_executable(instance_dir).ok_or_else(|| {
                    BedrockError::NotFound(format!(
                        "Minecraft.Windows.exe not found in {}",
                        instance_dir.display()
                    ))
                })?;
                let mut args: Vec<String> = meta
                    .launch_args
                    .split_whitespace()
                    .map(str::to_string)
                    .collect();
                if meta.enable_editor_mode && meta.supports_editor_mode() {
                    args.push("-Editor".into());
                    args.push("true".into());
                }
                if meta.enable_isolation {
                    env.insert(
                        "LEVI_ISOLATION_DIR".into(),
                        instance_dir.to_string_lossy().into_owned(),
                    );
                }
                notes.push("Launching loose Windows GDK executable directly".into());
                Ok(BedrockLaunchCommand {
                    program: exe,
                    args,
                    working_dir: instance_dir.to_path_buf(),
                    env,
                    backend_label: "Windows GDK (Loose)".into(),
                    notes,
                })
            }
        }
        BedrockPackageType::Uwp => {
            let aumid = format!("{}!App", meta.channel.uwp_family_name());
            if meta.enable_editor_mode && meta.supports_editor_mode() {
                let uri = format!("{}:?Editor=true", meta.channel.protocol_scheme());
                notes.push(format!("Launching UWP Editor via protocol {uri}"));
                Ok(BedrockLaunchCommand {
                    program: PathBuf::from("explorer.exe"),
                    args: vec![uri],
                    working_dir: instance_dir.to_path_buf(),
                    env,
                    backend_label: "Windows UWP (Editor)".into(),
                    notes,
                })
            } else {
                if !meta.supports_levi_uwp_isolation() || meta.use_legacy_uwp_symlink {
                    notes.push(
                        "Using BedrockLauncher legacy UWP symlink save redirection (pre-1.19.70.2 compatible)".into(),
                    );
                } else {
                    notes.push("Using LeviLauncher UWP x64 COM ApplicationData isolation".into());
                }
                Ok(BedrockLaunchCommand {
                    program: PathBuf::from("explorer.exe"),
                    args: vec![format!("shell:AppsFolder\\{aumid}")],
                    working_dir: instance_dir.to_path_buf(),
                    env,
                    backend_label: "Windows UWP (Appx)".into(),
                    notes,
                })
            }
        }
        BedrockPackageType::ApkLinux => Err(BedrockError::Platform {
            code: "ERR_WRONG_PLATFORM".into(),
            message: "Linux APK instances require Linux/macOS mcpelauncher".into(),
        }),
    }
}

#[cfg(target_os = "windows")]
async fn prepare_windows_prelaunch(
    instance_dir: &Path,
    meta: &BedrockVersionMeta,
) -> BedrockResult<()> {
    if let Some(exe) = find_windows_executable(instance_dir) {
        let arch = inspect_pe_arch(&exe)?;
        if meta.package_type == BedrockPackageType::Gdk {
            let _ = set_pe_subsystem(&exe, meta.enable_console);
            if arch == PeArch::X64 && instance_dir.join("LeviLauncher.dll").is_file() {
                let _ = patch_import_table(&exe, "LeviLauncher.dll", "LeviLauncherEntry");
            }
        } else if meta.package_type == BedrockPackageType::Uwp {
            if arch == PeArch::X64
                && instance_dir.join("LeviLauncher.dll").is_file()
                && (meta.enable_console || meta.supports_levi_uwp_isolation())
            {
                let _ = patch_import_table(&exe, "LeviLauncher.dll", "LeviLauncherEntry");
            }
            if meta.enable_isolation && (meta.use_legacy_uwp_symlink || !meta.supports_levi_uwp_isolation()) {
                redirect_legacy_uwp_save_data(instance_dir, meta)?;
            }
        }
    }
    Ok(())
}

/// BedrockLauncher pre-1.19.70.2 UWP symlink save redirection (`PackageHandler.cs::RedirectSaveData`).
#[cfg(target_os = "windows")]
fn redirect_legacy_uwp_save_data(
    instance_dir: &Path,
    meta: &BedrockVersionMeta,
) -> BedrockResult<()> {
    let Some(base) = directories::BaseDirs::new() else {
        return Ok(());
    };
    let family = meta.channel.uwp_family_name();
    let local_state = base
        .data_local_dir()
        .join("Packages")
        .join(family)
        .join("LocalState");
    let games_dir = local_state.join("games");
    let com_mojang = games_dir.join("com.mojang");
    let target = instance_dir.join("packageData").join("games").join("com.mojang");
    std::fs::create_dir_all(&target)?;
    std::fs::create_dir_all(&games_dir)?;

    if com_mojang.exists() {
        let meta_fs = std::fs::symlink_metadata(&com_mojang)?;
        if meta_fs.file_type().is_symlink() {
            let _ = std::fs::remove_dir(&com_mojang);
        } else {
            let mut backup = games_dir.join("com.mojang.default");
            let mut n = 1usize;
            while backup.exists() {
                backup = games_dir.join(format!("com.mojang.default_{n}"));
                n += 1;
            }
            std::fs::rename(&com_mojang, &backup)?;
        }
    }
    std::os::windows::fs::symlink_dir(&target, &com_mojang)?;
    Ok(())
}

/// Registers a Windows UWP or GDK instance via `Add-AppxPackage -Register`.
/// Automatically restores `gamelaunchhelper.dll` before unregistration to protect Gaming Services.
pub async fn register_windows_package(
    instance_dir: &Path,
    meta: &BedrockVersionMeta,
) -> BedrockResult<String> {
    if !cfg!(target_os = "windows") {
        return Err(BedrockError::Platform {
            code: "ERR_WINDOWS_ONLY".into(),
            message: "Appx/GDK package registration is only available on Windows".into(),
        });
    }
    let manifest_path = instance_dir.join("AppxManifest.xml");
    if !manifest_path.is_file() {
        return Err(BedrockError::NotFound(format!(
            "AppxManifest.xml not found in {}",
            instance_dir.display()
        )));
    }

    // Save original manifest bytes so we can restore byte-for-byte after registration
    let original_manifest = tokio::fs::read(&manifest_path).await?;
    let sccd_path = instance_dir.join("CustomCapability.SCCD");
    let original_xml = String::from_utf8_lossy(&original_manifest);

    let patched_xml = if meta.legacy_uwp_manifest_compat {
        normalize_legacy_uwp_manifest(&original_xml)
    } else {
        tokio::fs::write(&sccd_path, CUSTOM_CAPABILITY_SCCD).await?;
        patch_appx_manifest_full_trust(&original_xml)
    };
    tokio::fs::write(&manifest_path, patched_xml.as_bytes()).await?;

    let ps_cmd = format!(
        "Add-AppxPackage -ForceApplicationShutdown -ForceUpdateFromAnyVersion -Register '{}'",
        manifest_path.display()
    );
    let output = tokio::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &ps_cmd])
        .output()
        .await;

    // Always restore original manifest byte-for-byte & remove temporary SCCD
    let _ = tokio::fs::write(&manifest_path, &original_manifest).await;
    let _ = tokio::fs::remove_file(&sccd_path).await;

    let output = output?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if let Some(hr) = decode_uwp_hresult(&stderr) {
            return Err(BedrockError::Platform {
                code: hr.code.into(),
                message: format!("{} ({}): {}", hr.code, hr.hresult, hr.hint),
            });
        }
        return Err(BedrockError::Platform {
            code: "ERR_REGISTER_FAILED".into(),
            message: stderr.trim().to_string(),
        });
    }

    Ok("Registered successfully".to_string())
}

/// Unregisters a Windows package while preserving application data and restoring `gamelaunchhelper.dll`.
pub async fn unregister_windows_package(
    instance_dir: &Path,
    package_full_name: &str,
) -> BedrockResult<()> {
    let _ = restore_gamelaunchhelper_dll(instance_dir);
    if !cfg!(target_os = "windows") {
        return Err(BedrockError::Platform {
            code: "ERR_WINDOWS_ONLY".into(),
            message: "Appx unregistration is only available on Windows".into(),
        });
    }
    let ps_cmd = format!(
        "Remove-AppxPackage -Package '{package_full_name}' -PreserveApplicationData"
    );
    let output = tokio::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &ps_cmd])
        .output()
        .await?;
    if !output.status.success() {
        return Err(BedrockError::Platform {
            code: "ERR_UNREGISTER_FAILED".into(),
            message: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    Ok(())
}

// =============================================================================
// macOS Wine / GDK Runner (`LeviLauncher` `events_darwin.go` + `gameruntime`)
// =============================================================================

pub fn detect_macos_wine_runtime(pref: WineRuntimeKind) -> Option<(WineRuntimeKind, PathBuf, PathBuf)> {
    let candidates: Vec<(WineRuntimeKind, PathBuf, PathBuf)> = vec![
        (
            WineRuntimeKind::CrossOver,
            PathBuf::from("/Applications/CrossOver.app/Contents/SharedSupport/CrossOver/bin/cxbottle"),
            PathBuf::from("/Applications/CrossOver.app/Contents/SharedSupport/CrossOver/bin/wine"),
        ),
        (
            WineRuntimeKind::Sikarugir,
            PathBuf::from("/Applications/LeviLauncherWine.app/Contents/MacOS/wineskinlauncher"),
            PathBuf::from("/Applications/LeviLauncherWine.app/Contents/SharedSupport/wine/bin/wine"),
        ),
        (
            WineRuntimeKind::SystemWine,
            PathBuf::from("/opt/homebrew/bin/wine"),
            PathBuf::from("/opt/homebrew/bin/wine"),
        ),
        (
            WineRuntimeKind::SystemWine,
            PathBuf::from("/usr/local/bin/wine"),
            PathBuf::from("/usr/local/bin/wine"),
        ),
    ];

    for (kind, launcher, wine_bin) in candidates {
        if pref != WineRuntimeKind::Auto && pref != kind {
            continue;
        }
        if launcher.is_file() || wine_bin.is_file() {
            let bin = if wine_bin.is_file() { wine_bin } else { launcher };
            return Some((kind, bin, instance_default_wine_prefix()));
        }
    }
    None
}

fn instance_default_wine_prefix() -> PathBuf {
    directories::BaseDirs::new()
        .map(|b| b.data_dir().join("LeviLauncher").join("wineprefix"))
        .unwrap_or_else(|| PathBuf::from("/tmp/levilauncher-wineprefix"))
}

fn build_macos_wine_launch(
    instance_dir: &Path,
    meta: &BedrockVersionMeta,
) -> BedrockResult<BedrockLaunchCommand> {
    if meta.package_type == BedrockPackageType::ApkLinux {
        return build_linux_mcpelauncher_launch(instance_dir, meta);
    }

    let exe = find_windows_executable(instance_dir).ok_or_else(|| {
        BedrockError::NotFound(format!(
            "Minecraft.Windows.exe not found in {}",
            instance_dir.display()
        ))
    })?;

    let (kind, wine_bin, prefix) = detect_macos_wine_runtime(meta.wine_runtime).ok_or_else(|| {
        BedrockError::Platform {
            code: "ERR_WINE_NOT_FOUND".into(),
            message: "No macOS Wine runtime (CrossOver, Sikarugir, or Homebrew Wine) found.".into(),
        }
    })?;

    let mut env = meta.parsed_env_vars();
    env.insert("WINEPREFIX".into(), prefix.to_string_lossy().into_owned());
    env.insert("WINEDEBUG".into(), "-all".into());
    env.insert("XGR_MODS".into(), "0".into());
    env.insert("LEVI_WINE_INPUT_FIX".into(), "1".into());
    env.insert("XGR_SIGNIN_NOMSGBOX".into(), "0".into());
    env.insert(
        "MICROSOFT_WINDOWSAPPRUNTIME_BOOTSTRAP_INITIALIZE_SHOWUI".into(),
        "0".into(),
    );
    env.insert(
        "MICROSOFT_WINDOWSAPPRUNTIME_BOOTSTRAP_INITIALIZE_FAILFAST".into(),
        "0".into(),
    );
    env.insert(
        "MICROSOFT_WINDOWSAPPRUNTIME_DEPLOYMENT_INITIALIZE_ONERRORSHOWUI".into(),
        "0".into(),
    );
    env.insert("NO_PROXY".into(), "localhost,127.0.0.1,::1".into());

    if meta.wine_d3d_metal {
        env.insert(
            "WINEDLLOVERRIDES".into(),
            "d3d11,d3d12,d3d12core,dxgi=n,b;mscoree,mshtml=".into(),
        );
    } else {
        env.insert(
            "WINEDLLOVERRIDES".into(),
            "d3d11,d3d12,d3d12core,dxgi=b;mscoree,mshtml=".into(),
        );
    }
    match meta.wine_sync_mode {
        WineSyncMode::Msync => {
            env.insert("WINEMSYNC".into(), "1".into());
        }
        WineSyncMode::Esync => {
            env.insert("WINEESYNC".into(), "1".into());
        }
        WineSyncMode::None => {}
    }

    let mut args = vec![exe.to_string_lossy().into_owned()];
    if meta.enable_editor_mode && meta.supports_editor_mode() {
        args.push("-Editor".into());
        args.push("true".into());
    }
    args.extend(meta.launch_args.split_whitespace().map(str::to_string));

    Ok(BedrockLaunchCommand {
        program: wine_bin,
        args,
        working_dir: instance_dir.to_path_buf(),
        env,
        backend_label: format!("macOS Wine/GDK ({kind:?})"),
        notes: vec![format!(
            "Renderer: {} | Sync: {:?}",
            if meta.wine_d3d_metal {
                "D3DMetal"
            } else {
                "WineD3D"
            },
            meta.wine_sync_mode
        )],
    })
}

// =============================================================================
// Linux `mcpelauncher-client` Runner (`minecraft-linux/mcpelauncher-manifest`)
// =============================================================================

pub fn find_linux_apk_abi(instance_dir: &Path) -> Option<String> {
    let lib_dir = instance_dir.join("lib");
    let preferred_abi = if cfg!(target_arch = "aarch64") {
        ["arm64-v8a", "armeabi-v7a", "x86_64", "x86"]
    } else {
        ["x86_64", "x86", "arm64-v8a", "armeabi-v7a"]
    };
    preferred_abi
        .iter()
        .find(|abi| lib_dir.join(abi).join("libminecraftpe.so").is_file())
        .map(|abi| (*abi).to_string())
}

fn is_executable_file(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(path) {
            return meta.permissions().mode() & 0o111 != 0;
        }
        false
    }
    #[cfg(not(unix))]
    {
        true
    }
}

pub fn find_binary_in_path(name: &str) -> Option<PathBuf> {
    let mut candidates = vec![
        PathBuf::from(format!("/usr/bin/{name}")),
        PathBuf::from(format!("/usr/local/bin/{name}")),
        PathBuf::from(format!("/opt/mcpelauncher/bin/{name}")),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        candidates.push(PathBuf::from(home).join(".local/bin").join(name));
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            candidates.push(dir.join(name));
        }
    }
    candidates.into_iter().find(|p| is_executable_file(p))
}

pub fn is_flatpak_app_installed(app_id: &str) -> bool {
    if Path::new("/var/lib/flatpak/app")
        .join(app_id)
        .join("current/active")
        .exists()
    {
        return true;
    }
    if let Some(home) = std::env::var_os("HOME") {
        if PathBuf::from(home)
            .join(".local/share/flatpak/app")
            .join(app_id)
            .join("current/active")
            .exists()
        {
            return true;
        }
    }
    let Some(flatpak) = find_binary_in_path("flatpak") else {
        return false;
    };
    std::process::Command::new(flatpak)
        .args(["info", app_id])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn detect_mcpelauncher_binary(instance_dir: &Path) -> Option<(PathBuf, Vec<String>, String)> {
    let detected_abi = find_linux_apk_abi(instance_dir).unwrap_or_else(|| "x86_64".to_string());

    let bin_name = match detected_abi.as_str() {
        "x86" | "armeabi-v7a" if cfg!(target_pointer_width = "64") => "mcpelauncher-client32",
        _ => "mcpelauncher-client",
    };

    // 1. Search PATH & common Linux install locations
    if let Some(path) =
        find_binary_in_path(bin_name).or_else(|| find_binary_in_path("mcpelauncher-client"))
    {
        return Some((path, Vec::new(), detected_abi));
    }

    // 2. Fallback: Flatpak `io.mrarm.mcpelauncher` (only if actually installed)
    if let Some(flatpak) = find_binary_in_path("flatpak") {
        if is_flatpak_app_installed("io.mrarm.mcpelauncher") {
            return Some((
                flatpak,
                vec![
                    "run".into(),
                    "--command=mcpelauncher-client".into(),
                    "io.mrarm.mcpelauncher".into(),
                ],
                detected_abi,
            ));
        }
    }

    None
}

fn build_linux_mcpelauncher_launch(
    instance_dir: &Path,
    meta: &BedrockVersionMeta,
) -> BedrockResult<BedrockLaunchCommand> {
    let abi = find_linux_apk_abi(instance_dir).ok_or_else(|| BedrockError::Platform {
        code: "ERR_MISSING_GAME_FILES".into(),
        message: format!(
            "No Bedrock Android game files (lib/<abi>/libminecraftpe.so) found in {}. Use Install Package to import a Minecraft Bedrock .apk / .xapk file for this instance.",
            instance_dir.display()
        ),
    })?;

    let (program, mut args, _) = detect_mcpelauncher_binary(instance_dir).ok_or_else(|| {
        BedrockError::Platform {
            code: "ERR_MCPELAUNCHER_NOT_FOUND".into(),
            message: "mcpelauncher-client not found. Install mcpelauncher-client or the `io.mrarm.mcpelauncher` Flatpak (`flatpak install flathub io.mrarm.mcpelauncher`) to launch Bedrock APK instances on Linux.".into(),
        }
    })?;

    if program.file_name().and_then(|s| s.to_str()) == Some("flatpak") {
        if let Some(pos) = args.iter().position(|a| a == "io.mrarm.mcpelauncher") {
            args.insert(pos, format!("--filesystem={}", instance_dir.display()));
        }
    }

    let data_dir = instance_dir.join("data");
    let cache_dir = instance_dir.join("cache");
    let _ = std::fs::create_dir_all(&data_dir);
    let _ = std::fs::create_dir_all(&cache_dir);

    args.push("-dg".into());
    args.push(instance_dir.to_string_lossy().into_owned());
    args.push("-dd".into());
    args.push(data_dir.to_string_lossy().into_owned());
    args.push("-dc".into());
    args.push(cache_dir.to_string_lossy().into_owned());
    args.push("-ww".into());
    args.push(meta.mcpe_window_width.to_string());
    args.push("-wh".into());
    args.push(meta.mcpe_window_height.to_string());

    if meta.mcpe_texture_patch {
        args.push("-tp".into());
        args.push("1".into());
    }
    if meta.mcpe_force_opengl_es {
        args.push("-fes".into());
    }
    let mods_dir = instance_dir.join("mods");
    if mods_dir.is_dir() {
        args.push("-m".into());
        args.push(mods_dir.to_string_lossy().into_owned());
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        args.push("-v8f".into());
        args.push("--jitless".into());
    }
    args.extend(meta.launch_args.split_whitespace().map(str::to_string));

    Ok(BedrockLaunchCommand {
        program,
        args,
        working_dir: instance_dir.to_path_buf(),
        env: meta.parsed_env_vars(),
        backend_label: format!("mcpelauncher ({abi})"),
        notes: vec![format!("Extracted APK ABI: {abi}")],
    })
}

fn build_linux_wine_launch(
    data_root: &Path,
    instance_dir: &Path,
    meta: &BedrockVersionMeta,
) -> BedrockResult<BedrockLaunchCommand> {
    let exe = find_windows_executable(instance_dir).ok_or_else(|| BedrockError::Platform {
        code: "ERR_MISSING_GAME_FILES".into(),
        message: format!(
            "Minecraft.Windows.exe not found in {}. Download the version from the catalog or install a Bedrock package first.",
            instance_dir.display()
        ),
    })?;
    let exe_dir = exe.parent().unwrap_or(instance_dir);

    let mut game_args = Vec::new();
    if meta.enable_editor_mode && meta.supports_editor_mode() {
        game_args.push("-Editor".into());
        game_args.push("true".into());
    }
    game_args.extend(meta.launch_args.split_whitespace().map(str::to_string));

    let mut env = meta.parsed_env_vars();
    if meta.package_type == BedrockPackageType::Uwp {
        let pkg_data = instance_dir.join("packageData");
        let _ = std::fs::create_dir_all(pkg_data.join("LocalState"));
        let _ = std::fs::create_dir_all(pkg_data.join("LocalCache"));
        let shim_log = instance_dir.join(".levilauncher").join("uwp-shim.log");
        env.entry("MC_UWP_DATA_DIR".into())
            .or_insert_with(|| crate::uwp_linux::linux_path_to_wine_z(&pkg_data));
        env.entry("MC_UWP_LOG_PATH".into())
            .or_insert_with(|| crate::uwp_linux::linux_path_to_wine_z(&shim_log));
        env.entry("WINEDLLOVERRIDES".into())
            .or_insert_with(|| crate::uwp_linux::UWP_DLL_OVERRIDES.to_string());
    }

    let (base_program, base_args, backend_label, mut notes) =
        if let Some(proton_dir) = crate::gdk_linux::find_gdk_proton(data_root) {
            let compat = instance_dir.join("compatdata");
            let pfx = compat.join("pfx");
            let _ = std::fs::create_dir_all(&pfx);
            let _ = std::fs::create_dir_all(crate::gdk_linux::runtime_dir(data_root));
            env.insert(
                "STEAM_COMPAT_DATA_PATH".into(),
                compat.to_string_lossy().into_owned(),
            );
            env.insert(
                "STEAM_COMPAT_CLIENT_INSTALL_PATH".into(),
                crate::gdk_linux::runtime_dir(data_root)
                    .to_string_lossy()
                    .into_owned(),
            );
            env.insert(
                "WINEPREFIX".into(),
                pfx.to_string_lossy().into_owned(),
            );
            env.insert("PROTON_USE_WOW64".into(), "1".into());
            env.insert("PROTON_NO_ESYNC".into(), "0".into());
            env.entry("WINEDEBUG".into()).or_insert_with(|| "-all".into());
            env.insert("XGR_MODS".into(), "0".into());

            if meta.package_type == BedrockPackageType::Uwp {
                env.entry("WINEDLLPATH".into()).or_insert_with(|| {
                    proton_dir
                        .join("files/lib/wine")
                        .to_string_lossy()
                        .into_owned()
                });
                if let Some(wine_bin) = crate::uwp_linux::find_wine_binary(&proton_dir) {
                    (
                        wine_bin,
                        Vec::new(),
                        "Linux UWP Compat (GDK-Proton)".to_string(),
                        vec![
                            format!("GDK-Proton: {}", proton_dir.display()),
                            "Minimal Linux UWP shim active (no Microsoft Store ClipSVC DRM)".into(),
                        ],
                    )
                } else {
                    let python = find_binary_in_path("python3")
                        .unwrap_or_else(|| PathBuf::from("python3"));
                    let proton_script = proton_dir.join("proton");
                    (
                        python,
                        vec![
                            proton_script.to_string_lossy().into_owned(),
                            "run".into(),
                        ],
                        "Linux UWP Compat (GDK-Proton)".to_string(),
                        vec![
                            format!("GDK-Proton: {}", proton_dir.display()),
                            "Minimal Linux UWP shim active (no Microsoft Store ClipSVC DRM)".into(),
                        ],
                    )
                }
            } else {
                let python = find_binary_in_path("python3")
                    .unwrap_or_else(|| PathBuf::from("python3"));
                let proton_script = proton_dir.join("proton");
                (
                    python,
                    vec![
                        proton_script.to_string_lossy().into_owned(),
                        "run".into(),
                    ],
                    "Linux GDK-Proton".to_string(),
                    vec![format!("GDK-Proton: {}", proton_dir.display())],
                )
            }
        } else {
            let wine = find_binary_in_path("wine64")
                .or_else(|| find_binary_in_path("wine"))
                .ok_or_else(|| BedrockError::Platform {
                    code: "ERR_WINE_NOT_FOUND".into(),
                    message: "Neither GDK-Proton nor system Wine was found.".into(),
                })?;
            let prefix = instance_dir.join("wineprefix");
            let _ = std::fs::create_dir_all(&prefix);
            env.insert("WINEPREFIX".into(), prefix.to_string_lossy().into_owned());
            env.insert("WINEDEBUG".into(), "-all".into());
            (
                wine,
                Vec::new(),
                "Linux Wine".to_string(),
                vec![format!("Wine prefix: {}", prefix.display())],
            )
        };

    if crate::gdk_linux::has_xodus_package_cache(exe_dir) {
        if !crate::gdk_linux::is_xodus_signed_in(data_root) {
            return Err(BedrockError::Platform {
                code: "ERR_XODUS_LOGIN".into(),
                message: "Microsoft Store sign-in is required to decrypt and launch this GDK build. Sign in under Bedrock Hub -> Microsoft Store.".into(),
            });
        }
        let xodus_bin = crate::gdk_linux::xodus_bin_path(data_root);
        if !xodus_bin.is_file() {
            return Err(BedrockError::Platform {
                code: "ERR_XODUS_MISSING".into(),
                message: format!("xodus-cli not found at {}", xodus_bin.display()),
            });
        }
        let mut proton_argv = vec![base_program.to_string_lossy().into_owned()];
        proton_argv.extend(base_args);
        let orig_env = BTreeMap::from([
            ("HOME".to_string(), std::env::var("HOME").ok()),
            ("XDG_DATA_HOME".to_string(), std::env::var("XDG_DATA_HOME").ok()),
            ("XDG_CACHE_HOME".to_string(), std::env::var("XDG_CACHE_HOME").ok()),
            ("XDG_STATE_HOME".to_string(), std::env::var("XDG_STATE_HOME").ok()),
            (
                "WEBKIT_DISABLE_DMABUF_RENDERER".to_string(),
                std::env::var("WEBKIT_DISABLE_DMABUF_RENDERER").ok(),
            ),
            (
                "WEBKIT_A11Y_BUS_ADDRESS".to_string(),
                std::env::var("WEBKIT_A11Y_BUS_ADDRESS").ok(),
            ),
            ("XAUTHORITY".to_string(), std::env::var("XAUTHORITY").ok()),
        ]);
        let wrapper = crate::gdk_linux::prepare_xodus_launch_wrapper(
            instance_dir,
            &proton_argv,
            &game_args,
            &orig_env,
        )?;
        for (k, v) in crate::gdk_linux::xodus_isolated_env(data_root)? {
            env.insert(k, v);
        }
        notes.push("Decryption: xodus-cli runtime streaming".into());
        return Ok(BedrockLaunchCommand {
            program: xodus_bin,
            args: vec![
                "run".into(),
                exe_dir.to_string_lossy().into_owned(),
                wrapper.to_string_lossy().into_owned(),
            ],
            working_dir: exe_dir.to_path_buf(),
            env,
            backend_label,
            notes,
        });
    }

    let mut args = base_args;
    args.push(exe.to_string_lossy().into_owned());
    args.extend(game_args);

    Ok(BedrockLaunchCommand {
        program: base_program,
        args,
        working_dir: exe_dir.to_path_buf(),
        env,
        backend_label,
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patches_uwp_manifests_and_gameinput_idt() {
        let base = r#"<Package Identity="x"><Applications><Application Id="App" Executable="GameLaunchHelper.exe" EntryPoint="Old"/></Applications><Capabilities><Capability Name="internetClient"/></Capabilities></Package>"#;
        let ft = patch_appx_manifest_full_trust(base);
        assert!(ft.contains("uap10:TrustLevel=\"mediumIL\""));
        assert!(ft.contains("rescap:Capability Name=\"runFullTrust\""));

        let legacy = normalize_legacy_uwp_manifest(&ft);
        assert!(legacy.contains("Minecraft.Windows.exe"));
        assert!(legacy.contains("EntryPoint=\"Minecraft_Win10.App\""));
        assert!(!legacy.contains("runFullTrust"));

        let idt = "ServiceInstall\tName\tStartType\r\ns72\ts255\ti4\r\nServiceInstall\tServiceInstall\r\nSvc1\tGameInputRedistService\t2\r\n";
        let (patched, changed) = patch_gameinput_service_install_idt(idt);
        assert!(changed);
        assert!(patched.contains("Svc1\tGameInputRedistService\t4"));

        let hr = decode_uwp_hresult("Deployment failed with HRESULT: 0x80073CFF").unwrap();
        assert_eq!(hr.code, "ERR_UWP_DEVELOPER_MODE");
    }

    #[test]
    fn linux_launch_rejects_missing_apk_and_missing_windows_exe() {
        let tmp = std::env::temp_dir().join(format!("oc_bedrock_plat_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();

        let apk_meta = BedrockVersionMeta {
            package_type: BedrockPackageType::ApkLinux,
            ..Default::default()
        };
        let err = build_linux_mcpelauncher_launch(&tmp, &apk_meta).unwrap_err();
        assert!(err.to_string().contains("ERR_MISSING_GAME_FILES"));

        let gdk_meta = BedrockVersionMeta {
            package_type: BedrockPackageType::Gdk,
            ..Default::default()
        };
        let err2 = build_linux_wine_launch(&tmp, &tmp, &gdk_meta).unwrap_err();
        assert!(err2.to_string().contains("ERR_MISSING_GAME_FILES"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn linux_uwp_launch_sets_data_dir_and_dll_overrides() {
        let tmp = std::env::temp_dir().join(format!("oc_bedrock_uwp_{}", uuid::Uuid::new_v4()));
        let inst = tmp.join("instances").join("mc_uwp");
        let proton_dir = tmp.join("runtime").join("gdk-proton");
        let wine_bin = proton_dir.join("files/bin-wow64/wine");
        std::fs::create_dir_all(&inst).unwrap();
        std::fs::create_dir_all(wine_bin.parent().unwrap()).unwrap();
        std::fs::write(inst.join("Minecraft.Windows.exe"), b"MZ").unwrap();
        std::fs::write(&proton_dir.join("proton"), b"#!/bin/sh\n").unwrap();
        std::fs::write(&wine_bin, b"elf").unwrap();

        let uwp_meta = BedrockVersionMeta {
            package_type: BedrockPackageType::Uwp,
            ..Default::default()
        };
        let cmd = build_linux_wine_launch(&tmp, &inst, &uwp_meta).unwrap();
        assert_eq!(cmd.program, wine_bin);
        assert_eq!(cmd.backend_label, "Linux UWP Compat (GDK-Proton)");
        assert_eq!(
            cmd.env.get("WINEDLLOVERRIDES").map(String::as_str),
            Some(crate::uwp_linux::UWP_DLL_OVERRIDES)
        );
        let expected_data = crate::uwp_linux::linux_path_to_wine_z(&inst.join("packageData"));
        assert_eq!(cmd.env.get("MC_UWP_DATA_DIR"), Some(&expected_data));
        assert!(cmd.env.contains_key("WINEDLLPATH"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn launch_instance_reports_immediate_nonzero_exit() {
        let plan = BedrockLaunchCommand {
            program: PathBuf::from("sh"),
            args: vec!["-c".into(), "echo simulated launch failure >&2; exit 42".into()],
            working_dir: std::env::temp_dir(),
            env: BTreeMap::new(),
            backend_label: "test".into(),
            notes: Vec::new(),
        };
        let tmp_root = std::env::temp_dir().join("oneclient_bedrock_spawn_test");
        let _ = std::fs::create_dir_all(&tmp_root);
        let err = spawn_and_verify("test-inst", &tmp_root, &plan, None)
            .await
            .unwrap_err();
        let _ = std::fs::remove_dir_all(&tmp_root);
        let msg = err.to_string();
        assert!(msg.contains("ERR_LAUNCH_FAILED"));
        assert!(msg.contains("simulated launch failure"));
    }
}
