//! Linux Windows-GDK Bedrock support:
//! - Managed `xodus-cli` installer/authenticator (downloads & decrypts `.msixvc` via user's own
//!   Microsoft Store account, with zero APK required)
//! - Managed `GDK-Proton-xuser` runtime downloader & launcher wrapper (`WINE_DLL_FILE_MAP` staging).

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use regex::Regex;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt};

use crate::meta::find_windows_executable;
use crate::{BedrockError, BedrockResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XodusProgressEvent {
    Stage(String),
    Download {
        done_bytes: u64,
        total_bytes: u64,
        label: String,
    },
    Notice(String),
}

pub type XodusProgressCallback = Arc<dyn Fn(XodusProgressEvent) + Send + Sync>;

fn emit_progress(cb: Option<&XodusProgressCallback>, event: XodusProgressEvent) {
    if let Some(cb) = cb {
        cb(event);
    }
}

static XODUS_LOGIN_ACTIVE: AtomicBool = AtomicBool::new(false);

struct XodusLoginGuard;

impl XodusLoginGuard {
    fn acquire() -> BedrockResult<Self> {
        if XODUS_LOGIN_ACTIVE
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(BedrockError::Platform {
                code: "ERR_XODUS_LOGIN_BUSY".into(),
                message: "A Microsoft Store sign-in window is already open. Finish signing in or close that window before starting another.".into(),
            });
        }
        Ok(Self)
    }
}

impl Drop for XodusLoginGuard {
    fn drop(&mut self) {
        XODUS_LOGIN_ACTIVE.store(false, Ordering::SeqCst);
    }
}

pub const XODUS_REV: &str = "64d39eb87a56-p15";
pub const XODUS_URL: &str = "https://github.com/Wyze3306/BedrockOnLinux/releases/download/xodus-64d39eb87a56-p15/xodus-cli-64d39eb87a56-p15.tar.gz";

pub const GDK_PROTON_REV: &str = "wow64-archs-native28";
pub const GDK_PROTON_URL: &str = "https://github.com/Wyze3306/BedrockOnLinux/releases/download/engine-wow64-archs-native28/GDK-Proton-xuser-wow64-archs-native28.tar.gz";

pub const PACKAGE_CACHE_FILE: &str = ".xodus-streaming.msixvc";

pub fn runtime_dir(data_root: &Path) -> PathBuf {
    data_root.join("runtime")
}

pub fn xodus_dir(data_root: &Path) -> PathBuf {
    runtime_dir(data_root).join("xodus")
}

pub fn xodus_bin_path(data_root: &Path) -> PathBuf {
    xodus_dir(data_root).join("xodus-cli")
}

pub fn xodus_home(data_root: &Path) -> PathBuf {
    xodus_dir(data_root).join("home")
}

pub fn xodus_keyring_path(data_root: &Path) -> PathBuf {
    xodus_home(data_root).join(".xodus-keyring.ron")
}

pub fn gdk_proton_dir(data_root: &Path) -> PathBuf {
    runtime_dir(data_root).join("proton").join("GDK-Proton-xuser")
}

pub fn runtime_cache_dir(data_root: &Path) -> PathBuf {
    runtime_dir(data_root).join("cache")
}

pub fn parse_sha256_text(text: &str) -> Option<String> {
    let token = text.split_whitespace().next()?.trim();
    if token.len() == 64 && token.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(token.to_ascii_lowercase())
    } else {
        None
    }
}

pub async fn download_and_verify_sha256(
    http: &reqwest::Client,
    url: &str,
    dest_path: &Path,
) -> BedrockResult<()> {
    download_and_verify_sha256_with_progress(http, url, dest_path, "runtime archive", None).await
}

pub async fn download_and_verify_sha256_with_progress(
    http: &reqwest::Client,
    url: &str,
    dest_path: &Path,
    label: &str,
    progress: Option<&XodusProgressCallback>,
) -> BedrockResult<()> {
    if let Some(parent) = dest_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    emit_progress(progress, XodusProgressEvent::Stage(format!("Checking {label}...")));

    let sha_url = format!("{url}.sha256");
    let sha_resp = http
        .get(&sha_url)
        .send()
        .await?
        .error_for_status()
        .map_err(|e| BedrockError::InvalidFormat(format!("failed to fetch {sha_url}: {e}")))?;
    let sha_text = sha_resp.text().await?;
    let expected = parse_sha256_text(&sha_text)
        .ok_or_else(|| BedrockError::InvalidFormat(format!("invalid .sha256 payload at {sha_url}")))?;

    if dest_path.is_file() {
        if let Ok(existing) = tokio::fs::read(dest_path).await {
            let actual = hex_lower(&Sha256::digest(&existing));
            if actual == expected {
                return Ok(());
            }
        }
        let _ = tokio::fs::remove_file(dest_path).await;
    }

    emit_progress(
        progress,
        XodusProgressEvent::Stage(format!("Downloading {label}...")),
    );
    let part = dest_path.with_extension("tar.gz.part");
    let resp = http.get(url).send().await?.error_for_status()?;
    let content_len = resp.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&part).await?;
    let mut hasher = Sha256::new();
    let mut done_bytes = 0u64;
    let mut last_emit = Instant::now() - Duration::from_secs(1);
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        hasher.update(&chunk);
        file.write_all(&chunk).await?;
        done_bytes = done_bytes.saturating_add(chunk.len() as u64);
        if progress.is_some() && last_emit.elapsed() >= Duration::from_millis(150) {
            last_emit = Instant::now();
            emit_progress(
                progress,
                XodusProgressEvent::Download {
                    done_bytes,
                    total_bytes: content_len.max(done_bytes).max(1),
                    label: label.to_string(),
                },
            );
        }
    }
    file.flush().await?;
    drop(file);
    if done_bytes > 0 {
        emit_progress(
            progress,
            XodusProgressEvent::Download {
                done_bytes,
                total_bytes: content_len.max(done_bytes).max(1),
                label: label.to_string(),
            },
        );
    }

    let actual = hex_lower(&hasher.finalize());
    if actual != expected {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(BedrockError::InvalidFormat(format!(
            "SHA-256 mismatch for {}: expected {expected}, got {actual}",
            dest_path.display()
        )));
    }

    tokio::fs::rename(&part, dest_path).await?;
    Ok(())
}

pub fn has_xodus_package_cache(game_dir: &Path) -> bool {
    game_dir.join(PACKAGE_CACHE_FILE).is_file()
}

pub fn keyring_has_user_session(text: &str) -> bool {
    text.contains("\"user-tokens\"") && text.contains("\"user-DA\"")
}

fn ensure_private_dir(dir: &Path) -> BedrockResult<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

fn lock_keyring_permissions(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if path.is_file() {
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
    }
}

fn adopt_existing_keyring(data_root: &Path) {
    let target = xodus_keyring_path(data_root);
    if target.is_file() {
        lock_keyring_permissions(&target);
        return;
    }
    let Some(real_home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return;
    };
    let candidates = [
        real_home.join(".local/share/bedrock-on-linux/xodus/home/.xodus-keyring.ron"),
        real_home.join(".xodus-keyring.ron"),
    ];
    for src in candidates {
        if let Ok(content) = std::fs::read_to_string(&src) {
            if keyring_has_user_session(&content) && ensure_private_dir(&xodus_home(data_root)).is_ok()
            {
                if std::fs::write(&target, content).is_ok() {
                    lock_keyring_permissions(&target);
                    return;
                }
            }
        }
    }
}

pub fn is_xodus_signed_in(data_root: &Path) -> bool {
    adopt_existing_keyring(data_root);
    let path = xodus_keyring_path(data_root);
    std::fs::read_to_string(path)
        .map(|s| keyring_has_user_session(&s))
        .unwrap_or(false)
}

pub fn xodus_device_registered(data_root: &Path) -> bool {
    adopt_existing_keyring(data_root);
    let path = xodus_keyring_path(data_root);
    std::fs::read_to_string(path)
        .map(|s| s.contains("\"dev_license\""))
        .unwrap_or(false)
}

fn build_isolated_env_map(
    home_dir: &Path,
    real_home: Option<&Path>,
    existing_dmabuf: Option<&str>,
    has_a11y_bus: bool,
    opt_in_a11y: bool,
    existing_xauthority: Option<&str>,
) -> BTreeMap<String, String> {
    let mut env = BTreeMap::new();
    env.insert("HOME".into(), home_dir.to_string_lossy().into_owned());
    env.insert(
        "XDG_DATA_HOME".into(),
        home_dir.join(".local/share").to_string_lossy().into_owned(),
    );
    env.insert(
        "XDG_CACHE_HOME".into(),
        home_dir.join(".cache").to_string_lossy().into_owned(),
    );
    env.insert(
        "XDG_STATE_HOME".into(),
        home_dir.join(".local/state").to_string_lossy().into_owned(),
    );
    if existing_dmabuf.is_none_or(|v| v.trim().is_empty()) {
        env.insert("WEBKIT_DISABLE_DMABUF_RENDERER".into(), "1".into());
    }
    if !has_a11y_bus && !opt_in_a11y {
        env.insert("WEBKIT_A11Y_BUS_ADDRESS".into(), String::new());
    }
    if existing_xauthority.is_none_or(|v| v.trim().is_empty()) {
        if let Some(rh) = real_home {
            let xauth = rh.join(".Xauthority");
            if xauth.is_file() {
                env.insert("XAUTHORITY".into(), xauth.to_string_lossy().into_owned());
            }
        }
    }
    env
}

pub fn xodus_isolated_env(data_root: &Path) -> BedrockResult<BTreeMap<String, String>> {
    let home_dir = xodus_home(data_root);
    ensure_private_dir(&home_dir)?;
    for rel in [".local/share", ".cache", ".local/state"] {
        ensure_private_dir(&home_dir.join(rel))?;
    }
    let real_home = std::env::var_os("HOME").map(PathBuf::from);
    let existing_dmabuf = std::env::var("WEBKIT_DISABLE_DMABUF_RENDERER").ok();
    let has_a11y_bus = std::env::var_os("WEBKIT_A11Y_BUS_ADDRESS").is_some();
    let opt_in_a11y = std::env::var("ONECLIENT_WEBVIEW_A11Y").ok().as_deref() == Some("1");
    let existing_xauthority = std::env::var("XAUTHORITY").ok();
    Ok(build_isolated_env_map(
        &home_dir,
        real_home.as_deref(),
        existing_dmabuf.as_deref(),
        has_a11y_bus,
        opt_in_a11y,
        existing_xauthority.as_deref(),
    ))
}

fn reset_xodus_webview_state(data_root: &Path) {
    let home_dir = xodus_home(data_root);
    for rel in [
        ".local/share/xodus-cli",
        ".cache/xodus-cli",
        ".local/state/xodus-cli",
    ] {
        let p = home_dir.join(rel);
        if p.exists() {
            let _ = std::fs::remove_dir_all(p);
        }
    }
}

pub async fn ensure_xodus_cli(data_root: &Path) -> BedrockResult<PathBuf> {
    ensure_xodus_cli_with_progress(data_root, None).await
}

pub async fn ensure_xodus_cli_with_progress(
    data_root: &Path,
    progress: Option<XodusProgressCallback>,
) -> BedrockResult<PathBuf> {
    let bin = xodus_bin_path(data_root);
    let marker = xodus_dir(data_root).join(".rev");
    if bin.is_file() {
        if let Ok(rev) = tokio::fs::read_to_string(&marker).await {
            if rev.trim() == XODUS_REV {
                return Ok(bin);
            }
        }
    }

    let archive = runtime_cache_dir(data_root).join(format!("xodus-cli-{XODUS_REV}.tar.gz"));
    let http = reqwest::Client::builder()
        .user_agent("OneClient-BedrockEngine/1.0")
        .build()
        .unwrap_or_default();
    download_and_verify_sha256_with_progress(
        &http,
        XODUS_URL,
        &archive,
        "xodus-cli",
        progress.as_ref(),
    )
    .await?;

    emit_progress(
        progress.as_ref(),
        XodusProgressEvent::Stage("Extracting xodus-cli...".into()),
    );

    let target_dir = xodus_dir(data_root);
    tokio::fs::create_dir_all(&target_dir).await?;
    let staging = target_dir.join(format!(".tmp-{}", uuid::Uuid::new_v4().simple()));
    tokio::fs::create_dir_all(&staging).await?;

    let out = tokio::process::Command::new("tar")
        .arg("-xzf")
        .arg(&archive)
        .arg("-C")
        .arg(&staging)
        .output()
        .await
        .map_err(|e| BedrockError::Platform {
            code: "ERR_TAR_FAILED".into(),
            message: format!("failed to run tar while unpacking xodus-cli: {e}"),
        })?;
    if !out.status.success() {
        let _ = tokio::fs::remove_dir_all(&staging).await;
        return Err(BedrockError::Platform {
            code: "ERR_XODUS_EXTRACT".into(),
            message: format!(
                "tar failed unpacking xodus-cli: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ),
        });
    }

    let extracted_bin = if staging.join("xodus-cli").is_file() {
        staging.join("xodus-cli")
    } else {
        find_file_named(&staging, "xodus-cli", 2).ok_or_else(|| {
            BedrockError::InvalidFormat("xodus-cli archive did not contain an xodus-cli binary".into())
        })?
    };

    tokio::fs::copy(&extracted_bin, &bin).await?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).await?;
    }
    tokio::fs::write(&marker, format!("{XODUS_REV}\n")).await?;
    let _ = tokio::fs::remove_dir_all(&staging).await;
    Ok(bin)
}

fn open_private_log_sync(path: &Path) -> Option<std::fs::File> {
    if let Some(parent) = path.parent() {
        let _ = ensure_private_dir(parent);
    }
    let mut opts = std::fs::OpenOptions::new();
    opts.create(true).write(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(path).ok()
}

fn append_log_line(log: Option<&mut std::fs::File>, line: &str) {
    use std::io::Write as _;
    if let Some(f) = log {
        let _ = writeln!(f, "{line}");
        let _ = f.flush();
    }
}

#[cfg(unix)]
async fn terminate_process_group(child: &mut tokio::process::Child) -> Option<std::process::ExitStatus> {
    if let Some(pid) = child.id() {
        let pgid = pid as libc::pid_t;
        unsafe {
            let _ = libc::kill(-pgid, libc::SIGTERM);
        }
        if let Ok(Ok(status)) = tokio::time::timeout(Duration::from_secs(2), child.wait()).await {
            return Some(status);
        }
        unsafe {
            let _ = libc::kill(-pgid, libc::SIGKILL);
        }
    } else {
        let _ = child.start_kill();
    }
    tokio::time::timeout(Duration::from_secs(2), child.wait())
        .await
        .ok()
        .and_then(Result::ok)
}

#[cfg(not(unix))]
async fn terminate_process_group(child: &mut tokio::process::Child) -> Option<std::process::ExitStatus> {
    let _ = child.start_kill();
    tokio::time::timeout(Duration::from_secs(2), child.wait())
        .await
        .ok()
        .and_then(Result::ok)
}

pub async fn xodus_login(data_root: &Path) -> BedrockResult<()> {
    xodus_login_with_progress(data_root, None).await
}

pub async fn xodus_login_with_progress(
    data_root: &Path,
    progress: Option<XodusProgressCallback>,
) -> BedrockResult<()> {
    let _guard = XodusLoginGuard::acquire()?;
    let bin = ensure_xodus_cli_with_progress(data_root, progress.clone()).await?;
    reset_xodus_webview_state(data_root);
    let env = xodus_isolated_env(data_root)?;

    if !xodus_device_registered(data_root) && crate::platform::find_binary_in_path("pkexec").is_some()
    {
        emit_progress(
            progress.as_ref(),
            XodusProgressEvent::Notice(
                "Your system may ask for your password once so xodus-cli can read hardware info for Microsoft Store device registration. Cancelling that prompt is fine — registration will continue without it.".into(),
            ),
        );
    }
    emit_progress(
        progress.as_ref(),
        XodusProgressEvent::Stage("Waiting for Microsoft Store sign-in...".into()),
    );

    let mut cmd = tokio::process::Command::new(&bin);
    cmd.arg("login")
        .envs(&env)
        .env_remove("XODUS_LOG")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());

    #[cfg(unix)]
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            libc::umask(0o077);
            Ok(())
        });
    }

    let mut child = cmd.spawn().map_err(|e| BedrockError::Platform {
        code: "ERR_XODUS_LOGIN".into(),
        message: format!("failed to launch xodus-cli login: {e}"),
    })?;

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    if let Some(stdout) = child.stdout.take() {
        let tx_out = tx.clone();
        tokio::spawn(async move {
            let mut lines = tokio::io::BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let _ = tx_out.send(line);
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let tx_err = tx.clone();
        tokio::spawn(async move {
            let mut lines = tokio::io::BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let _ = tx_err.send(line);
            }
        });
    }
    drop(tx);

    let log_path = xodus_dir(data_root).join("store-login.log");
    let mut log_file = open_private_log_sync(&log_path);
    append_log_line(
        log_file.as_mut(),
        &format!("{} xodus-cli login started", chrono::Utc::now().to_rfc3339()),
    );

    let mut tail: VecDeque<String> = VecDeque::with_capacity(64);
    let mut egl_aborted = false;
    while let Some(raw_line) = rx.recv().await {
        let clean = strip_ansi(&raw_line).trim().to_string();
        if clean.is_empty() {
            continue;
        }
        append_log_line(log_file.as_mut(), &clean);
        if tail.len() >= 60 {
            tail.pop_front();
        }
        tail.push_back(clean.clone());
        if is_egl_abort_line(&clean) {
            egl_aborted = true;
            let _ = terminate_process_group(&mut child).await;
            break;
        }
    }

    let status = if egl_aborted {
        None
    } else {
        child.wait().await.ok()
    };

    lock_keyring_permissions(&xodus_keyring_path(data_root));
    if !egl_aborted && status.is_some_and(|s| s.success()) && is_xodus_signed_in(data_root) {
        append_log_line(log_file.as_mut(), "-- signed in successfully");
        return Ok(());
    }

    let exit_note = status
        .map(|s| format!("exit {s}"))
        .unwrap_or_else(|| "terminated after blank EGL window".into());
    append_log_line(log_file.as_mut(), &format!("-- not signed in ({exit_note})"));

    let combined = tail.into_iter().collect::<Vec<_>>().join("\n");
    let classified = if combined.trim().is_empty() {
        format!("Microsoft Store sign-in did not complete ({exit_note}). See {}", log_path.display())
    } else {
        classify_xodus_error(&combined)
    };
    Err(BedrockError::Platform {
        code: "ERR_XODUS_LOGIN".into(),
        message: classified,
    })
}

pub async fn xodus_logout(data_root: &Path) -> BedrockResult<()> {
    let bin = xodus_bin_path(data_root);
    if bin.is_file() {
        let env = xodus_isolated_env(data_root)?;
        let _ = tokio::process::Command::new(&bin)
            .arg("logout")
            .envs(&env)
            .env_remove("XODUS_LOG")
            .output()
            .await;
    }
    reset_xodus_webview_state(data_root);
    let keyring = xodus_keyring_path(data_root);
    if keyring.exists() {
        let _ = tokio::fs::remove_file(&keyring).await;
    }
    Ok(())
}

pub fn normalize_msixvc_urls(urls: &[String]) -> Vec<String> {
    let mut tier1 = Vec::new();
    let mut tier2 = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for raw in urls {
        let stripped = strip_filename_query(raw);
        let Ok(parsed) = url::Url::parse(&stripped) else {
            continue;
        };
        if !matches!(parsed.scheme(), "http" | "https") {
            continue;
        }
        let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
        let valid_host = host == "xboxlive.com" || host.ends_with(".xboxlive.com");
        let valid_path = parsed.path().to_ascii_lowercase().ends_with(".msixvc");
        if !valid_host || !valid_path {
            continue;
        }
        let canon = parsed.to_string();
        if !seen.insert(canon.clone()) {
            continue;
        }
        if host == "assets1.xboxlive.com" || host == "assets2.xboxlive.com" {
            tier1.push(canon);
        } else {
            tier2.push(canon);
        }
    }

    tier1.extend(tier2);
    tier1
}

pub fn free_disk_bytes(path: &Path) -> Option<u64> {
    #[cfg(unix)]
    {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;
        let mut probe = path;
        while !probe.exists() {
            probe = probe.parent()?;
        }
        let c_path = CString::new(probe.as_os_str().as_bytes()).ok()?;
        let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
        let rc = unsafe { libc::statvfs(c_path.as_ptr(), &mut st) };
        if rc == 0 {
            Some((st.f_bavail as u64).saturating_mul(st.f_frsize as u64))
        } else {
            None
        }
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}

async fn probe_package_size(urls: &[String]) -> u64 {
    let Ok(http) = reqwest::Client::builder()
        .user_agent("OneClient-BedrockEngine/1.0")
        .timeout(Duration::from_secs(10))
        .build()
    else {
        return 0;
    };
    for url in urls.iter().take(3) {
        if let Ok(resp) = http.head(url).send().await {
            if resp.status().is_success() {
                if let Some(len) = resp.content_length() {
                    if len > 0 {
                        return len;
                    }
                }
            }
        }
    }
    0
}

fn required_room_bytes(package_size: u64) -> u64 {
    const MIN_ROOM: u64 = 1 << 30;
    if package_size == 0 {
        MIN_ROOM
    } else {
        package_size.saturating_add((package_size / 8).max(256 << 20))
    }
}

fn format_human_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    let v = bytes as f64;
    if v >= GIB {
        format!("{:.2} GiB", v / GIB)
    } else if v >= MIB {
        format!("{:.0} MiB", v / MIB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(target_os = "linux")]
fn open_pty_pair() -> BedrockResult<(std::os::fd::OwnedFd, std::os::fd::OwnedFd)> {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    let master = unsafe {
        let fd = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY);
        if fd < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        OwnedFd::from_raw_fd(fd)
    };
    if unsafe { libc::grantpt(master.as_raw_fd()) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    if unsafe { libc::unlockpt(master.as_raw_fd()) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let mut name_buf = [0 as libc::c_char; 256];
    if unsafe { libc::ptsname_r(master.as_raw_fd(), name_buf.as_mut_ptr(), name_buf.len()) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let slave = unsafe {
        let fd = libc::open(name_buf.as_ptr(), libc::O_RDWR | libc::O_NOCTTY);
        if fd < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        OwnedFd::from_raw_fd(fd)
    };
    let ws = libc::winsize {
        ws_row: 24,
        ws_col: 120,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    unsafe {
        let _ = libc::ioctl(slave.as_raw_fd(), libc::TIOCSWINSZ, &ws);
    }
    Ok((master, slave))
}

struct StreamingRunOutput {
    status: Option<std::process::ExitStatus>,
    tail: Vec<String>,
    stalled: bool,
}

async fn run_xodus_streaming_once(
    bin: &Path,
    url: &str,
    dest_dir: &Path,
    env: &BTreeMap<String, String>,
    log_file: Option<&mut std::fs::File>,
    progress: Option<&XodusProgressCallback>,
) -> BedrockResult<StreamingRunOutput> {
    let mut run_env = env.clone();
    let term_unusable = std::env::var("TERM")
        .ok()
        .is_none_or(|t| matches!(t.trim().to_ascii_lowercase().as_str(), "" | "dumb" | "unknown"));
    if term_unusable {
        run_env.insert("TERM".into(), "xterm-256color".into());
    }

    let mut cmd = tokio::process::Command::new(bin);
    cmd.arg("streaming")
        .arg(url)
        .arg(dest_dir)
        .envs(&run_env)
        .env_remove("XODUS_LOG");

    #[cfg(unix)]
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();

    #[cfg(target_os = "linux")]
    let mut child = {
        let (master, slave) = open_pty_pair()?;
        cmd.stdin(std::process::Stdio::from(slave.try_clone()?))
            .stdout(std::process::Stdio::from(slave.try_clone()?))
            .stderr(std::process::Stdio::from(slave));
        let child = cmd.spawn().map_err(|e| BedrockError::Platform {
            code: "ERR_XODUS_STREAMING".into(),
            message: format!("failed to run xodus-cli streaming: {e}"),
        })?;
        drop(cmd);

        let master_file = std::fs::File::from(master);
        std::thread::spawn(move || {
            use std::io::Read as _;
            let mut reader = master_file;
            let mut buf = [0u8; 32 * 1024];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if tx.send(buf[..n].to_vec()).is_err() {
                            break;
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(e) if e.raw_os_error() == Some(libc::EIO) => break,
                    Err(_) => break,
                }
            }
        });
        child
    };

    #[cfg(not(target_os = "linux"))]
    let mut child = {
        cmd.stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        let mut child = cmd.spawn().map_err(|e| BedrockError::Platform {
            code: "ERR_XODUS_STREAMING".into(),
            message: format!("failed to run xodus-cli streaming: {e}"),
        })?;
        if let Some(stdout) = child.stdout.take() {
            let tx_out = tx.clone();
            tokio::spawn(async move {
                use tokio::io::AsyncReadExt as _;
                let mut reader = stdout;
                let mut buf = [0u8; 16 * 1024];
                while let Ok(n) = reader.read(&mut buf).await {
                    if n == 0 {
                        break;
                    }
                    let _ = tx_out.send(buf[..n].to_vec());
                }
            });
        }
        if let Some(stderr) = child.stderr.take() {
            let tx_err = tx.clone();
            tokio::spawn(async move {
                use tokio::io::AsyncReadExt as _;
                let mut reader = stderr;
                let mut buf = [0u8; 16 * 1024];
                while let Ok(n) = reader.read(&mut buf).await {
                    if n == 0 {
                        break;
                    }
                    let _ = tx_err.send(buf[..n].to_vec());
                }
            });
        }
        drop(tx);
        child
    };

    const STALL_NOTICE: Duration = Duration::from_secs(90);
    const STALL_LIMIT: Duration = Duration::from_secs(600);
    let mut log_file = log_file;
    let mut line_buf = String::new();
    let mut tail: VecDeque<String> = VecDeque::with_capacity(50);
    let mut write_errors = std::collections::HashSet::new();
    let mut last_heard = Instant::now();
    let mut last_progress_emit = Instant::now() - Duration::from_secs(1);
    let mut stall_noticed = false;
    let mut stalled = false;
    let mut tick = tokio::time::interval(Duration::from_secs(5));
    let mut channel_open = true;

    while channel_open {
        tokio::select! {
            maybe_chunk = rx.recv() => {
                match maybe_chunk {
                    Some(bytes) => {
                        last_heard = Instant::now();
                        stall_noticed = false;
                        line_buf.push_str(&String::from_utf8_lossy(&bytes));
                        let mut consumed = 0usize;
                        for (idx, ch) in line_buf.char_indices() {
                            if ch == '\r' || ch == '\n' {
                                let segment = &line_buf[consumed..idx];
                                consume_streaming_line(
                                    segment,
                                    &mut tail,
                                    &mut write_errors,
                                    log_file.as_deref_mut(),
                                    progress,
                                    &mut last_progress_emit,
                                );
                                consumed = idx + ch.len_utf8();
                            }
                        }
                        if consumed > 0 {
                            line_buf.drain(..consumed);
                        }
                    }
                    None => {
                        channel_open = false;
                    }
                }
            }
            _ = tick.tick() => {
                let silent = last_heard.elapsed();
                if silent >= STALL_LIMIT {
                    stalled = true;
                    break;
                }
                if silent >= STALL_NOTICE && !stall_noticed {
                    stall_noticed = true;
                    emit_progress(
                        progress,
                        XodusProgressEvent::Notice(
                            "No download data has arrived for 90 seconds; waiting for Microsoft's CDN before switching mirrors...".into(),
                        ),
                    );
                }
            }
        }
    }

    if !line_buf.is_empty() {
        consume_streaming_line(
            &line_buf,
            &mut tail,
            &mut write_errors,
            log_file.as_deref_mut(),
            progress,
            &mut last_progress_emit,
        );
    }

    let status = if stalled {
        let msg = "No download data arrived for 10 minutes; aborted this mirror attempt.".to_string();
        append_log_line(log_file, &msg);
        tail.push_back(msg);
        terminate_process_group(&mut child).await
    } else {
        child.wait().await.ok()
    };

    Ok(StreamingRunOutput {
        status,
        tail: tail.into_iter().collect(),
        stalled,
    })
}

fn consume_streaming_line(
    raw: &str,
    tail: &mut VecDeque<String>,
    write_errors: &mut std::collections::HashSet<String>,
    log_file: Option<&mut std::fs::File>,
    progress: Option<&XodusProgressCallback>,
    last_progress_emit: &mut Instant,
) {
    let cleaned = strip_ansi(raw).replace('\0', "");
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return;
    }
    if let Some((done_bytes, total_bytes, label)) = parse_indicatif_progress(trimmed) {
        if progress.is_some()
            && (last_progress_emit.elapsed() >= Duration::from_millis(150)
                || done_bytes >= total_bytes)
        {
            *last_progress_emit = Instant::now();
            emit_progress(
                progress,
                XodusProgressEvent::Download {
                    done_bytes,
                    total_bytes: total_bytes.max(1),
                    label,
                },
            );
        }
    }

    let prose = strip_bar_frames(trimmed);
    if prose.is_empty() {
        return;
    }
    if let Some(cap) = write_err_re().captures(&prose) {
        let err_text = cap["error"].trim().to_string();
        if write_errors.insert(err_text.clone()) {
            emit_progress(
                progress,
                XodusProgressEvent::Notice(format!(
                    "Disk write warning while saving Bedrock files ({err_text})."
                )),
            );
        }
    }
    append_log_line(log_file, &prose);
    if tail.len() >= 50 {
        tail.pop_front();
    }
    tail.push_back(prose);
}

pub async fn xodus_stream_install(
    data_root: &Path,
    urls: &[String],
    dest_dir: &Path,
) -> BedrockResult<PathBuf> {
    xodus_stream_install_with_progress(data_root, urls, dest_dir, None).await
}

pub async fn xodus_stream_install_with_progress(
    data_root: &Path,
    urls: &[String],
    dest_dir: &Path,
    progress: Option<XodusProgressCallback>,
) -> BedrockResult<PathBuf> {
    let msixvc_urls = normalize_msixvc_urls(urls);
    if msixvc_urls.is_empty() {
        return Err(BedrockError::InvalidFormat(
            "selected Bedrock version has no downloadable .msixvc CDN URLs".into(),
        ));
    }

    let bin = ensure_xodus_cli_with_progress(data_root, progress.clone()).await?;
    if !is_xodus_signed_in(data_root) {
        xodus_login_with_progress(data_root, progress.clone()).await?;
    }

    tokio::fs::create_dir_all(dest_dir).await?;
    cleanup_stale_package_caches(dest_dir);

    let needed_bytes = if find_windows_executable(dest_dir).is_none() {
        let pkg_size = probe_package_size(&msixvc_urls).await;
        let needed = required_room_bytes(pkg_size);
        if let Some(free) = free_disk_bytes(dest_dir) {
            if free < needed {
                return Err(BedrockError::Platform {
                    code: "ERR_DISK_SPACE".into(),
                    message: format!(
                        "Not enough free disk space in {}: need about {}, only {} free.",
                        dest_dir.display(),
                        format_human_bytes(needed),
                        format_human_bytes(free)
                    ),
                });
            }
        }
        needed
    } else {
        0
    };

    let env = xodus_isolated_env(data_root)?;
    let log_path = xodus_dir(data_root).join("store-download.log");
    let mut log_file = open_private_log_sync(&log_path);
    append_log_line(
        log_file.as_mut(),
        &format!(
            "{} store download into {}",
            chrono::Utc::now().to_rfc3339(),
            dest_dir.display()
        ),
    );

    let mut queue: VecDeque<String> = msixvc_urls.into_iter().collect();
    let mut races_left = 3usize;
    let mut attempt = 0usize;
    let mut last_err = String::from("Bedrock download failed");

    while let Some(url) = queue.pop_front() {
        attempt += 1;
        emit_progress(
            progress.as_ref(),
            XodusProgressEvent::Stage(format!("Streaming & decrypting Bedrock (attempt {attempt})...")),
        );
        append_log_line(log_file.as_mut(), &format!("== attempt {attempt}: {url}"));

        let run = run_xodus_streaming_once(
            &bin,
            &url,
            dest_dir,
            &env,
            log_file.as_mut(),
            progress.as_ref(),
        )
        .await?;

        let exit_desc = run
            .status
            .map(|s| s.to_string())
            .unwrap_or_else(|| "terminated".into());
        append_log_line(log_file.as_mut(), &format!("-- finished ({exit_desc})"));

        if !run.stalled && run.status.is_some_and(|s| s.success()) {
            if let Some(exe) = find_windows_executable(dest_dir) {
                let exe_dir = exe.parent().unwrap_or(dest_dir);
                if has_xodus_package_cache(exe_dir) {
                    append_log_line(log_file.as_mut(), "-- installed");
                    return Ok(exe);
                }
                last_err = format!(
                    "download finished without creating {PACKAGE_CACHE_FILE} beside {}",
                    exe.display()
                );
                cleanup_stale_package_caches(dest_dir);
                continue;
            }
        }

        cleanup_stale_package_caches(dest_dir);
        let combined = run.tail.join("\n");
        let lower = combined.to_ascii_lowercase();
        last_err = if combined.trim().is_empty() {
            format!(
                "xodus-cli finished ({exit_desc}) without installing Bedrock game files. See {}",
                log_path.display()
            )
        } else {
            classify_xodus_error(&combined)
        };

        let unretryable = lower.contains("not entitled to this content")
            || lower.contains("package was not found")
            || lower.contains("is it owned by the user")
            || lower.contains("device group")
            || lower.contains("10 devices")
            || (lower.contains("singular token") && lower.contains("fault"))
            || lower.contains("refused again after signing it in afresh")
            || lower.contains("not enough free disk space")
            || lower.contains("failed to determine available space")
            || lower.contains("invalid sts token")
            || lower.contains("unable to initialize credentials")
            || lower.contains("no user token")
            || lower.contains("not logged in")
            || lower.contains("didn't log in")
            || lower.contains("did not log in")
            || lower.contains("unspported user token")
            || lower.contains("unsupported user token")
            || lower.contains("failed to get exchange ms token")
            || lower.contains("the license could not be read")
            || (lower.contains("unknown variant")
                && (lower.contains("keyholder") || lower.contains("offline") || lower.contains("trial")))
            || lower.contains("error while loading shared libraries")
            || lower.contains("glibc_");

        if unretryable {
            break;
        }

        if lower.contains("cache ended before cached_len") {
            let room_ok = needed_bytes == 0
                || free_disk_bytes(dest_dir).is_none_or(|free| free >= needed_bytes);
            if !room_ok {
                last_err = format!(
                    "Not enough free disk space in {} to finish streaming the Bedrock package.",
                    dest_dir.display()
                );
                break;
            }
            if races_left > 0 {
                races_left -= 1;
                queue.push_front(url);
                emit_progress(
                    progress.as_ref(),
                    XodusProgressEvent::Notice(
                        "xodus-cli hit a temporary package cache read race; retrying automatically...".into(),
                    ),
                );
                continue;
            }
        }
    }

    Err(BedrockError::Platform {
        code: "ERR_XODUS_DOWNLOAD_FAILED".into(),
        message: last_err,
    })
}

pub fn find_gdk_proton(data_root: &Path) -> Option<PathBuf> {
    let managed = gdk_proton_dir(data_root);
    if is_valid_proton_dir(&managed) {
        return Some(managed);
    }
    let alt_managed = runtime_dir(data_root).join("gdk-proton");
    if is_valid_proton_dir(&alt_managed) {
        return Some(alt_managed);
    }
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        let external = home.join(".local/share/bedrock-on-linux/proton/GDK-Proton-xuser");
        if is_valid_proton_dir(&external) {
            return Some(external);
        }
    }
    None
}

fn is_valid_proton_dir(dir: &Path) -> bool {
    dir.join("proton").is_file() && dir.join("files").is_dir()
}

pub async fn ensure_gdk_proton(data_root: &Path) -> BedrockResult<PathBuf> {
    ensure_gdk_proton_with_progress(data_root, None).await
}

pub async fn ensure_gdk_proton_with_progress(
    data_root: &Path,
    progress: Option<XodusProgressCallback>,
) -> BedrockResult<PathBuf> {
    if let Some(existing) = find_gdk_proton(data_root) {
        return Ok(existing);
    }

    let archive = runtime_cache_dir(data_root).join(format!("GDK-Proton-xuser-{GDK_PROTON_REV}.tar.gz"));
    let http = reqwest::Client::builder()
        .user_agent("OneClient-BedrockEngine/1.0")
        .build()
        .unwrap_or_default();
    download_and_verify_sha256_with_progress(
        &http,
        GDK_PROTON_URL,
        &archive,
        "GDK-Proton",
        progress.as_ref(),
    )
    .await?;

    emit_progress(
        progress.as_ref(),
        XodusProgressEvent::Stage("Extracting GDK-Proton runtime...".into()),
    );

    let target_dir = gdk_proton_dir(data_root);
    let parent = target_dir
        .parent()
        .ok_or_else(|| BedrockError::InvalidFormat("invalid GDK-Proton path".into()))?;
    tokio::fs::create_dir_all(parent).await?;
    let staging = parent.join(format!(".tmp-proton-{}", uuid::Uuid::new_v4().simple()));
    tokio::fs::create_dir_all(&staging).await?;

    let out = tokio::process::Command::new("tar")
        .arg("-xzf")
        .arg(&archive)
        .arg("-C")
        .arg(&staging)
        .output()
        .await
        .map_err(|e| BedrockError::Platform {
            code: "ERR_TAR_FAILED".into(),
            message: format!("failed to unpack GDK-Proton archive: {e}"),
        })?;
    if !out.status.success() {
        let _ = tokio::fs::remove_dir_all(&staging).await;
        return Err(BedrockError::Platform {
            code: "ERR_PROTON_EXTRACT".into(),
            message: format!(
                "tar failed unpacking GDK-Proton: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ),
        });
    }

    let source_root = if is_valid_proton_dir(&staging) {
        staging.clone()
    } else {
        let mut found = None;
        if let Ok(mut rd) = tokio::fs::read_dir(&staging).await {
            while let Ok(Some(entry)) = rd.next_entry().await {
                if entry.path().is_dir() && is_valid_proton_dir(&entry.path()) {
                    found = Some(entry.path());
                    break;
                }
            }
        }
        found.ok_or_else(|| {
            BedrockError::InvalidFormat("extracted GDK-Proton archive lacks proton / files/".into())
        })?
    };

    if target_dir.exists() {
        let _ = tokio::fs::remove_dir_all(&target_dir).await;
    }
    tokio::fs::rename(&source_root, &target_dir).await?;
    let _ = tokio::fs::write(target_dir.join(".rev"), format!("{GDK_PROTON_REV}\n")).await;
    if staging.exists() {
        let _ = tokio::fs::remove_dir_all(&staging).await;
    }
    Ok(target_dir)
}

pub fn prepare_xodus_launch_wrapper(
    instance_dir: &Path,
    proton_argv: &[String],
    game_args: &[String],
    orig_env: &BTreeMap<String, Option<String>>,
) -> BedrockResult<PathBuf> {
    let meta_dir = instance_dir.join(".levilauncher");
    std::fs::create_dir_all(&meta_dir)?;
    let wrapper = meta_dir.join("xodus-launch-wrapper.py");
    let stage_dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| PathBuf::from("/dev/shm"))
        .join("oneclient-bedrock-stage");

    let argv_json = serde_json::to_string(proton_argv)?;
    let game_args_json = serde_json::to_string(game_args)?;
    let orig_env_json = serde_json::to_string(orig_env)?;
    let stage_dir_json = serde_json::to_string(&stage_dir.to_string_lossy().into_owned())?;

    let script = format!(
        r#"#!/usr/bin/env python3
import json
import os
import shutil
import subprocess
import sys
import tempfile

PROTON_ARGV = json.loads({argv_json:?})
GAME_ARGS = json.loads({game_args_json:?})
ORIG_ENV = json.loads({orig_env_json:?})
STAGE_DIR = json.loads({stage_dir_json:?})

entries = []
for part in (os.environ.get("WINE_DLL_FILE_MAP") or "").split("|"):
    fd_text, _, mapped = part.partition(":")
    if fd_text.isdigit() and mapped:
        entries.append((int(fd_text), mapped))

target = next(
    (e for e in entries if e[1].lower().rsplit("\\", 1)[-1] == "minecraft.windows.exe"),
    None,
)
nt_name = target[1] if target else (sys.argv[1] if len(sys.argv) > 1 else None)
if not nt_name:
    sys.exit("xodus-launch-wrapper: missing NT executable path")

os.makedirs(STAGE_DIR, mode=0o700, exist_ok=True)
staged = {{}}
try:
    for fd_num, mapped in entries:
        fd_out, path = tempfile.mkstemp(prefix="oc-mc-", dir=STAGE_DIR)
        try:
            os.fchmod(fd_out, 0o600)
            os.lseek(fd_num, 0, os.SEEK_SET)
            with os.fdopen(fd_num, "rb", closefd=False) as src, os.fdopen(fd_out, "wb", closefd=False) as dst:
                shutil.copyfileobj(src, dst, length=1 << 22)
        finally:
            os.close(fd_out)
        staged[mapped] = path

    if staged:
        os.environ["WINE_DLL_FILE_MAP"] = "|".join(f"{{p}}:{{m}}" for m, p in staged.items())
    for k, v in ORIG_ENV.items():
        if v is None:
            os.environ.pop(k, None)
        else:
            os.environ[k] = v

    rc = subprocess.call(PROTON_ARGV + [nt_name] + GAME_ARGS)
    sys.exit(rc)
except OSError as exc:
    sys.exit(f"xodus-launch-wrapper: failed running staged executable: {{exc}}")
finally:
    for p in staged.values():
        try:
            os.unlink(p)
        except OSError:
            pass
"#
    );

    std::fs::write(&wrapper, script)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(wrapper)
}

fn ansi_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\x1b\[[0-9;?]*[A-Za-z]").expect("valid ANSI regex"))
}

fn egl_abort_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)Could not create (?:(\w+) )?EGL display:\s*([^.\r\n]+)\.\s*Aborting")
            .expect("valid EGL abort regex")
    })
}

fn total_progress_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)^\s*(Initializing|Downloading)\s+([\d.]+)\s*([KMGT]?i?B)\s*/\s*([\d.]+)\s*([KMGT]?i?B)\b",
        )
        .expect("valid progress regex")
    })
}

fn bar_frame_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)(?:Initializing|Downloading|[A-Za-z0-9_./\\-]{1,32})\s{2,}[\d.]+\s*[KMGT]?i?B\s*/\s*[\d.]+\s*[KMGT]?i?B[^\[\]\r\n]*\[[^\]]*\]\s*\d+\s*%",
        )
        .expect("valid bar frame regex")
    })
}

fn bar_remnant_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)\s*[\d.]+\s*[KMGT]?i?B\s*/\s*[\d.]+\s*[KMGT]?i?B\s*")
            .expect("valid bar remnant regex")
    })
}

fn write_err_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"Error write file (?P<error>.+?) waiting \d+s").expect("valid write err regex")
    })
}

fn dns_host_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?i)(?:url:\s*"https?://|Domain\(")([^/":)\s]+)"#).expect("valid DNS host regex")
    })
}

fn dns_reason_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?i)failed to lookup address information:\s*([^"}\r\n]+)"#)
            .expect("valid DNS reason regex")
    })
}

fn loader_err_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"error while loading shared libraries:\s*([^:\s]+)")
            .expect("valid loader regex")
    })
}

fn glibc_err_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)version\s+[`']?(GLIBC_\d+(?:\.\d+)+)'?\s+not found")
            .expect("valid glibc regex")
    })
}

pub fn strip_ansi(text: &str) -> String {
    ansi_re().replace_all(text, "").into_owned()
}

fn parse_size_unit(val: &str, unit: &str) -> Option<u64> {
    let n: f64 = val.parse().ok()?;
    if !n.is_finite() || n < 0.0 {
        return None;
    }
    let mult: f64 = match unit.to_ascii_lowercase().as_str() {
        "b" => 1.0,
        "kib" => (1u64 << 10) as f64,
        "mib" => (1u64 << 20) as f64,
        "gib" => (1u64 << 30) as f64,
        "tib" => (1u64 << 40) as f64,
        "kb" => 1_000.0,
        "mb" => 1_000_000.0,
        "gb" => 1_000_000_000.0,
        "tb" => 1_000_000_000_000.0,
        _ => return None,
    };
    Some((n * mult) as u64)
}

pub fn parse_indicatif_progress(line: &str) -> Option<(u64, u64, String)> {
    let clean = strip_ansi(line).replace('\0', "");
    let cap = total_progress_re().captures(clean.trim())?;
    let label = cap.get(1)?.as_str().trim().to_string();
    let done = parse_size_unit(cap.get(2)?.as_str(), cap.get(3)?.as_str())?;
    let total = parse_size_unit(cap.get(4)?.as_str(), cap.get(5)?.as_str())?;
    if total == 0 {
        return None;
    }
    Some((done.min(total), total, label))
}

pub fn strip_bar_frames(line: &str) -> String {
    let clean = strip_ansi(line).replace('\0', "");
    let without_bars = bar_frame_re().replace_all(&clean, " ");
    let without_remnants = bar_remnant_re().replace_all(&without_bars, " ");
    let collapsed = without_remnants
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if collapsed.chars().count() <= 1000 {
        collapsed
    } else {
        collapsed.chars().take(1000).collect()
    }
}

pub fn is_egl_abort_line(line: &str) -> bool {
    egl_abort_re().is_match(line)
}

pub fn classify_xodus_error(output: &str) -> String {
    let clean = strip_ansi(output).replace('\0', "");
    let lower = clean.to_ascii_lowercase();

    if lower.contains("error 71")
        || (lower.contains("protocol error") && lower.contains("wayland display"))
    {
        return "Wayland aborted the Microsoft Store sign-in popup (Gdk Error 71 / DMABUF). OneClient now enables WEBKIT_DISABLE_DMABUF_RENDERER=1 automatically — retry the sign-in.".into();
    }
    if let Some(cap) = egl_abort_re().captures(&clean) {
        let plat = cap.get(1).map(|m| m.as_str()).unwrap_or("default");
        let reason = cap.get(2).map(|m| m.as_str().trim()).unwrap_or("EGL error");
        return format!(
            "The Microsoft Store sign-in window could not render because WebKitGTK failed to open its {plat} EGL display ({reason}). Check Mesa/EGL drivers and retry."
        );
    }
    if let Some(cap) = glibc_err_re().captures(&clean) {
        let ver = cap.get(1).map(|m| m.as_str()).unwrap_or("newer GLIBC");
        return format!(
            "xodus-cli requires {ver}, which is newer than this system's C library."
        );
    }
    if let Some(cap) = loader_err_re().captures(&clean) {
        let lib = cap.get(1).map(|m| m.as_str()).unwrap_or("a shared library");
        return format!(
            "xodus-cli could not start because required library {lib} is missing (install webkit2gtk-4.1)."
        );
    }
    if lower.contains("device group") || lower.contains("10 devices") {
        return "Microsoft Store device limit (10 devices) reached for this account. Remove old devices at https://account.microsoft.com/devices/content and retry.".into();
    }
    if lower.contains("not entitled to this content")
        || lower.contains("package was not found")
        || lower.contains("is it owned by the user")
    {
        return "Your signed-in Microsoft Store account does not own Minecraft: Bedrock Edition for Windows (or entitlement verification failed). Sign in with the Microsoft account that owns Minecraft for Windows.".into();
    }
    if (lower.contains("singular token") && lower.contains("fault"))
        || lower.contains("refused again after signing it in afresh")
    {
        return "Microsoft rejected this computer's Store session. Click MS Store Sign Out, sign in to Microsoft Store again, and retry.".into();
    }
    if lower.contains("the license could not be read")
        || (lower.contains("unknown variant")
            && (lower.contains("keyholder") || lower.contains("offline") || lower.contains("trial")))
    {
        return "Microsoft answered with a Store license format xodus-cli could not parse (for example a temporary Trial/subscription entitlement). Wait a moment and retry, or check ownership on Microsoft Store.".into();
    }
    if lower.contains("dns error") || lower.contains("failed to lookup address information") {
        let host = dns_host_re()
            .captures(&clean)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str())
            .unwrap_or("assets.xboxlive.com");
        let reason = dns_reason_re()
            .captures(&clean)
            .and_then(|c| c.get(1))
            .map(|m| format!(" ({})", m.as_str().trim()))
            .unwrap_or_default();
        return format!(
            "DNS lookup failed for Microsoft download server {host}{reason}. Check your DNS/VPN/ad-blocker so *.xboxlive.com is reachable."
        );
    }
    if lower.contains("not enough free disk space")
        || lower.contains("failed to determine available space")
        || lower.contains("no space left on device")
    {
        return "Not enough free disk space to download and decrypt Minecraft Bedrock (requires ~3 GiB free).".into();
    }
    if lower.contains("singular token")
        || lower.contains("invalid sts token")
        || lower.contains("unable to initialize credentials")
        || lower.contains("no user token")
        || lower.contains("not logged in")
        || lower.contains("didn't log in")
        || lower.contains("did not log in")
        || lower.contains("unspported user token")
        || lower.contains("unsupported user token")
        || lower.contains("failed to get exchange ms token")
    {
        return "Microsoft Store session expired or was cancelled. Sign in to Microsoft Store again and retry.".into();
    }

    let lines: Vec<&str> = clean
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("note:") && !l.contains("RUST_BACKTRACE"))
        .collect();
    for (idx, line) in lines.iter().enumerate() {
        if line.contains("panicked at") {
            if let Some(reason) = lines.get(idx + 1) {
                return (*reason).to_string();
            }
            return (*line).to_string();
        }
    }
    lines
        .last()
        .copied()
        .unwrap_or("xodus-cli operation failed")
        .to_string()
}

fn strip_filename_query(raw_url: &str) -> String {
    if let Ok(mut parsed) = url::Url::parse(raw_url) {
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
        return parsed.to_string();
    }
    raw_url.to_string()
}

pub fn cleanup_stale_package_caches(dest_dir: &Path) {
    let has_exe = find_windows_executable(dest_dir).is_some();
    if let Ok(rd) = std::fs::read_dir(dest_dir) {
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_tmp = name.starts_with(".xodus-streaming-tmp") && name.ends_with(".msixvc");
            let is_orphaned_cache = !has_exe && name == PACKAGE_CACHE_FILE;
            if is_tmp || is_orphaned_cache {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

fn find_file_named(dir: &Path, target: &str, max_depth: usize) -> Option<PathBuf> {
    if max_depth == 0 {
        return None;
    }
    let rd = std::fs::read_dir(dir).ok()?;
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_file() && p.file_name().and_then(|s| s.to_str()) == Some(target) {
            return Some(p);
        }
        if p.is_dir() {
            if let Some(found) = find_file_named(&p, target, max_depth - 1) {
                return Some(found);
            }
        }
    }
    None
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
    fn parses_sha256_and_classifies_xodus_errors() {
        let valid = "adb23afbcf6315b4278ec01e06ee9d512a3ea705d0ed182c26d9a1a5952d853a  xodus-cli.tar.gz\n";
        assert_eq!(
            parse_sha256_text(valid).as_deref(),
            Some("adb23afbcf6315b4278ec01e06ee9d512a3ea705d0ed182c26d9a1a5952d853a")
        );
        assert!(parse_sha256_text("not-a-hash").is_none());

        assert!(classify_xodus_error("Package was not found, is it owned by the user?")
            .contains("does not own"));
        assert!(classify_xodus_error("not enough free disk space on /home")
            .contains("disk space"));
        assert!(classify_xodus_error("Exchange token supports only singular token\nFault(Fault)")
            .contains("MS Store Sign Out"));
        assert!(classify_xodus_error("Failed to get exchange MS token")
            .contains("expired"));
        assert!(classify_xodus_error("Gdk-Message: Error 71 (Protocol error) dispatching to Wayland display")
            .contains("WEBKIT_DISABLE_DMABUF_RENDERER"));
        assert!(classify_xodus_error("Could not create default EGL display: EGL_BAD_PARAMETER. Aborting...")
            .contains("EGL display"));
        assert!(classify_xodus_error(r#"url: "http://assets1.xboxlive.com/a.msixvc", error: failed to lookup address information: Name or service not known"#)
            .contains("assets1.xboxlive.com"));
        assert!(classify_xodus_error("unknown variant `Trial`, expected one of `Device`, `KeyHolder`")
            .contains("license"));
        assert_eq!(
            classify_xodus_error("thread 'main' panicked at crates/xodus/src/foo.rs:10:5:\nserver returned 503\nnote: run with `RUST_BACKTRACE=1`"),
            "server returned 503"
        );
    }

    #[test]
    fn parses_indicatif_progress_and_strips_bars() {
        assert_eq!(
            parse_indicatif_progress("  Downloading   512.00 MiB / 1024.00 MiB [====>---] 50%"),
            Some((512 << 20, 1024 << 20, "Downloading".to_string()))
        );
        assert_eq!(
            parse_indicatif_progress("\x1b[32mInitializing\x1b[0m 10.0 MiB / 100.0 MiB [=>] 10%"),
            Some((10 << 20, 100 << 20, "Initializing".to_string()))
        );
        // Per-file progress bar must NOT drive total progress
        assert!(parse_indicatif_progress("  Downloading hurt_land1.fsb   1.2 MiB / 2.0 MiB [==] 60%").is_none());

        assert_eq!(
            strip_bar_frames("Downloading                   12.34 MiB / 862.00 MiB [===>----] 1%\0\0"),
            ""
        );
        assert_eq!(
            strip_bar_frames("not entitled to this content  Downloading          12.34 MiB / 862.00 MiB [===>] 1%"),
            "not entitled to this content"
        );
    }

    #[test]
    fn normalizes_msixvc_urls_and_env_defaults_and_cache_cleanup() {
        let urls = vec![
            "https://evil.example.com/game.msixvc".into(),
            "http://assets9.xboxlive.com/p/game.msixvc?filename=Game.msixvc".into(),
            "http://assets2.xboxlive.com/p/game.msixvc?filename=Game.msixvc&v=1".into(),
            "http://assets1.xboxlive.com/p/game.msixvc?filename=Other.msixvc".into(),
            "http://assets1.xboxlive.com/p/game.msixvc".into(),
            "http://assets1.xboxlive.com/p/other.zip".into(),
        ];
        assert_eq!(
            normalize_msixvc_urls(&urls),
            vec![
                "http://assets2.xboxlive.com/p/game.msixvc?v=1",
                "http://assets1.xboxlive.com/p/game.msixvc",
                "http://assets9.xboxlive.com/p/game.msixvc",
            ]
        );

        let fake_home = std::env::temp_dir().join(format!("oc_xodus_home_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&fake_home).unwrap();
        std::fs::write(fake_home.join(".Xauthority"), b"xauth").unwrap();
        let env = build_isolated_env_map(
            &fake_home.join("xodus_home"),
            Some(&fake_home),
            None,
            false,
            false,
            None,
        );
        assert_eq!(env.get("WEBKIT_DISABLE_DMABUF_RENDERER").map(String::as_str), Some("1"));
        assert_eq!(env.get("WEBKIT_A11Y_BUS_ADDRESS").map(String::as_str), Some(""));
        assert_eq!(
            env.get("XAUTHORITY").map(String::as_str),
            Some(fake_home.join(".Xauthority").to_string_lossy().as_ref())
        );

        let dest = fake_home.join("dest");
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(dest.join(PACKAGE_CACHE_FILE), b"cache").unwrap();
        std::fs::write(dest.join(".xodus-streaming-tmp.msixvc"), b"tmp").unwrap();
        cleanup_stale_package_caches(&dest);
        assert!(!dest.join(PACKAGE_CACHE_FILE).exists());
        assert!(!dest.join(".xodus-streaming-tmp.msixvc").exists());

        std::fs::write(dest.join("Minecraft.Windows.exe"), b"MZ").unwrap();
        std::fs::write(dest.join(PACKAGE_CACHE_FILE), b"cache").unwrap();
        std::fs::write(dest.join(".xodus-streaming-tmp2.msixvc"), b"tmp").unwrap();
        cleanup_stale_package_caches(&dest);
        assert!(dest.join(PACKAGE_CACHE_FILE).is_file());
        assert!(!dest.join(".xodus-streaming-tmp2.msixvc").exists());
        let _ = std::fs::remove_dir_all(&fake_home);
    }

    #[test]
    fn validates_keyring_and_generates_wrapper() {
        assert!(keyring_has_user_session(
            r#"{"user-tokens": {}, "user-DA": "ok"}"#
        ));
        assert!(!keyring_has_user_session(r#"{"device-tokens": {}}"#));

        let tmp = std::env::temp_dir().join(format!("oc_xodus_wrap_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();
        let orig_env = BTreeMap::from([
            ("HOME".to_string(), Some("/home/tester".to_string())),
            ("XDG_DATA_HOME".to_string(), None),
        ]);
        let wrapper = prepare_xodus_launch_wrapper(
            &tmp,
            &["python3".into(), "/opt/proton/proton".into(), "run".into()],
            &["-Editor".into(), "true".into()],
            &orig_env,
        )
        .unwrap();
        let text = std::fs::read_to_string(&wrapper).unwrap();
        assert!(text.contains("WINE_DLL_FILE_MAP"));
        assert!(text.contains("/opt/proton/proton"));
        assert!(text.contains("-Editor"));
        assert!(text.contains("/home/tester"));
        assert!(text.contains("finally:"));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
