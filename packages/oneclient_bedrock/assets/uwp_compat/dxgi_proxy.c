typedef unsigned char u8;
typedef unsigned short u16;
typedef unsigned int u32;
typedef int i32;
typedef unsigned long long u64;
typedef long HRESULT;

#define S_OK ((HRESULT)0)
#define E_NOINTERFACE ((HRESULT)0x80004002L)
#define E_POINTER ((HRESULT)0x80004003L)
#define E_FAIL ((HRESULT)0x80004005L)

typedef struct { u32 Data1; u16 Data2, Data3; u8 Data4[8]; } GUID;
typedef struct { i32 left, top, right, bottom; } RECT;
typedef struct {
    u32 Width, Height, Format, Stereo;
    u32 SampleCount, SampleQuality;
    u32 BufferUsage, BufferCount, Scaling, SwapEffect, AlphaMode, Flags;
} DXGI_SWAP_CHAIN_DESC1;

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
__declspec(dllimport) int   __stdcall GetClientRect(void*, RECT*);
__declspec(dllimport) int   __stdcall VirtualProtect(void*, u64, u32, u32*);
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

static int guid_eq(const GUID* a, const GUID* b) {
    const u64* pa = (const u64*)a; const u64* pb = (const u64*)b;
    return pa[0] == pb[0] && pa[1] == pb[1];
}

static const GUID IID_IUnknown         = {0x00000000,0x0000,0x0000,{0xC0,0x00,0x00,0x00,0x00,0x00,0x00,0x46}};
static const GUID IID_ICoreWindowInterop= {0x45D64A29,0xA63E,0x4CB6,{0xB4,0x98,0x57,0x81,0xD2,0x98,0xCB,0x4F}};
static const GUID IID_IDXGIFactory     = {0x7B7166EC,0x21C7,0x44AE,{0xB2,0x1A,0xC9,0xAE,0x32,0x1A,0xE3,0x69}};
static const GUID IID_IDXGIFactory1    = {0x770AAE78,0xF26F,0x4DBA,{0xA8,0x29,0x25,0x3C,0x83,0xD1,0xB3,0x87}};
static const GUID IID_IDXGIFactory2    = {0x50C83A1C,0xE072,0x4C48,{0x87,0xB0,0x36,0x30,0xFA,0x36,0xA6,0xD0}};
static const GUID IID_IDXGIFactory3    = {0x25483823,0xCD46,0x4C7D,{0x86,0xCA,0x47,0xAA,0x95,0xB8,0x37,0xBD}};
static const GUID IID_IDXGIFactory4    = {0x1BC6EA02,0xEF36,0x464F,{0xBF,0x0C,0x21,0xCA,0x39,0xE5,0x16,0x8A}};
static const GUID IID_IDXGIFactory5    = {0x7632E1F5,0xEE65,0x4DCA,{0x87,0xFD,0x84,0xCD,0x75,0xF8,0x83,0x8D}};
static const GUID IID_IDXGIFactory6    = {0xC1B6694F,0xFF09,0x44A9,{0xB0,0x3C,0x77,0x90,0x0A,0x0A,0x1D,0x17}};
static const GUID IID_IDXGIFactory7    = {0xA4966EED,0x76DB,0x44DA,{0x84,0xC1,0xEE,0x9A,0x7A,0xFB,0x20,0xA8}};
static const GUID IID_IDXGISwapChain   = {0x310D36A0,0xD2E7,0x4C0A,{0xAA,0x04,0x6A,0x9D,0x23,0xB8,0x88,0x6A}};
static const GUID IID_IDXGISwapChain1  = {0x790A45F7,0x0D42,0x4876,{0x98,0x3A,0x0A,0x55,0xCF,0xE6,0xF4,0xAA}};
static const GUID IID_IDXGISwapChain2  = {0xA8BE2AC4,0x199F,0x4946,{0xB3,0x31,0x79,0x59,0x9F,0xB9,0x8D,0xE7}};
static const GUID IID_IDXGISwapChain3  = {0x94D99BDB,0xF1F8,0x4AB0,{0xB2,0x36,0x7D,0xA0,0x17,0x0E,0xDA,0xB1}};
static const GUID IID_IDXGISwapChain4  = {0x3D585D5A,0xBD4A,0x489E,{0xB1,0xF4,0x3D,0xBC,0xB6,0x45,0x2F,0xFB}};

/* SwapChain proxy: offset 0 = lpVtbl, offset 8 = real_sc */
typedef struct {
    void* lpVtbl;
    void* real;
    volatile long ref;
    void* core_win;
    u64 present_count;
} SwapProxy;

#define FWD_THUNK(NAME, SLOT) \
    __attribute__((naked)) static void NAME(void) { \
        __asm__ volatile( \
            ".intel_syntax noprefix\n" \
            "mov rcx, qword ptr [rcx + 8]\n" \
            "mov rax, qword ptr [rcx]\n" \
            "jmp qword ptr [rax + " #SLOT "*8]\n" \
            ".att_syntax\n" \
        ); \
    }

/* Forward slots 3..40 for IDXGISwapChain4 except 8 (Present), 21 (GetCoreWindow), 22 (Present1) */
FWD_THUNK(sc_fwd_3, 3)  FWD_THUNK(sc_fwd_4, 4)  FWD_THUNK(sc_fwd_5, 5)  FWD_THUNK(sc_fwd_6, 6)  FWD_THUNK(sc_fwd_7, 7)
FWD_THUNK(sc_fwd_9, 9)  FWD_THUNK(sc_fwd_10,10) FWD_THUNK(sc_fwd_11,11) FWD_THUNK(sc_fwd_12,12)
FWD_THUNK(sc_fwd_14,14) FWD_THUNK(sc_fwd_15,15) FWD_THUNK(sc_fwd_16,16) FWD_THUNK(sc_fwd_17,17) FWD_THUNK(sc_fwd_18,18)
FWD_THUNK(sc_fwd_19,19) FWD_THUNK(sc_fwd_20,20)
FWD_THUNK(sc_fwd_23,23) FWD_THUNK(sc_fwd_24,24) FWD_THUNK(sc_fwd_25,25) FWD_THUNK(sc_fwd_26,26) FWD_THUNK(sc_fwd_27,27)
FWD_THUNK(sc_fwd_28,28) FWD_THUNK(sc_fwd_29,29) FWD_THUNK(sc_fwd_30,30) FWD_THUNK(sc_fwd_31,31) FWD_THUNK(sc_fwd_32,32)
FWD_THUNK(sc_fwd_33,33) FWD_THUNK(sc_fwd_34,34) FWD_THUNK(sc_fwd_35,35) FWD_THUNK(sc_fwd_36,36) FWD_THUNK(sc_fwd_37,37)
FWD_THUNK(sc_fwd_38,38) FWD_THUNK(sc_fwd_39,39) FWD_THUNK(sc_fwd_40,40)

static HRESULT __stdcall sc_qi(void* T, const GUID* r, void** pp) {
    SwapProxy* p = (SwapProxy*)T;
    if (!pp) return E_POINTER;
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IDXGISwapChain) || guid_eq(r, &IID_IDXGISwapChain1) ||
        guid_eq(r, &IID_IDXGISwapChain2) || guid_eq(r, &IID_IDXGISwapChain3) || guid_eq(r, &IID_IDXGISwapChain4)) {
        void* tmp = 0;
        typedef HRESULT (__stdcall *QIFn)(void*, const GUID*, void**);
        typedef u32 (__stdcall *RelFn)(void*);
        HRESULT hr = ((QIFn)(*(void***)p->real)[0])(p->real, r, &tmp);
        if (hr != S_OK) { *pp = 0; return hr; }
        ((RelFn)(*(void***)tmp)[2])(tmp);
        InterlockedIncrement(&p->ref);
        *pp = T;
        return S_OK;
    }
    return ((HRESULT (__stdcall *)(void*, const GUID*, void**))(*(void***)p->real)[0])(p->real, r, pp);
}
static u32 __stdcall sc_addref(void* T) { return (u32)InterlockedIncrement(&((SwapProxy*)T)->ref); }
static u32 __stdcall sc_release(void* T) {
    SwapProxy* p = (SwapProxy*)T;
    long r = InterlockedDecrement(&p->ref);
    if (r == 0) {
        if (p->real) ((u32 (__stdcall *)(void*))(*(void***)p->real)[2])(p->real);
        if (p->core_win) ((u32 (__stdcall *)(void*))(*(void***)p->core_win)[2])(p->core_win);
        HeapFree(GetProcessHeap(), 0, p);
    }
    return (u32)r;
}
static void log_present(SwapProxy* p, HRESULT hr) {
    p->present_count++;
    if (p->present_count == 1 || p->present_count == 10 || p->present_count == 60 || p->present_count == 120 || (p->present_count % 300) == 0) {
        log_hex("[dxgi_proxy] Present frame=", p->present_count);
        if (p->present_count == 1) log_hex("[dxgi_proxy] Present(1) hr=", (u32)hr);
    }
}
static HRESULT __stdcall sc_present(void* T, u32 sync, u32 flags) {
    SwapProxy* p = (SwapProxy*)T;
    HRESULT hr = ((HRESULT (__stdcall *)(void*, u32, u32))(*(void***)p->real)[8])(p->real, sync, flags);
    log_present(p, hr);
    return hr;
}
static HRESULT __stdcall sc_present1(void* T, u32 sync, u32 flags, const void* params) {
    SwapProxy* p = (SwapProxy*)T;
    HRESULT hr = ((HRESULT (__stdcall *)(void*, u32, u32, const void*))(*(void***)p->real)[22])(p->real, sync, flags, params);
    log_present(p, hr);
    return hr;
}
static HRESULT __stdcall sc_resize_buffers(void* T, u32 BufferCount, u32 Width, u32 Height, u32 NewFormat, u32 SwapChainFlags) {
    SwapProxy* p = (SwapProxy*)T;
    if (BufferCount > 1) BufferCount = 1;
    SwapChainFlags &= ~0x840U;
    HRESULT hr = ((HRESULT (__stdcall *)(void*, u32, u32, u32, u32, u32))(*(void***)p->real)[13])(p->real, BufferCount, Width, Height, NewFormat, SwapChainFlags);
    static int logged = 0;
    if (logged < 5) { logged++; log_hex("[dxgi_proxy] ResizeBuffers hr=", (u32)hr); }
    return hr;
}
static HRESULT __stdcall sc_get_corewin(void* T, const GUID* riid, void** pp) {
    SwapProxy* p = (SwapProxy*)T;
    if (!p->core_win || !pp) return E_POINTER;
    return ((HRESULT (__stdcall *)(void*, const GUID*, void**))(*(void***)p->core_win)[0])(p->core_win, riid, pp);
}

static void* g_sc_vt[] = {
    sc_qi, sc_addref, sc_release,
    sc_fwd_3, sc_fwd_4, sc_fwd_5, sc_fwd_6, sc_fwd_7, sc_present, sc_fwd_9, sc_fwd_10,
    sc_fwd_11, sc_fwd_12, sc_resize_buffers, sc_fwd_14, sc_fwd_15, sc_fwd_16, sc_fwd_17,
    sc_fwd_18, sc_fwd_19, sc_fwd_20, sc_get_corewin, sc_present1, sc_fwd_23, sc_fwd_24,
    sc_fwd_25, sc_fwd_26, sc_fwd_27, sc_fwd_28, sc_fwd_29, sc_fwd_30, sc_fwd_31,
    sc_fwd_32, sc_fwd_33, sc_fwd_34, sc_fwd_35, sc_fwd_36, sc_fwd_37, sc_fwd_38, sc_fwd_39, sc_fwd_40
};

/* Factory proxy: offset 0 = lpVtbl, offset 8 = real */
typedef struct {
    void* lpVtbl;
    void* real;
    volatile long ref;
} FacProxy;

FWD_THUNK(fac_fwd_3, 3)  FWD_THUNK(fac_fwd_4, 4)  FWD_THUNK(fac_fwd_5, 5)  FWD_THUNK(fac_fwd_6, 6)
FWD_THUNK(fac_fwd_7, 7)  FWD_THUNK(fac_fwd_8, 8)  FWD_THUNK(fac_fwd_9, 9)  FWD_THUNK(fac_fwd_10,10) FWD_THUNK(fac_fwd_11,11)
FWD_THUNK(fac_fwd_12,12) FWD_THUNK(fac_fwd_13,13) FWD_THUNK(fac_fwd_14,14) FWD_THUNK(fac_fwd_15,15)
FWD_THUNK(fac_fwd_17,17) FWD_THUNK(fac_fwd_18,18) FWD_THUNK(fac_fwd_19,19) FWD_THUNK(fac_fwd_20,20)
FWD_THUNK(fac_fwd_21,21) FWD_THUNK(fac_fwd_22,22) FWD_THUNK(fac_fwd_23,23) FWD_THUNK(fac_fwd_24,24)
FWD_THUNK(fac_fwd_25,25) FWD_THUNK(fac_fwd_26,26) FWD_THUNK(fac_fwd_27,27) FWD_THUNK(fac_fwd_28,28)
FWD_THUNK(fac_fwd_29,29) FWD_THUNK(fac_fwd_30,30) FWD_THUNK(fac_fwd_31,31)

static HRESULT __stdcall fac_qi(void* T, const GUID* r, void** pp) {
    FacProxy* f = (FacProxy*)T;
    if (!pp) return E_POINTER;
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IDXGIFactory) || guid_eq(r, &IID_IDXGIFactory1) ||
        guid_eq(r, &IID_IDXGIFactory2) || guid_eq(r, &IID_IDXGIFactory3) || guid_eq(r, &IID_IDXGIFactory4) ||
        guid_eq(r, &IID_IDXGIFactory5) || guid_eq(r, &IID_IDXGIFactory6) || guid_eq(r, &IID_IDXGIFactory7)) {
        void* tmp = 0;
        HRESULT hr = ((HRESULT (__stdcall *)(void*, const GUID*, void**))(*(void***)f->real)[0])(f->real, r, &tmp);
        if (hr != S_OK) { *pp = 0; return hr; }
        ((u32 (__stdcall *)(void*))(*(void***)tmp)[2])(tmp);
        InterlockedIncrement(&f->ref);
        *pp = T;
        return S_OK;
    }
    return ((HRESULT (__stdcall *)(void*, const GUID*, void**))(*(void***)f->real)[0])(f->real, r, pp);
}
static u32 __stdcall fac_addref(void* T) { return (u32)InterlockedIncrement(&((FacProxy*)T)->ref); }
static u32 __stdcall fac_release(void* T) {
    FacProxy* f = (FacProxy*)T;
    long r = InterlockedDecrement(&f->ref);
    if (r == 0) {
        if (f->real) ((u32 (__stdcall *)(void*))(*(void***)f->real)[2])(f->real);
        HeapFree(GetProcessHeap(), 0, f);
    }
    return (u32)r;
}

static HRESULT create_for_corewin_common(void* real_fac, void* pDevice, void* pWindow, const DXGI_SWAP_CHAIN_DESC1* pDesc, void* pOut, void** ppSwapChain) {
    log_raw("[dxgi_proxy] CreateSwapChainForCoreWindow called!\r\n");
    if (!real_fac || !pWindow || !ppSwapChain) return E_POINTER;

    void* interop = 0;
    HRESULT hr = ((HRESULT (__stdcall *)(void*, const GUID*, void**))(*(void***)pWindow)[0])(pWindow, &IID_ICoreWindowInterop, &interop);
    if (hr != S_OK || !interop) {
        log_hex("[dxgi_proxy] QI ICoreWindowInterop failed hr=", (u32)hr);
        return hr ? hr : E_NOINTERFACE;
    }
    void* hwnd = 0;
    hr = ((HRESULT (__stdcall *)(void*, void**))(*(void***)interop)[3])(interop, &hwnd);
    ((u32 (__stdcall *)(void*))(*(void***)interop)[2])(interop);
    log_hex("[dxgi_proxy] Got CoreWindow HWND=", (u64)hwnd);
    if (!hwnd) return E_FAIL;

    DXGI_SWAP_CHAIN_DESC1 desc = {0};
    if (pDesc) desc = *pDesc;
    if (desc.Width == 0 || desc.Height == 0) {
        RECT rc = {0, 0, 1280, 720};
        GetClientRect(hwnd, &rc);
        if (desc.Width == 0) desc.Width = (u32)(rc.right > rc.left ? rc.right - rc.left : 1280);
        if (desc.Height == 0) desc.Height = (u32)(rc.bottom > rc.top ? rc.bottom - rc.top : 720);
    }
    log_hex("[dxgi_proxy] SwapChain W=", desc.Width);
    log_hex("[dxgi_proxy] SwapChain H=", desc.Height);
    log_hex("[dxgi_proxy] SwapChain Format=", desc.Format);
    log_hex("[dxgi_proxy] SwapChain SwapEffect(orig)=", desc.SwapEffect);
    log_hex("[dxgi_proxy] SwapChain Flags(orig)=", desc.Flags);

    /* Normalize UWP flip-model / multi-backbuffer swapchains for WineD3D presentation */
    if (desc.SwapEffect == 3 || desc.SwapEffect == 4) {
        desc.SwapEffect = 0 /*DXGI_SWAP_EFFECT_DISCARD*/;
        desc.Scaling = 0;
        desc.AlphaMode = 0;
    }
    if (desc.BufferCount > 1) desc.BufferCount = 1;
    desc.Flags &= ~0x840U;

    typedef HRESULT (__stdcall *HwndFn)(void*, void*, void*, const DXGI_SWAP_CHAIN_DESC1*, void*, void*, void**);
    HwndFn create_hwnd = (HwndFn)(*(void***)real_fac)[15];
    void* real_sc = 0;
    hr = create_hwnd(real_fac, pDevice, hwnd, &desc, 0, pOut, &real_sc);
    log_hex("[dxgi_proxy] CreateSwapChainForHwnd hr=", (u32)hr);
    if (hr != S_OK || !real_sc) return hr;

    SwapProxy* sp = (SwapProxy*)HeapAlloc(GetProcessHeap(), 8, sizeof(SwapProxy));
    sp->lpVtbl = g_sc_vt; sp->real = real_sc; sp->ref = 1; sp->core_win = pWindow; sp->present_count = 0;
    ((u32 (__stdcall *)(void*))(*(void***)pWindow)[1])(pWindow);
    *ppSwapChain = sp;
    return S_OK;
}

static HRESULT __stdcall fac_create_for_corewin(void* T, void* pDevice, void* pWindow, const DXGI_SWAP_CHAIN_DESC1* pDesc, void* pOut, void** ppSwapChain) {
    FacProxy* f = (FacProxy*)T;
    return create_for_corewin_common(f->real, pDevice, pWindow, pDesc, pOut, ppSwapChain);
}

static HRESULT __stdcall hook_create_for_corewin(void* T, void* pDevice, void* pWindow, const DXGI_SWAP_CHAIN_DESC1* pDesc, void* pOut, void** ppSwapChain) {
    return create_for_corewin_common(T, pDevice, pWindow, pDesc, pOut, ppSwapChain);
}

void __stdcall Proxy_UWP_HookDXGIFactory(void* fac) {
    if (!fac) return;
    void** vtbl = *(void***)fac;
    if (!vtbl || vtbl[16] == (void*)hook_create_for_corewin || vtbl[16] == (void*)fac_create_for_corewin) return;
    u32 oldp = 0;
    if (VirtualProtect(&vtbl[16], sizeof(void*), 0x40 /*PAGE_EXECUTE_READWRITE*/, &oldp)) {
        vtbl[16] = (void*)hook_create_for_corewin;
        VirtualProtect(&vtbl[16], sizeof(void*), oldp, &oldp);
        log_raw("[dxgi_proxy] Hooked IDXGIFactory2::CreateSwapChainForCoreWindow vtbl slot 16\r\n");
    } else {
        log_raw("[dxgi_proxy] WARNING: VirtualProtect failed on factory vtbl\r\n");
    }
}

static void* g_fac_vt[] = {
    fac_qi, fac_addref, fac_release,
    fac_fwd_3, fac_fwd_4, fac_fwd_5, fac_fwd_6,
    fac_fwd_7, fac_fwd_8, fac_fwd_9, fac_fwd_10, fac_fwd_11,
    fac_fwd_12, fac_fwd_13,
    fac_fwd_14, fac_fwd_15, fac_create_for_corewin, fac_fwd_17,
    fac_fwd_18, fac_fwd_19, fac_fwd_20, fac_fwd_21, fac_fwd_22, fac_fwd_23, fac_fwd_24,
    fac_fwd_25, fac_fwd_26, fac_fwd_27, fac_fwd_28, fac_fwd_29, fac_fwd_30, fac_fwd_31
};

static void* g_real_dxgi = 0;
static void* get_real(void) {
    if (!g_real_dxgi) g_real_dxgi = LoadLibraryA("dxgi_real.dll");
    return g_real_dxgi;
}

static HRESULT wrap_factory(void* real, void** out) {
    Proxy_UWP_HookDXGIFactory(real);
    FacProxy* fp = (FacProxy*)HeapAlloc(GetProcessHeap(), 8, sizeof(FacProxy));
    fp->lpVtbl = g_fac_vt; fp->real = real; fp->ref = 1;
    *out = fp;
    return S_OK;
}

HRESULT __stdcall Proxy_CreateDXGIFactory(const GUID* riid, void** ppFactory) {
    log_raw("[dxgi_proxy] CreateDXGIFactory called\r\n");
    typedef HRESULT (__stdcall *Fn)(const GUID*, void**);
    Fn f = (Fn)GetProcAddress(get_real(), "CreateDXGIFactory");
    void* real = 0; HRESULT hr = f ? f(riid, &real) : E_FAIL;
    if (hr == S_OK && real) return wrap_factory(real, ppFactory);
    return hr;
}
HRESULT __stdcall Proxy_CreateDXGIFactory1(const GUID* riid, void** ppFactory) {
    log_raw("[dxgi_proxy] CreateDXGIFactory1 called\r\n");
    typedef HRESULT (__stdcall *Fn)(const GUID*, void**);
    Fn f = (Fn)GetProcAddress(get_real(), "CreateDXGIFactory1");
    void* real = 0; HRESULT hr = f ? f(riid, &real) : E_FAIL;
    if (hr == S_OK && real) return wrap_factory(real, ppFactory);
    return hr;
}
HRESULT __stdcall Proxy_CreateDXGIFactory2(u32 Flags, const GUID* riid, void** ppFactory) {
    log_hex("[dxgi_proxy] CreateDXGIFactory2 Flags=", Flags);
    typedef HRESULT (__stdcall *Fn)(u32, const GUID*, void**);
    Fn f = (Fn)GetProcAddress(get_real(), "CreateDXGIFactory2");
    void* real = 0; HRESULT hr = f ? f(Flags, riid, &real) : E_FAIL;
    log_hex("[dxgi_proxy] CreateDXGIFactory2 hr=", (u32)hr);
    if (hr == S_OK && real) return wrap_factory(real, ppFactory);
    return hr;
}

int __stdcall DllMain(void* h, u32 r, void* p) { return 1; }
