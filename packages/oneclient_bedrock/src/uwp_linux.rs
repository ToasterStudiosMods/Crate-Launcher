//! Minimal Linux UWP compatibility layer provisioning for legacy Windows UWP (`.appx`) Bedrock builds.
//!
//! Sets up:
//! - Official Microsoft VCLibs 14.0 (`Microsoft.VCLibs.x64.14.00.Desktop.appx`) desktop runtime DLLs
//! - Generated `_app.dll` forwarders (`concrt140_app`, `msvcp140_app`, `vcruntime140_app`, `vccorlib140_app`
//!   with `ResolveDelayLoadsFromDll` IAT resolution hook)
//! - WineD3D UWP interop proxies (`d3d11.dll`, `dxgi.dll`, `d3dcompiler_47.dll`)
//! - `uwp_compat.dll` minimal WinRT shim and Wine `ActivatableClassId` registrations inside the instance prefix
//!
//! Store licensing (`CurrentApp::LicenseInformation`) is strictly reported honestly (`IsTrial = 1`, `IsActive = 0`)
//! without DRM spoofing or bypasses.

use std::path::{Path, PathBuf};

use byteorder::{ByteOrder, LittleEndian};
use sha2::{Digest, Sha256};

use crate::{BedrockError, BedrockResult};

/// Official Microsoft Visual C++ UWP Desktop runtime package (verified by `VCLIBS_APPX_SHA256`).
pub const VCLIBS_APPX_URL: &str = "https://aka.ms/Microsoft.VCLibs.x64.14.00.Desktop.appx";
pub const VCLIBS_APPX_SHA256: &str =
    "b56a9101f706f9d95f815f5b7fa6efbac972e86573d378b96a07cff5540c5961";

pub const VCLIBS_RUNTIME_DLLS: &[&str] = &[
    "vccorlib140.dll",
    "msvcp140.dll",
    "msvcp140_1.dll",
    "msvcp140_2.dll",
    "msvcp140_atomic_wait.dll",
    "msvcp140_codecvt_ids.dll",
    "concrt140.dll",
    "vcruntime140.dll",
    "vcruntime140_1.dll",
];

pub const UWP_DLL_OVERRIDES: &str =
    "vccorlib140,msvcp140,concrt140,vcruntime140,vcruntime140_1,dxgi,d3d11,d3dcompiler_47=n";

/// All WinRT `ActivatableClassId` names implemented in `uwp_compat.c` (`DllGetActivationFactory`).
pub const ACTIVATABLE_CLASSES: &[&str] = &[
    "Windows.Devices.Enumeration.Pnp.PnpObject",
    "Windows.ApplicationModel.Core.CoreApplication",
    "Windows.UI.Core.CoreWindow",
    "Windows.UI.Core.CoreCursor",
    "Windows.UI.ViewManagement.ApplicationView",
    "Windows.Graphics.Display.DisplayInformation",
    "Windows.Foundation.Metadata.ApiInformation",
    "Windows.System.Profile.AnalyticsInfo",
    "Windows.UI.Core.SystemNavigationManager",
    "Windows.Devices.Input.MouseDevice",
    "Windows.UI.Input.PointerVisualizationSettings",
    "Windows.UI.ViewManagement.ApplicationViewScaling",
    "Windows.UI.ViewManagement.InputPane",
    "Windows.ApplicationModel.Preview.Holographic.HolographicApplicationPreview",
    "Windows.ApplicationModel.Resources.Core.ResourceContext",
    "Windows.Devices.Input.MouseCapabilities",
    "Windows.System.MemoryManager",
    "Windows.System.Threading.ThreadPoolTimer",
    "Windows.Foundation.Diagnostics.LoggingChannel",
    "Windows.Foundation.Diagnostics.LoggingFields",
    "Windows.ApplicationModel.DataTransfer.Clipboard",
    "Windows.ApplicationModel.DataTransfer.StandardDataFormats",
    "Windows.ApplicationModel.Package",
    "Windows.Storage.ApplicationData",
    "Windows.System.Profile.HardwareIdentification",
    "Windows.Networking.Connectivity.NetworkInformation",
    "Windows.Storage.Streams.DataReader",
    "Windows.Security.Cryptography.Core.MacAlgorithmNames",
    "Windows.Security.Cryptography.Core.MacAlgorithmProvider",
    "Windows.Security.Cryptography.Core.CryptographicEngine",
    "Windows.Security.Cryptography.DataProtection.DataProtectionProvider",
    "Windows.Security.Cryptography.CryptographicBuffer",
    "Windows.System.User",
    "Windows.System.UserPicker",
    "Windows.Security.Authentication.Web.Core.WebAuthenticationCoreManager",
    "Windows.Security.Authentication.Web.Core.WebTokenRequest",
    "Windows.Security.Credentials.WebAccountProvider",
    "Windows.Security.Credentials.WebAccount",
    "Windows.ApplicationModel.Store.CurrentApp",
];

const SRC_UWP_COMPAT_C: &str = include_str!("../assets/uwp_compat/uwp_compat.c");
const SRC_UWP_COMPAT_DEF: &str = include_str!("../assets/uwp_compat/uwp_compat.def");
const SRC_D3D11_PROXY_C: &str = include_str!("../assets/uwp_compat/d3d11_proxy.c");
const SRC_DXGI_PROXY_C: &str = include_str!("../assets/uwp_compat/dxgi_proxy.c");
const SRC_D3DCOMPILER_PROXY_C: &str = include_str!("../assets/uwp_compat/d3dcompiler_proxy.c");
const SRC_VCCORLIB_SHIM_C: &str = include_str!("../assets/uwp_compat/vccorlib_shim.c");
const SRC_DLLMAIN_C: &str = include_str!("../assets/uwp_compat/dllmain.c");

const BUILT_SHIM_FILES: &[&str] = &[
    "uwp_compat.dll",
    "concrt140_app.dll",
    "msvcp140_app.dll",
    "vcruntime140_app.dll",
    "vccorlib140_app.dll",
    "d3d11.dll",
    "dxgi.dll",
    "d3dcompiler_47.dll",
];

pub fn uwp_compat_dir(data_root: &Path) -> PathBuf {
    crate::gdk_linux::runtime_dir(data_root).join("uwp-compat")
}

pub fn linux_path_to_wine_z(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let trimmed = raw.trim_start_matches('/');
    if trimmed.is_empty() {
        "Z:\\".to_string()
    } else {
        format!("Z:\\{}", trimmed.replace('/', "\\"))
    }
}

pub fn find_wine_binary(proton_dir: &Path) -> Option<PathBuf> {
    let candidates = [
        proton_dir.join("files/bin-wow64/wine"),
        proton_dir.join("files/bin/wine64"),
        proton_dir.join("files/bin/wine"),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

pub fn find_wineserver_binary(proton_dir: &Path) -> Option<PathBuf> {
    let candidates = [
        proton_dir.join("files/bin-wow64/wineserver"),
        proton_dir.join("files/bin/wineserver"),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

/// Reads named exports from a PE32+ (x86_64) DLL without shelling out.
pub fn read_pe_exports(path: &Path) -> BedrockResult<Vec<String>> {
    let data = std::fs::read(path)?;
    parse_pe_exports_bytes(&data).map_err(|msg| {
        BedrockError::Pe(format!("{}: {msg}", path.display()))
    })
}

pub fn parse_pe_exports_bytes(data: &[u8]) -> Result<Vec<String>, String> {
    if data.len() < 0x40 || &data[0..2] != b"MZ" {
        return Err("missing MZ header".into());
    }
    let pe_off = LittleEndian::read_u32(&data[0x3c..0x40]) as usize;
    if pe_off.checked_add(24).is_none_or(|end| end > data.len()) || &data[pe_off..pe_off + 4] != b"PE\0\0" {
        return Err("missing PE signature".into());
    }
    let num_sections = LittleEndian::read_u16(&data[pe_off + 6..pe_off + 8]) as usize;
    let opt_size = LittleEndian::read_u16(&data[pe_off + 20..pe_off + 22]) as usize;
    let opt_off = pe_off + 24;
    let sec_off = opt_off
        .checked_add(opt_size)
        .ok_or_else(|| "invalid optional header size".to_string())?;
    if opt_size < 120 || sec_off + num_sections * 40 > data.len() {
        return Err("truncated PE headers or section table".into());
    }
    let magic = LittleEndian::read_u16(&data[opt_off..opt_off + 2]);
    let dir_off = match magic {
        0x20b => opt_off + 112, // PE32+
        0x10b => opt_off + 96,  // PE32
        other => return Err(format!("unsupported PE optional magic 0x{other:x}")),
    };
    let exp_rva = LittleEndian::read_u32(&data[dir_off..dir_off + 4]);
    if exp_rva == 0 {
        return Ok(Vec::new());
    }

    let mut sections = Vec::with_capacity(num_sections);
    for i in 0..num_sections {
        let o = sec_off + i * 40;
        let vsize = LittleEndian::read_u32(&data[o + 8..o + 12]);
        let va = LittleEndian::read_u32(&data[o + 12..o + 16]);
        let rsize = LittleEndian::read_u32(&data[o + 16..o + 20]);
        let ra = LittleEndian::read_u32(&data[o + 20..o + 24]);
        sections.push((va, vsize.max(rsize), ra));
    }

    let rva_to_off = |rva: u32| -> Option<usize> {
        for &(va, sz, ra) in &sections {
            if rva >= va && rva < va.saturating_add(sz) {
                return (ra as usize).checked_add((rva - va) as usize);
            }
        }
        None
    };

    let exp_off = rva_to_off(exp_rva).ok_or_else(|| "export directory RVA unmapped".to_string())?;
    if exp_off + 40 > data.len() {
        return Err("truncated export directory".into());
    }
    let num_names = LittleEndian::read_u32(&data[exp_off + 24..exp_off + 28]) as usize;
    let names_rva = LittleEndian::read_u32(&data[exp_off + 32..exp_off + 36]);
    if num_names == 0 {
        return Ok(Vec::new());
    }
    let names_off = rva_to_off(names_rva).ok_or_else(|| "export names RVA unmapped".to_string())?;
    if names_off + num_names * 4 > data.len() {
        return Err("truncated export name table".into());
    }

    let mut out = Vec::with_capacity(num_names);
    for i in 0..num_names {
        let sym_rva = LittleEndian::read_u32(&data[names_off + i * 4..names_off + i * 4 + 4]);
        let sym_off = rva_to_off(sym_rva)
            .ok_or_else(|| format!("export symbol #{i} RVA 0x{sym_rva:x} unmapped"))?;
        let rest = &data[sym_off..];
        let nul = rest
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| format!("unterminated export symbol #{i}"))?;
        let name = std::str::from_utf8(&rest[..nul])
            .map_err(|e| format!("non-UTF8 export symbol #{i}: {e}"))?;
        out.push(name.to_string());
    }
    Ok(out)
}

/// Ensures official Microsoft VCLibs 14.0 Desktop DLLs are downloaded (SHA-256 verified) and extracted.
pub async fn ensure_vclibs(data_root: &Path) -> BedrockResult<PathBuf> {
    let base = uwp_compat_dir(data_root);
    let vclibs_dir = base.join("vclibs");
    if VCLIBS_RUNTIME_DLLS.iter().all(|dll| vclibs_dir.join(dll).is_file()) {
        return Ok(vclibs_dir);
    }

    tokio::fs::create_dir_all(&base).await?;
    let appx_path = base.join("Microsoft.VCLibs.x64.14.00.Desktop.appx");
    let mut need_download = true;
    if appx_path.is_file() {
        if let Ok(bytes) = tokio::fs::read(&appx_path).await {
            if sha256_hex(&bytes) == VCLIBS_APPX_SHA256 {
                need_download = false;
            }
        }
    }

    if need_download {
        let http = reqwest::Client::builder()
            .user_agent("OneClient-BedrockEngine/1.0")
            .build()
            .unwrap_or_default();
        let resp = http.get(VCLIBS_APPX_URL).send().await?.error_for_status()?;
        let bytes = resp.bytes().await?;
        let actual = sha256_hex(&bytes);
        if actual != VCLIBS_APPX_SHA256 {
            return Err(BedrockError::InvalidFormat(format!(
                "VCLibs checksum mismatch: expected {VCLIBS_APPX_SHA256}, got {actual}"
            )));
        }
        let part = base.join("Microsoft.VCLibs.x64.14.00.Desktop.appx.part");
        tokio::fs::write(&part, &bytes).await?;
        tokio::fs::rename(&part, &appx_path).await?;
    }

    let tmp_dir = base.join(format!(".tmp-vclibs-{}", uuid::Uuid::new_v4().simple()));
    tokio::fs::create_dir_all(&tmp_dir).await?;
    extract_selected_from_zip(&appx_path, &tmp_dir, VCLIBS_RUNTIME_DLLS).await?;
    if vclibs_dir.exists() {
        let _ = tokio::fs::remove_dir_all(&vclibs_dir).await;
    }
    tokio::fs::rename(&tmp_dir, &vclibs_dir).await?;
    Ok(vclibs_dir)
}

async fn extract_selected_from_zip(
    zip_path: &Path,
    dest_dir: &Path,
    wanted: &[&str],
) -> BedrockResult<()> {
    #[allow(deprecated)]
    let reader = async_zip::tokio::read::fs::ZipFileReader::new(zip_path)
        .await
        .map_err(|e| BedrockError::Zip(format!("opening VCLibs appx: {e}")))?;

    for name in wanted {
        let idx = reader
            .file()
            .entries()
            .iter()
            .enumerate()
            .find_map(|(i, e)| {
                let raw = e.filename().as_str().ok()?;
                let norm = raw.replace('\\', "/");
                let base = norm.rsplit('/').next().unwrap_or(&norm);
                base.eq_ignore_ascii_case(name).then_some(i)
            })
            .ok_or_else(|| {
                BedrockError::Zip(format!("'{name}' not found inside VCLibs package"))
            })?;

        use futures_util::io::AsyncReadExt as _;
        let mut entry = reader
            .reader_with_entry(idx)
            .await
            .map_err(|e| BedrockError::Zip(format!("reading zip entry '{name}': {e}")))?;
        let mut buf = Vec::new();
        entry
            .read_to_end(&mut buf)
            .await
            .map_err(|e| BedrockError::Zip(format!("decompressing '{name}': {e}")))?;
        tokio::fs::write(dest_dir.join(name), &buf).await?;
    }
    Ok(())
}

/// Ensures `uwp_compat.dll`, `_app.dll` forwarders, and WineD3D UWP proxy DLLs are compiled and cached.
pub async fn ensure_uwp_shim_binaries(
    data_root: &Path,
    proton_dir: &Path,
    vclibs_dir: &Path,
) -> BedrockResult<PathBuf> {
    let base = uwp_compat_dir(data_root);
    let bin_dir = base.join("bin");
    let build_dir = base.join("build");

    let expected_stamp = compute_build_stamp(proton_dir, vclibs_dir);
    let stamp_path = bin_dir.join(".stamp");
    let all_built = BUILT_SHIM_FILES.iter().all(|f| bin_dir.join(f).is_file());
    if all_built {
        if let Ok(cur) = tokio::fs::read_to_string(&stamp_path).await {
            if cur.trim() == expected_stamp {
                return Ok(bin_dir);
            }
        }
    }

    let clang = crate::platform::find_binary_in_path("clang");
    let lld_link = crate::platform::find_binary_in_path("lld-link");
    let llvm_dlltool = crate::platform::find_binary_in_path("llvm-dlltool");
    let (Some(clang), Some(lld_link), Some(llvm_dlltool)) = (clang, lld_link, llvm_dlltool) else {
        if all_built {
            return Ok(bin_dir);
        }
        return Err(BedrockError::Platform {
            code: "ERR_UWP_TOOLCHAIN_MISSING".into(),
            message: "Building the Linux UWP compatibility shim requires `clang`, `lld-link`, and `llvm-dlltool` in PATH.".into(),
        });
    };

    let proton = proton_dir.to_path_buf();
    let vclibs = vclibs_dir.to_path_buf();
    let b_dir = build_dir.clone();
    let o_dir = bin_dir.clone();
    let stamp = expected_stamp.clone();

    tokio::task::spawn_blocking(move || {
        build_all_shims_blocking(&clang, &lld_link, &llvm_dlltool, &proton, &vclibs, &b_dir, &o_dir, &stamp)
    })
    .await
    .map_err(|e| BedrockError::Platform {
        code: "ERR_UWP_BUILD".into(),
        message: format!("shim build task panicked: {e}"),
    })??;

    Ok(bin_dir)
}

#[allow(clippy::too_many_arguments)]
fn build_all_shims_blocking(
    clang: &Path,
    lld_link: &Path,
    llvm_dlltool: &Path,
    proton_dir: &Path,
    vclibs_dir: &Path,
    build_dir: &Path,
    out_dir: &Path,
    stamp: &str,
) -> BedrockResult<()> {
    std::fs::create_dir_all(build_dir)?;
    let stage_out = build_dir.join("out");
    std::fs::create_dir_all(&stage_out)?;

    // Stage embedded sources
    for (name, content) in [
        ("uwp_compat.c", SRC_UWP_COMPAT_C),
        ("uwp_compat.def", SRC_UWP_COMPAT_DEF),
        ("d3d11_proxy.c", SRC_D3D11_PROXY_C),
        ("dxgi_proxy.c", SRC_DXGI_PROXY_C),
        ("d3dcompiler_proxy.c", SRC_D3DCOMPILER_PROXY_C),
        ("vccorlib_shim.c", SRC_VCCORLIB_SHIM_C),
        ("dllmain.c", SRC_DLLMAIN_C),
    ] {
        std::fs::write(build_dir.join(name), content)?;
    }

    let wine_x64 = proton_dir.join("files/lib/wine/x86_64-windows");

    // 1. Generate Win32/COM import libraries from Proton's x86_64-windows builtins
    for dll in ["kernel32", "user32", "gdi32", "combase", "ole32"] {
        let src_dll = wine_x64.join(format!("{dll}.dll"));
        let syms = read_pe_exports(&src_dll)?;
        let def_path = build_dir.join(format!("{dll}_wine.def"));
        let lib_path = build_dir.join(format!("{dll}.lib"));

        let mut def = format!("LIBRARY {dll}.dll\nEXPORTS\n");
        for s in syms {
            if s.starts_with('?') || s.starts_with('@') {
                def.push_str(&format!("    \"{s}\"\n"));
            } else {
                def.push_str(&format!("    {s}\n"));
            }
        }
        std::fs::write(&def_path, def)?;
        run_tool(
            llvm_dlltool,
            build_dir,
            &[
                "-m",
                "i386:x86-64",
                "-d",
                &def_path.to_string_lossy(),
                "-l",
                &lib_path.to_string_lossy(),
            ],
            &format!("llvm-dlltool {dll}"),
        )?;
    }

    // 2. Compile C objects
    for (src, obj) in [
        ("uwp_compat.c", "uwp_compat.obj"),
        ("d3d11_proxy.c", "d3d11_proxy.obj"),
        ("dxgi_proxy.c", "dxgi_proxy.obj"),
        ("d3dcompiler_proxy.c", "d3dcompiler_proxy.obj"),
        ("vccorlib_shim.c", "vccorlib_shim.obj"),
        ("dllmain.c", "dllmain.obj"),
    ] {
        run_tool(
            clang,
            build_dir,
            &[
                "--target=x86_64-pc-windows-msvc",
                "-ffreestanding",
                "-fno-builtin",
                "-fno-stack-protector",
                "-mno-stack-arg-probe",
                "-O2",
                "-Wall",
                "-c",
                src,
                "-o",
                obj,
            ],
            &format!("clang {src}"),
        )?;
    }

    // 3. Link uwp_compat.dll
    run_tool(
        lld_link,
        build_dir,
        &[
            "/dll",
            "/noentry",
            "/machine:x64",
            "/entry:DllMain",
            "/def:uwp_compat.def",
            "uwp_compat.obj",
            "kernel32.lib",
            "user32.lib",
            "gdi32.lib",
            "combase.lib",
            "ole32.lib",
            &format!("/out:{}", stage_out.join("uwp_compat.dll").display()),
        ],
        "lld-link uwp_compat.dll",
    )?;

    // 4. Link *_app.dll forwarders (NOTE: do not quote right-hand C++ mangled target symbols)
    for base_name in ["concrt140", "vcruntime140", "vccorlib140", "msvcp140"] {
        let app_name = format!("{base_name}_app");
        let syms = read_pe_exports(&vclibs_dir.join(format!("{base_name}.dll")))?;
        let def_path = build_dir.join(format!("{app_name}.def"));
        let mut def = format!("LIBRARY {app_name}.dll\nEXPORTS\n");
        for s in syms {
            def.push_str(&format!("    {s}={base_name}.{s}\n"));
        }
        std::fs::write(&def_path, def)?;

        let out_dll = stage_out.join(format!("{app_name}.dll"));
        let def_arg = format!("/def:{app_name}.def");
        let out_arg = format!("/out:{}", out_dll.display());
        if base_name == "vccorlib140" {
            run_tool(
                lld_link,
                build_dir,
                &[
                    "/dll",
                    "/nodefaultlib",
                    "/machine:x64",
                    "/entry:DllMain",
                    &def_arg,
                    "vccorlib_shim.obj",
                    "kernel32.lib",
                    &out_arg,
                ],
                "lld-link vccorlib140_app.dll",
            )?;
        } else {
            run_tool(
                lld_link,
                build_dir,
                &[
                    "/dll",
                    "/nodefaultlib",
                    "/machine:x64",
                    "/entry:DllMain",
                    &def_arg,
                    "dllmain.obj",
                    &out_arg,
                ],
                &format!("lld-link {app_name}.dll"),
            )?;
        }
    }

    // 5. Link d3d11.dll, dxgi.dll, d3dcompiler_47.dll WineD3D interop proxies
    link_proxy_dll(
        lld_link,
        build_dir,
        &wine_x64.join("d3d11.dll"),
        "d3d11.dll",
        "d3d11_real",
        "d3d11_proxy.def",
        &[
            ("CreateDirect3D11DeviceFromDXGIDevice", "Proxy_CreateDirect3D11DeviceFromDXGIDevice"),
            ("D3D11CreateDevice", "Proxy_D3D11CreateDevice"),
        ],
        &["d3d11_proxy.obj", "kernel32.lib"],
        &stage_out.join("d3d11.dll"),
    )?;

    link_proxy_dll(
        lld_link,
        build_dir,
        &wine_x64.join("dxgi.dll"),
        "dxgi.dll",
        "dxgi_real",
        "dxgi_proxy.def",
        &[
            ("CreateDXGIFactory", "Proxy_CreateDXGIFactory"),
            ("CreateDXGIFactory1", "Proxy_CreateDXGIFactory1"),
            ("CreateDXGIFactory2", "Proxy_CreateDXGIFactory2"),
            ("UWP_HookDXGIFactory", "Proxy_UWP_HookDXGIFactory"),
        ],
        &["dxgi_proxy.obj", "kernel32.lib", "user32.lib"],
        &stage_out.join("dxgi.dll"),
    )?;

    link_proxy_dll(
        lld_link,
        build_dir,
        &wine_x64.join("d3dcompiler_47.dll"),
        "d3dcompiler_47.dll",
        "d3dcompiler_47_real",
        "d3dcompiler_proxy.def",
        &[
            ("D3DCompile", "Proxy_D3DCompile"),
            ("D3DCompile2", "Proxy_D3DCompile2"),
        ],
        &["d3dcompiler_proxy.obj", "kernel32.lib"],
        &stage_out.join("d3dcompiler_47.dll"),
    )?;

    std::fs::create_dir_all(out_dir)?;
    for f in BUILT_SHIM_FILES {
        std::fs::copy(stage_out.join(f), out_dir.join(f))?;
    }
    std::fs::write(out_dir.join(".stamp"), format!("{stamp}\n"))?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn link_proxy_dll(
    lld_link: &Path,
    build_dir: &Path,
    real_dll: &Path,
    library_name: &str,
    real_alias: &str,
    def_name: &str,
    overrides: &[(&str, &str)],
    link_inputs: &[&str],
    out_dll: &Path,
) -> BedrockResult<()> {
    let real_exports = read_pe_exports(real_dll)?;
    let mut def = format!("LIBRARY {library_name}\nEXPORTS\n");
    for &(ext, internal) in overrides {
        def.push_str(&format!("    {ext}={internal}\n"));
    }
    for sym in real_exports {
        if overrides.iter().any(|&(ext, _)| ext == sym) {
            continue;
        }
        def.push_str(&format!("    {sym}={real_alias}.{sym}\n"));
    }
    std::fs::write(build_dir.join(def_name), def)?;

    let def_arg = format!("/def:{def_name}");
    let out_arg = format!("/out:{}", out_dll.display());
    let mut args = vec!["/dll", "/nodefaultlib", "/machine:x64", "/entry:DllMain", &def_arg];
    args.extend_from_slice(link_inputs);
    args.push(&out_arg);
    run_tool(lld_link, build_dir, &args, &format!("lld-link {library_name}"))
}

fn run_tool(exe: &Path, cwd: &Path, args: &[&str], label: &str) -> BedrockResult<()> {
    let out = std::process::Command::new(exe)
        .args(args)
        .current_dir(cwd)
        .output()
        .map_err(|e| BedrockError::Platform {
            code: "ERR_UWP_BUILD".into(),
            message: format!("failed to run {label}: {e}"),
        })?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        return Err(BedrockError::Platform {
            code: "ERR_UWP_BUILD".into(),
            message: format!(
                "{label} failed ({}): {stderr}{stdout}",
                out.status
            ),
        });
    }
    Ok(())
}

/// Prepares a Linux UWP instance directory and its Wine prefix for launch.
pub async fn prepare_linux_uwp_instance(
    data_root: &Path,
    instance_dir: &Path,
    exe_dir: &Path,
    proton_dir: &Path,
) -> BedrockResult<()> {
    let vclibs_dir = ensure_vclibs(data_root).await?;
    let bin_dir = ensure_uwp_shim_binaries(data_root, proton_dir, &vclibs_dir).await?;

    let wine_x64 = proton_dir.join("files/lib/wine/x86_64-windows");
    let compat_dir = instance_dir.join("compatdata");
    let pfx = compat_dir.join("pfx");
    let sys32 = pfx.join("drive_c/windows/system32");
    let pkg_data = instance_dir.join("packageData");

    tokio::fs::create_dir_all(&pkg_data.join("LocalState")).await?;
    tokio::fs::create_dir_all(&pkg_data.join("LocalCache")).await?;

    // Copy VCLibs, *_app forwarders, proxies, and WineD3D *_real backends into exe_dir
    for dll in VCLIBS_RUNTIME_DLLS {
        copy_if_changed(&vclibs_dir.join(dll), &exe_dir.join(dll)).await?;
    }
    for f in BUILT_SHIM_FILES {
        if *f == "uwp_compat.dll" {
            continue;
        }
        copy_if_changed(&bin_dir.join(f), &exe_dir.join(f)).await?;
    }
    for (src, dst) in [
        ("d3d11.dll", "d3d11_real.dll"),
        ("dxgi.dll", "dxgi_real.dll"),
        ("d3dcompiler_47.dll", "d3dcompiler_47_real.dll"),
    ] {
        copy_if_changed(&wine_x64.join(src), &exe_dir.join(dst)).await?;
    }

    // Ensure Wine prefix is initialized, builtins are symlinked, uwp_compat.dll is installed,
    // and all WinRT ActivatableClassId registry entries are registered.
    let wine = find_wine_binary(proton_dir).ok_or_else(|| BedrockError::Platform {
        code: "ERR_WINE_NOT_FOUND".into(),
        message: format!("No wine binary found inside GDK-Proton at {}", proton_dir.display()),
    })?;
    let wineserver = find_wineserver_binary(proton_dir);
    let dll_path = proton_dir.join("files/lib/wine");

    if !pfx.join("system.reg").is_file() {
        let runtime_dir = crate::gdk_linux::runtime_dir(data_root);
        tokio::fs::create_dir_all(&compat_dir).await?;
        tokio::fs::create_dir_all(&runtime_dir).await?;
        let proton_script = proton_dir.join("proton");
        if proton_script.is_file() {
            let python = crate::platform::find_binary_in_path("python3")
                .unwrap_or_else(|| PathBuf::from("python3"));
            let out = tokio::process::Command::new(&python)
                .args([
                    proton_script.as_os_str(),
                    std::ffi::OsStr::new("run"),
                    std::ffi::OsStr::new("cmd"),
                    std::ffi::OsStr::new("/c"),
                    std::ffi::OsStr::new("exit"),
                    std::ffi::OsStr::new("0"),
                ])
                .env_remove("WINEPREFIX")
                .env_remove("WINEDLLOVERRIDES")
                .env("STEAM_COMPAT_DATA_PATH", &compat_dir)
                .env("STEAM_COMPAT_CLIENT_INSTALL_PATH", &runtime_dir)
                .env("PROTON_USE_WOW64", "1")
                .env("PROTON_NO_ESYNC", "0")
                .env("WINEDEBUG", "-all")
                .output()
                .await
                .map_err(|e| BedrockError::Platform {
                    code: "ERR_WINE_INIT".into(),
                    message: format!("failed to run proton prefix setup: {e}"),
                })?;
            if let Some(ws) = wineserver.as_ref() {
                let _ = tokio::process::Command::new(ws)
                    .arg("-w")
                    .env("WINEPREFIX", &pfx)
                    .status()
                    .await;
            }
            if !out.status.success() || !pfx.join("system.reg").is_file() {
                let stderr = String::from_utf8_lossy(&out.stderr);
                return Err(BedrockError::Platform {
                    code: "ERR_WINE_INIT".into(),
                    message: format!(
                        "proton prefix setup failed ({}): {stderr}",
                        out.status
                    ),
                });
            }
        } else {
            tokio::fs::create_dir_all(&pfx).await?;
            let status = tokio::process::Command::new(&wine)
                .args(["wineboot", "--init"])
                .env_remove("WINEDLLOVERRIDES")
                .env("WINEPREFIX", &pfx)
                .env("WINEDLLPATH", &dll_path)
                .env("WINEDEBUG", "-all")
                .status()
                .await
                .map_err(|e| BedrockError::Platform {
                    code: "ERR_WINE_INIT".into(),
                    message: format!("failed to run wineboot --init: {e}"),
                })?;
            if !status.success() {
                return Err(BedrockError::Platform {
                    code: "ERR_WINE_INIT".into(),
                    message: format!("wineboot --init exited with {status}"),
                });
            }
        }
    }

    tokio::fs::create_dir_all(&sys32).await?;
    symlink_missing_builtins(&wine_x64, &sys32)?;
    copy_if_changed(&bin_dir.join("uwp_compat.dll"), &sys32.join("uwp_compat.dll")).await?;

    let reg_contents = build_activatable_reg_file();
    let reg_stamp = compat_dir.join(".uwp_reg_stamp");
    let expected_reg_stamp = sha256_hex(reg_contents.as_bytes());
    let need_reg = tokio::fs::read_to_string(&reg_stamp)
        .await
        .map(|s| s.trim() != expected_reg_stamp)
        .unwrap_or(true);

    if need_reg {
        let reg_file = compat_dir.join("uwp_activatable.reg");
        tokio::fs::write(&reg_file, &reg_contents).await?;
        let reg_win = linux_path_to_wine_z(&reg_file);
        let out = tokio::process::Command::new(&wine)
            .args(["reg", "import", &reg_win])
            .env_remove("WINEDLLOVERRIDES")
            .env("WINEPREFIX", &pfx)
            .env("WINEDLLPATH", &dll_path)
            .env("WINEDEBUG", "-all")
            .output()
            .await
            .map_err(|e| BedrockError::Platform {
                code: "ERR_WINE_REG".into(),
                message: format!("failed to register UWP WinRT classes: {e}"),
            })?;
        if let Some(ws) = wineserver {
            let _ = tokio::process::Command::new(ws)
                .arg("-w")
                .env("WINEPREFIX", &pfx)
                .status()
                .await;
        }
        let _ = tokio::fs::remove_file(&reg_file).await;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            return Err(BedrockError::Platform {
                code: "ERR_WINE_REG".into(),
                message: format!("wine reg import failed ({}): {stderr}", out.status),
            });
        }
        tokio::fs::write(&reg_stamp, format!("{expected_reg_stamp}\n")).await?;
    }

    Ok(())
}

fn build_activatable_reg_file() -> String {
    let mut s = String::from("Windows Registry Editor Version 5.00\r\n\r\n");
    for cls in ACTIVATABLE_CLASSES {
        s.push_str(&format!(
            "[HKEY_LOCAL_MACHINE\\Software\\Microsoft\\WindowsRuntime\\ActivatableClassId\\{cls}]\r\n\
             \"DllPath\"=\"C:\\\\windows\\\\system32\\\\uwp_compat.dll\"\r\n\
             \"ActivationType\"=dword:00000000\r\n\
             \"Threading\"=dword:00000000\r\n\
             \"TrustLevel\"=dword:00000000\r\n\r\n"
        ));
    }
    s.push_str(
        "[HKEY_LOCAL_MACHINE\\Software\\Classes\\CLSID\\{88D96A09-F192-11D4-A65F-0040963251E5}\\InprocServer32]\r\n\
         @=\"C:\\\\windows\\\\system32\\\\uwp_compat.dll\"\r\n\
         \"ThreadingModel\"=\"Both\"\r\n\r\n",
    );
    s
}

#[cfg(unix)]
fn symlink_missing_builtins(wine_x64: &Path, sys32: &Path) -> BedrockResult<()> {
    let Ok(entries) = std::fs::read_dir(wine_x64) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let src = entry.path();
        if src.extension().and_then(|e| e.to_str()).is_none_or(|e| !e.eq_ignore_ascii_case("dll")) {
            continue;
        }
        let name = entry.file_name();
        let dst = sys32.join(&name);
        if dst.symlink_metadata().is_err() && !dst.exists() {
            let _ = std::os::unix::fs::symlink(&src, &dst);
        }
    }
    Ok(())
}

#[cfg(not(unix))]
fn symlink_missing_builtins(_wine_x64: &Path, _sys32: &Path) -> BedrockResult<()> {
    Ok(())
}

async fn copy_if_changed(src: &Path, dst: &Path) -> BedrockResult<()> {
    let bytes = tokio::fs::read(src).await?;
    if let Ok(existing) = tokio::fs::read(dst).await {
        if existing == bytes {
            return Ok(());
        }
    }
    tokio::fs::write(dst, &bytes).await?;
    Ok(())
}

fn compute_build_stamp(proton_dir: &Path, vclibs_dir: &Path) -> String {
    let mut h = Sha256::new();
    for s in [
        SRC_UWP_COMPAT_C,
        SRC_UWP_COMPAT_DEF,
        SRC_D3D11_PROXY_C,
        SRC_DXGI_PROXY_C,
        SRC_D3DCOMPILER_PROXY_C,
        SRC_VCCORLIB_SHIM_C,
        SRC_DLLMAIN_C,
    ] {
        h.update(s.as_bytes());
    }
    h.update(proton_dir.to_string_lossy().as_bytes());
    h.update(vclibs_dir.to_string_lossy().as_bytes());
    let digest = h.finalize();
    hex_lower(&digest)
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex_lower(&Sha256::digest(bytes))
}

fn hex_lower(bytes: &[u8]) -> String {
    const H: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(H[(b >> 4) as usize] as char);
        out.push(H[(b & 0x0f) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_path_converts_to_wine_z_drive() {
        assert_eq!(linux_path_to_wine_z(Path::new("/tmp/foo/bar")), "Z:\\tmp\\foo\\bar");
        assert_eq!(linux_path_to_wine_z(Path::new("/")), "Z:\\");
    }

    #[test]
    fn activatable_classes_cover_all_uwp_compat_dispatch_entries() {
        for line in SRC_UWP_COMPAT_C.lines() {
            let trimmed = line.trim();
            if !trimmed.contains("wstr_eq(cls, L\"Windows.") {
                continue;
            }
            let start = trimmed.find("L\"Windows.").unwrap() + 2;
            let end = trimmed[start..].find('"').unwrap() + start;
            let cls = &trimmed[start..end];
            assert!(
                ACTIVATABLE_CLASSES.contains(&cls),
                "ACTIVATABLE_CLASSES missing WinRT class '{cls}' dispatched in uwp_compat.c"
            );
        }
    }

    #[test]
    fn parses_synthesized_pe64_export_table() {
        let mut pe = vec![0u8; 0x300];
        pe[0..2].copy_from_slice(b"MZ");
        LittleEndian::write_u32(&mut pe[0x3c..0x40], 0x80);
        // PE header at 0x80
        pe[0x80..0x84].copy_from_slice(b"PE\0\0");
        LittleEndian::write_u16(&mut pe[0x86..0x88], 1); // 1 section
        LittleEndian::write_u16(&mut pe[0x94..0x96], 0xf0); // optional header size
        // Optional header at 0x98, PE32+ magic 0x20b
        LittleEndian::write_u16(&mut pe[0x98..0x9a], 0x20b);
        // Export directory RVA at 0x98 + 112 = 0x108 -> RVA 0x1000
        LittleEndian::write_u32(&mut pe[0x108..0x10c], 0x1000);
        // Section header at 0x80 + 24 + 0xf0 = 0x188
        LittleEndian::write_u32(&mut pe[0x190..0x194], 0x100); // vsize
        LittleEndian::write_u32(&mut pe[0x194..0x198], 0x1000); // va
        LittleEndian::write_u32(&mut pe[0x198..0x19c], 0x100); // rsize
        LittleEndian::write_u32(&mut pe[0x19c..0x1a0], 0x200); // ra

        // Export dir at file offset 0x200 (RVA 0x1000)
        LittleEndian::write_u32(&mut pe[0x218..0x21c], 2); // NumberOfNames = 2
        LittleEndian::write_u32(&mut pe[0x220..0x224], 0x1040); // AddressOfNames RVA
        // Names table at file offset 0x240
        LittleEndian::write_u32(&mut pe[0x240..0x244], 0x1050);
        LittleEndian::write_u32(&mut pe[0x244..0x248], 0x1060);
        // Strings at 0x250 & 0x260
        pe[0x250..0x259].copy_from_slice(b"AlphaFn\0\0");
        pe[0x260..0x267].copy_from_slice(b"BetaFn\0");

        let exps = parse_pe_exports_bytes(&pe).unwrap();
        assert_eq!(exps, vec!["AlphaFn", "BetaFn"]);
    }

    #[test]
    fn reg_file_formats_all_classes() {
        let reg = build_activatable_reg_file();
        assert!(reg.starts_with("Windows Registry Editor Version 5.00"));
        assert!(reg.contains("Windows.ApplicationModel.Core.CoreApplication"));
        assert!(reg.contains("Windows.ApplicationModel.Store.CurrentApp"));
        assert!(reg.contains("{88D96A09-F192-11D4-A65F-0040963251E5}\\InprocServer32"));
    }
}
