typedef unsigned char u8;
typedef unsigned short u16;
typedef unsigned int u32;
typedef unsigned long long u64;

__declspec(dllimport) void* __stdcall GetModuleHandleW(const u16* name);
__declspec(dllimport) void* __stdcall LoadLibraryA(const char* name);
__declspec(dllimport) void* __stdcall GetProcAddress(void* mod, const char* name);
__declspec(dllimport) int   __stdcall VirtualProtect(void* addr, u64 size, u32 newprot, u32* oldprot);
__declspec(dllimport) void  __stdcall OutputDebugStringA(const char* s);
__declspec(dllimport) void* __stdcall CreateFileA(const char*, u32, u32, void*, u32, u32, void*);
__declspec(dllimport) int   __stdcall WriteFile(void*, const void*, u32, u32*, void*);
__declspec(dllimport) int   __stdcall CloseHandle(void*);
__declspec(dllimport) u32   __stdcall GetEnvironmentVariableA(const char*, char*, u32);
__declspec(dllimport) void* __stdcall ResolveDelayLoadedAPI(void* Base, const void* Desc, void* FailDll, void* FailSys, void* Thunk, u32 Flags);

static void log_str(const char* s) {
    OutputDebugStringA(s);
    static int init = 0;
    static char path[512];
    if (!init) {
        init = 1;
        u32 n = GetEnvironmentVariableA("MC_UWP_LOG_PATH", path, sizeof(path));
        if (n == 0 || n >= sizeof(path)) path[0] = 0;
    }
    if (!path[0]) return;
    void* h = CreateFileA(path, 4 /*FILE_APPEND_DATA*/, 7, 0, 4 /*OPEN_ALWAYS*/, 0x80, 0);
    if (h && h != (void*)(-1LL)) {
        u32 n = 0, wr = 0;
        while (s[n]) n++;
        WriteFile(h, s, n, &wr, 0);
        CloseHandle(h);
    }
}

static int ci_eq(const char* a, const char* b) {
    if (!a || !b) return 0;
    while (*a && *b) {
        char ca = *a, cb = *b;
        if (ca >= 'A' && ca <= 'Z') ca += 32;
        if (cb >= 'A' && cb <= 'Z') cb += 32;
        if (ca != cb) return 0;
        a++; b++;
    }
    return *a == 0 && *b == 0;
}

typedef struct {
    u32 grAttrs;
    u32 szName;
    u32 phmod;
    u32 pIAT;
    u32 pINT;
    u32 pBoundIAT;
    u32 pUnloadIAT;
    u32 dwTimeStamp;
} DELAY_DESC;

static long __stdcall ResolveDelayLoadsFromDllShim(void* ParentBase, const char* TargetDllName, u32 Flags) {
    log_str("[vccorlib_shim] ResolveDelayLoadsFromDll target=");
    log_str(TargetDllName ? TargetDllName : "(null)");
    log_str("\r\n");

    if (!ParentBase) return (long)0xC000000D;
    u8* base = (u8*)ParentBase;
    if (base[0] != 'M' || base[1] != 'Z') return (long)0xC000000D;
    u32 pe_off = *(u32*)(base + 0x3C);
    if (*(u32*)(base + pe_off) != 0x4550) return (long)0xC000000D;
    u32 del_rva = *(u32*)(base + pe_off + 24 + 112 + 13 * 8);
    if (!del_rva) return 0;

    DELAY_DESC* desc = (DELAY_DESC*)(base + del_rva);
    for (; desc->szName != 0; desc++) {
        const char* dll = (const char*)(base + desc->szName);
        if (!TargetDllName || ci_eq(dll, TargetDllName) || (TargetDllName[0] == '*' && TargetDllName[1] == 0)) {
            u64* iat = (u64*)(base + desc->pIAT);
            for (u32 i = 0; iat[i] != 0; i++) {
                ResolveDelayLoadedAPI(ParentBase, desc, 0, 0, &iat[i], Flags);
            }
        }
    }
    return 0;
}

static void patch_iat(void* mod_base) {
    if (!mod_base) return;
    u8* base = (u8*)mod_base;
    if (base[0] != 'M' || base[1] != 'Z') return;
    u32 pe_off = *(u32*)(base + 0x3C);
    if (*(u32*)(base + pe_off) != 0x4550) return;
    u32 imp_rva = *(u32*)(base + pe_off + 24 + 112 + 8);
    if (!imp_rva) return;

    typedef struct { u32 ilt, ts, fc, name, iat; } IMP_DESC;
    IMP_DESC* imp = (IMP_DESC*)(base + imp_rva);
    for (; imp->name != 0; imp++) {
        const char* dll = (const char*)(base + imp->name);
        if (!ci_eq(dll, "KERNEL32.dll")) continue;
        u64* ilt = (u64*)(base + (imp->ilt ? imp->ilt : imp->iat));
        u64* iat = (u64*)(base + imp->iat);
        for (u32 i = 0; ilt[i] != 0; i++) {
            if (ilt[i] >> 63) continue;
            const char* fn = (const char*)(base + (u32)(ilt[i] & 0x7FFFFFFF) + 2);
            if (ci_eq(fn, "ResolveDelayLoadsFromDll")) {
                u32 old = 0;
                if (VirtualProtect(&iat[i], 8, 0x04 /*PAGE_READWRITE*/, &old)) {
                    iat[i] = (u64)(void*)&ResolveDelayLoadsFromDllShim;
                    VirtualProtect(&iat[i], 8, old, &old);
                    log_str("[vccorlib_shim] Patched KERNEL32!ResolveDelayLoadsFromDll IAT slot\r\n");
                }
            }
        }
    }
}

int __stdcall DllMain(void* h, u32 reason, void* p) {
    if (reason == 1 /*DLL_PROCESS_ATTACH*/) {
        patch_iat(GetModuleHandleW(0));
    }
    return 1;
}
