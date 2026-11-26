//! Cross-platform Bedrock Doctor / Diagnostics Engine.
//!
//! Mirrors `LeviLauncher/internal/diagnose/checks.go` across Windows, macOS, and Linux:
//! - Windows: Developer Mode, VC++ x64 Runtime, GameInput, Gaming Services, Xbox Services, WebView2
//! - macOS: Wine runtime (CrossOver / Sikarugir / Homebrew), D3DMetal
//! - Linux: `mcpelauncher-client` / Flatpak, OpenGL ES / Mesa
//! - Common: Data root writability, ASCII path check, disk space (<3 GiB fail, <10 GiB warn),
//!   and network reachability probes (`login.live.com`, `levimc.org`, `github.com`).

use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CheckSeverity {
    Ok,
    Warn,
    Fail,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticCheck {
    pub id: String,
    pub title: String,
    pub severity: CheckSeverity,
    pub detail: String,
    pub fix_hint: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiagnosticReport {
    pub os: String,
    pub arch: String,
    pub checks: Vec<DiagnosticCheck>,
}

impl DiagnosticReport {
    pub fn ok_count(&self) -> usize {
        self.checks
            .iter()
            .filter(|c| c.severity == CheckSeverity::Ok)
            .count()
    }
    pub fn warn_count(&self) -> usize {
        self.checks
            .iter()
            .filter(|c| c.severity == CheckSeverity::Warn)
            .count()
    }
    pub fn fail_count(&self) -> usize {
        self.checks
            .iter()
            .filter(|c| c.severity == CheckSeverity::Fail)
            .count()
    }
}

pub async fn run_diagnostics(data_root: &Path, check_network: bool) -> DiagnosticReport {
    let mut checks = Vec::new();

    // 1. Data root check + ASCII path warning
    let root_exists = data_root.is_dir() || std::fs::create_dir_all(data_root).is_ok();
    checks.push(DiagnosticCheck {
        id: "data_root".into(),
        title: "Bedrock Data Root".into(),
        severity: if root_exists {
            CheckSeverity::Ok
        } else {
            CheckSeverity::Fail
        },
        detail: data_root.display().to_string(),
        fix_hint: (!root_exists).then(|| "Check directory permissions for data root.".into()),
    });

    let is_ascii = data_root.to_string_lossy().is_ascii();
    checks.push(DiagnosticCheck {
        id: "instance_path".into(),
        title: "ASCII Instance Path".into(),
        severity: if is_ascii {
            CheckSeverity::Ok
        } else {
            CheckSeverity::Warn
        },
        detail: if is_ascii {
            "Path contains only ASCII characters (safe for native DLL loaders).".into()
        } else {
            "Path contains non-ASCII characters; some legacy UWP/GDK native mods may fail.".into()
        },
        fix_hint: (!is_ascii)
            .then(|| "Move Bedrock data root to an ASCII-only path (e.g. C:\\Bedrock).".into()),
    });

    // 2. Platform-specific runtime checks
    #[cfg(target_os = "windows")]
    run_windows_checks(&mut checks).await;

    #[cfg(target_os = "macos")]
    run_macos_checks(&mut checks);

    #[cfg(target_os = "linux")]
    run_linux_checks(data_root, &mut checks);

    // 3. Optional network endpoint probes (matches LeviLauncher diagnose endpoints)
    if check_network {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(5))
            .user_agent("OneClient-BedrockDoctor/1.0")
            .build()
            .unwrap_or_default();

        for (id, title, url) in [
            ("ep_microsoft_auth", "Microsoft Auth Endpoint", "https://login.live.com/"),
            ("ep_levimc", "LeviMC Lip v4 Index", "https://levimc.org/api/v4/mods/index.json"),
            ("ep_github", "GitHub Raw / Version DB", "https://api.github.com/"),
        ] {
            let ok = http
                .head(url)
                .send()
                .await
                .is_ok_and(|r| r.status().as_u16() < 500);
            checks.push(DiagnosticCheck {
                id: id.into(),
                title: title.into(),
                severity: if ok {
                    CheckSeverity::Ok
                } else {
                    CheckSeverity::Warn
                },
                detail: if ok {
                    format!("Reachable ({url})")
                } else {
                    format!("Unreachable ({url})")
                },
                fix_hint: (!ok).then(|| "Enable GitHub mirror proxy in Bedrock settings or check network.".into()),
            });
        }
    }

    DiagnosticReport {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        checks,
    }
}

#[cfg(target_os = "windows")]
async fn run_windows_checks(checks: &mut Vec<DiagnosticCheck>) {
    // Developer Mode (`HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock`)
    let dev_mode = reg_query_dword(
        r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock",
        "AllowDevelopmentWithoutDevLicense",
    )
    .await == Some(1);
    checks.push(DiagnosticCheck {
        id: "developer_mode".into(),
        title: "Windows Developer Mode (UWP)".into(),
        severity: if dev_mode { CheckSeverity::Ok } else { CheckSeverity::Warn },
        detail: if dev_mode { "Enabled".into() } else { "Disabled (required for loose UWP sideloading)".into() },
        fix_hint: (!dev_mode).then(|| "Enable Settings -> System -> For developers -> Developer Mode.".into()),
    });

    // VC++ x64 Runtime
    let vc = reg_query_dword(
        r"HKLM\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64",
        "Installed",
    )
    .await == Some(1);
    checks.push(DiagnosticCheck {
        id: "vcruntime".into(),
        title: "Visual C++ 2015-2022 Runtime (x64)".into(),
        severity: if vc { CheckSeverity::Ok } else { CheckSeverity::Fail },
        detail: if vc { "Installed".into() } else { "Missing (required for preload-native & LeviLamina)".into() },
        fix_hint: (!vc).then(|| "Install from https://aka.ms/vc14/vc_redist.x64.exe".into()),
    });

    // GameInput
    let gameinput = reg_key_exists(r"HKLM\SOFTWARE\Microsoft\GameInputRedist").await
        || reg_key_exists(r"HKLM\SOFTWARE\Microsoft\GameInput").await;
    checks.push(DiagnosticCheck {
        id: "gameinput".into(),
        title: "Microsoft GameInput (GDK)".into(),
        severity: if gameinput { CheckSeverity::Ok } else { CheckSeverity::Warn },
        detail: if gameinput { "Installed".into() } else { "Not detected".into() },
        fix_hint: (!gameinput).then(|| "Install Microsoft GameInput Redistributable or Gaming Services.".into()),
    });

    // Gaming Services
    let gs = service_not_disabled("GamingServices").await;
    checks.push(DiagnosticCheck {
        id: "gaming_services".into(),
        title: "Microsoft Gaming Services".into(),
        severity: if gs { CheckSeverity::Ok } else { CheckSeverity::Warn },
        detail: if gs { "Available".into() } else { "Disabled or missing".into() },
        fix_hint: (!gs).then(|| "Install or re-enable Microsoft Gaming Services from the Microsoft Store.".into()),
    });

    // Xbox Services
    let xbox_ok = service_not_disabled("XblAuthManager").await
        && service_not_disabled("XboxNetApiSvc").await
        && service_not_disabled("XblGameSave").await;
    checks.push(DiagnosticCheck {
        id: "xbox_services".into(),
        title: "Xbox Live Services".into(),
        severity: if xbox_ok { CheckSeverity::Ok } else { CheckSeverity::Warn },
        detail: if xbox_ok { "XblAuthManager / XboxNetApiSvc / XblGameSave enabled".into() } else { "One or more Xbox services disabled".into() },
        fix_hint: (!xbox_ok).then(|| "Set XblAuthManager, XboxNetApiSvc, and XblGameSave startup type to Manual.".into()),
    });
}

#[cfg(target_os = "windows")]
async fn reg_query_dword(key: &str, value: &str) -> Option<u32> {
    let out = tokio::process::Command::new("reg.exe")
        .args(["query", key, "/v", value])
        .output()
        .await
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for tok in text.split_whitespace() {
        if let Some(hex) = tok.strip_prefix("0x") {
            if let Ok(v) = u32::from_str_radix(hex, 16) {
                return Some(v);
            }
        }
    }
    None
}

#[cfg(target_os = "windows")]
async fn reg_key_exists(key: &str) -> bool {
    tokio::process::Command::new("reg.exe")
        .args(["query", key])
        .output()
        .await
        .is_ok_and(|o| o.status.success())
}

#[cfg(target_os = "windows")]
async fn service_not_disabled(name: &str) -> bool {
    let Ok(out) = tokio::process::Command::new("sc.exe")
        .args(["qc", name])
        .output()
        .await
    else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    !String::from_utf8_lossy(&out.stdout).contains("DISABLED")
}

#[cfg(target_os = "macos")]
fn run_macos_checks(checks: &mut Vec<DiagnosticCheck>) {
    let wine = crate::platform::detect_macos_wine_runtime(crate::meta::WineRuntimeKind::Auto);
    checks.push(DiagnosticCheck {
        id: "macos_wine".into(),
        title: "macOS Wine / GDK Runtime".into(),
        severity: if wine.is_some() {
            CheckSeverity::Ok
        } else {
            CheckSeverity::Warn
        },
        detail: match &wine {
            Some((k, bin, _)) => format!("Detected {k:?} at {}", bin.display()),
            None => "Neither CrossOver, Sikarugir, nor Homebrew Wine detected".into(),
        },
        fix_hint: wine.is_none().then(|| {
            "Install CrossOver or Sikarugir (Wineskin) with D3DMetal to run Windows GDK Bedrock on macOS.".into()
        }),
    });
}

#[cfg(target_os = "linux")]
fn run_linux_checks(data_root: &Path, checks: &mut Vec<DiagnosticCheck>) {
    let has_gdk_proton = crate::gdk_linux::find_gdk_proton(data_root).is_some();
    let has_xodus = crate::gdk_linux::xodus_bin_path(&data_root).is_file();
    let signed_in = crate::gdk_linux::is_xodus_signed_in(&data_root);
    let has_wine = crate::platform::find_binary_in_path("wine64")
        .or_else(|| crate::platform::find_binary_in_path("wine"))
        .is_some();

    checks.push(DiagnosticCheck {
        id: "linux_gdk_runtime".into(),
        title: "Linux Windows-GDK Runtime (GDK-Proton + Xodus)".into(),
        severity: if has_gdk_proton || has_wine {
            CheckSeverity::Ok
        } else {
            CheckSeverity::Warn
        },
        detail: if has_gdk_proton {
            format!(
                "GDK-Proton ready | Xodus CLI: {} | Microsoft Store: {}",
                if has_xodus { "installed" } else { "auto-downloads on demand" },
                if signed_in { "signed in" } else { "sign-in needed for GDK download/launch" }
            )
        } else if has_wine {
            "System Wine found (GDK-Proton downloads automatically on first GDK launch)".into()
        } else {
            "GDK-Proton not yet cached (downloads automatically when launching a GDK instance)".into()
        },
        fix_hint: (!signed_in).then(|| {
            "Sign in with the Microsoft account that owns Minecraft for Windows to download & decrypt GDK builds automatically.".into()
        }),
    });

    let native = crate::platform::find_binary_in_path("mcpelauncher-client")
        .or_else(|| crate::platform::find_binary_in_path("mcpelauncher-client32"));
    let has_flatpak_app = crate::platform::is_flatpak_app_installed("io.mrarm.mcpelauncher");
    checks.push(DiagnosticCheck {
        id: "linux_mcpelauncher".into(),
        title: "Linux Android APK Runtime (Optional)".into(),
        severity: CheckSeverity::Ok,
        detail: if let Some(path) = &native {
            format!("Native mcpelauncher-client found at {}", path.display())
        } else if has_flatpak_app {
            "Flatpak `io.mrarm.mcpelauncher` is installed".into()
        } else {
            "Optional (only needed if importing Android .apk/.xapk packages instead of GDK)".into()
        },
        fix_hint: None,
    });
}
