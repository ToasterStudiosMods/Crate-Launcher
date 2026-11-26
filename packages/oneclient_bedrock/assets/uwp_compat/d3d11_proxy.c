typedef unsigned char u8;
typedef unsigned short u16;
typedef unsigned int u32;
typedef unsigned long long u64;
typedef long HRESULT;

#define S_OK ((HRESULT)0)
#define E_NOINTERFACE ((HRESULT)0x80004002L)
#define E_POINTER ((HRESULT)0x80004003L)
#define E_FAIL ((HRESULT)0x80004005L)

typedef struct { u32 Data1; u16 Data2, Data3; u8 Data4[8]; } GUID;

__declspec(dllimport) void* __stdcall LoadLibraryA(const char*);
__declspec(dllimport) void* __stdcall GetProcAddress(void*, const char*);
__declspec(dllimport) void* __stdcall GetProcessHeap(void);
__declspec(dllimport) void* __stdcall HeapAlloc(void*, u32, u64);
__declspec(dllimport) int   __stdcall HeapFree(void*, u32, void*);
#define InterlockedIncrement(p) __sync_add_and_fetch((p), 1)
#define InterlockedDecrement(p) __sync_sub_and_fetch((p), 1)
__declspec(dllimport) void  __stdcall OutputDebugStringA(const char*);
__declspec(dllimport) void* __stdcall CreateFileA(const char*, u32, u32, void*, u32, u32, void*);
__declspec(dllimport) int   __stdcall WriteFile(void*, const void*, u32, u32*, void*);
__declspec(dllimport) int   __stdcall CloseHandle(void*);
__declspec(dllimport) u32   __stdcall GetEnvironmentVariableA(const char*, char*, u32);

int _fltused = 0;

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

static void log_guid(const char* pfx, const GUID* g) {
    char buf[200]; int i = 0;
    static const char H[] = "0123456789abcdef";
    while (pfx[i] && i < 130) { buf[i] = pfx[i]; i++; }
    buf[i++] = '{';
    for (int k = 3; k >= 0; k--) { buf[i++] = H[(g->Data1 >> (k*8+4))&0xF]; buf[i++] = H[(g->Data1 >> (k*8))&0xF]; }
    buf[i++] = '-';
    buf[i++] = H[(g->Data2>>12)&0xF]; buf[i++] = H[(g->Data2>>8)&0xF]; buf[i++] = H[(g->Data2>>4)&0xF]; buf[i++] = H[g->Data2&0xF];
    buf[i++] = '-';
    buf[i++] = H[(g->Data3>>12)&0xF]; buf[i++] = H[(g->Data3>>8)&0xF]; buf[i++] = H[(g->Data3>>4)&0xF]; buf[i++] = H[g->Data3&0xF];
    buf[i++] = '-';
    for (int k = 0; k < 2; k++) { buf[i++] = H[(g->Data4[k]>>4)&0xF]; buf[i++] = H[g->Data4[k]&0xF]; }
    buf[i++] = '-';
    for (int k = 2; k < 8; k++) { buf[i++] = H[(g->Data4[k]>>4)&0xF]; buf[i++] = H[g->Data4[k]&0xF]; }
    buf[i++] = '}'; buf[i++] = '\r'; buf[i++] = '\n'; buf[i] = 0;
    log_raw(buf);
}

static int guid_eq(const GUID* a, const GUID* b) {
    const u64* pa = (const u64*)a; const u64* pb = (const u64*)b;
    return pa[0] == pb[0] && pa[1] == pb[1];
}

static const GUID IID_IUnknown      = {0x00000000,0x0000,0x0000,{0xC0,0x00,0x00,0x00,0x00,0x00,0x00,0x46}};
static const GUID IID_IInspectable  = {0xAF86E2E0,0xB12D,0x4C6A,{0x9C,0x5A,0xD7,0xAA,0x65,0x10,0x1E,0x90}};
static const GUID IID_IAgileObject  = {0x94EA2B94,0xE9CC,0x49E0,{0xC0,0xFF,0xEE,0x64,0xCA,0x8F,0x5B,0x90}};
static const GUID IID_IClosable     = {0x30D5A829,0x7FA4,0x4026,{0x83,0xBB,0xD7,0x5B,0xAE,0x4E,0xA9,0x9E}};
static const GUID IID_ID3DDevice    = {0xA37624AB,0x8D5F,0x4650,{0x9D,0x3E,0x9E,0xAE,0x3D,0x9B,0xC6,0x70}};
static const GUID IID_IDxgiAccess   = {0xA9B3D012,0x3DF2,0x4EE3,{0xB8,0xD1,0x86,0x95,0xF4,0x57,0xD3,0xC1}};
static const GUID IID_IDXGIDevice  = {0x54EC77FA,0x1377,0x44E6,{0x8C,0x32,0x88,0xFD,0x5F,0x44,0xC8,0x4C}};
static const GUID IID_IDXGIDevice3 = {0x6007896C,0x3244,0x4AFD,{0xBF,0x18,0xA6,0xD3,0xBE,0xDA,0x50,0x23}};
static const GUID IID_IDXGIFactory2 = {0x50C83A1C,0xE072,0x4C48,{0x87,0xB0,0x36,0x30,0xFA,0x36,0xA6,0xD0}};

typedef struct {
    void* vt_dev;
    void* vt_dxgi;
    void* vt_close;
    volatile long ref;
    void* dxgi_dev;
} D3D11WinRTDev;

static D3D11WinRTDev* base_from_sub(void* This, int idx) {
    return (D3D11WinRTDev*)((u8*)This - idx * sizeof(void*));
}

static u32 __stdcall sub_addref(void* T, int idx) {
    D3D11WinRTDev* d = base_from_sub(T, idx);
    return (u32)InterlockedIncrement(&d->ref);
}
static u32 __stdcall sub_release(void* T, int idx) {
    D3D11WinRTDev* d = base_from_sub(T, idx);
    long r = InterlockedDecrement(&d->ref);
    if (r == 0) {
        if (d->dxgi_dev) {
            typedef u32 (__stdcall *RelFn)(void*);
            void*** vt = (void***)d->dxgi_dev;
            ((RelFn)(*vt)[2])(d->dxgi_dev);
        }
        HeapFree(GetProcessHeap(), 0, d);
    }
    return (u32)r;
}
static HRESULT __stdcall sub_qi(void* T, int idx, const GUID* r, void** pp) {
    D3D11WinRTDev* d = base_from_sub(T, idx);
    if (!pp) return E_POINTER;
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_ID3DDevice) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &d->vt_dev; InterlockedIncrement(&d->ref); return S_OK;
    }
    if (guid_eq(r, &IID_IDxgiAccess)) {
        *pp = &d->vt_dxgi; InterlockedIncrement(&d->ref); return S_OK;
    }
    if (guid_eq(r, &IID_IClosable)) {
        *pp = &d->vt_close; InterlockedIncrement(&d->ref); return S_OK;
    }
    log_guid("[d3d11_proxy] WinRTDevice unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}

static HRESULT __stdcall dev_qi(void* T, const GUID* r, void** pp) { return sub_qi(T, 0, r, pp); }
static u32     __stdcall dev_ar(void* T) { return sub_addref(T, 0); }
static u32     __stdcall dev_rl(void* T) { return sub_release(T, 0); }

static HRESULT __stdcall dx_qi(void* T, const GUID* r, void** pp) { return sub_qi(T, 1, r, pp); }
static u32     __stdcall dx_ar(void* T) { return sub_addref(T, 1); }
static u32     __stdcall dx_rl(void* T) { return sub_release(T, 1); }

static HRESULT __stdcall cl_qi(void* T, const GUID* r, void** pp) { return sub_qi(T, 2, r, pp); }
static u32     __stdcall cl_ar(void* T) { return sub_addref(T, 2); }
static u32     __stdcall cl_rl(void* T) { return sub_release(T, 2); }

static HRESULT __stdcall insp_iids(void* T, u32* c, GUID** iids) { if (c)*c=0; if (iids)*iids=0; return S_OK; }
static HRESULT __stdcall insp_name(void* T, void** s) { if (s)*s=0; return S_OK; }
static HRESULT __stdcall insp_trust(void* T, int* l) { if (l)*l=0; return S_OK; }

static HRESULT __stdcall dev_trim(void* T) {
    D3D11WinRTDev* d = base_from_sub(T, 0);
    if (d->dxgi_dev) {
        typedef HRESULT (__stdcall *QIFn)(void*, const GUID*, void**);
        typedef void    (__stdcall *TrimFn)(void*);
        typedef u32     (__stdcall *RelFn)(void*);
        void*** vt = (void***)d->dxgi_dev;
        void* d3 = 0;
        if (((QIFn)(*vt)[0])(d->dxgi_dev, &IID_IDXGIDevice3, &d3) == S_OK && d3) {
            void*** vt3 = (void***)d3;
            ((TrimFn)(*vt3)[14])(d3);
            ((RelFn)(*vt3)[2])(d3);
        }
    }
    return S_OK;
}
static HRESULT __stdcall dxgi_get_iface(void* T, const GUID* iid, void** p) {
    D3D11WinRTDev* d = base_from_sub(T, 1);
    if (!d->dxgi_dev || !p) return E_POINTER;
    typedef HRESULT (__stdcall *QIFn)(void*, const GUID*, void**);
    void*** vt = (void***)d->dxgi_dev;
    return ((QIFn)(*vt)[0])(d->dxgi_dev, iid, p);
}
static HRESULT __stdcall cl_close(void* T) {
    D3D11WinRTDev* d = base_from_sub(T, 2);
    if (d->dxgi_dev) {
        typedef u32 (__stdcall *RelFn)(void*);
        void*** vt = (void***)d->dxgi_dev;
        ((RelFn)(*vt)[2])(d->dxgi_dev);
        d->dxgi_dev = 0;
    }
    return S_OK;
}

static void* g_dev_vt[]   = { dev_qi, dev_ar, dev_rl, insp_iids, insp_name, insp_trust, dev_trim };
static void* g_dxgi_vt[]  = { dx_qi,  dx_ar,  dx_rl,  dxgi_get_iface };
static void* g_close_vt[] = { cl_qi,  cl_ar,  cl_rl,  insp_iids, insp_name, insp_trust, cl_close };

HRESULT __stdcall Proxy_CreateDirect3D11DeviceFromDXGIDevice(void* dxgiDevice, void** graphicsDevice) {
    log_raw("[d3d11_proxy] CreateDirect3D11DeviceFromDXGIDevice called\r\n");
    if (!dxgiDevice || !graphicsDevice) return E_POINTER;
    D3D11WinRTDev* d = (D3D11WinRTDev*)HeapAlloc(GetProcessHeap(), 8, sizeof(D3D11WinRTDev));
    if (!d) return E_FAIL;
    d->vt_dev = g_dev_vt; d->vt_dxgi = g_dxgi_vt; d->vt_close = g_close_vt;
    d->ref = 1; d->dxgi_dev = dxgiDevice;
    typedef u32 (__stdcall *AddRefFn)(void*);
    ((AddRefFn)(*(void***)dxgiDevice)[1])(dxgiDevice);
    *graphicsDevice = &d->vt_dev;
    return S_OK;
}

static void* g_real_d3d11 = 0;
static void* get_real(void) {
    if (!g_real_d3d11) g_real_d3d11 = LoadLibraryA("d3d11_real.dll");
    return g_real_d3d11;
}

HRESULT __stdcall Proxy_D3D11CreateDevice(
    void* pAdapter, u32 DriverType, void* Software, u32 Flags,
    const u32* pFeatureLevels, u32 FeatureLevels, u32 SDKVersion,
    void** ppDevice, u32* pFeatureLevel, void** ppImmediateContext)
{
    typedef HRESULT (__stdcall *Fn)(void*, u32, void*, u32, const u32*, u32, u32, void**, u32*, void**);
    void* r = get_real();
    Fn f = r ? (Fn)GetProcAddress(r, "D3D11CreateDevice") : 0;
    if (!f) { log_raw("[d3d11_proxy] ERROR: d3d11_real!D3D11CreateDevice missing\r\n"); return E_FAIL; }
    log_hex("[d3d11_proxy] D3D11CreateDevice Flags=", Flags);
    HRESULT hr = f(pAdapter, DriverType, Software, Flags, pFeatureLevels, FeatureLevels, SDKVersion, ppDevice, pFeatureLevel, ppImmediateContext);
    log_hex("[d3d11_proxy] D3D11CreateDevice hr=", (u32)hr);
    if (pFeatureLevel && hr == S_OK) log_hex("[d3d11_proxy] D3D11CreateDevice featureLevel=", *pFeatureLevel);
    if (hr == S_OK && ppDevice && *ppDevice) {
        void* dxgimod = LoadLibraryA("dxgi.dll");
        typedef void (__stdcall *HookFn)(void*);
        HookFn hook = dxgimod ? (HookFn)GetProcAddress(dxgimod, "UWP_HookDXGIFactory") : 0;
        if (hook) {
            void* dxdev = 0;
            typedef HRESULT (__stdcall *QIFn)(void*, const GUID*, void**);
            typedef HRESULT (__stdcall *GetAdFn)(void*, void**);
            typedef HRESULT (__stdcall *GetParFn)(void*, const GUID*, void**);
            typedef u32 (__stdcall *RelFn)(void*);
            if (((QIFn)(*(void***)*ppDevice)[0])(*ppDevice, &IID_IDXGIDevice, &dxdev) == S_OK && dxdev) {
                void* ad = 0;
                if (((GetAdFn)(*(void***)dxdev)[7])(dxdev, &ad) == S_OK && ad) {
                    void* fac = 0;
                    if (((GetParFn)(*(void***)ad)[6])(ad, &IID_IDXGIFactory2, &fac) == S_OK && fac) {
                        hook(fac);
                        ((RelFn)(*(void***)fac)[2])(fac);
                    }
                    ((RelFn)(*(void***)ad)[2])(ad);
                }
                ((RelFn)(*(void***)dxdev)[2])(dxdev);
            }
        }
    }
    return hr;
}

int __stdcall DllMain(void* h, u32 r, void* p) { return 1; }
