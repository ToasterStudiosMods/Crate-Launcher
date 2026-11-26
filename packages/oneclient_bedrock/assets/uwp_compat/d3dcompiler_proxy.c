typedef unsigned char u8;
typedef unsigned short u16;
typedef unsigned int u32;
typedef unsigned long long u64;
typedef long HRESULT;

#define S_OK ((HRESULT)0)
#define E_FAIL ((HRESULT)0x80004005L)

__declspec(dllimport) void* __stdcall LoadLibraryA(const char*);
__declspec(dllimport) void* __stdcall GetProcAddress(void*, const char*);
__declspec(dllimport) void* __stdcall GetProcessHeap(void);
__declspec(dllimport) void* __stdcall HeapAlloc(void*, u32, u64);
__declspec(dllimport) int   __stdcall HeapFree(void*, u32, void*);
__declspec(dllimport) void  __stdcall OutputDebugStringA(const char*);
__declspec(dllimport) void* __stdcall CreateFileA(const char*, u32, u32, void*, u32, u32, void*);
__declspec(dllimport) int   __stdcall WriteFile(void*, const void*, u32, u32*, void*);
__declspec(dllimport) int   __stdcall CloseHandle(void*);
__declspec(dllimport) u32   __stdcall GetEnvironmentVariableA(const char*, char*, u32);

int _fltused = 0;

void* memcpy(void* dst, const void* src, u64 n) {
    volatile u8* d = (volatile u8*)dst;
    const u8* s = (const u8*)src;
    while (n--) *d++ = *s++;
    return dst;
}

static void log_raw(const char* s) {
    OutputDebugStringA(s);
    static int init = 0;
    static char path[512];
    if (!init) {
        init = 1;
        u32 n = GetEnvironmentVariableA("MC_UWP_LOG_PATH", path, sizeof(path));
        if (n == 0 || n >= sizeof(path)) path[0] = 0;
    }
    if (!path[0]) return;
    void* h = CreateFileA(path, 4, 7, 0, 4, 0x80, 0);
    if (h && h != (void*)(-1LL)) {
        u32 n = 0, wr = 0; while (s[n]) n++;
        WriteFile(h, s, n, &wr, 0);
        CloseHandle(h);
    }
}

static void log_hex(const char* pfx, u64 val) {
    char buf[160]; int i = 0;
    while (pfx[i] && i < 120) { buf[i] = pfx[i]; i++; }
    buf[i++] = '0'; buf[i++] = 'x';
    static const char H[] = "0123456789abcdef";
    for (int s = 60; s >= 0; s -= 4) buf[i++] = H[(val >> s) & 0xF];
    buf[i++] = '\r'; buf[i++] = '\n'; buf[i] = 0;
    log_raw(buf);
}

static void log_fail(const char* src, const char* target, HRESULT hr, void* err_blob) {
    static int err_logged = 0;
    if (err_logged >= 12) return;
    err_logged++;
    log_raw("[d3dcompiler_proxy] Compile FAILED src=");
    log_raw(src ? src : "(null)");
    log_raw(" target=");
    log_raw(target ? target : "(null)");
    log_raw("\r\n");
    log_hex("[d3dcompiler_proxy] hr=", (u32)hr);
    if (err_blob) {
        const char* p = ((const char* (__stdcall *)(void*))(*(void***)err_blob)[3])(err_blob);
        u64 sz = ((u64 (__stdcall *)(void*))(*(void***)err_blob)[4])(err_blob);
        if (p && sz > 0) {
            char msg[420];
            u64 lim = sz > 400 ? 400 : sz;
            for (u64 i = 0; i < lim; i++) msg[i] = p[i];
            msg[lim] = 0;
            log_raw("[d3dcompiler_proxy] err: ");
            log_raw(msg);
            log_raw("\r\n");
        }
    }
}

static int is_ident(u8 c) {
    return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '_';
}

static void* sanitize_hlsl(const void* src, u64 sz) {
    if (!src || !sz) return 0;
    u8* buf = (u8*)HeapAlloc(GetProcessHeap(), 0, sz + 1);
    if (!buf) return 0;
    memcpy(buf, src, sz);
    buf[sz] = 0;

    static const char tok[] = "ROOT_SIGNATURE"; /* 14 chars */
    static const char rs_attr[] = "[RootSignature("; /* 15 chars */
    u64 i = 0;
    while (i < sz) {
        if (i + 14 <= sz && (!i || !is_ident(buf[i - 1])) &&
            (i + 14 == sz || !is_ident(buf[i + 14]))) {
            int match = 1;
            for (int k = 0; k < 14; k++) {
                if ((char)buf[i + k] != tok[k]) { match = 0; break; }
            }
            if (match) {
                /* Preserve `#define ROOT_SIGNATURE` definitions if any */
                u64 ls = i;
                while (ls > 0 && buf[ls - 1] != '\n') ls--;
                while (ls < i && (buf[ls] == ' ' || buf[ls] == '\t')) ls++;
                int is_def = (ls + 7 <= i && buf[ls] == '#' && buf[ls + 1] == 'd' &&
                              buf[ls + 2] == 'e' && buf[ls + 3] == 'f');
                if (!is_def) {
                    for (int k = 0; k < 14; k++) buf[i + k] = ' ';
                    i += 14;
                    continue;
                }
            }
        }
        if (i + 15 <= sz) {
            int match = 1;
            for (int k = 0; k < 15; k++) {
                if ((char)buf[i + k] != rs_attr[k]) { match = 0; break; }
            }
            if (match) {
                int depth = 1;
                u64 j = i + 15;
                while (j < sz && depth > 0) {
                    if (buf[j] == '(') depth++;
                    else if (buf[j] == ')') depth--;
                    j++;
                }
                if (j < sz && buf[j] == ']') j++;
                for (u64 k = i; k < j; k++) {
                    if (buf[k] != '\r' && buf[k] != '\n') buf[k] = ' ';
                }
                i = j;
                continue;
            }
        }
        i++;
    }
    return buf;
}

static void* g_real_d3dc = 0;
static void* get_real(void) {
    if (!g_real_d3dc) g_real_d3dc = LoadLibraryA("d3dcompiler_47_real.dll");
    return g_real_d3dc;
}

HRESULT __stdcall Proxy_D3DCompile2(
    const void* pSrcData, u64 SrcDataSize, const char* pSourceName,
    const void* pDefines, void* pInclude, const char* pEntrypoint, const char* pTarget,
    u32 Flags1, u32 Flags2, u32 SecondaryDataFlags, const void* pSecondaryData, u64 SecondaryDataSize,
    void** ppCode, void** ppErrorMsgs)
{
    typedef HRESULT (__stdcall *Fn)(const void*, u64, const char*, const void*, void*, const char*, const char*, u32, u32, u32, const void*, u64, void**, void**);
    void* r = get_real();
    Fn f = r ? (Fn)GetProcAddress(r, "D3DCompile2") : 0;
    if (!f) { log_raw("[d3dcompiler_proxy] ERROR: d3dcompiler_47_real!D3DCompile2 missing\r\n"); return E_FAIL; }

    void* clean = sanitize_hlsl(pSrcData, SrcDataSize);
    void* err_local = 0;
    void** err_ptr = ppErrorMsgs ? ppErrorMsgs : &err_local;
    HRESULT hr = f(clean ? clean : pSrcData, SrcDataSize, pSourceName, pDefines, pInclude,
                   pEntrypoint, pTarget, Flags1, Flags2, SecondaryDataFlags, pSecondaryData,
                   SecondaryDataSize, ppCode, err_ptr);
    if (clean) HeapFree(GetProcessHeap(), 0, clean);

    static int ok_logged = 0;
    if (hr == S_OK && ok_logged < 3) {
        ok_logged++;
        log_raw("[d3dcompiler_proxy] D3DCompile2 OK src=");
        log_raw(pSourceName ? pSourceName : "(null)");
        log_raw("\r\n");
    } else if (hr != S_OK) {
        log_fail(pSourceName, pTarget, hr, *err_ptr);
    }
    if (!ppErrorMsgs && err_local) {
        ((u32 (__stdcall *)(void*))(*(void***)err_local)[2])(err_local);
    }
    return hr;
}

HRESULT __stdcall Proxy_D3DCompile(
    const void* pSrcData, u64 SrcDataSize, const char* pSourceName,
    const void* pDefines, void* pInclude, const char* pEntrypoint, const char* pTarget,
    u32 Flags1, u32 Flags2, void** ppCode, void** ppErrorMsgs)
{
    return Proxy_D3DCompile2(pSrcData, SrcDataSize, pSourceName, pDefines, pInclude,
                             pEntrypoint, pTarget, Flags1, Flags2, 0, 0, 0, ppCode, ppErrorMsgs);
}

int __stdcall DllMain(void* h, u32 r, void* p) { return 1; }
