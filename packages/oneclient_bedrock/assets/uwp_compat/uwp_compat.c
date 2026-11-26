typedef unsigned char u8;
typedef short i16;
typedef unsigned short u16;
typedef unsigned int u32;
typedef int i32;
typedef unsigned long long u64;
typedef long long i64;
typedef long HRESULT;
int _fltused = 0;

void* memset(void* dst, int c, u64 n) {
    volatile u8* p = (volatile u8*)dst;
    while (n--) *p++ = (u8)c;
    return dst;
}
void* memcpy(void* dst, const void* src, u64 n) {
    volatile u8* d = (volatile u8*)dst;
    const u8* s = (const u8*)src;
    while (n--) *d++ = *s++;
    return dst;
}

#define S_OK ((HRESULT)0)
#define E_NOINTERFACE ((HRESULT)0x80004002L)
#define E_NOTIMPL ((HRESULT)0x80004001L)
#define E_POINTER ((HRESULT)0x80004003L)
#define E_FAIL ((HRESULT)0x80004005L)
#define E_BOUNDS ((HRESULT)0x8000000BL)
#define CLASS_E_CLASSNOTAVAILABLE ((HRESULT)0x80040111L)

typedef struct {
    u32 Data1;
    u16 Data2;
    u16 Data3;
    u8  Data4[8];
} GUID;

typedef struct { float X, Y, Width, Height; } WFRect;
typedef struct { float Width, Height; } WFSize;
typedef struct { float X, Y; } WFPoint;
typedef struct { i64 value; } EventToken;

/* Win32 / COM imports */
__declspec(dllimport) void  __stdcall OutputDebugStringA(const char*);
__declspec(dllimport) void* __stdcall CreateFileA(const char*, u32, u32, void*, u32, u32, void*);
__declspec(dllimport) int   __stdcall WriteFile(void*, const void*, u32, u32*, void*);
__declspec(dllimport) int   __stdcall CloseHandle(void*);
__declspec(dllimport) u32   __stdcall GetCurrentThreadId(void);
__declspec(dllimport) void* __stdcall GetModuleHandleW(const u16*);
__declspec(dllimport) u32   __stdcall GetModuleFileNameW(void*, u16*, u32);
__declspec(dllimport) u32   __stdcall GetEnvironmentVariableA(const char*, char*, u32);
__declspec(dllimport) u32   __stdcall GetEnvironmentVariableW(const u16*, u16*, u32);
__declspec(dllimport) int   __stdcall CreateDirectoryW(const u16*, void*);
__declspec(dllimport) void* __stdcall GetProcessHeap(void);
__declspec(dllimport) void* __stdcall HeapAlloc(void*, u32, u64);
__declspec(dllimport) void* __stdcall HeapReAlloc(void*, u32, void*, u64);
__declspec(dllimport) int   __stdcall HeapFree(void*, u32, void*);
__declspec(dllimport) u32   __stdcall GetLastError(void);
__declspec(dllimport) void  __stdcall InitializeCriticalSection(void*);
__declspec(dllimport) void  __stdcall EnterCriticalSection(void*);
__declspec(dllimport) void  __stdcall LeaveCriticalSection(void*);
__declspec(dllimport) void  __stdcall DeleteCriticalSection(void*);
__declspec(dllimport) int   __stdcall MultiByteToWideChar(u32, u32, const char*, int, u16*, int);
__declspec(dllimport) int   __stdcall WideCharToMultiByte(u32, u32, const u16*, int, char*, int, const char*, int*);
__declspec(dllimport) void  __stdcall Sleep(u32);
__declspec(dllimport) void* __stdcall LoadLibraryA(const char*);
__declspec(dllimport) void* __stdcall GetProcAddress(void*, const char*);
__declspec(dllimport) u32   __stdcall GetTickCount(void);
__declspec(dllimport) void* __stdcall CreateThread(void*, u64, u32 (__stdcall *)(void*), void*, u32, u32*);
typedef struct {
    u32 dwLength, dwMemoryLoad;
    u64 ullTotalPhys, ullAvailPhys, ullTotalPageFile, ullAvailPageFile, ullTotalVirtual, ullAvailVirtual, ullAvailExtendedVirtual;
} MEMORYSTATUSEX;
__declspec(dllimport) int   __stdcall GlobalMemoryStatusEx(MEMORYSTATUSEX*);

__declspec(dllimport) void* __stdcall CoTaskMemAlloc(u64);
__declspec(dllimport) HRESULT __stdcall WindowsCreateString(const u16*, u32, void**);
__declspec(dllimport) HRESULT __stdcall WindowsDuplicateString(void*, void**);
__declspec(dllimport) const u16* __stdcall WindowsGetStringRawBuffer(void*, u32*);
__declspec(dllimport) HRESULT __stdcall WindowsDeleteString(void*);
__declspec(dllimport) HRESULT __stdcall RoActivateInstance(void*, void**);

typedef i64 (__stdcall *WNDPROC)(void*, u32, u64, i64);
typedef struct {
    u32 cbSize, style;
    WNDPROC lpfnWndProc;
    int cbClsExtra, cbWndExtra;
    void *hInstance, *hIcon, *hCursor, *hbrBackground;
    const u16 *lpszMenuName, *lpszClassName;
    void *hIconSm;
} WNDCLASSEXW;
typedef struct { i32 left, top, right, bottom; } RECT;
typedef struct { i32 x, y; } POINT;
typedef struct { void* hwnd; u32 message; u64 wParam; i64 lParam; u32 time; POINT pt; } MSG;

__declspec(dllimport) u16   __stdcall RegisterClassExW(const WNDCLASSEXW*);
__declspec(dllimport) void* __stdcall CreateWindowExW(u32, const u16*, const u16*, u32, int, int, int, int, void*, void*, void*, void*);
__declspec(dllimport) i64   __stdcall DefWindowProcW(void*, u32, u64, i64);
__declspec(dllimport) int   __stdcall ShowWindow(void*, int);
__declspec(dllimport) int   __stdcall UpdateWindow(void*);
__declspec(dllimport) int   __stdcall SetForegroundWindow(void*);
__declspec(dllimport) int   __stdcall DestroyWindow(void*);
__declspec(dllimport) int   __stdcall GetClientRect(void*, RECT*);
__declspec(dllimport) int   __stdcall AdjustWindowRectEx(RECT*, u32, int, u32);
__declspec(dllimport) int   __stdcall SetWindowTextW(void*, const u16*);
__declspec(dllimport) int   __stdcall PeekMessageW(MSG*, void*, u32, u32, u32);
__declspec(dllimport) int   __stdcall GetMessageW(MSG*, void*, u32, u32);
__declspec(dllimport) int   __stdcall TranslateMessage(const MSG*);
__declspec(dllimport) i64   __stdcall DispatchMessageW(const MSG*);
__declspec(dllimport) void  __stdcall PostQuitMessage(int);
__declspec(dllimport) int   __stdcall GetCursorPos(POINT*);
__declspec(dllimport) int   __stdcall ScreenToClient(void*, POINT*);
__declspec(dllimport) short __stdcall GetKeyState(int);
__declspec(dllimport) short __stdcall GetAsyncKeyState(int);
__declspec(dllimport) int   __stdcall GetSystemMetrics(int);
__declspec(dllimport) void* __stdcall LoadCursorW(void*, const u16*);
__declspec(dllimport) void* __stdcall SetCursor(void*);
__declspec(dllimport) int   __stdcall ShowCursor(int);
__declspec(dllimport) void* __stdcall SetCapture(void*);
__declspec(dllimport) int   __stdcall ReleaseCapture(void);
__declspec(dllimport) int   __stdcall ClipCursor(const RECT*);
__declspec(dllimport) int   __stdcall GetWindowRect(void*, RECT*);
__declspec(dllimport) int   __stdcall ClientToScreen(void*, POINT*);
__declspec(dllimport) int   __stdcall SetCursorPos(int, int);

typedef struct { u16 usUsagePage, usUsage; u32 dwFlags; void* hwndTarget; } RAWINPUTDEVICE;
typedef struct { u32 dwType, dwSize; void* hDevice; u64 wParam; } RAWINPUTHEADER;
typedef struct {
    RAWINPUTHEADER header;
    u16 usFlags, pad0;
    union { u32 ulButtons; struct { u16 usButtonFlags, usButtonData; }; };
    u32 ulRawButtons;
    i32 lLastX, lLastY;
    u32 ulExtraInformation;
} RAWINPUTMOUSE;
__declspec(dllimport) int __stdcall RegisterRawInputDevices(const RAWINPUTDEVICE*, u32, u32);
__declspec(dllimport) u32 __stdcall GetRawInputData(void*, u32, void*, u32*, u32);

/* Logging helpers */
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
    void* h = CreateFileA(path, 4 /*FILE_APPEND_DATA*/, 7, 0, 4 /*OPEN_ALWAYS*/, 0x80, 0);
    if (h && h != (void*)(-1LL)) {
        u32 n = 0, wr = 0;
        while (s[n]) n++;
        WriteFile(h, s, n, &wr, 0);
        CloseHandle(h);
    }
}

static void log_wstr(const char* pfx, const u16* w) {
    char buf[512];
    int i = 0;
    while (pfx[i] && i < 200) { buf[i] = pfx[i]; i++; }
    if (w) {
        int j = 0;
        while (w[j] && i < 500) { buf[i++] = (w[j] < 128) ? (char)w[j] : '?'; j++; }
    }
    buf[i++] = '\r'; buf[i++] = '\n'; buf[i] = 0;
    log_raw(buf);
}

static void hex_byte(char* o, u8 b) {
    static const char H[] = "0123456789abcdef";
    o[0] = H[(b >> 4) & 0xF];
    o[1] = H[b & 0xF];
}

static void log_guid(const char* pfx, const GUID* g) {
    char buf[256];
    int i = 0;
    while (pfx[i] && i < 160) { buf[i] = pfx[i]; i++; }
    buf[i++] = '{';
    for (int k = 3; k >= 0; k--) { hex_byte(buf + i, (g->Data1 >> (k * 8)) & 0xFF); i += 2; }
    buf[i++] = '-';
    hex_byte(buf + i, (g->Data2 >> 8) & 0xFF); i += 2;
    hex_byte(buf + i, g->Data2 & 0xFF); i += 2;
    buf[i++] = '-';
    hex_byte(buf + i, (g->Data3 >> 8) & 0xFF); i += 2;
    hex_byte(buf + i, g->Data3 & 0xFF); i += 2;
    buf[i++] = '-';
    hex_byte(buf + i, g->Data4[0]); i += 2;
    hex_byte(buf + i, g->Data4[1]); i += 2;
    buf[i++] = '-';
    for (int k = 2; k < 8; k++) { hex_byte(buf + i, g->Data4[k]); i += 2; }
    buf[i++] = '}'; buf[i++] = '\r'; buf[i++] = '\n'; buf[i] = 0;
    log_raw(buf);
}

static int guid_eq(const GUID* a, const GUID* b) {
    const u64* pa = (const u64*)a;
    const u64* pb = (const u64*)b;
    return pa[0] == pb[0] && pa[1] == pb[1];
}

static int wstr_eq(const u16* a, const u16* b) {
    while (*a && *b) { if (*a != *b) return 0; a++; b++; }
    return *a == *b;
}

static u32 wstr_len(const u16* s) { u32 n = 0; while (s[n]) n++; return n; }

static HRESULT mk_hstr(const u16* s, void** out) {
    if (!out) return E_POINTER;
    return WindowsCreateString(s, wstr_len(s), out);
}

/* Standard IIDs */
static const GUID IID_IUnknown          = {0x00000000,0x0000,0x0000,{0xC0,0x00,0x00,0x00,0x00,0x00,0x00,0x46}};
static const GUID IID_IInspectable      = {0xAF86E2E0,0xB12D,0x4C6A,{0x9C,0x5A,0xD7,0xAA,0x65,0x10,0x1E,0x90}};
static const GUID IID_IActivationFactory= {0x00000035,0x0000,0x0000,{0xC0,0x00,0x00,0x00,0x00,0x00,0x00,0x46}};
static const GUID IID_IAgileObject      = {0x94EA2B94,0xE9CC,0x49E0,{0xC0,0xFF,0xEE,0x64,0xCA,0x8F,0x5B,0x90}};
static const GUID IID_IAsyncInfo        = {0x00000036,0x0000,0x0000,{0xC0,0x00,0x00,0x00,0x00,0x00,0x00,0x46}};
static const GUID IID_IAsyncAction      = {0x5A648006,0x843A,0x4DA9,{0x86,0x5B,0x9D,0x26,0xE5,0xDF,0xAD,0x7B}};

/* Specific WinRT IIDs (all verified from IDLs) */
static const GUID IID_IPnpObjectStatics = {0xB3C32A3D,0xD168,0x4660,{0xBB,0xF3,0xA7,0x33,0xB1,0x4B,0x6E,0x01}};
static const GUID IID_IPnpObject        = {0x95C66258,0x733B,0x4A8F,{0x93,0xA3,0xDB,0x07,0x8A,0xC8,0x70,0xC1}};
static const GUID IID_IPnpObjectWatcher = {0x83C95CA8,0x4772,0x4A7A,{0xAC,0xA8,0xE4,0x8C,0x42,0xA8,0x9C,0x44}};
static const GUID IID_IAsyncOp_PnpObj   = {0x22B0FB93,0x30E6,0x501A,{0xBD,0x3B,0x9F,0xA3,0x06,0x3E,0x9C,0x16}};
static const GUID IID_IAsyncOp_PnpColl  = {0xF383C2CC,0xF326,0x5BBE,{0x95,0xD1,0xCB,0xC2,0x47,0x14,0xEF,0x86}};
static const GUID IID_IMapView_StrObj   = {0xBB78502A,0xF79D,0x54FA,{0x92,0xC9,0x90,0xC5,0x03,0x9F,0xDF,0x7E}};
static const GUID IID_IVectorView_Pnp   = {0xCCE5A798,0xD269,0x5FCE,{0x99,0xCE,0xEF,0x0A,0xE3,0xCD,0x05,0x69}};
static const GUID IID_IIterable_Pnp     = {0x30B50092,0x36EE,0x53FF,{0x94,0x50,0x02,0x90,0x04,0x43,0x6C,0x60}};

static const GUID IID_ICoreApplication         = {0x0AACF7A4,0x5E1D,0x49DF,{0x80,0x34,0xFB,0x6A,0x68,0xBC,0x5E,0xD1}};
static const GUID IID_ICoreApplication2        = {0x998681FB,0x1AB6,0x4B7F,{0xBE,0x4A,0x9A,0x06,0x45,0x22,0x4C,0x04}};
static const GUID IID_ICoreApplicationExit     = {0xCF86461D,0x261E,0x4B72,{0x9A,0xCD,0x44,0xED,0x2A,0xCE,0x6A,0x29}};
static const GUID IID_ICoreApplicationUseCount = {0x518DC408,0xC077,0x475B,{0x80,0x9E,0x0B,0xC0,0xC5,0x7E,0x4B,0x74}};
static const GUID IID_ICoreApplicationView     = {0x638BB2DB,0x451D,0x4661,{0xB0,0x99,0x41,0x4F,0x34,0xFF,0xB9,0xF1}};
static const GUID IID_ICoreApplicationView2    = {0x68EB7ADF,0x917F,0x48EB,{0x9A,0xEB,0x7D,0xE5,0x3E,0x08,0x6A,0xB1}};
static const GUID IID_ICoreApplicationView3    = {0x07EBE1B3,0xA4CF,0x4550,{0xAB,0x70,0xB0,0x7E,0x85,0x33,0x0B,0xC8}};

static const GUID IID_IActivatedEventArgs      = {0xCF651713,0xCD08,0x4FD8,{0xB6,0x97,0xA2,0x81,0xB6,0x54,0x4E,0x2E}};
static const GUID IID_ILaunchActivatedEventArgs= {0xFBC93E26,0xA14A,0x4B4F,{0x82,0xB0,0x33,0xBE,0xD9,0x20,0xAF,0x52}};

static const GUID IID_ICoreWindowStatic        = {0x4D239005,0x3C2A,0x41B1,{0x90,0x22,0x53,0x6B,0xB9,0xCF,0x93,0xB1}};
static const GUID IID_ICoreWindow              = {0x79B9D5F2,0x879E,0x4B89,{0xB7,0x98,0x79,0xE4,0x75,0x98,0x03,0x0C}};
static const GUID IID_ICoreWindow2             = {0x7C2B1B85,0x6917,0x4361,{0x9C,0x02,0x0D,0x9E,0x3A,0x42,0x0B,0x95}};
static const GUID IID_ICoreWindow3             = {0x32C20DD8,0xFAEF,0x4375,{0xA2,0xAB,0x32,0x64,0x0E,0x48,0x15,0xC7}};
static const GUID IID_ICoreWindow4             = {0x35CAF0D0,0x47F0,0x436C,{0xAF,0x97,0x0D,0xD8,0x8F,0x6F,0x5F,0x02}};
static const GUID IID_ICoreWindow5             = {0x4B4AE1E1,0x2E6D,0x4EAA,{0xBD,0xA1,0x1C,0x5C,0xC1,0xBE,0xE1,0x41}};
static const GUID IID_ICoreWindowInterop       = {0x45D64A29,0xA63E,0x4CB6,{0xB4,0x98,0x57,0x81,0xD2,0x98,0xCB,0x4F}};
static const GUID IID_ICoreDispatcher          = {0x60DB2FA8,0xB705,0x4FDE,{0xA7,0xD6,0xEB,0xBB,0x18,0x91,0xD3,0x9E}};
static const GUID IID_ICoreDispatcher2         = {0x6F5E63C7,0xE3AA,0x4EAE,{0xB0,0xE0,0xDC,0xF3,0x21,0xCA,0x4B,0x2F}};
static const GUID IID_ICoreDispatcherWithTaskPriority = {0xBAFAECAD,0x484D,0x41BE,{0xBA,0x80,0x1D,0x58,0xC6,0x52,0x63,0xEA}};
static const GUID IID_ICoreAcceleratorKeys     = {0x9FFDF7F5,0xB8C9,0x4EF0,{0xB7,0xD2,0x1D,0xE6,0x26,0x56,0x1F,0xC8}};
static const GUID IID_IAsyncOp_Bool            = {0xCDB5EFB3,0x5788,0x509D,{0x9B,0xE1,0x71,0xCC,0xB8,0xA3,0x36,0x2A}};

static const GUID IID_IApplicationViewStatics2 = {0xAF338AE5,0xCF64,0x423C,{0x85,0xE5,0xF3,0xE7,0x24,0x48,0xFB,0x23}};
static const GUID IID_IApplicationViewStatics3 = {0xA28D7594,0x8C41,0x4E13,{0x97,0x19,0x51,0x64,0x79,0x6F,0xE4,0xC7}};
static const GUID IID_IApplicationView         = {0xD222D519,0x4361,0x451E,{0x96,0xC4,0x60,0xF4,0xF9,0x74,0x2D,0xB0}};
static const GUID IID_IApplicationView2        = {0xE876B196,0xA545,0x40DC,{0xB5,0x94,0x45,0x0C,0xBA,0x68,0xCC,0x00}};
static const GUID IID_IApplicationView3        = {0x903C9CE5,0x793A,0x4FDF,{0xA2,0xB2,0xAF,0x1A,0xC2,0x1E,0x31,0x08}};
static const GUID IID_IApplicationView4        = {0x15E5CBEC,0x9E0F,0x46B5,{0xBC,0x3F,0x9B,0xF6,0x53,0xE7,0x4B,0x5E}};

static const GUID IID_IDisplayInformationStatics = {0xC6A02A6C,0xD452,0x44DC,{0xBA,0x07,0x96,0xF3,0xC6,0xAD,0xF9,0xD1}};
static const GUID IID_IDisplayInformation        = {0xBED112AE,0xADC3,0x4DC9,{0xAE,0x65,0x85,0x1F,0x4D,0x7D,0x47,0x99}};
static const GUID IID_IDisplayInformation2       = {0x4DCD0021,0xFAD1,0x4B8E,{0x8E,0xDF,0x77,0x58,0x87,0xB8,0xBF,0x19}};
static const GUID IID_IDisplayInformation4       = {0xC972CE2F,0x1242,0x46BE,{0xB5,0x36,0xE1,0xAA,0xFE,0x9E,0x7A,0xCF}};

static const GUID IID_IApiInformationStatics     = {0x997439FE,0xF681,0x4A11,{0xB4,0x16,0xC1,0x3A,0x47,0xE8,0xBA,0x36}};
static const GUID IID_IAnalyticsInfoStatics      = {0x1D5EE066,0x188D,0x5BA9,{0x43,0x87,0xAC,0xAE,0xB0,0xE7,0xE3,0x05}};
static const GUID IID_IAnalyticsVersionInfo      = {0x926130B8,0x9955,0x4C74,{0xBD,0xC1,0x7C,0xD0,0xDE,0xCF,0x9B,0x03}};

static const GUID IID_ISysNavMgrStatics          = {0xDC52B5CE,0xBEE0,0x4305,{0x8C,0x54,0x68,0x22,0x8E,0xD6,0x83,0xB5}};
static const GUID IID_ISysNavMgr                 = {0x93023118,0xCF50,0x42A6,{0x97,0x06,0x69,0x10,0x7F,0xA1,0x22,0xE1}};
static const GUID IID_ISysNavMgr2                = {0x8C510401,0x67BE,0x49AE,{0x95,0x09,0x67,0x1C,0x1E,0x54,0xA3,0x89}};
static const GUID IID_IMouseDeviceStatics        = {0x484A9045,0x6D70,0x49DB,{0x8E,0x68,0x46,0xFF,0xBD,0x17,0xD3,0x8D}};
static const GUID IID_IMouseDevice               = {0x88EDF458,0xF2C8,0x49F4,{0xBE,0x1F,0xC2,0x56,0xB3,0x88,0xBC,0x11}};
static const GUID IID_IPtrVisStatics             = {0x68870EDB,0x165B,0x4214,{0xB4,0xF3,0x58,0x4E,0xCA,0x8C,0x8A,0x69}};
static const GUID IID_IPtrVis                    = {0x4D1E6461,0x84F7,0x499D,{0xBD,0x91,0x2A,0x36,0xE2,0xB7,0xAA,0xA2}};
static const GUID IID_IAppViewScalingStatics     = {0xB08FECF0,0xB946,0x45C8,{0xA5,0xE3,0x71,0xF5,0xAA,0x78,0xF8,0x61}};
static const GUID IID_IInputPaneStatics          = {0x95F4AF3A,0xEF47,0x424A,{0x97,0x41,0xFD,0x28,0x15,0xEB,0xA2,0xBD}};
static const GUID IID_IInputPane                 = {0x640ADA70,0x06F3,0x4C87,{0xA6,0x78,0x98,0x29,0xC9,0x12,0x7C,0x28}};
static const GUID IID_IInputPane2                = {0x8A6B3F26,0x7090,0x4793,{0x94,0x4C,0xC3,0xF2,0xCD,0xE2,0x62,0x76}};
static const GUID IID_IInputPaneControl          = {0x088BB24F,0x962F,0x489D,{0xAA,0x6E,0xC6,0xBE,0x1A,0x0A,0x6E,0x52}};
static const GUID IID_IHoloAppPreviewStatics     = {0xFE038691,0x2A3A,0x45A9,{0xA2,0x08,0x7B,0xED,0x69,0x19,0x19,0xF3}};

static const GUID IID_IResourceContext           = {0x2FA22F4B,0x707E,0x4B27,{0xAD,0x0D,0xD0,0xD8,0xCD,0x46,0x8F,0xD2}};
static const GUID IID_IResourceContextStatics    = {0x98BE9D6C,0x6338,0x4B31,{0x99,0xDF,0xB2,0xB4,0x42,0xF1,0x71,0x49}};
static const GUID IID_IResourceContextStatics2   = {0x41F752EF,0x12AF,0x41B9,{0xAB,0x36,0xB1,0xEB,0x4B,0x51,0x24,0x60}};
static const GUID IID_IResourceContextStatics3   = {0x20CF492C,0xAF0F,0x450B,{0x9D,0xA6,0x10,0x6D,0xD0,0xC2,0x9A,0x39}};
static const GUID IID_IVectorView_HSTRING        = {0x2F13C006,0xA03A,0x5F69,{0xB0,0x90,0x75,0xA4,0x3E,0x33,0x42,0x3E}};
static const GUID IID_IIterable_HSTRING          = {0xE2FCC7C1,0x3BFC,0x5A0B,{0xB2,0xB0,0x72,0xE7,0x69,0xD1,0xCB,0x7E}};
static const GUID IID_IIterator_HSTRING          = {0x8C304EBB,0x6615,0x50A4,{0x88,0x29,0x87,0x9E,0xCD,0x44,0x32,0x36}};
static const GUID IID_IObsMap_StrStr             = {0x1E036276,0x2F60,0x55F6,{0xB7,0xF3,0xF8,0x60,0x79,0xE6,0x90,0x0B}};
static const GUID IID_IMap_StrStr                = {0xF6D1F700,0x49C2,0x52AE,{0x81,0x54,0x82,0x6F,0x99,0x08,0x77,0x3C}};
static const GUID IID_IMapView_StrStr            = {0xE480CE40,0xA338,0x4ADA,{0xAD,0xCF,0x27,0x22,0x72,0xE4,0x8C,0xB9}};

static const GUID IID_IMouseCapabilities         = {0xBCA5E023,0x7DD9,0x4B6B,{0x9A,0x92,0x55,0xD4,0x3C,0xB3,0x8F,0x73}};
static const GUID IID_IMemoryManagerStatics      = {0x5C6C279C,0xD7CA,0x4779,{0x91,0x88,0x40,0x57,0x21,0x9C,0xE6,0x4C}};
static const GUID IID_IMemoryManagerStatics2     = {0x6EEE351F,0x6D62,0x423F,{0x94,0x79,0xB0,0x1F,0x9C,0x9F,0x76,0x69}};
static const GUID IID_IMemoryManagerStatics3     = {0x149B59CE,0x92AD,0x4E35,{0x89,0xEB,0x50,0xDF,0xB4,0xC0,0xD9,0x1C}};
static const GUID IID_IMemoryManagerStatics4     = {0xC5A94828,0xE84E,0x4886,{0x8A,0x0D,0x44,0xB3,0x19,0x0E,0x3B,0x72}};
static const GUID IID_IThreadPoolTimerStatics    = {0x1A8A9D02,0xE482,0x461B,{0xB8,0xC7,0x8E,0xFA,0xD1,0xCC,0xE5,0x90}};
static const GUID IID_IThreadPoolTimer           = {0x594EBE78,0x55EA,0x4A88,{0xA5,0x0D,0x34,0x02,0xAE,0x1F,0x9C,0xF2}};
static const GUID IID_ILoggingChannelFactory     = {0x4EDC5B9C,0xAF80,0x4A9B,{0xB0,0xDC,0x39,0x8F,0x9A,0xE5,0x20,0x7B}};
static const GUID IID_ILoggingChannelFactory2    = {0x4C6EF5DD,0x3B27,0x4DC9,{0x99,0xF0,0x29,0x9C,0x6E,0x46,0x03,0xA1}};
static const GUID IID_ILoggingChannel            = {0xE9A50343,0x11D7,0x4F01,{0xB5,0xCA,0xCF,0x49,0x52,0x78,0xC0,0xA8}};
static const GUID IID_ILoggingFields             = {0xD7F6B7AF,0x762D,0x4579,{0x83,0xBD,0x52,0xC2,0x3B,0xC3,0x33,0xBC}};
static const GUID IID_IClipboardStatics          = {0xC627E291,0x34E2,0x4963,{0x8E,0xED,0x93,0xCB,0xB0,0xEA,0x3D,0x70}};
static const GUID IID_IStdDataFormatsStatics     = {0xED62F6A9,0x33AF,0x4C24,{0xB6,0x7E,0x97,0x89,0x9E,0xAB,0x7A,0x67}};
static const GUID IID_IClosable                  = {0x30D5A829,0x7FA4,0x4026,{0x83,0xBB,0xD7,0x5B,0xAE,0x4E,0xA9,0x9E}};

static const GUID IID_IPackageStatics            = {0x4E534BDF,0x2960,0x4878,{0x97,0xA4,0x96,0x24,0xDE,0xB7,0x2F,0x2D}};
static const GUID IID_IPackage                   = {0x163C792F,0xBD75,0x413C,{0xBF,0x23,0xB1,0xFE,0x7B,0x95,0xD8,0x25}};
static const GUID IID_IPackage2                  = {0xA6612FB6,0x7688,0x4ACE,{0x95,0xFB,0x35,0x95,0x38,0xE7,0xAA,0x01}};
static const GUID IID_IPackageId                 = {0x1ADB665E,0x37C7,0x4790,{0x99,0x80,0xDD,0x7A,0xE7,0x4E,0x8B,0xB2}};
static const GUID IID_IAppDataStatics            = {0x5612147B,0xE843,0x45E3,{0x94,0xD8,0x06,0x16,0x9E,0x3C,0x8E,0x17}};
static const GUID IID_IAppData                   = {0xC3DA6FB7,0xB744,0x4B45,{0xB0,0xB8,0x22,0x3A,0x09,0x38,0xD0,0xDC}};
static const GUID IID_IAppData2                  = {0x9E65CD69,0x0BA3,0x4E32,{0xBE,0x29,0xB0,0x2D,0xE6,0x60,0x76,0x38}};
static const GUID IID_IAppData3                  = {0xDC222CF4,0x2772,0x4C1D,{0xAA,0x2C,0xC9,0xF7,0x43,0xAD,0xE8,0xD1}};
static const GUID IID_IAppDataContainer          = {0xC5AEFD1E,0xF467,0x40BA,{0x85,0x66,0xAB,0x64,0x0A,0x44,0x1E,0x1D}};
static const GUID IID_IStorageItem               = {0x4207A996,0xCA2F,0x42F7,{0xBD,0xE8,0x8B,0x10,0x45,0x7A,0x7F,0x30}};
static const GUID IID_IStorageFolder             = {0x72D1CB78,0xB3EF,0x4F75,{0xA8,0x0B,0x6F,0xD9,0xDA,0xE2,0x94,0x4B}};

static const GUID IID_IHardwareIdStatics         = {0x971260E0,0xF170,0x4A42,{0xBD,0x55,0xA9,0x00,0xB2,0x12,0xDA,0xE2}};
static const GUID IID_IHardwareToken             = {0x28F6D4C0,0xFB12,0x40A4,{0x81,0x67,0x7F,0x4E,0x03,0xD2,0x72,0x4C}};
static const GUID IID_IBuffer                    = {0x905A0FE0,0xBC53,0x11DF,{0x8C,0x49,0x00,0x1E,0x4F,0xC6,0x86,0xDA}};
static const GUID IID_IBufferByteAccess          = {0x905A0FEF,0xBC53,0x11DF,{0x8C,0x49,0x00,0x1E,0x4F,0xC6,0x86,0xDA}};
static const GUID IID_INetInfoStatics            = {0x5074F851,0x950D,0x4165,{0x9C,0x15,0x36,0x56,0x19,0x48,0x1E,0xEA}};
static const GUID IID_IConnectionProfile         = {0x71BA143C,0x598E,0x49D0,{0x84,0xEB,0x8F,0xEB,0xAE,0xDC,0xC1,0x95}};
static const GUID IID_IConnectionProfile2        = {0xE2045145,0x4C9F,0x400C,{0x91,0x50,0x7E,0xC7,0xD6,0xE2,0x88,0x8A}};
static const GUID IID_IConnectionCost            = {0xBAD7D829,0x3416,0x4B10,{0xA2,0x02,0xBA,0xC0,0xB0,0x75,0xBD,0xAE}};
static const GUID IID_IConnectionCost2           = {0x8E113A05,0xE209,0x4549,{0xBB,0x25,0x5E,0x0D,0xB6,0x91,0xCB,0x05}};

static const GUID IID_IDataReaderStatics         = {0x11FCBFC8,0xF93A,0x471B,{0xB1,0x21,0xF3,0x79,0xE3,0x49,0x31,0x3C}};
static const GUID IID_IDataReader                = {0xE2B50029,0xB4C1,0x4314,{0xA4,0xB8,0xFB,0x81,0x3A,0x2F,0x27,0x5E}};
static const GUID IID_IMacAlgNamesStatics        = {0x41412678,0xFB1E,0x43A4,{0x89,0x5E,0xA9,0x02,0x6E,0x43,0x90,0xA3}};
static const GUID IID_IMacAlgProvStatics         = {0xC9BDC147,0xCC77,0x4DF0,{0x9E,0x4E,0xB9,0x21,0xE0,0x80,0x64,0x4C}};
static const GUID IID_IMacAlgProv                = {0x4A3FC5C3,0x1CBD,0x41CE,{0xA0,0x92,0xAA,0x0B,0xC5,0xD2,0xD2,0xF5}};
static const GUID IID_ICryptoKey                 = {0xED2A3B70,0x8E7B,0x4009,{0x84,0x01,0xFF,0xD1,0xA6,0x2E,0xEB,0x27}};
static const GUID IID_ICryptoEngineStatics       = {0x9FEA0639,0x6FF7,0x4C85,{0xA0,0x95,0x95,0xEB,0x31,0x71,0x5E,0xB9}};
static const GUID IID_ICryptoBufferStatics       = {0x320B7E22,0x3CB0,0x4CDF,{0x86,0x63,0x1D,0x28,0x91,0x00,0x65,0xEB}};
static const GUID IID_IDataProtProvFactory       = {0xADF33DAC,0x4932,0x4CDF,{0xAC,0x41,0x72,0x14,0x33,0x35,0x14,0xCA}};
static const GUID IID_IDataProtProv              = {0x09639948,0xED22,0x4270,{0xBD,0x1C,0x6D,0x72,0xC0,0x0F,0xD7,0x87}};
static const GUID IID_IAsyncOp_IBuffer           = {0x3BEE8834,0xB9A7,0x5A80,{0xA7,0x46,0x5E,0xF0,0x97,0x22,0x78,0x78}};
static const GUID IID_IUserStatics               = {0x155EB23B,0x242A,0x45E0,{0xA2,0xE9,0x31,0x71,0xFC,0x6A,0x7F,0xDD}};
static const GUID IID_IUserWatcher               = {0x155EB23B,0x242A,0x45E0,{0xA2,0xE9,0x31,0x71,0xFC,0x6A,0x7F,0xBB}};

static const GUID IID_ICurrentApp                = {0xD52DC065,0xDA3F,0x4685,{0x99,0x5E,0x9B,0x48,0x2E,0xB5,0xE6,0x03}};
static const GUID IID_ILicenseInformation        = {0x8EB7DC30,0xF170,0x4ED5,{0x8E,0x21,0x15,0x16,0xDA,0x3F,0xD3,0x67}};
static const GUID IID_IMapView_StrProdLic        = {0xD6434F65,0xDD84,0x534C,{0xB5,0x79,0xCC,0x10,0xD6,0x9E,0xC3,0x0A}};
static const GUID IID_IIterable_StrProdLic       = {0xFFE05002,0x6E65,0x5001,{0xA7,0x52,0x9B,0x27,0xED,0x3E,0x28,0x39}};

static const GUID IID_IWindowActivatedEventArgs  = {0x179D65E7,0x4658,0x4CB6,{0xAA,0x13,0x41,0xD0,0x94,0xEA,0x25,0x5E}};
static const GUID IID_ICoreWindowEventArgs       = {0x272B1EF3,0xC633,0x4DA5,{0xA2,0x6C,0xC6,0xD0,0xF5,0x6B,0x29,0xDA}};
static const GUID IID_IWindowSizeChangedEventArgs= {0x5A200EC7,0x0426,0x47DC,{0xB8,0x6C,0x6F,0x47,0x59,0x15,0xE4,0x51}};
static const GUID IID_IKeyEventArgs              = {0x5FF5E930,0x2544,0x4A17,{0xBD,0x78,0x1F,0x2F,0xDE,0xBB,0x10,0x6B}};
static const GUID IID_ICharReceivedEventArgs     = {0xC584659F,0x99B2,0x4BCC,{0xBD,0x33,0x04,0xE6,0x3F,0x42,0x90,0x2E}};
static const GUID IID_IPointerEventArgs          = {0x920D9CB1,0xA5FC,0x4A21,{0x8C,0x09,0x49,0xDF,0xE6,0xFF,0xE2,0x5F}};
static const GUID IID_IPointerPoint              = {0xE995317D,0x7296,0x42D9,{0x82,0x33,0xC5,0xBE,0x73,0xB7,0x4A,0x4A}};
static const GUID IID_IPointerPointProperties    = {0xC79D8A4B,0xC163,0x4EE7,{0x80,0x3F,0x67,0xCE,0x79,0xF9,0x97,0x2D}};
static const GUID IID_IPointerDevice             = {0x93C9BAFC,0xEBCB,0x467E,{0x82,0xC6,0x27,0x6F,0xEA,0xE3,0x6B,0x5A}};
static const GUID IID_IVector_PointerPoint       = {0xDFA655CF,0xFDE7,0x5048,{0xB4,0xBF,0xC9,0x09,0x23,0x1B,0x7E,0xDB}};
static const GUID IID_IMouseEventArgs            = {0xF625AA5D,0x2354,0x4CC7,{0x92,0x30,0x96,0x94,0x1C,0x96,0x9F,0xDE}};
static const GUID IID_ICoreCursor                = {0x96893ACF,0x111D,0x442C,{0x8A,0x77,0xB8,0x79,0x92,0xF8,0xE2,0xD6}};
static const GUID IID_ICoreCursorFactory         = {0xF6359621,0xA79D,0x4ED3,{0x8C,0x32,0xA9,0xEF,0x9D,0x6B,0x76,0xA4}};

/* WAM / Credentials / UserPicker IIDs */
static const GUID IID_IWebAuthCoreMgrStatics     = {0x6ACA7C92,0xA581,0x4479,{0x9C,0x10,0x75,0x2E,0xFF,0x44,0xFD,0x34}};
static const GUID IID_IWebAuthCoreMgrStatics2    = {0xF584184A,0x8B57,0x4820,{0xB6,0xA4,0x70,0xA5,0xB6,0xFC,0xF4,0x4A}};
static const GUID IID_IWebAuthCoreMgrStatics3    = {0x2404EEB2,0x8924,0x4D93,{0xAB,0x3A,0x99,0x68,0x8B,0x41,0x9D,0x56}};
static const GUID IID_IWebAuthCoreMgrStatics4    = {0x54E633FE,0x96E0,0x41E8,{0x98,0x32,0x12,0x98,0x89,0x7C,0x2A,0xAF}};
static const GUID IID_IWebTokenRequestFactory    = {0x6CF2141C,0x0FF0,0x4C67,{0xB8,0x4F,0x99,0xDD,0xBE,0x4A,0x72,0xC9}};
static const GUID IID_IWebTokenRequest           = {0xB77B4D68,0xADCB,0x4673,{0xB3,0x64,0x0C,0xF7,0xB3,0x5C,0xAF,0x97}};
static const GUID IID_IWebTokenRequest2          = {0xD700C079,0x30C8,0x4397,{0x96,0x54,0x96,0x1C,0x3B,0xE8,0xB8,0x55}};
static const GUID IID_IWebTokenRequest3          = {0x5A755B51,0x3BB1,0x41A5,{0xA6,0x3D,0x90,0xBC,0x32,0xC7,0xDB,0x9A}};
static const GUID IID_IWebTokenRequestResult     = {0xC12A8305,0xD1F8,0x4483,{0x8D,0x54,0x38,0xFE,0x29,0x27,0x84,0xFF}};
static const GUID IID_IWebTokenResponse          = {0x67A7C5CA,0x83F6,0x44C6,{0xA3,0xB1,0x0E,0xB6,0x9E,0x41,0xFA,0x8A}};
static const GUID IID_IWebAccountProvider        = {0x29DCC8C3,0x7AB9,0x4A7C,{0xA3,0x36,0xB9,0x42,0xF9,0xDB,0xF7,0xC7}};
static const GUID IID_IWebAccountProvider2       = {0x4A01EB05,0x4E42,0x41D4,{0xB5,0x18,0xE0,0x08,0xA5,0x16,0x36,0x14}};
static const GUID IID_IWebAccountProvider3       = {0xDA1C518B,0x970D,0x4D49,{0x82,0x5C,0xF2,0x70,0x6F,0x8C,0xA7,0xFE}};
static const GUID IID_IWebAccountProvider4       = {0x718FD8DB,0xE796,0x4210,{0xB7,0x4E,0x84,0xD2,0x98,0x94,0xB0,0x80}};
static const GUID IID_IWebAccount                = {0x69473EB2,0x8031,0x49BE,{0x80,0xBB,0x96,0xCB,0x46,0xD9,0x9A,0xBA}};
static const GUID IID_IWebAccount2               = {0x7B56D6F8,0x990B,0x4EB5,{0x94,0xA7,0x56,0x21,0xF3,0xA8,0xB8,0x24}};
static const GUID IID_IMapView_SS                = {0xAC7F26F2,0xFEB7,0x5B2A,{0x8A,0xC4,0x34,0x5B,0xC6,0x2C,0xAE,0xDE}};
static const GUID IID_IKVP_SS                    = {0x60310303,0x49C5,0x52E6,{0xAB,0xC6,0xA9,0xB3,0x6E,0xCC,0xC7,0x16}};
static const GUID IID_IIterable_KVP_SS           = {0xE9BDAAF0,0xCBF6,0x5C72,{0xBE,0x90,0x29,0xCB,0xF3,0xA1,0x31,0x9B}};
static const GUID IID_IIterator_KVP_SS           = {0x05EB86F1,0x7140,0x5517,{0xB8,0x8D,0xCB,0xAE,0xBE,0x57,0xE6,0xB1}};
static const GUID IID_IVectorView_WResp          = {0x199E065C,0x8195,0x55DA,{0x9C,0x10,0x8A,0xEA,0xF9,0xAC,0x10,0x62}};
static const GUID IID_IIterable_WResp            = {0x7E5BB7EC,0xBBD7,0x5575,{0x9A,0x61,0xF5,0x81,0x5F,0xA2,0x2A,0x0E}};
static const GUID IID_IIterator_WResp            = {0xF080B0C9,0xA095,0x5B3A,{0xA1,0xDC,0xD1,0x7E,0x7D,0x29,0x82,0xC7}};
static const GUID IID_IAsyncOp_WAP               = {0x88C66009,0x12F7,0x58E2,{0x8D,0xBE,0x6E,0xFC,0x62,0x0C,0x85,0xBA}};
static const GUID IID_IAsyncOp_WA                = {0xACD76B54,0x297F,0x5A18,{0x91,0x43,0x20,0xA3,0x09,0xE2,0xDF,0xD3}};
static const GUID IID_IAsyncOp_WTR               = {0x0A815852,0x7C44,0x5674,{0xB3,0xD2,0xFA,0x2E,0x4C,0x1E,0x46,0xC9}};
static const GUID IID_IUserPickerStatics         = {0xDE3290DC,0x7E73,0x4DF6,{0xA1,0xAE,0x4D,0x7E,0xCA,0x82,0xB4,0x0D}};
static const GUID CLSID_FreeThreadedXMLHTTP60    = {0x88D96A09,0xF192,0x11D4,{0xA6,0x5F,0x00,0x40,0x96,0x32,0x51,0xE5}};
static const GUID IID_IClassFactory              = {0x00000001,0x0000,0x0000,{0xC0,0x00,0x00,0x00,0x00,0x00,0x00,0x46}};
static const GUID IID_IXMLHTTPRequest2           = {0xE5D37DC0,0x552A,0x4D52,{0x9C,0xC0,0xA1,0x4D,0x54,0x6F,0xBD,0x04}};
static const GUID IID_IXMLHTTPRequest3           = {0xA1C9FEEE,0x0617,0x4F23,{0x9D,0x58,0x89,0x61,0xEA,0x43,0x56,0x7C}};
static const GUID IID_ISequentialStream          = {0x0C733A30,0x2A1C,0x11CE,{0xAD,0xE5,0x00,0xAA,0x00,0x44,0x77,0x3D}};

/* Generic COM base helpers */
static u32 __stdcall static_addref(void* This) { return 2; }
static u32 __stdcall static_release(void* This) { return 1; }
static HRESULT __stdcall insp_get_iids(void* This, u32* cnt, GUID** iids) {
    if (cnt) *cnt = 0;
    if (iids) *iids = 0;
    return S_OK;
}
static HRESULT __stdcall insp_get_trust(void* This, i32* lvl) {
    if (lvl) *lvl = 0;
    return S_OK;
}
static HRESULT __stdcall insp_get_rc_coreapp(void* T, void** s) { return mk_hstr(L"Windows.ApplicationModel.Core.CoreApplication", s); }
static HRESULT __stdcall insp_get_rc_corewin(void* T, void** s) { return mk_hstr(L"Windows.UI.Core.CoreWindow", s); }
static HRESULT __stdcall insp_get_rc_appview(void* T, void** s) { return mk_hstr(L"Windows.UI.ViewManagement.ApplicationView", s); }
static HRESULT __stdcall insp_get_rc_dispinfo(void* T, void** s) { return mk_hstr(L"Windows.Graphics.Display.DisplayInformation", s); }
static HRESULT __stdcall insp_get_rc_pnp(void* T, void** s) { return mk_hstr(L"Windows.Devices.Enumeration.Pnp.PnpObject", s); }
static HRESULT __stdcall insp_get_rc_api(void* T, void** s) { return mk_hstr(L"Windows.Foundation.Metadata.ApiInformation", s); }
static HRESULT __stdcall insp_get_rc_anal(void* T, void** s) { return mk_hstr(L"Windows.System.Profile.AnalyticsInfo", s); }

/* ======================== Globals & Event Storage ======================== */
static void* g_hwnd = 0;
static u32   g_tid = 0;
static int   g_visible = 1;
static int   g_fullscreen = 0;
static int   g_exiting = 0;
static i64   g_next_token = 1;
static WFSize g_pref_size = {1280.0f, 720.0f};
static i32   g_launch_mode = 0;

typedef struct { i64 token; void* handler; } EventSlot;
static EventSlot g_appview_activated[8];
static EventSlot g_cw_activated[8];
static EventSlot g_cw_size_changed[8];
static EventSlot g_cw_closed[8];
static EventSlot g_cw_vis_changed[8];
static EventSlot g_cw_key_down[8];
static EventSlot g_cw_key_up[8];
static EventSlot g_cw_char_recv[8];
static EventSlot g_cw_ptr_moved[8];
static EventSlot g_cw_ptr_pressed[8];
static EventSlot g_cw_ptr_released[8];
static EventSlot g_cw_ptr_wheel[8];
static EventSlot g_md_moved[8];

static HRESULT add_slot(EventSlot* arr, void* handler, EventToken* tok) {
    if (!handler || !tok) return E_POINTER;
    typedef u32 (__stdcall *AddRefFn)(void*);
    for (int i = 0; i < 8; i++) {
        if (!arr[i].handler) {
            void*** vt = (void***)handler;
            ((AddRefFn)(*vt)[1])(handler);
            arr[i].token = g_next_token++;
            arr[i].handler = handler;
            tok->value = arr[i].token;
            return S_OK;
        }
    }
    tok->value = g_next_token++;
    return S_OK;
}
static HRESULT rem_slot(EventSlot* arr, EventToken tok) {
    typedef u32 (__stdcall *RelFn)(void*);
    for (int i = 0; i < 8; i++) {
        if (arr[i].handler && arr[i].token == tok.value) {
            void*** vt = (void***)arr[i].handler;
            ((RelFn)(*vt)[2])(arr[i].handler);
            arr[i].handler = 0;
            arr[i].token = 0;
            break;
        }
    }
    return S_OK;
}

/* ======================== Async & PnpObject Shims ======================== */
typedef struct { void* lpVtbl; void* lpAsyncInfo; } AsyncPnpColl;
static AsyncPnpColl g_empty_pnp_async;
static void* g_empty_pnp_vec_obj;
static void* g_pnp_watcher_obj;

static HRESULT __stdcall empty_vec_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IAgileObject) ||
        guid_eq(r, &IID_IVectorView_Pnp) || guid_eq(r, &IID_IIterable_Pnp)) {
        *pp = &g_empty_pnp_vec_obj; return S_OK;
    }
    log_guid("[uwp_compat] EmptyVec unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall vec_get_at(void* T, u32 idx, void** item) { *item = 0; return E_BOUNDS; }
static HRESULT __stdcall vec_get_size(void* T, u32* sz) { if (sz) *sz = 0; return S_OK; }
static HRESULT __stdcall vec_index_of(void* T, void* item, u32* idx, u8* found) { if (idx) *idx = 0; if (found) *found = 0; return S_OK; }
static HRESULT __stdcall vec_get_many(void* T, u32 start, u32 cap, void** items, u32* actual) { if (actual) *actual = 0; return S_OK; }
static void* g_empty_vec_vt[] = {
    empty_vec_qi, static_addref, static_release, insp_get_iids, insp_get_rc_pnp, insp_get_trust,
    vec_get_at, vec_get_size, vec_index_of, vec_get_many
};
static void* g_empty_pnp_vec_obj = g_empty_vec_vt;

static HRESULT __stdcall async_info_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IAsyncInfo) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_empty_pnp_async.lpAsyncInfo; return S_OK;
    }
    if (guid_eq(r, &IID_IAsyncOp_PnpColl)) { *pp = &g_empty_pnp_async; return S_OK; }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall ai_get_id(void* T, u32* id) { if (id) *id = 1; return S_OK; }
static HRESULT __stdcall ai_get_status(void* T, i32* st) { if (st) *st = 1 /*Completed*/; return S_OK; }
static HRESULT __stdcall ai_get_err(void* T, HRESULT* err) { if (err) *err = S_OK; return S_OK; }
static HRESULT __stdcall ai_void(void* T) { return S_OK; }
static void* g_async_info_vt[] = {
    async_info_qi, static_addref, static_release, insp_get_iids, insp_get_rc_pnp, insp_get_trust,
    ai_get_id, ai_get_status, ai_get_err, ai_void, ai_void
};

static HRESULT __stdcall async_pnp_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IAsyncOp_PnpColl) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_empty_pnp_async; return S_OK;
    }
    if (guid_eq(r, &IID_IAsyncInfo)) { *pp = &g_empty_pnp_async.lpAsyncInfo; return S_OK; }
    log_guid("[uwp_compat] AsyncPnpColl unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall async_pnp_put_comp(void* T, void* handler) {
    if (handler) {
        typedef HRESULT (__stdcall *InvokeFn)(void*, void*, i32);
        void*** vt = (void***)handler;
        log_raw("[uwp_compat] AsyncOp<PnpColl>::put_Completed -> invoking Completed synchronously\r\n");
        ((InvokeFn)(*vt)[3])(handler, &g_empty_pnp_async, 1 /*Completed*/);
    }
    return S_OK;
}
static HRESULT __stdcall async_pnp_get_comp(void* T, void** handler) { if (handler) *handler = 0; return S_OK; }
static HRESULT __stdcall async_pnp_get_res(void* T, void** res) { if (res) *res = &g_empty_pnp_vec_obj; return S_OK; }
static void* g_async_pnp_vt[] = {
    async_pnp_qi, static_addref, static_release, insp_get_iids, insp_get_rc_pnp, insp_get_trust,
    async_pnp_put_comp, async_pnp_get_comp, async_pnp_get_res
};
static AsyncPnpColl g_empty_pnp_async = { g_async_pnp_vt, g_async_info_vt };

/* PnpObjectWatcher */
static void* g_watcher_enum_handler = 0;
static i32   g_watcher_status = 0;
static HRESULT __stdcall watcher_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IPnpObjectWatcher) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_pnp_watcher_obj; return S_OK;
    }
    log_guid("[uwp_compat] PnpWatcher unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall w_add_noop(void* T, void* h, EventToken* tok) { if (tok) tok->value = g_next_token++; return S_OK; }
static HRESULT __stdcall w_rem_noop(void* T, EventToken tok) { return S_OK; }
static HRESULT __stdcall w_add_enumcomp(void* T, void* h, EventToken* tok) {
    if (tok) tok->value = g_next_token++;
    if (h) {
        typedef u32 (__stdcall *AddRefFn)(void*);
        void*** vt = (void***)h; ((AddRefFn)(*vt)[1])(h);
        g_watcher_enum_handler = h;
    }
    return S_OK;
}
static HRESULT __stdcall w_get_status(void* T, i32* st) { if (st) *st = g_watcher_status; return S_OK; }
static HRESULT __stdcall w_start(void* T) {
    log_raw("[uwp_compat] PnpObjectWatcher::Start\r\n");
    g_watcher_status = 2; /* EnumerationCompleted */
    if (g_watcher_enum_handler) {
        typedef HRESULT (__stdcall *InvFn)(void*, void*, void*);
        void*** vt = (void***)g_watcher_enum_handler;
        ((InvFn)(*vt)[3])(g_watcher_enum_handler, &g_pnp_watcher_obj, 0);
    }
    return S_OK;
}
static HRESULT __stdcall w_stop(void* T) { g_watcher_status = 4; return S_OK; }
static void* g_pnp_watcher_vt[] = {
    watcher_qi, static_addref, static_release, insp_get_iids, insp_get_rc_pnp, insp_get_trust,
    w_add_noop, w_rem_noop, w_add_noop, w_rem_noop, w_add_noop, w_rem_noop,
    w_add_enumcomp, w_rem_noop, w_add_noop, w_rem_noop,
    w_get_status, w_start, w_stop
};
static void* g_pnp_watcher_obj = g_pnp_watcher_vt;

/* IPnpObjectStatics Factory */
static void* g_empty_map_view_obj;
static HRESULT __stdcall empty_mv_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IAgileObject) || guid_eq(r, &IID_IMapView_StrObj)) {
        *pp = &g_empty_map_view_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall mv_lookup(void* T, void* key, void** val) { if (val) *val = 0; return (HRESULT)0x8000000BL /*E_BOUNDS*/; }
static HRESULT __stdcall mv_size(void* T, u32* sz) { if (sz) *sz = 0; return S_OK; }
static HRESULT __stdcall mv_haskey(void* T, void* key, u8* f) { if (f) *f = 0; return S_OK; }
static HRESULT __stdcall mv_split(void* T, void** a, void** b) { if (a) *a = 0; if (b) *b = 0; return S_OK; }
static void* g_empty_mv_vt[] = { empty_mv_qi, static_addref, static_release, insp_get_iids, insp_get_rc_pnp, insp_get_trust, mv_lookup, mv_size, mv_haskey, mv_split };
static void* g_empty_map_view_obj = g_empty_mv_vt;

static void* g_pnp_single_obj;
static i32 g_pnp_last_type = 0;
static u16 g_pnp_last_id[256] = L"";
static HRESULT __stdcall pnp_obj_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IPnpObject) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_pnp_single_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall pnp_obj_type(void* T, i32* t) { if (t) *t = g_pnp_last_type; return S_OK; }
static HRESULT __stdcall pnp_obj_id(void* T, void** s) { return mk_hstr(g_pnp_last_id, s); }
static HRESULT __stdcall pnp_obj_props(void* T, void** mv) { if (mv) *mv = &g_empty_map_view_obj; return S_OK; }
static HRESULT __stdcall pnp_obj_upd(void* T, void* u) { return S_OK; }
static void* g_pnp_obj_vt[] = { pnp_obj_qi, static_addref, static_release, insp_get_iids, insp_get_rc_pnp, insp_get_trust, pnp_obj_type, pnp_obj_id, pnp_obj_props, pnp_obj_upd };
static void* g_pnp_single_obj = g_pnp_obj_vt;

typedef struct { void* lpVtbl; void* lpAsyncInfo; } AsyncPnpSingle;
static AsyncPnpSingle g_single_pnp_async;
static HRESULT __stdcall async_pnp_single_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IAsyncOp_PnpObj) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_single_pnp_async; return S_OK;
    }
    if (guid_eq(r, &IID_IAsyncInfo)) { *pp = &g_single_pnp_async.lpAsyncInfo; return S_OK; }
    log_guid("[uwp_compat] AsyncPnpSingle unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall async_pnp_single_put_comp(void* T, void* h) {
    if (h) { typedef HRESULT (__stdcall *Fn)(void*, void*, i32); void*** vt=(void***)h; ((Fn)(*vt)[3])(h, &g_single_pnp_async, 1); }
    return S_OK;
}
static HRESULT __stdcall async_pnp_single_get_res(void* T, void** res) { if (res) *res = &g_pnp_single_obj; return S_OK; }
static void* g_async_pnp_single_vt[] = { async_pnp_single_qi, static_addref, static_release, insp_get_iids, insp_get_rc_pnp, insp_get_trust, async_pnp_single_put_comp, async_pnp_get_comp, async_pnp_single_get_res };
static AsyncPnpSingle g_single_pnp_async = { g_async_pnp_single_vt, g_async_info_vt };

static HRESULT __stdcall pnp_activate_fail(void* T, void** out) { *out = 0; return E_NOINTERFACE; }
static HRESULT __stdcall pnp_create_from_id(void* T, i32 t, void* id, void* props, void** op) {
    const u16* w = id ? WindowsGetStringRawBuffer(id, 0) : L"";
    log_wstr("[uwp_compat] PnpObject::CreateFromIdAsync id=", w);
    g_pnp_last_type = t;
    int i = 0; while (w && w[i] && i < 255) { g_pnp_last_id[i] = w[i]; i++; } g_pnp_last_id[i] = 0;
    *op = &g_single_pnp_async;
    return S_OK;
}
static HRESULT __stdcall pnp_findall(void* T, i32 t, void* props, void** op) {
    log_raw("[uwp_compat] PnpObject::FindAllAsync\r\n");
    *op = &g_empty_pnp_async; return S_OK;
}
static HRESULT __stdcall pnp_findall_aqs(void* T, i32 t, void* props, void* aqs, void** op) {
    log_wstr("[uwp_compat] PnpObject::FindAllAsyncAqsFilter: ", aqs ? WindowsGetStringRawBuffer(aqs, 0) : L"(null)");
    *op = &g_empty_pnp_async; return S_OK;
}
static HRESULT __stdcall pnp_create_watcher(void* T, i32 t, void* props, void** w) {
    log_raw("[uwp_compat] PnpObject::CreateWatcher\r\n");
    *w = &g_pnp_watcher_obj; return S_OK;
}
static HRESULT __stdcall pnp_create_watcher_aqs(void* T, i32 t, void* props, void* aqs, void** w) {
    log_wstr("[uwp_compat] PnpObject::CreateWatcherAqsFilter: ", aqs ? WindowsGetStringRawBuffer(aqs, 0) : L"(null)");
    *w = &g_pnp_watcher_obj; return S_OK;
}
typedef struct { void* vt_act; void* vt_stat; } PnpFactoryObj;
static PnpFactoryObj g_pnp_f;
static HRESULT __stdcall pnp_f2_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_pnp_f.vt_act; return S_OK;
    }
    if (guid_eq(r, &IID_IPnpObjectStatics)) {
        *pp = &g_pnp_f.vt_stat; return S_OK;
    }
    log_guid("[uwp_compat] PnpFactory unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static void* g_pnp_stat_vt[] = {
    pnp_f2_qi, static_addref, static_release, insp_get_iids, insp_get_rc_pnp, insp_get_trust,
    pnp_create_from_id, pnp_findall, pnp_findall_aqs, pnp_create_watcher, pnp_create_watcher_aqs
};
static void* g_pnp_act_vt[] = {
    pnp_f2_qi, static_addref, static_release, insp_get_iids, insp_get_rc_pnp, insp_get_trust, pnp_activate_fail
};
static PnpFactoryObj g_pnp_f = { g_pnp_act_vt, g_pnp_stat_vt };

/* ======================== EventArgs & CoreDispatcher ======================== */
typedef struct { void* vt_act; void* vt_launch; } LaunchArgsObj;
static LaunchArgsObj g_launch_args;
static HRESULT __stdcall launch_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivatedEventArgs) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_launch_args.vt_act; return S_OK;
    }
    if (guid_eq(r, &IID_ILaunchActivatedEventArgs)) { *pp = &g_launch_args.vt_launch; return S_OK; }
    log_guid("[uwp_compat] LaunchArgs unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall la_kind(void* T, i32* k) { if (k) *k = 0 /*Launch*/; return S_OK; }
static HRESULT __stdcall la_prev_state(void* T, i32* s) { if (s) *s = 0 /*NotRunning*/; return S_OK; }
static HRESULT __stdcall la_splash(void* T, void** sp) { if (sp) *sp = 0; return S_OK; }
static HRESULT __stdcall la_args(void* T, void** s) { return mk_hstr(L"", s); }
static HRESULT __stdcall la_tile(void* T, void** s) { return mk_hstr(L"App", s); }
static void* g_launch_act_vt[] = { launch_qi, static_addref, static_release, insp_get_iids, insp_get_rc_coreapp, insp_get_trust, la_kind, la_prev_state, la_splash };
static void* g_launch_la_vt[]  = { launch_qi, static_addref, static_release, insp_get_iids, insp_get_rc_coreapp, insp_get_trust, la_args, la_tile };
static LaunchArgsObj g_launch_args = { g_launch_act_vt, g_launch_la_vt };

typedef struct { void* vt_ev; void* vt_act; WFRect size; i32 act_state; } CWEventArgs;
static void* g_cw_act_vt[];
static void* g_cw_sz_vt[];
static HRESULT __stdcall cwe_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_ICoreWindowEventArgs) || guid_eq(r, &IID_IAgileObject)) {
        *pp = T; return S_OK;
    }
    if (guid_eq(r, &IID_IWindowActivatedEventArgs)) { *pp = T; return S_OK; }
    if (guid_eq(r, &IID_IWindowSizeChangedEventArgs)) { *pp = T; return S_OK; }
    *pp = 0; return E_NOINTERFACE;
}
static i32   g_act_state = 0;
static i32   g_win_w = 1280;
static i32   g_win_h = 720;

static HRESULT __stdcall cwa_get_state(void* T, i32* s) { if (s) *s = g_act_state; return S_OK; }
static HRESULT __stdcall cws_get_size(void* T, WFSize* s) {
    RECT rc = {0, 0, g_win_w, g_win_h};
    if (g_hwnd) GetClientRect(g_hwnd, &rc);
    if (s) { s->Width = (float)(rc.right > rc.left ? rc.right - rc.left : g_win_w); s->Height = (float)(rc.bottom > rc.top ? rc.bottom - rc.top : g_win_h); }
    return S_OK;
}
static void* g_cw_act_vt[] = { cwe_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, cwa_get_state };
static void* g_cw_sz_vt[]  = { cwe_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, cws_get_size };
static void* g_cw_act_obj = g_cw_act_vt;
static void* g_cw_sz_obj  = g_cw_sz_vt;

/* ======================== Stage C Input EventArgs & CoreCursor ======================== */
typedef struct { u32 RepeatCount, ScanCode; u8 IsExtendedKey, IsMenuKeyDown, WasKeyDown, IsKeyReleased; } CorePhysicalKeyStatus;
typedef struct { i32 X, Y; } WFMouseDelta;

typedef struct { void* vt_main; void* vt_cwe; i32 vkey; CorePhysicalKeyStatus ks; u8 handled; } KeyEvArgs;
static HRESULT __stdcall kev_qi(void* T, const GUID* r, void** pp) {
    KeyEvArgs* e = (KeyEvArgs*)T;
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IKeyEventArgs) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &e->vt_main; return S_OK;
    }
    if (guid_eq(r, &IID_ICoreWindowEventArgs)) { *pp = &e->vt_cwe; return S_OK; }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall kev_qi1(void* T, const GUID* r, void** pp) { return kev_qi((u8*)T - sizeof(void*), r, pp); }
static HRESULT __stdcall kev_vkey(void* T, i32* v) { if (v) *v = ((KeyEvArgs*)T)->vkey; return S_OK; }
static HRESULT __stdcall kev_ks(void* T, CorePhysicalKeyStatus* s) { if (s) *s = ((KeyEvArgs*)T)->ks; return S_OK; }
static HRESULT __stdcall kev_gh(void* T, u8* v) { KeyEvArgs* e=(KeyEvArgs*)((u8*)T - sizeof(void*)); if(v)*v=e->handled; return S_OK; }
static HRESULT __stdcall kev_ph(void* T, u8 v)  { KeyEvArgs* e=(KeyEvArgs*)((u8*)T - sizeof(void*)); e->handled=v; return S_OK; }
static void* g_kev_main_vt[] = { kev_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, kev_vkey, kev_ks };
static void* g_kev_cwe_vt[]  = { kev_qi1, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, kev_gh, kev_ph };

typedef struct { void* vt_main; void* vt_cwe; u32 keycode; CorePhysicalKeyStatus ks; u8 handled; } CharEvArgs;
static HRESULT __stdcall cev_qi(void* T, const GUID* r, void** pp) {
    CharEvArgs* e = (CharEvArgs*)T;
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_ICharReceivedEventArgs) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &e->vt_main; return S_OK;
    }
    if (guid_eq(r, &IID_ICoreWindowEventArgs)) { *pp = &e->vt_cwe; return S_OK; }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall cev_qi1(void* T, const GUID* r, void** pp) { return cev_qi((u8*)T - sizeof(void*), r, pp); }
static HRESULT __stdcall cev_code(void* T, u32* v) { if (v) *v = ((CharEvArgs*)T)->keycode; return S_OK; }
static HRESULT __stdcall cev_ks(void* T, CorePhysicalKeyStatus* s) { if (s) *s = ((CharEvArgs*)T)->ks; return S_OK; }
static HRESULT __stdcall cev_gh(void* T, u8* v) { CharEvArgs* e=(CharEvArgs*)((u8*)T - sizeof(void*)); if(v)*v=e->handled; return S_OK; }
static HRESULT __stdcall cev_ph(void* T, u8 v)  { CharEvArgs* e=(CharEvArgs*)((u8*)T - sizeof(void*)); e->handled=v; return S_OK; }
static void* g_cev_main_vt[] = { cev_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, cev_code, cev_ks };
static void* g_cev_cwe_vt[]  = { cev_qi1, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, cev_gh, cev_ph };

static void* g_ptr_dev_obj;
static HRESULT __stdcall pdev_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IPointerDevice) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_ptr_dev_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall pdev_type(void* T, i32* v) { if (v) *v = 2 /*Mouse*/; return S_OK; }
static HRESULT __stdcall pdev_int(void* T, u8* v)   { if (v) *v = 0; return S_OK; }
static HRESULT __stdcall pdev_max(void* T, u32* v)  { if (v) *v = 1; return S_OK; }
static HRESULT __stdcall pdev_rect(void* T, WFRect* r) { if (r) { r->X=0; r->Y=0; r->Width=(float)g_win_w; r->Height=(float)g_win_h; } return S_OK; }
static HRESULT __stdcall pdev_usages(void* T, void** v) { if (v) *v = 0; return E_NOTIMPL; }
static void* g_ptr_dev_vt[] = { pdev_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, pdev_type, pdev_int, pdev_max, pdev_rect, pdev_rect, pdev_usages };
static void* g_ptr_dev_obj = g_ptr_dev_vt;

typedef struct {
    void* lpVtbl;
    u8 left, right, middle, x1, x2;
    i32 wheel_delta;
    i32 update_kind;
    float x, y;
} PtrPropsObj;
static PtrPropsObj g_ptr_props;
static HRESULT __stdcall ppr_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IPointerPointProperties) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_ptr_props; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall ppr_pres(void* T, float* v) { PtrPropsObj* p=(PtrPropsObj*)T; if(v)*v=(p->left||p->right)?1.0f:0.5f; return S_OK; }
static HRESULT __stdcall ppr_f0(void* T, float* v) { if(v)*v=0.0f; return S_OK; }
static HRESULT __stdcall ppr_u8_0(void* T, u8* v)  { if(v)*v=0; return S_OK; }
static HRESULT __stdcall ppr_u8_1(void* T, u8* v)  { if(v)*v=1; return S_OK; }
static HRESULT __stdcall ppr_crect(void* T, WFRect* r) { PtrPropsObj* p=(PtrPropsObj*)T; if(r){r->X=p->x;r->Y=p->y;r->Width=1;r->Height=1;} return S_OK; }
static HRESULT __stdcall ppr_l(void* T, u8* v)  { if(v)*v=((PtrPropsObj*)T)->left; return S_OK; }
static HRESULT __stdcall ppr_r(void* T, u8* v)  { if(v)*v=((PtrPropsObj*)T)->right; return S_OK; }
static HRESULT __stdcall ppr_m(void* T, u8* v)  { if(v)*v=((PtrPropsObj*)T)->middle; return S_OK; }
static HRESULT __stdcall ppr_wh(void* T, i32* v){ if(v)*v=((PtrPropsObj*)T)->wheel_delta; return S_OK; }
static HRESULT __stdcall ppr_x1(void* T, u8* v) { if(v)*v=((PtrPropsObj*)T)->x1; return S_OK; }
static HRESULT __stdcall ppr_x2(void* T, u8* v) { if(v)*v=((PtrPropsObj*)T)->x2; return S_OK; }
static HRESULT __stdcall ppr_uk(void* T, i32* v){ if(v)*v=((PtrPropsObj*)T)->update_kind; return S_OK; }
static HRESULT __stdcall ppr_hu(void* T, u32 a, u32 b, u8* v) { if(v)*v=0; return S_OK; }
static HRESULT __stdcall ppr_gu(void* T, u32 a, u32 b, i32* v){ if(v)*v=0; return S_OK; }
static void* g_ppr_vt[] = {
    ppr_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust,
    ppr_pres, ppr_u8_0, ppr_u8_0, ppr_f0, ppr_f0, ppr_f0, ppr_f0, ppr_crect, ppr_crect, ppr_u8_1,
    ppr_l, ppr_r, ppr_m, ppr_wh, ppr_u8_0, ppr_u8_1, ppr_u8_1, ppr_u8_0, ppr_u8_0, ppr_x1, ppr_x2,
    ppr_uk, ppr_hu, ppr_gu
};
static PtrPropsObj g_ptr_props = { g_ppr_vt, 0 };

typedef struct { void* lpVtbl; float x, y; u32 frame_id; u8 in_contact; } PtrPointObj;
static PtrPointObj g_ptr_pt;
static HRESULT __stdcall ppt_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IPointerPoint) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_ptr_pt; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall ppt_dev(void* T, void** v) { if (v) *v = &g_ptr_dev_obj; return S_OK; }
static HRESULT __stdcall ppt_pos(void* T, WFPoint* p) { PtrPointObj* o=(PtrPointObj*)T; if(p){p->X=o->x; p->Y=o->y;} return S_OK; }
static HRESULT __stdcall ppt_pid(void* T, u32* v) { if (v) *v = 1; return S_OK; }
static HRESULT __stdcall ppt_fid(void* T, u32* v) { if (v) *v = ((PtrPointObj*)T)->frame_id; return S_OK; }
static HRESULT __stdcall ppt_ts(void* T, u64* v)  { if (v) *v = (u64)GetTickCount() * 1000ULL; return S_OK; }
static HRESULT __stdcall ppt_ic(void* T, u8* v)   { if (v) *v = ((PtrPointObj*)T)->in_contact; return S_OK; }
static HRESULT __stdcall ppt_pr(void* T, void** v){ if (v) *v = &g_ptr_props; return S_OK; }
static void* g_ppt_vt[] = { ppt_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, ppt_dev, ppt_pos, ppt_pos, ppt_pid, ppt_fid, ppt_ts, ppt_ic, ppt_pr };
static PtrPointObj g_ptr_pt = { g_ppt_vt, 0 };

static void* g_ptr_vec_obj;
static HRESULT __stdcall pvec_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IVector_PointerPoint) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_ptr_vec_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall pvec_getat(void* T, u32 idx, void** out) { if(idx==0&&out){*out=&g_ptr_pt; return S_OK;} if(out)*out=0; return E_BOUNDS; }
static HRESULT __stdcall pvec_size(void* T, u32* sz) { if(sz)*sz=1; return S_OK; }
static void* g_pvec_vt[] = {
    pvec_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust,
    pvec_getat, pvec_size, pdev_int, pdev_max, pdev_int, pdev_int, pdev_int, pdev_int, pdev_int, pdev_int, pdev_int, pdev_int
};
static void* g_ptr_vec_obj = g_pvec_vt;

typedef struct { void* vt_main; void* vt_cwe; u32 modifiers; u8 handled; } PtrEvArgs;
static HRESULT __stdcall pev_qi(void* T, const GUID* r, void** pp) {
    PtrEvArgs* e = (PtrEvArgs*)T;
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IPointerEventArgs) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &e->vt_main; return S_OK;
    }
    if (guid_eq(r, &IID_ICoreWindowEventArgs)) { *pp = &e->vt_cwe; return S_OK; }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall pev_qi1(void* T, const GUID* r, void** pp) { return pev_qi((u8*)T - sizeof(void*), r, pp); }
static HRESULT __stdcall pev_curpt(void* T, void** out) { if(out)*out=&g_ptr_pt; return S_OK; }
static HRESULT __stdcall pev_mods(void* T, u32* m) { if(m)*m=((PtrEvArgs*)T)->modifiers; return S_OK; }
static HRESULT __stdcall pev_inter(void* T, void** out) { if(out)*out=&g_ptr_vec_obj; return S_OK; }
static HRESULT __stdcall pev_gh(void* T, u8* v) { PtrEvArgs* e=(PtrEvArgs*)((u8*)T-sizeof(void*)); if(v)*v=e->handled; return S_OK; }
static HRESULT __stdcall pev_ph(void* T, u8 v)  { PtrEvArgs* e=(PtrEvArgs*)((u8*)T-sizeof(void*)); e->handled=v; return S_OK; }
static void* g_pev_main_vt[] = { pev_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, pev_curpt, pev_mods, pev_inter };
static void* g_pev_cwe_vt[]  = { pev_qi1, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, pev_gh, pev_ph };

typedef struct { void* lpVtbl; WFMouseDelta delta; } MouseEvArgs;
static HRESULT __stdcall mev_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IMouseEventArgs) || guid_eq(r, &IID_IAgileObject)) {
        *pp = T; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall mev_delta(void* T, WFMouseDelta* d) { if (d) *d = ((MouseEvArgs*)T)->delta; return S_OK; }
static void* g_mev_vt[] = { mev_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, mev_delta };

typedef struct { void* lpVtbl; i32 type; u32 id; } CoreCursorObj;
static void* g_ccur_vt[];
static CoreCursorObj g_default_cursor;
static HRESULT __stdcall ccur_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_ICoreCursor) || guid_eq(r, &IID_IAgileObject)) {
        *pp = T; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall ccur_id(void* T, u32* v)   { if (v) *v = ((CoreCursorObj*)T)->id; return S_OK; }
static HRESULT __stdcall ccur_type(void* T, i32* v) { if (v) *v = ((CoreCursorObj*)T)->type; return S_OK; }
static void* g_ccur_vt[] = { ccur_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, ccur_id, ccur_type };
static CoreCursorObj g_default_cursor = { g_ccur_vt, 0, 0 };

static void* g_ccurf_obj;
static HRESULT __stdcall ccurf_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_ICoreCursorFactory) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_ccurf_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall ccurf_create(void* T, i32 type, u32 id, void** out) {
    CoreCursorObj* c = (CoreCursorObj*)HeapAlloc(GetProcessHeap(), 8, sizeof(CoreCursorObj));
    c->lpVtbl = g_ccur_vt; c->type = type; c->id = id;
    if (out) *out = c;
    return S_OK;
}
static void* g_ccurf_vt[] = { ccurf_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, ccurf_create };
static void* g_ccurf_obj = g_ccurf_vt;

/* CoreDispatcher */
typedef struct { void* vt_disp; void* vt_accel; void* vt_prio; void* vt_disp2; } CoreDispObj;
static CoreDispObj g_disp;
static i32 g_disp_prio = 0;
static volatile i32 g_stop_events = 0;
static HRESULT __stdcall disp_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_ICoreDispatcher) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_disp.vt_disp; return S_OK;
    }
    if (guid_eq(r, &IID_ICoreAcceleratorKeys)) { *pp = &g_disp.vt_accel; return S_OK; }
    if (guid_eq(r, &IID_ICoreDispatcherWithTaskPriority)) { *pp = &g_disp.vt_prio; return S_OK; }
    if (guid_eq(r, &IID_ICoreDispatcher2)) { *pp = &g_disp.vt_disp2; return S_OK; }
    log_guid("[uwp_compat] CoreDispatcher unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall disp_has_access(void* T, u8* v) { if (v) *v = (GetCurrentThreadId() == g_tid) ? 1 : 0; return S_OK; }
static HRESULT __stdcall disp_process_events(void* T, i32 opts) {
    MSG msg;
    g_stop_events = 0;
    /* 0=ProcessOneAndAllPending, 1=ProcessOneIfPresent, 2=ProcessUntilQuit, 3=ProcessAllIfPresent */
    if (opts == 2 /* ProcessUntilQuit */) {
        while (!g_exiting && !g_stop_events && GetMessageW(&msg, 0, 0, 0) > 0) {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    } else if (opts == 1 /* ProcessOneIfPresent */) {
        if (PeekMessageW(&msg, 0, 0, 0, 1 /*PM_REMOVE*/)) {
            if (msg.message == 0x0012 /*WM_QUIT*/) g_exiting = 1;
            else { TranslateMessage(&msg); DispatchMessageW(&msg); }
        }
    } else {
        while (!g_stop_events && PeekMessageW(&msg, 0, 0, 0, 1 /*PM_REMOVE*/)) {
            if (msg.message == 0x0012 /*WM_QUIT*/) { g_exiting = 1; break; }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    return S_OK;
}
static void* g_completed_action_obj;
static HRESULT __stdcall act_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IAsyncAction) ||
        guid_eq(r, &IID_IAsyncInfo) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_completed_action_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall act_put_comp(void* T, void* h) {
    if (h) { typedef HRESULT (__stdcall *Fn)(void*, void*, i32); void*** vt=(void***)h; ((Fn)(*vt)[3])(h, &g_completed_action_obj, 1); }
    return S_OK;
}
static HRESULT __stdcall act_get_comp(void* T, void** h) { if (h) *h = 0; return S_OK; }
static HRESULT __stdcall act_get_res(void* T) { return S_OK; }
static void* g_completed_action_vt[] = { act_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, act_put_comp, act_get_comp, act_get_res };
static void* g_completed_action_obj = g_completed_action_vt;

static void* g_bool_op_obj;
static HRESULT __stdcall bop_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IAsyncOp_Bool) ||
        guid_eq(r, &IID_IAsyncInfo) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_bool_op_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall bop_put_comp(void* T, void* h) {
    if (h) { typedef HRESULT (__stdcall *Fn)(void*, void*, i32); void*** vt=(void***)h; ((Fn)(*vt)[3])(h, &g_bool_op_obj, 1); }
    return S_OK;
}
static HRESULT __stdcall bop_get_comp(void* T, void** h) { if (h) *h = 0; return S_OK; }
static HRESULT __stdcall bop_get_res(void* T, u8* res) { if (res) *res = 1; return S_OK; }
static void* g_bool_op_vt[] = { bop_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, bop_put_comp, bop_get_comp, bop_get_res };
static void* g_bool_op_obj = g_bool_op_vt;

static HRESULT __stdcall disp_run_async(void* T, i32 prio, void* cb, void** action) {
    if (cb) { typedef HRESULT (__stdcall *Inv)(void*); void*** vt=(void***)cb; ((Inv)(*vt)[3])(cb); }
    if (action) *action = &g_completed_action_obj;
    return S_OK;
}
static HRESULT __stdcall disp_run_idle(void* T, void* cb, void** action) {
    if (action) *action = &g_completed_action_obj;
    return S_OK;
}
static HRESULT __stdcall disp_try_run_async(void* T, i32 prio, void* cb, void** op) {
    if (cb) { typedef HRESULT (__stdcall *Inv)(void*); void*** vt=(void***)cb; ((Inv)(*vt)[3])(cb); }
    if (op) *op = &g_bool_op_obj;
    return S_OK;
}
static HRESULT __stdcall disp_try_run_idle(void* T, void* cb, void** op) {
    if (op) *op = &g_bool_op_obj;
    return S_OK;
}
static HRESULT __stdcall disp_get_prio(void* T, i32* v) { if (v) *v = g_disp_prio; return S_OK; }
static HRESULT __stdcall disp_put_prio(void* T, i32 v) { g_disp_prio = v; return S_OK; }
static HRESULT __stdcall disp_should_yield(void* T, u8* v) {
    MSG m;
    if (v) *v = PeekMessageW(&m, 0, 0, 0, 0 /*PM_NOREMOVE*/) ? 1 : 0;
    return S_OK;
}
static HRESULT __stdcall disp_should_yield_prio(void* T, i32 prio, u8* v) {
    MSG m;
    if (v) *v = PeekMessageW(&m, 0, 0, 0, 0 /*PM_NOREMOVE*/) ? 1 : 0;
    return S_OK;
}
static HRESULT __stdcall disp_stop_events(void* T) { g_stop_events = 1; return S_OK; }
static HRESULT __stdcall accel_add(void* T, void* h, EventToken* tok) { if (tok) tok->value = g_next_token++; return S_OK; }
static HRESULT __stdcall accel_rem(void* T, EventToken tok) { return S_OK; }
static void* g_disp_vt[]  = { disp_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, disp_has_access, disp_process_events, disp_run_async, disp_run_idle };
static void* g_accel_vt[] = { disp_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, accel_add, accel_rem };
static void* g_disp_prio_vt[] = { disp_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, disp_get_prio, disp_put_prio, disp_should_yield, disp_should_yield_prio, disp_stop_events };
static void* g_disp2_vt[] = { disp_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, disp_try_run_async, disp_try_run_idle };
static CoreDispObj g_disp = { g_disp_vt, g_accel_vt, g_disp_prio_vt, g_disp2_vt };

/* ======================== CoreWindow ======================== */
typedef struct {
    void* vt_cw;
    void* vt_cw2;
    void* vt_cw3;
    void* vt_cw4;
    void* vt_cw5;
    void* vt_interop;
} CoreWindowObj;
static CoreWindowObj g_cw;

static HRESULT __stdcall cw_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_ICoreWindow) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_cw.vt_cw; return S_OK;
    }
    if (guid_eq(r, &IID_ICoreWindow2)) { *pp = &g_cw.vt_cw2; return S_OK; }
    if (guid_eq(r, &IID_ICoreWindow3)) { *pp = &g_cw.vt_cw3; return S_OK; }
    if (guid_eq(r, &IID_ICoreWindow4)) { *pp = &g_cw.vt_cw4; return S_OK; }
    if (guid_eq(r, &IID_ICoreWindow5)) { *pp = &g_cw.vt_cw5; return S_OK; }
    if (guid_eq(r, &IID_ICoreWindowInterop)) { *pp = &g_cw.vt_interop; return S_OK; }
    log_guid("[uwp_compat] CoreWindow unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall cw_get_auto(void* T, void** v) { if (v) *v = 0; return S_OK; }
static HRESULT __stdcall cw_get_bounds(void* T, WFRect* r) {
    RECT rc = {0, 0, 1280, 720};
    if (g_hwnd) GetClientRect(g_hwnd, &rc);
    if (r) { r->X = 0.0f; r->Y = 0.0f; r->Width = (float)(rc.right - rc.left); r->Height = (float)(rc.bottom - rc.top); }
    return S_OK;
}
static HRESULT __stdcall cw_get_props(void* T, void** v) {
    if (!v) return E_POINTER;
    void* hs = 0; mk_hstr(L"Windows.Foundation.Collections.PropertySet", &hs);
    HRESULT hr = RoActivateInstance(hs, v);
    WindowsDeleteString(hs);
    return hr;
}
static HRESULT __stdcall cw_get_disp(void* T, void** v) { if (v) *v = &g_disp.vt_disp; return S_OK; }
static HRESULT __stdcall cw_get_i32_0(void* T, i32* v) { if (v) *v = 0; return S_OK; }
static HRESULT __stdcall cw_put_i32(void* T, i32 v) { return S_OK; }
static HRESULT __stdcall cw_get_u8_1(void* T, u8* v) { if (v) *v = 1; return S_OK; }
static HRESULT __stdcall cw_put_u8(void* T, u8 v) { return S_OK; }
static void* g_cursor = &g_default_cursor;
static int   g_cursor_hidden = 0;
static HRESULT __stdcall cw_get_cur(void* T, void** v) { if (v) *v = g_cursor; return S_OK; }
static HRESULT __stdcall cw_put_cur(void* T, void* v) {
    g_cursor = v;
    if (!v && !g_cursor_hidden) {
        g_cursor_hidden = 1;
        while (ShowCursor(0) >= 0) {}
        if (g_hwnd) SetCapture(g_hwnd);
    } else if (v && g_cursor_hidden) {
        g_cursor_hidden = 0;
        while (ShowCursor(1) < 0) {}
        ReleaseCapture();
        SetCursor(LoadCursorW(0, (const u16*)32512));
    }
    return S_OK;
}
static HRESULT __stdcall cw_get_pt(void* T, WFPoint* p) {
    POINT pt = {0, 0};
    GetCursorPos(&pt);
    if (g_hwnd) ScreenToClient(g_hwnd, &pt);
    if (p) { p->X = (float)pt.x; p->Y = (float)pt.y; }
    return S_OK;
}
static HRESULT __stdcall cw_get_vis(void* T, u8* v) { if (v) *v = (u8)g_visible; return S_OK; }
static HRESULT __stdcall cw_activate(void* T) {
    log_raw("[uwp_compat] CoreWindow::Activate\r\n");
    g_visible = 1;
    if (g_hwnd) { ShowWindow(g_hwnd, 5 /*SW_SHOW*/); UpdateWindow(g_hwnd); SetForegroundWindow(g_hwnd); }
    return S_OK;
}
static HRESULT __stdcall cw_close(void* T) {
    g_exiting = 1;
    if (g_hwnd) DestroyWindow(g_hwnd);
    return S_OK;
}
static HRESULT __stdcall cw_get_keystate(void* T, i32 vk, u32* st) {
    short k = GetAsyncKeyState(vk);
    if (st) *st = (k & 0x8000) ? 1 : 0;
    return S_OK;
}
static HRESULT __stdcall cw_noop(void* T) { return S_OK; }
static HRESULT __stdcall cw_add_act(void* T, void* h, EventToken* t) { return add_slot(g_cw_activated, h, t); }
static HRESULT __stdcall cw_rem_act(void* T, EventToken t) { return rem_slot(g_cw_activated, t); }
static HRESULT __stdcall cw_add_cls(void* T, void* h, EventToken* t) { return add_slot(g_cw_closed, h, t); }
static HRESULT __stdcall cw_rem_cls(void* T, EventToken t) { return rem_slot(g_cw_closed, t); }
static HRESULT __stdcall cw_add_sz(void* T, void* h, EventToken* t) { return add_slot(g_cw_size_changed, h, t); }
static HRESULT __stdcall cw_rem_sz(void* T, EventToken t) { return rem_slot(g_cw_size_changed, t); }
static HRESULT __stdcall cw_add_vis(void* T, void* h, EventToken* t) { return add_slot(g_cw_vis_changed, h, t); }
static HRESULT __stdcall cw_rem_vis(void* T, EventToken t) { return rem_slot(g_cw_vis_changed, t); }
static HRESULT __stdcall cw_add_kd(void* T, void* h, EventToken* t)  { return add_slot(g_cw_key_down, h, t); }
static HRESULT __stdcall cw_rem_kd(void* T, EventToken t)           { return rem_slot(g_cw_key_down, t); }
static HRESULT __stdcall cw_add_ku(void* T, void* h, EventToken* t)  { return add_slot(g_cw_key_up, h, t); }
static HRESULT __stdcall cw_rem_ku(void* T, EventToken t)           { return rem_slot(g_cw_key_up, t); }
static HRESULT __stdcall cw_add_chr(void* T, void* h, EventToken* t) { return add_slot(g_cw_char_recv, h, t); }
static HRESULT __stdcall cw_rem_chr(void* T, EventToken t)           { return rem_slot(g_cw_char_recv, t); }
static HRESULT __stdcall cw_add_pm(void* T, void* h, EventToken* t)  { return add_slot(g_cw_ptr_moved, h, t); }
static HRESULT __stdcall cw_rem_pm(void* T, EventToken t)           { return rem_slot(g_cw_ptr_moved, t); }
static HRESULT __stdcall cw_add_pp(void* T, void* h, EventToken* t)  { return add_slot(g_cw_ptr_pressed, h, t); }
static HRESULT __stdcall cw_rem_pp(void* T, EventToken t)           { return rem_slot(g_cw_ptr_pressed, t); }
static HRESULT __stdcall cw_add_pr(void* T, void* h, EventToken* t)  { return add_slot(g_cw_ptr_released, h, t); }
static HRESULT __stdcall cw_rem_pr(void* T, EventToken t)           { return rem_slot(g_cw_ptr_released, t); }
static HRESULT __stdcall cw_add_pw(void* T, void* h, EventToken* t)  { return add_slot(g_cw_ptr_wheel, h, t); }
static HRESULT __stdcall cw_rem_pw(void* T, EventToken t)           { return rem_slot(g_cw_ptr_wheel, t); }
static HRESULT __stdcall cw_add_noop(void* T, void* h, EventToken* t) { if (t) t->value = g_next_token++; return S_OK; }
static HRESULT __stdcall cw_rem_noop(void* T, EventToken t) { return S_OK; }

static HRESULT __stdcall cw2_put_pt(void* T, WFPoint pt) { return S_OK; }
static HRESULT __stdcall cw3_get_dev(void* T, void** s) { return mk_hstr(L"", s); }
static HRESULT __stdcall cw5_dispq(void* T, void** dq) { if (dq) *dq = 0; return E_NOINTERFACE; }
static HRESULT __stdcall cw5_actmode(void* T, i32* m) { if (m) *m = 1 /*ActivatedInForeground*/; return S_OK; }
static HRESULT __stdcall cwi_get_hwnd(void* T, void** hwnd) {
    log_raw("[uwp_compat] ICoreWindowInterop::get_WindowHandle\r\n");
    if (hwnd) *hwnd = g_hwnd;
    return S_OK;
}
static HRESULT __stdcall cwi_put_msghandled(void* T, u8 h) { return S_OK; }

static void* g_cw_vt[58] = {
    cw_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust,
    cw_get_auto, cw_get_bounds, cw_get_props, cw_get_disp, cw_get_i32_0, cw_put_i32,
    cw_get_u8_1, cw_put_u8, cw_get_cur, cw_put_cur, cw_get_pt, cw_get_vis,
    cw_activate, cw_close, cw_get_keystate, cw_get_keystate, cw_noop, cw_noop,
    cw_add_act, cw_rem_act,       /* Activated 18,19 */
    cw_add_noop, cw_rem_noop,     /* AutomationProviderRequested 20,21 */
    cw_add_chr, cw_rem_chr,       /* CharacterReceived 22,23 */
    cw_add_cls, cw_rem_cls,       /* Closed 24,25 */
    cw_add_noop, cw_rem_noop,     /* InputEnabled 26,27 */
    cw_add_kd, cw_rem_kd,         /* KeyDown 28,29 */
    cw_add_ku, cw_rem_ku,         /* KeyUp 30,31 */
    cw_add_noop, cw_rem_noop,     /* PointerCaptureLost 32,33 */
    cw_add_noop, cw_rem_noop,     /* PointerEntered 34,35 */
    cw_add_noop, cw_rem_noop,     /* PointerExited 36,37 */
    cw_add_pm, cw_rem_pm,         /* PointerMoved 38,39 */
    cw_add_pp, cw_rem_pp,         /* PointerPressed 40,41 */
    cw_add_pr, cw_rem_pr,         /* PointerReleased 42,43 */
    cw_add_noop, cw_rem_noop,     /* TouchHitTesting 44,45 */
    cw_add_pw, cw_rem_pw,         /* PointerWheelChanged 46,47 */
    cw_add_sz, cw_rem_sz,         /* SizeChanged 48,49 */
    cw_add_vis, cw_rem_vis        /* VisibilityChanged 50,51 */
};
static void* g_cw2_vt[] = { cw_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, cw2_put_pt };
static void* g_cw3_vt[] = { cw_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, cw_add_noop, cw_rem_noop, cw3_get_dev };
static void* g_cw4_vt[] = { cw_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, cw_add_noop, cw_rem_noop, cw_add_noop, cw_rem_noop };
static void* g_cw5_vt[] = { cw_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, cw5_dispq, cw5_actmode };
static void* g_cwi_vt[] = { cw_qi, static_addref, static_release, cwi_get_hwnd, cwi_put_msghandled };
static CoreWindowObj g_cw = { g_cw_vt, g_cw2_vt, g_cw3_vt, g_cw4_vt, g_cw5_vt, g_cwi_vt };

static void* g_cw_stat_obj;
static HRESULT __stdcall cws_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_ICoreWindowStatic) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_cw_stat_obj; return S_OK;
    }
    log_guid("[uwp_compat] CoreWindowStatic unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall cws_get_for_thread(void* T, void** out) {
    if (out) *out = g_hwnd ? &g_cw.vt_cw : 0;
    return S_OK;
}
static void* g_cw_stat_vt[] = { cws_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, cws_get_for_thread };
static void* g_cw_stat_obj = g_cw_stat_vt;

/* ======================== CoreApplication & View ======================== */
typedef struct { void* vt_1; void* vt_2; void* vt_3; } CoreAppViewObj;
static CoreAppViewObj g_cav;
static HRESULT __stdcall cav_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_ICoreApplicationView) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_cav.vt_1; return S_OK;
    }
    if (guid_eq(r, &IID_ICoreApplicationView2)) { *pp = &g_cav.vt_2; return S_OK; }
    if (guid_eq(r, &IID_ICoreApplicationView3)) { *pp = &g_cav.vt_3; return S_OK; }
    log_guid("[uwp_compat] CoreApplicationView unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall cav_get_cw(void* T, void** cw) { if (cw) *cw = &g_cw.vt_cw; return S_OK; }
static HRESULT __stdcall cav_add_act(void* T, void* h, EventToken* t) { return add_slot(g_appview_activated, h, t); }
static HRESULT __stdcall cav_rem_act(void* T, EventToken t) { return rem_slot(g_appview_activated, t); }
static HRESULT __stdcall cav_true(void* T, u8* b) { if (b) *b = 1; return S_OK; }
static HRESULT __stdcall cav_false(void* T, u8* b) { if (b) *b = 0; return S_OK; }
static HRESULT __stdcall cav_disp(void* T, void** d) { if (d) *d = &g_disp.vt_disp; return S_OK; }
static HRESULT __stdcall cav_tbar(void* T, void** tb) { if (tb) *tb = 0; return E_NOINTERFACE; }
static void* g_cav1_vt[] = { cav_qi, static_addref, static_release, insp_get_iids, insp_get_rc_coreapp, insp_get_trust, cav_get_cw, cav_add_act, cav_rem_act, cav_true, cav_false };
static void* g_cav2_vt[] = { cav_qi, static_addref, static_release, insp_get_iids, insp_get_rc_coreapp, insp_get_trust, cav_disp };
static void* g_cav3_vt[] = { cav_qi, static_addref, static_release, insp_get_iids, insp_get_rc_coreapp, insp_get_trust, cav_false, cav_tbar, cw_add_noop, cw_rem_noop };
static CoreAppViewObj g_cav = { g_cav1_vt, g_cav2_vt, g_cav3_vt };

static void* g_md_obj;

static void fire_ev2(EventSlot* arr, void* sender, void* args) {
    typedef HRESULT (__stdcall *Ev2Fn)(void*, void*, void*);
    for (int i = 0; i < 8; i++) {
        if (arr[i].handler) {
            void*** vt = (void***)arr[i].handler;
            ((Ev2Fn)(*vt)[3])(arr[i].handler, sender, args);
        }
    }
}

static CorePhysicalKeyStatus decode_ks(u32 msg, i64 lp) {
    CorePhysicalKeyStatus ks = {0};
    ks.RepeatCount = (u32)(lp & 0xFFFF);
    ks.ScanCode = (u32)((lp >> 16) & 0xFF);
    ks.IsExtendedKey = (lp & (1LL << 24)) ? 1 : 0;
    ks.IsMenuKeyDown = (lp & (1LL << 29)) ? 1 : 0;
    ks.WasKeyDown = (lp & (1LL << 30)) ? 1 : 0;
    ks.IsKeyReleased = (msg == 0x0101 || msg == 0x0105) ? 1 : 0;
    return ks;
}

static u32 cur_key_mods(void) {
    u32 m = 0;
    if (GetKeyState(0x11) & 0x8000) m |= 1; /* Control */
    if (GetKeyState(0x12) & 0x8000) m |= 2; /* Menu */
    if (GetKeyState(0x10) & 0x8000) m |= 4; /* Shift */
    return m;
}

static void dispatch_ptr(EventSlot* slots, void* hwnd, u64 wp, i64 lp, i32 uk, i32 wheel, int is_screen) {
    i32 x = (i16)(lp & 0xFFFF);
    i32 y = (i16)((lp >> 16) & 0xFFFF);
    if (is_screen) {
        POINT pt = { x, y };
        ScreenToClient(hwnd, &pt);
        x = pt.x; y = pt.y;
    }
    g_ptr_pt.x = (float)x; g_ptr_pt.y = (float)y; g_ptr_pt.frame_id++;
    g_ptr_props.x = (float)x; g_ptr_props.y = (float)y;
    g_ptr_props.left   = (wp & 0x0001) ? 1 : 0;
    g_ptr_props.right  = (wp & 0x0002) ? 1 : 0;
    g_ptr_props.middle = (wp & 0x0010) ? 1 : 0;
    g_ptr_props.x1     = (wp & 0x0020) ? 1 : 0;
    g_ptr_props.x2     = (wp & 0x0040) ? 1 : 0;
    g_ptr_props.wheel_delta = wheel;
    g_ptr_props.update_kind = uk;
    g_ptr_pt.in_contact = (g_ptr_props.left || g_ptr_props.right || g_ptr_props.middle || g_ptr_props.x1 || g_ptr_props.x2) ? 1 : 0;

    PtrEvArgs ev = { g_pev_main_vt, g_pev_cwe_vt, cur_key_mods(), 0 };
    fire_ev2(slots, &g_cw.vt_cw, &ev.vt_main);
}

static i64 __stdcall shim_wndproc(void* hwnd, u32 msg, u64 wp, i64 lp) {
    if (msg == 0x0005 /* WM_SIZE */) {
        i32 w = (i32)(lp & 0xFFFF), h = (i32)((lp >> 16) & 0xFFFF);
        if (w > 0 && h > 0) { g_win_w = w; g_win_h = h; }
        fire_ev2(g_cw_size_changed, &g_cw.vt_cw, &g_cw_sz_obj);
    } else if (msg == 0x0006 /* WM_ACTIVATE */) {
        g_act_state = ((wp & 0xFFFF) != 0) ? 0 /*CodeActivated*/ : 1 /*Deactivated*/;
        fire_ev2(g_cw_activated, &g_cw.vt_cw, &g_cw_act_obj);
    } else if (msg == 0x0100 /* WM_KEYDOWN */ || msg == 0x0104 /* WM_SYSKEYDOWN */) {
        KeyEvArgs ev = { g_kev_main_vt, g_kev_cwe_vt, (i32)wp, decode_ks(msg, lp), 0 };
        fire_ev2(g_cw_key_down, &g_cw.vt_cw, &ev.vt_main);
        if (msg == 0x0100) return 0;
    } else if (msg == 0x0101 /* WM_KEYUP */ || msg == 0x0105 /* WM_SYSKEYUP */) {
        KeyEvArgs ev = { g_kev_main_vt, g_kev_cwe_vt, (i32)wp, decode_ks(msg, lp), 0 };
        fire_ev2(g_cw_key_up, &g_cw.vt_cw, &ev.vt_main);
        if (msg == 0x0101) return 0;
    } else if (msg == 0x0102 /* WM_CHAR */) {
        CharEvArgs ev = { g_cev_main_vt, g_cev_cwe_vt, (u32)wp, decode_ks(msg, lp), 0 };
        fire_ev2(g_cw_char_recv, &g_cw.vt_cw, &ev.vt_main);
        return 0;
    } else if (msg == 0x0200 /* WM_MOUSEMOVE */) {
        dispatch_ptr(g_cw_ptr_moved, hwnd, wp, lp, 0, 0, 0);
        return 0;
    } else if (msg == 0x0201 /* WM_LBUTTONDOWN */) {
        if (!g_cursor_hidden) SetCapture(hwnd);
        dispatch_ptr(g_cw_ptr_pressed, hwnd, wp | 1, lp, 1, 0, 0);
        return 0;
    } else if (msg == 0x0202 /* WM_LBUTTONUP */) {
        if (!g_cursor_hidden) ReleaseCapture();
        dispatch_ptr(g_cw_ptr_released, hwnd, wp, lp, 2, 0, 0);
        return 0;
    } else if (msg == 0x0204 /* WM_RBUTTONDOWN */) {
        if (!g_cursor_hidden) SetCapture(hwnd);
        dispatch_ptr(g_cw_ptr_pressed, hwnd, wp | 2, lp, 3, 0, 0);
        return 0;
    } else if (msg == 0x0205 /* WM_RBUTTONUP */) {
        if (!g_cursor_hidden) ReleaseCapture();
        dispatch_ptr(g_cw_ptr_released, hwnd, wp, lp, 4, 0, 0);
        return 0;
    } else if (msg == 0x0207 /* WM_MBUTTONDOWN */) {
        dispatch_ptr(g_cw_ptr_pressed, hwnd, wp | 0x10, lp, 5, 0, 0);
        return 0;
    } else if (msg == 0x0208 /* WM_MBUTTONUP */) {
        dispatch_ptr(g_cw_ptr_released, hwnd, wp, lp, 6, 0, 0);
        return 0;
    } else if (msg == 0x020B /* WM_XBUTTONDOWN */) {
        i32 xb = ((wp >> 16) & 0xFFFF) == 1 ? 7 : 9;
        dispatch_ptr(g_cw_ptr_pressed, hwnd, wp, lp, xb, 0, 0);
        return 1;
    } else if (msg == 0x020C /* WM_XBUTTONUP */) {
        i32 xb = ((wp >> 16) & 0xFFFF) == 1 ? 8 : 10;
        dispatch_ptr(g_cw_ptr_released, hwnd, wp, lp, xb, 0, 0);
        return 1;
    } else if (msg == 0x020A /* WM_MOUSEWHEEL */) {
        dispatch_ptr(g_cw_ptr_wheel, hwnd, wp, lp, 0, (i16)((wp >> 16) & 0xFFFF), 1);
        return 0;
    } else if (msg == 0x00FF /* WM_INPUT */) {
        RAWINPUTMOUSE ri = {0};
        u32 sz = sizeof(ri);
        if (GetRawInputData((void*)lp, 0x10000003u /*RID_INPUT*/, &ri, &sz, sizeof(RAWINPUTHEADER)) != (u32)-1 &&
            ri.header.dwType == 0 /*RIM_TYPEMOUSE*/ && (ri.lLastX || ri.lLastY)) {
            MouseEvArgs mev = { g_mev_vt, { ri.lLastX, ri.lLastY } };
            fire_ev2(g_md_moved, &g_md_obj, &mev);
        }
    } else if (msg == 0x0010 /* WM_CLOSE */) {
        fire_ev2(g_cw_closed, &g_cw.vt_cw, &g_cw_act_obj);
        g_exiting = 1;
        PostQuitMessage(0);
        return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

typedef struct { void* vt_1; void* vt_2; void* vt_exit; void* vt_use; } CoreAppFactoryObj;
static CoreAppFactoryObj g_ca;
static HRESULT __stdcall ca_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_ICoreApplication) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_ca.vt_1; return S_OK;
    }
    if (guid_eq(r, &IID_ICoreApplication2)) { *pp = &g_ca.vt_2; return S_OK; }
    if (guid_eq(r, &IID_ICoreApplicationExit)) { *pp = &g_ca.vt_exit; return S_OK; }
    if (guid_eq(r, &IID_ICoreApplicationUseCount)) { *pp = &g_ca.vt_use; return S_OK; }
    log_guid("[uwp_compat] CoreApplication unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall ca_get_id(void* T, void** s) { return mk_hstr(L"App", s); }
static HRESULT __stdcall ca_get_props(void* T, void** v) { return cw_get_props(T, v); }
static HRESULT __stdcall ca_get_view(void* T, void** v) { if (v) *v = &g_cav.vt_1; return S_OK; }
static HRESULT __stdcall ca_run(void* T, void* viewSource) {
    log_raw("[uwp_compat] CoreApplication::Run entered!\r\n");
    if (!viewSource) return E_POINTER;
    g_tid = GetCurrentThreadId();
    WNDCLASSEXW wc = {0};
    wc.cbSize = sizeof(wc);
    wc.style = 0x20 /* CS_OWNDC */;
    wc.lpfnWndProc = shim_wndproc;
    wc.hInstance = GetModuleHandleW(0);
    wc.hCursor = LoadCursorW(0, (const u16*)32512);
    wc.lpszClassName = L"McUwpCompatWnd";
    RegisterClassExW(&wc);

    RECT rc = {0, 0, (i32)g_pref_size.Width, (i32)g_pref_size.Height};
    u32 style = 0x00CF0000u /* WS_OVERLAPPEDWINDOW */ | 0x10000000u /* WS_VISIBLE */;
    AdjustWindowRectEx(&rc, style, 0, 0);
    g_hwnd = CreateWindowExW(0, L"McUwpCompatWnd", L"Minecraft: Bedrock Edition",
                             style, 100, 100, rc.right - rc.left, rc.bottom - rc.top, 0, 0, wc.hInstance, 0);
    log_raw(g_hwnd ? "[uwp_compat] Created Win32 HWND\r\n" : "[uwp_compat] CreateWindowExW FAILED\r\n");
    if (g_hwnd) {
        RAWINPUTDEVICE rid = { 1 /*GenericDesktop*/, 2 /*Mouse*/, 0, g_hwnd };
        RegisterRawInputDevices(&rid, 1, sizeof(rid));
    }

    typedef HRESULT (__stdcall *CreateViewFn)(void*, void**);
    typedef HRESULT (__stdcall *InitFn)(void*, void*);
    typedef HRESULT (__stdcall *SetWndFn)(void*, void*);
    typedef HRESULT (__stdcall *LoadFn)(void*, void*);
    typedef HRESULT (__stdcall *RunFn)(void*);
    typedef HRESULT (__stdcall *UninitFn)(void*);
    typedef HRESULT (__stdcall *ActFn)(void*, void*, void*);
    typedef u32     (__stdcall *RelFn)(void*);

    void* view = 0;
    void*** vsvt = (void***)viewSource;
    HRESULT hr = ((CreateViewFn)(*vsvt)[6])(viewSource, &view);
    if (hr == S_OK && view) {
        log_raw("[uwp_compat] Calling IFrameworkView::Initialize\r\n");
        void*** fvt = (void***)view;
        hr = ((InitFn)(*fvt)[6])(view, &g_cav.vt_1);
        if (hr == S_OK) {
            log_raw("[uwp_compat] Calling IFrameworkView::SetWindow\r\n");
            hr = ((SetWndFn)(*fvt)[7])(view, &g_cw.vt_cw);
        }
        if (hr == S_OK) {
            void* ep = 0;
            mk_hstr(L"Minecraft_Win10.App", &ep);
            log_raw("[uwp_compat] Calling IFrameworkView::Load\r\n");
            hr = ((LoadFn)(*fvt)[8])(view, ep);
            WindowsDeleteString(ep);
        }
        if (hr == S_OK) {
            log_raw("[uwp_compat] Invoking CoreApplicationView::Activated handlers\r\n");
            for (int i = 0; i < 8; i++) {
                if (g_appview_activated[i].handler) {
                    void*** avt = (void***)g_appview_activated[i].handler;
                    ((ActFn)(*avt)[3])(g_appview_activated[i].handler, &g_cav.vt_1, &g_launch_args.vt_act);
                }
            }
            log_raw("[uwp_compat] Calling IFrameworkView::Run\r\n");
            hr = ((RunFn)(*fvt)[9])(view);
        }
        log_raw("[uwp_compat] Calling IFrameworkView::Uninitialize\r\n");
        ((UninitFn)(*fvt)[10])(view);
        ((RelFn)(*fvt)[2])(view);
    }
    return hr;
}
static HRESULT __stdcall ca_run_act(void* T, void* fac) { return E_NOINTERFACE; }
static HRESULT __stdcall ca_enable_pre(void* T, u8 b) { return S_OK; }
static HRESULT __stdcall ca_exit(void* T) { g_exiting = 1; PostQuitMessage(0); return S_OK; }
static void* g_ca1_vt[] = {
    ca_qi, static_addref, static_release, insp_get_iids, insp_get_rc_coreapp, insp_get_trust,
    ca_get_id, cw_add_noop, cw_rem_noop, cw_add_noop, cw_rem_noop, ca_get_props, ca_get_view, ca_run, ca_run_act
};
static void* g_ca2_vt[] = { ca_qi, static_addref, static_release, insp_get_iids, insp_get_rc_coreapp, insp_get_trust, cw_add_noop, cw_rem_noop, cw_add_noop, cw_rem_noop, cw_add_noop, cw_rem_noop, ca_enable_pre };
static void* g_ca_exit_vt[] = { ca_qi, static_addref, static_release, insp_get_iids, insp_get_rc_coreapp, insp_get_trust, ca_exit, cw_add_noop, cw_rem_noop };
static void* g_ca_use_vt[]  = { ca_qi, static_addref, static_release, insp_get_iids, insp_get_rc_coreapp, insp_get_trust, cw_noop, cw_noop };
static CoreAppFactoryObj g_ca = { g_ca1_vt, g_ca2_vt, g_ca_exit_vt, g_ca_use_vt };

/* ======================== ApplicationView ======================== */
typedef struct { void* vt_1; void* vt_2; void* vt_3; void* vt_4; } AppViewObj;
static AppViewObj g_av;
static HRESULT __stdcall av_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IApplicationView) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_av.vt_1; return S_OK;
    }
    if (guid_eq(r, &IID_IApplicationView2)) { *pp = &g_av.vt_2; return S_OK; }
    if (guid_eq(r, &IID_IApplicationView3)) { *pp = &g_av.vt_3; return S_OK; }
    if (guid_eq(r, &IID_IApplicationView4)) { *pp = &g_av.vt_4; return S_OK; }
    log_guid("[uwp_compat] AppView unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall av_false(void* T, u8* b) { if (b) *b = 0; return S_OK; }
static HRESULT __stdcall av_true(void* T, u8* b)  { if (b) *b = 1; return S_OK; }
static HRESULT __stdcall av_isfs(void* T, u8* b)  { if (b) *b = (u8)g_fullscreen; return S_OK; }
static HRESULT __stdcall av_put_title(void* T, void* hs) {
    if (g_hwnd && hs) SetWindowTextW(g_hwnd, WindowsGetStringRawBuffer(hs, 0));
    return S_OK;
}
static HRESULT __stdcall av_get_title(void* T, void** hs) { return mk_hstr(L"Minecraft", hs); }
static HRESULT __stdcall av_get_id(void* T, i32* id) { if (id) *id = 1; return S_OK; }
static HRESULT __stdcall av_bounds(void* T, WFRect* r) { return cw_get_bounds(T, r); }
static HRESULT __stdcall av_try_enter_fs(void* T, u8* ok) { g_fullscreen = 1; if (ok) *ok = 1; return S_OK; }
static HRESULT __stdcall av_exit_fs(void* T) { g_fullscreen = 0; return S_OK; }
static HRESULT __stdcall av_try_resize(void* T, WFSize sz, u8* ok) { if (ok) *ok = 1; return S_OK; }
static HRESULT __stdcall av_set_min(void* T, WFSize sz) { return S_OK; }
static HRESULT __stdcall av_is_vm(void* T, i32 m, u8* ok) { if (ok) *ok = 1; return S_OK; }
static void* g_av1_vt[] = {
    av_qi, static_addref, static_release, insp_get_iids, insp_get_rc_appview, insp_get_trust,
    cw_get_i32_0 /*Landscape=0*/, av_false, av_false, av_isfs, av_false, av_true, cw_put_u8, av_put_title, av_get_title, av_get_id, cw_add_noop, cw_rem_noop
};
static void* g_av2_vt[] = { av_qi, static_addref, static_release, insp_get_iids, insp_get_rc_appview, insp_get_trust, av_false, cw_put_u8, av_bounds, cw_add_noop, cw_rem_noop, av_is_vm, cw_get_i32_0 };
static void* g_av3_vt[] = { av_qi, static_addref, static_release, insp_get_iids, insp_get_rc_appview, insp_get_trust, cav_tbar, cw_get_i32_0, cw_put_i32, av_isfs, av_try_enter_fs, av_exit_fs, cw_noop, av_try_resize, av_set_min };
static void* g_av4_vt[] = { av_qi, static_addref, static_release, insp_get_iids, insp_get_rc_appview, insp_get_trust, cw_get_i32_0, av_is_vm, cav_tbar, cav_tbar, cav_tbar };
static AppViewObj g_av = { g_av1_vt, g_av2_vt, g_av3_vt, g_av4_vt };

typedef struct { void* vt_s2; void* vt_s3; } AppViewStaticsObj;
static AppViewStaticsObj g_avs;
static HRESULT __stdcall avs_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_IApplicationViewStatics2) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_avs.vt_s2; return S_OK;
    }
    if (guid_eq(r, &IID_IApplicationViewStatics3)) { *pp = &g_avs.vt_s3; return S_OK; }
    log_guid("[uwp_compat] AppViewStatics unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall avs_get_curr(void* T, void** v) { if (v) *v = &g_av.vt_1; return S_OK; }
static HRESULT __stdcall avs3_get_mode(void* T, i32* m) { if (m) *m = g_launch_mode; return S_OK; }
static HRESULT __stdcall avs3_put_mode(void* T, i32 m) { g_launch_mode = m; return S_OK; }
static HRESULT __stdcall avs3_get_sz(void* T, WFSize* s) { if (s) *s = g_pref_size; return S_OK; }
static HRESULT __stdcall avs3_put_sz(void* T, WFSize s) { if (s.Width > 0 && s.Height > 0) g_pref_size = s; return S_OK; }
static void* g_avs2_vt[] = { avs_qi, static_addref, static_release, insp_get_iids, insp_get_rc_appview, insp_get_trust, avs_get_curr, av_false, cw_put_u8 };
static void* g_avs3_vt[] = { avs_qi, static_addref, static_release, insp_get_iids, insp_get_rc_appview, insp_get_trust, avs3_get_mode, avs3_put_mode, avs3_get_sz, avs3_put_sz };
static AppViewStaticsObj g_avs = { g_avs2_vt, g_avs3_vt };

/* ======================== DisplayInformation ======================== */
typedef struct { void* vt_1; void* vt_2; void* vt_4; } DispInfoObj;
static DispInfoObj g_di;
static HRESULT __stdcall di_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IDisplayInformation) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_di.vt_1; return S_OK;
    }
    if (guid_eq(r, &IID_IDisplayInformation2)) { *pp = &g_di.vt_2; return S_OK; }
    if (guid_eq(r, &IID_IDisplayInformation4)) { *pp = &g_di.vt_4; return S_OK; }
    log_guid("[uwp_compat] DisplayInformation unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall di_orient(void* T, i32* v) { if (v) *v = 1 /*Landscape*/; return S_OK; }
static HRESULT __stdcall di_scale(void* T, i32* v)  { if (v) *v = 100 /*Scale100Percent*/; return S_OK; }
static HRESULT __stdcall di_dpi(void* T, float* v)  { if (v) *v = 96.0f; return S_OK; }
static HRESULT __stdcall di_raw_per_view(void* T, double* v) { if (v) *v = 1.0; return S_OK; }
static HRESULT __stdcall di_scr_w(void* T, u32* w)  { int m = GetSystemMetrics(0); if (w) *w = (u32)(m > 0 ? m : 1920); return S_OK; }
static HRESULT __stdcall di_scr_h(void* T, u32* h)  { int m = GetSystemMetrics(1); if (h) *h = (u32)(m > 0 ? m : 1080); return S_OK; }
static void* g_di1_vt[] = {
    di_qi, static_addref, static_release, insp_get_iids, insp_get_rc_dispinfo, insp_get_trust,
    di_orient, di_orient, cw_add_noop, cw_rem_noop, di_scale, di_dpi, di_dpi, di_dpi,
    cw_add_noop, cw_rem_noop, av_false, cw_add_noop, cw_rem_noop, cav_tbar, cw_add_noop, cw_rem_noop
};
static void* g_di2_vt[] = { di_qi, static_addref, static_release, insp_get_iids, insp_get_rc_dispinfo, insp_get_trust, di_raw_per_view };
static void* g_di4_vt[] = { di_qi, static_addref, static_release, insp_get_iids, insp_get_rc_dispinfo, insp_get_trust, di_scr_w, di_scr_h };
static DispInfoObj g_di = { g_di1_vt, g_di2_vt, g_di4_vt };

static void* g_di_stat_obj;
static HRESULT __stdcall dis_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_IDisplayInformationStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_di_stat_obj; return S_OK;
    }
    log_guid("[uwp_compat] DisplayInfoStatics unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall dis_get_curr(void* T, void** out) { if (out) *out = &g_di.vt_1; return S_OK; }
static void* g_dis_vt[] = { dis_qi, static_addref, static_release, insp_get_iids, insp_get_rc_dispinfo, insp_get_trust, dis_get_curr, di_orient, cw_put_i32, cw_add_noop, cw_rem_noop };
static void* g_di_stat_obj = g_dis_vt;

/* ======================== ApiInformation & AnalyticsInfo ======================== */
static void* g_api_stat_obj;
static HRESULT __stdcall api_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_IApiInformationStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_api_stat_obj; return S_OK;
    }
    log_guid("[uwp_compat] ApiInformation unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static int w_starts(const u16* s, const u16* p) {
    while (*p) { if (*s != *p) return 0; s++; p++; } return 1;
}
static HRESULT __stdcall api_type_present(void* T, void* name, u8* val) {
    const u16* w = name ? WindowsGetStringRawBuffer(name, 0) : L"";
    log_wstr("[uwp_compat] ApiInformation::IsTypePresent: ", w);
    u8 res = 0;
    if (w_starts(w, L"Windows.ApplicationModel.Core.") || w_starts(w, L"Windows.UI.Core.") ||
        w_starts(w, L"Windows.UI.ViewManagement.ApplicationView") || w_starts(w, L"Windows.Graphics.Display.") ||
        w_starts(w, L"Windows.System.Profile.")) res = 1;
    if (val) *val = res;
    return S_OK;
}
static HRESULT __stdcall api_str2_false(void* T, void* a, void* b, u8* val) {
    const u16* wa = a ? WindowsGetStringRawBuffer(a, 0) : L"";
    const u16* wb = b ? WindowsGetStringRawBuffer(b, 0) : L"";
    log_wstr("[uwp_compat] ApiInformation::IsMemberPresent class=", wa);
    log_wstr("[uwp_compat] ApiInformation::IsMemberPresent member=", wb);
    if (val) *val = 0;
    return S_OK;
}
static HRESULT __stdcall api_method_arity(void* T, void* a, void* b, u32 n, u8* val) {
    if (val) *val = 0;
    return S_OK;
}
static HRESULT __stdcall api_contract_major(void* T, void* name, u16 maj, u8* val) {
    const u16* w = name ? WindowsGetStringRawBuffer(name, 0) : L"";
    log_wstr("[uwp_compat] ApiInformation::IsApiContractPresentByMajor: ", w);
    u8 res = 0;
    if (wstr_eq(w, L"Windows.Foundation.UniversalApiContract") && maj <= 8) res = 1;
    if (val) *val = res;
    return S_OK;
}
static HRESULT __stdcall api_contract_majmin(void* T, void* name, u16 maj, u16 min, u8* val) {
    const u16* w = name ? WindowsGetStringRawBuffer(name, 0) : L"";
    log_wstr("[uwp_compat] ApiInformation::IsApiContractPresentByMajorAndMinor: ", w);
    u8 res = 0;
    if (wstr_eq(w, L"Windows.Foundation.UniversalApiContract") && (maj < 8 || (maj == 8 && min == 0))) res = 1;
    if (val) *val = res;
    return S_OK;
}
static void* g_api_stat_vt[] = {
    api_qi, static_addref, static_release, insp_get_iids, insp_get_rc_api, insp_get_trust,
    api_type_present, api_str2_false, api_method_arity, api_str2_false, api_str2_false,
    api_str2_false, api_str2_false, api_str2_false, api_contract_major, api_contract_majmin
};
static void* g_api_stat_obj = g_api_stat_vt;

static void* g_avi_obj;
static HRESULT __stdcall avi_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IAnalyticsVersionInfo) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_avi_obj; return S_OK;
    }
    log_guid("[uwp_compat] AnalyticsVersionInfo unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall avi_fam(void* T, void** s) { return mk_hstr(L"Windows.Desktop", s); }
static HRESULT __stdcall avi_ver(void* T, void** s) { return mk_hstr(L"2814750901729280", s); }
static void* g_avi_vt[] = { avi_qi, static_addref, static_release, insp_get_iids, insp_get_rc_anal, insp_get_trust, avi_fam, avi_ver };
static void* g_avi_obj = g_avi_vt;

static void* g_anal_stat_obj;
static HRESULT __stdcall anal_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_IAnalyticsInfoStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_anal_stat_obj; return S_OK;
    }
    log_guid("[uwp_compat] AnalyticsInfo unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall anal_verinfo(void* T, void** out) { if (out) *out = &g_avi_obj; return S_OK; }
static HRESULT __stdcall anal_devform(void* T, void** s) { return mk_hstr(L"Desktop", s); }
static void* g_anal_stat_vt[] = { anal_qi, static_addref, static_release, insp_get_iids, insp_get_rc_anal, insp_get_trust, anal_verinfo, anal_devform };
static void* g_anal_stat_obj = g_anal_stat_vt;

/* ======================== SystemNavigationManager, MouseDevice, PointerVis, AppViewScaling ======================== */
typedef struct { void* vt_1; void* vt_2; } SysNavObj;
static SysNavObj g_snm;
static HRESULT __stdcall snm_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_ISysNavMgr) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_snm.vt_1; return S_OK;
    }
    if (guid_eq(r, &IID_ISysNavMgr2)) { *pp = &g_snm.vt_2; return S_OK; }
    log_guid("[uwp_compat] SysNavMgr unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static i32 g_back_vis = 2;
static HRESULT __stdcall snm2_get(void* T, i32* v) { if (v) *v = g_back_vis; return S_OK; }
static HRESULT __stdcall snm2_put(void* T, i32 v)  { g_back_vis = v; return S_OK; }
static void* g_snm1_vt[] = { snm_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, cw_add_noop, cw_rem_noop };
static void* g_snm2_vt[] = { snm_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, snm2_get, snm2_put };
static SysNavObj g_snm = { g_snm1_vt, g_snm2_vt };

static void* g_snm_stat_obj;
static HRESULT __stdcall snms_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_ISysNavMgrStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_snm_stat_obj; return S_OK;
    }
    log_guid("[uwp_compat] SysNavMgrStatics unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall snms_get(void* T, void** out) { if (out) *out = &g_snm.vt_1; return S_OK; }
static void* g_snms_vt[] = { snms_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, snms_get };
static void* g_snm_stat_obj = g_snms_vt;

static HRESULT __stdcall md_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IMouseDevice) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_md_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall md_add_moved(void* T, void* h, EventToken* t) { return add_slot(g_md_moved, h, t); }
static HRESULT __stdcall md_rem_moved(void* T, EventToken t) { return rem_slot(g_md_moved, t); }
static void* g_md_vt[] = { md_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, md_add_moved, md_rem_moved };
static void* g_md_obj = g_md_vt;
static void* g_mds_obj;
static HRESULT __stdcall mds_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_IMouseDeviceStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_mds_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall mds_get(void* T, void** out) { if (out) *out = &g_md_obj; return S_OK; }
static void* g_mds_vt[] = { mds_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, mds_get };
static void* g_mds_obj = g_mds_vt;

static void* g_pv_obj;
static HRESULT __stdcall pv_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IPtrVis) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_pv_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static void* g_pv_vt[] = { pv_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, cw_put_u8, av_false, cw_put_u8, av_false };
static void* g_pv_obj = g_pv_vt;
static void* g_pvs_obj;
static HRESULT __stdcall pvs_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_IPtrVisStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_pvs_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall pvs_get(void* T, void** out) { if (out) *out = &g_pv_obj; return S_OK; }
static void* g_pvs_vt[] = { pvs_qi, static_addref, static_release, insp_get_iids, insp_get_rc_corewin, insp_get_trust, pvs_get };
static void* g_pvs_obj = g_pvs_vt;

static void* g_avs_scale_obj;
static HRESULT __stdcall avsc_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_IAppViewScalingStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_avs_scale_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall avsc_try(void* T, u8 dis, u8* ok) { if (ok) *ok = 1; return S_OK; }
static void* g_avsc_vt[] = { avsc_qi, static_addref, static_release, insp_get_iids, insp_get_rc_appview, insp_get_trust, av_true, avsc_try };
static void* g_avs_scale_obj = g_avsc_vt;

/* ======================== InputPane ======================== */
typedef struct { void* vt_1; void* vt_2; void* vt_ctrl; } InputPaneObj;
static InputPaneObj g_ip;
static HRESULT __stdcall ip_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IInputPane) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_ip.vt_1; return S_OK;
    }
    if (guid_eq(r, &IID_IInputPane2)) { *pp = &g_ip.vt_2; return S_OK; }
    if (guid_eq(r, &IID_IInputPaneControl)) { *pp = &g_ip.vt_ctrl; return S_OK; }
    log_guid("[uwp_compat] InputPane unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall ip_occ(void* T, WFRect* r) { if (r) { r->X=0; r->Y=0; r->Width=0; r->Height=0; } return S_OK; }
static void* g_ip1_vt[] = { ip_qi, static_addref, static_release, insp_get_iids, insp_get_rc_appview, insp_get_trust, cw_add_noop, cw_rem_noop, cw_add_noop, cw_rem_noop, ip_occ };
static void* g_ip2_vt[] = { ip_qi, static_addref, static_release, insp_get_iids, insp_get_rc_appview, insp_get_trust, av_false, av_false };
static void* g_ipc_vt[] = { ip_qi, static_addref, static_release, insp_get_iids, insp_get_rc_appview, insp_get_trust, av_false, cw_put_u8 };
static InputPaneObj g_ip = { g_ip1_vt, g_ip2_vt, g_ipc_vt };

static void* g_ips_obj;
static HRESULT __stdcall ips_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_IInputPaneStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_ips_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall ips_get(void* T, void** out) { if (out) *out = &g_ip.vt_1; return S_OK; }
static void* g_ips_vt[] = { ips_qi, static_addref, static_release, insp_get_iids, insp_get_rc_appview, insp_get_trust, ips_get };
static void* g_ips_obj = g_ips_vt;

/* ======================== HolographicApplicationPreview ======================== */
static void* g_holo_obj;
static HRESULT __stdcall holo_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_IHoloAppPreviewStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_holo_obj; return S_OK;
    }
    log_guid("[uwp_compat] HoloPreview unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall holo_is_act(void* T, void* args, u8* res) { if (res) *res = 0; return S_OK; }
static void* g_holo_vt[] = { holo_qi, static_addref, static_release, insp_get_iids, insp_get_rc_coreapp, insp_get_trust, av_false, holo_is_act };
static void* g_holo_obj = g_holo_vt;

/* ======================== ResourceContext & Collections ======================== */
static HRESULT __stdcall insp_get_rc_resctx(void* T, void** s) { return mk_hstr(L"Windows.ApplicationModel.Resources.Core.ResourceContext", s); }
static HRESULT __stdcall insp_get_rc_mcap(void* T, void** s) { return mk_hstr(L"Windows.Devices.Input.MouseCapabilities", s); }
static HRESULT __stdcall insp_get_rc_mem(void* T, void** s) { return mk_hstr(L"Windows.System.MemoryManager", s); }
static HRESULT __stdcall insp_get_rc_tp(void* T, void** s) { return mk_hstr(L"Windows.System.Threading.ThreadPoolTimer", s); }

/* Single-item IVectorView<HSTRING> / IIterable<HSTRING> containing "en-US" */
typedef struct { void* vt; int idx; } StrIterObj;
static void* g_str_iter_vt[];
static HRESULT __stdcall si_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IIterator_HSTRING) || guid_eq(r, &IID_IAgileObject)) {
        *pp = T; ((u32 (__stdcall *)(void*))(*(void***)T)[1])(T); return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall si_curr(void* T, void** out) {
    StrIterObj* s = (StrIterObj*)T;
    if (s->idx != 0) return E_BOUNDS;
    return mk_hstr(L"en-US", out);
}
static HRESULT __stdcall si_hascurr(void* T, u8* b) { StrIterObj* s = (StrIterObj*)T; if (b) *b = (s->idx == 0) ? 1 : 0; return S_OK; }
static HRESULT __stdcall si_movenext(void* T, u8* b) { StrIterObj* s = (StrIterObj*)T; s->idx++; if (b) *b = 0; return S_OK; }
static HRESULT __stdcall si_getmany(void* T, u32 cap, void** items, u32* actual) {
    StrIterObj* s = (StrIterObj*)T;
    u32 n = 0;
    if (s->idx == 0 && cap > 0 && items) { mk_hstr(L"en-US", &items[0]); n = 1; s->idx = 1; }
    if (actual) *actual = n;
    return S_OK;
}
static u32 __stdcall heap_addref(void* T) { return 1; }
static void* g_str_iter_vt[] = { si_qi, heap_addref, static_release, insp_get_iids, insp_get_rc_resctx, insp_get_trust, si_curr, si_hascurr, si_movenext, si_getmany };
static StrIterObj g_str_iter_static = { g_str_iter_vt, 0 };

typedef struct { void* vt_vv; void* vt_it; } StrVecViewObj;
static StrVecViewObj g_langs_vv;
static HRESULT __stdcall svv_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IVectorView_HSTRING) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_langs_vv.vt_vv; return S_OK;
    }
    if (guid_eq(r, &IID_IIterable_HSTRING)) { *pp = &g_langs_vv.vt_it; return S_OK; }
    log_guid("[uwp_compat] LangsVec unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall svv_getat(void* T, u32 idx, void** out) { if (idx == 0) return mk_hstr(L"en-US", out); *out = 0; return E_BOUNDS; }
static HRESULT __stdcall svv_size(void* T, u32* sz) { if (sz) *sz = 1; return S_OK; }
static HRESULT __stdcall svv_idxof(void* T, void* item, u32* idx, u8* f) { if (idx) *idx = 0; if (f) *f = 0; return S_OK; }
static HRESULT __stdcall svv_many(void* T, u32 start, u32 cap, void** items, u32* act) {
    u32 n = 0;
    if (start == 0 && cap > 0 && items) { mk_hstr(L"en-US", &items[0]); n = 1; }
    if (act) *act = n;
    return S_OK;
}
static HRESULT __stdcall svv_first(void* T, void** out) { g_str_iter_static.idx = 0; *out = &g_str_iter_static; return S_OK; }
static void* g_svv_vt[] = { svv_qi, static_addref, static_release, insp_get_iids, insp_get_rc_resctx, insp_get_trust, svv_getat, svv_size, svv_idxof, svv_many };
static void* g_svi_vt[] = { svv_qi, static_addref, static_release, insp_get_iids, insp_get_rc_resctx, insp_get_trust, svv_first };
static StrVecViewObj g_langs_vv = { g_svv_vt, g_svi_vt };

/* Minimal IObservableMap<HSTRING, HSTRING> / IMap<HSTRING, HSTRING> */
typedef struct { void* vt_obs; void* vt_map; void* vt_mv; } QualMapObj;
static QualMapObj g_qmap;
static HRESULT __stdcall qmap_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IObsMap_StrStr) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_qmap.vt_obs; return S_OK;
    }
    if (guid_eq(r, &IID_IMap_StrStr)) { *pp = &g_qmap.vt_map; return S_OK; }
    if (guid_eq(r, &IID_IMapView_StrStr)) { *pp = &g_qmap.vt_mv; return S_OK; }
    log_guid("[uwp_compat] QualMap unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall qmap_lookup(void* T, void* key, void** val) {
    const u16* k = key ? WindowsGetStringRawBuffer(key, 0) : L"";
    if (wstr_eq(k, L"Language")) return mk_hstr(L"en-US", val);
    if (wstr_eq(k, L"Scale")) return mk_hstr(L"100", val);
    if (wstr_eq(k, L"HomeRegion")) return mk_hstr(L"001", val);
    if (wstr_eq(k, L"DeviceFamily")) return mk_hstr(L"Desktop", val);
    if (val) *val = 0;
    return E_BOUNDS;
}
static HRESULT __stdcall qmap_haskey(void* T, void* key, u8* f) {
    const u16* k = key ? WindowsGetStringRawBuffer(key, 0) : L"";
    u8 hit = (wstr_eq(k, L"Language") || wstr_eq(k, L"Scale") || wstr_eq(k, L"HomeRegion") || wstr_eq(k, L"DeviceFamily")) ? 1 : 0;
    if (f) *f = hit; return S_OK;
}
static HRESULT __stdcall qmap_getview(void* T, void** out) { if (out) *out = &g_qmap.vt_mv; return S_OK; }
static HRESULT __stdcall qmap_insert(void* T, void* k, void* v, u8* rep) { if (rep) *rep = 0; return S_OK; }
static HRESULT __stdcall qmap_remove(void* T, void* k) { return S_OK; }
static void* g_qmap_obs_vt[] = { qmap_qi, static_addref, static_release, insp_get_iids, insp_get_rc_resctx, insp_get_trust, cw_add_noop, cw_rem_noop };
static void* g_qmap_map_vt[] = { qmap_qi, static_addref, static_release, insp_get_iids, insp_get_rc_resctx, insp_get_trust, qmap_lookup, mv_size, qmap_haskey, qmap_getview, qmap_insert, qmap_remove, cw_noop };
static void* g_qmap_mv_vt[]  = { qmap_qi, static_addref, static_release, insp_get_iids, insp_get_rc_resctx, insp_get_trust, qmap_lookup, mv_size, qmap_haskey, mv_split };
static QualMapObj g_qmap = { g_qmap_obs_vt, g_qmap_map_vt, g_qmap_mv_vt };

static void* g_rc_obj;
static HRESULT __stdcall rc_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IResourceContext) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_rc_obj; return S_OK;
    }
    log_guid("[uwp_compat] ResourceContext unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall rc_qualvals(void* T, void** out) { if (out) *out = &g_qmap.vt_obs; return S_OK; }
static HRESULT __stdcall rc_clone(void* T, void** out) { if (out) *out = &g_rc_obj; return S_OK; }
static HRESULT __stdcall rc_langs(void* T, void** out) { if (out) *out = &g_langs_vv.vt_vv; return S_OK; }
static HRESULT __stdcall rc_noop1(void* T, void* a) { return S_OK; }
static void* g_rc_vt[] = { rc_qi, static_addref, static_release, insp_get_iids, insp_get_rc_resctx, insp_get_trust, rc_qualvals, cw_noop, rc_noop1, rc_noop1, rc_clone, rc_langs, rc_noop1 };
static void* g_rc_obj = g_rc_vt;

typedef struct { void* vt_act; void* vt_s1; void* vt_s2; void* vt_s3; } ResCtxFactoryObj;
static ResCtxFactoryObj g_rcf;
static HRESULT __stdcall rcf_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_rcf.vt_act; return S_OK;
    }
    if (guid_eq(r, &IID_IResourceContextStatics))  { *pp = &g_rcf.vt_s1; return S_OK; }
    if (guid_eq(r, &IID_IResourceContextStatics2)) { *pp = &g_rcf.vt_s2; return S_OK; }
    if (guid_eq(r, &IID_IResourceContextStatics3)) { *pp = &g_rcf.vt_s3; return S_OK; }
    log_guid("[uwp_compat] ResourceContextFactory unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall rcf_act(void* T, void** out) { if (out) *out = &g_rc_obj; return S_OK; }
static HRESULT __stdcall rcf_match(void* T, void* x, void** out) { if (out) *out = &g_rc_obj; return S_OK; }
static HRESULT __stdcall rcf_getview(void* T, void** out) { if (out) *out = &g_rc_obj; return S_OK; }
static HRESULT __stdcall rcf_setg(void* T, void* a, void* b) { return S_OK; }
static HRESULT __stdcall rcf_setgp(void* T, void* a, void* b, i32 p) { return S_OK; }
static void* g_rcf_act_vt[] = { rcf_qi, static_addref, static_release, insp_get_iids, insp_get_rc_resctx, insp_get_trust, rcf_act };
static void* g_rcf_s1_vt[]  = { rcf_qi, static_addref, static_release, insp_get_iids, insp_get_rc_resctx, insp_get_trust, rcf_match };
static void* g_rcf_s2_vt[]  = { rcf_qi, static_addref, static_release, insp_get_iids, insp_get_rc_resctx, insp_get_trust, rcf_getview, rcf_setg, cw_noop, rc_noop1, rcf_getview };
static void* g_rcf_s3_vt[]  = { rcf_qi, static_addref, static_release, insp_get_iids, insp_get_rc_resctx, insp_get_trust, rcf_setgp };
static ResCtxFactoryObj g_rcf = { g_rcf_act_vt, g_rcf_s1_vt, g_rcf_s2_vt, g_rcf_s3_vt };

/* ======================== MouseCapabilities ======================== */
static void* g_mc_obj;
static HRESULT __stdcall mc_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IMouseCapabilities) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_mc_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall mc_present(void* T, i32* v) { if (v) *v = 1; return S_OK; }
static HRESULT __stdcall mc_zero(void* T, i32* v) { if (v) *v = 0; return S_OK; }
static HRESULT __stdcall mc_btns(void* T, u32* v) { if (v) *v = 3; return S_OK; }
static void* g_mc_vt[] = { mc_qi, static_addref, static_release, insp_get_iids, insp_get_rc_mcap, insp_get_trust, mc_present, mc_present, mc_zero, mc_zero, mc_btns };
static void* g_mc_obj = g_mc_vt;
static void* g_mcf_obj;
static HRESULT __stdcall mcf_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_mcf_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall mcf_act(void* T, void** out) { if (out) *out = &g_mc_obj; return S_OK; }
static void* g_mcf_vt[] = { mcf_qi, static_addref, static_release, insp_get_iids, insp_get_rc_mcap, insp_get_trust, mcf_act };
static void* g_mcf_obj = g_mcf_vt;

/* ======================== MemoryManager ======================== */
typedef struct { void* vt1; void* vt2; void* vt3; void* vt4; } MemMgrObj;
static MemMgrObj g_mm;
static HRESULT __stdcall mm_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_IMemoryManagerStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_mm.vt1; return S_OK;
    }
    if (guid_eq(r, &IID_IMemoryManagerStatics2)) { *pp = &g_mm.vt2; return S_OK; }
    if (guid_eq(r, &IID_IMemoryManagerStatics3)) { *pp = &g_mm.vt3; return S_OK; }
    if (guid_eq(r, &IID_IMemoryManagerStatics4)) { *pp = &g_mm.vt4; return S_OK; }
    log_guid("[uwp_compat] MemoryManager unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall mm_usage(void* T, u64* v) { if (v) *v = 256ULL * 1024ULL * 1024ULL; return S_OK; }
static HRESULT __stdcall mm_limit(void* T, u64* v) {
    MEMORYSTATUSEX ms = {sizeof(ms)};
    GlobalMemoryStatusEx(&ms);
    if (v) *v = ms.ullTotalPhys ? (ms.ullTotalPhys / 2) : (4ULL * 1024 * 1024 * 1024);
    return S_OK;
}
static HRESULT __stdcall mm_level(void* T, i32* v) { if (v) *v = 0 /*Low*/; return S_OK; }
static HRESULT __stdcall mm_tryset(void* T, u64 lim, u8* ok) { if (ok) *ok = 1; return S_OK; }
static void* g_mm1_vt[] = { mm_qi, static_addref, static_release, insp_get_iids, insp_get_rc_mem, insp_get_trust, mm_usage, mm_limit, mm_level, cw_add_noop, cw_rem_noop, cw_add_noop, cw_rem_noop, cw_add_noop, cw_rem_noop };
static void* g_mm2_vt[] = { mm_qi, static_addref, static_release, insp_get_iids, insp_get_rc_mem, insp_get_trust, cav_tbar, cav_tbar };
static void* g_mm3_vt[] = { mm_qi, static_addref, static_release, insp_get_iids, insp_get_rc_mem, insp_get_trust, mm_tryset };
static void* g_mm4_vt[] = { mm_qi, static_addref, static_release, insp_get_iids, insp_get_rc_mem, insp_get_trust, mm_limit };
static MemMgrObj g_mm = { g_mm1_vt, g_mm2_vt, g_mm3_vt, g_mm4_vt };

/* ======================== ThreadPoolTimer ======================== */
typedef struct {
    void* lpVtbl;
    volatile i32 cancelled;
    int periodic;
    i64 period_100ns;
    void* handler;
    void* destroyed;
} TimerObj;
static HRESULT __stdcall tp_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IThreadPoolTimer) || guid_eq(r, &IID_IAgileObject)) {
        *pp = T; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall tp_get_span(void* T, i64* v) { TimerObj* o = (TimerObj*)T; if (v) *v = o->period_100ns; return S_OK; }
static HRESULT __stdcall tp_cancel(void* T) { TimerObj* o = (TimerObj*)T; o->cancelled = 1; return S_OK; }
static void* g_tp_obj_vt[] = { tp_qi, static_addref, static_release, insp_get_iids, insp_get_rc_tp, insp_get_trust, tp_get_span, tp_get_span, tp_cancel };
static u32 __stdcall timer_thread_proc(void* arg) {
    TimerObj* t = (TimerObj*)arg;
    typedef HRESULT (__stdcall *ElFn)(void*, void*);
    typedef HRESULT (__stdcall *DsFn)(void*, void*);
    u32 ms = (t->period_100ns > 0) ? (u32)(t->period_100ns / 10000LL) : 1;
    if (ms == 0) ms = 1;
    do {
        Sleep(ms);
        if (t->cancelled) break;
        if (t->handler) {
            void*** vt = (void***)t->handler;
            ((ElFn)(*vt)[3])(t->handler, t);
        }
    } while (t->periodic && !t->cancelled);
    if (t->destroyed) {
        void*** vt = (void***)t->destroyed;
        ((DsFn)(*vt)[3])(t->destroyed, t);
    }
    return 0;
}
static HRESULT make_timer(void* handler, i64 span, void* destroyed, int periodic, void** out) {
    TimerObj* t = (TimerObj*)HeapAlloc(GetProcessHeap(), 8, sizeof(TimerObj));
    t->lpVtbl = g_tp_obj_vt; t->cancelled = 0; t->periodic = periodic; t->period_100ns = span;
    t->handler = handler; t->destroyed = destroyed;
    if (handler) ((u32 (__stdcall *)(void*))(*(void***)handler)[1])(handler);
    if (destroyed) ((u32 (__stdcall *)(void*))(*(void***)destroyed)[1])(destroyed);
    CreateThread(0, 0, timer_thread_proc, t, 0, 0);
    if (out) *out = t;
    return S_OK;
}
static HRESULT __stdcall tps_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_IThreadPoolTimerStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = T; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall tps_per(void* T, void* h, i64 p, void** out) { return make_timer(h, p, 0, 1, out); }
static HRESULT __stdcall tps_one(void* T, void* h, i64 d, void** out) { return make_timer(h, d, 0, 0, out); }
static HRESULT __stdcall tps_perc(void* T, void* h, i64 p, void* ds, void** out) { return make_timer(h, p, ds, 1, out); }
static HRESULT __stdcall tps_onec(void* T, void* h, i64 d, void* ds, void** out) { return make_timer(h, d, ds, 0, out); }
static void* g_tps_vt[] = { tps_qi, static_addref, static_release, insp_get_iids, insp_get_rc_tp, insp_get_trust, tps_per, tps_one, tps_perc, tps_onec };
static void* g_tps_obj = g_tps_vt;

/* ======================== LoggingChannel / LoggingFields / Clipboard / StandardDataFormats ======================== */
static void* g_noop_log_obj;
static HRESULT __stdcall logch_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IAgileObject) ||
        guid_eq(r, &IID_ILoggingChannel) || guid_eq(r, &IID_ILoggingFields) || guid_eq(r, &IID_IClosable)) {
        *pp = &g_noop_log_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall log_ret_ok(void* T) { return S_OK; }
static void* g_log_noop_vt[132] = { logch_qi, static_addref, static_release, insp_get_iids, insp_get_rc_coreapp, insp_get_trust };
static void* g_noop_log_obj = g_log_noop_vt;
static void* g_logf_obj;
static HRESULT __stdcall logf_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_ILoggingChannelFactory) || guid_eq(r, &IID_ILoggingChannelFactory2) || guid_eq(r, &IID_IAgileObject)) {
        for (int i = 6; i < 132; i++) g_log_noop_vt[i] = log_ret_ok;
        *pp = &g_logf_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall logf_create(void* T, void* a, void** out) { for (int i = 6; i < 132; i++) g_log_noop_vt[i] = log_ret_ok; if (out) *out = &g_noop_log_obj; return S_OK; }
static HRESULT __stdcall logf_create2(void* T, void* a, void* b, void** out) { return logf_create(T, a, out); }
static void* g_logf_vt[] = { logf_qi, static_addref, static_release, insp_get_iids, insp_get_rc_coreapp, insp_get_trust, logf_create, logf_create2 };
static void* g_logf_obj = g_logf_vt;

static void* g_clip_obj;
static HRESULT __stdcall clip_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_IClipboardStatics) || guid_eq(r, &IID_IStdDataFormatsStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_clip_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall clip_get(void* T, void** out) { if (out) *out = 0; return E_FAIL; }
static HRESULT __stdcall clip_set(void* T, void* p) { return S_OK; }
static void* g_clip_vt[] = { clip_qi, static_addref, static_release, insp_get_iids, insp_get_rc_coreapp, insp_get_trust, clip_get, clip_set, cw_noop, cw_noop, cw_add_noop, cw_rem_noop };
static void* g_clip_obj = g_clip_vt;

/* ======================== StorageFolder, Package, ApplicationData ======================== */
static HRESULT __stdcall insp_get_rc_pkg(void* T, void** s) { return mk_hstr(L"Windows.ApplicationModel.Package", s); }
static HRESULT __stdcall insp_get_rc_appdata(void* T, void** s) { return mk_hstr(L"Windows.Storage.ApplicationData", s); }
static HRESULT __stdcall insp_get_rc_folder(void* T, void** s) { return mk_hstr(L"Windows.Storage.StorageFolder", s); }

static void w_append(u16* dst, const u16* src, u32 cap) {
    u32 i = 0; while (i < cap - 1 && dst[i]) i++;
    u32 j = 0; while (i < cap - 1 && src[j]) dst[i++] = src[j++];
    dst[i] = 0;
}
static void ensure_dirs(const u16* path) {
    u16 buf[512]; u32 i = 0;
    while (path[i] && i < 510) {
        buf[i] = path[i];
        if ((path[i] == L'\\' || path[i] == L'/') && i > 2) {
            buf[i] = 0; CreateDirectoryW(buf, 0); buf[i] = L'\\';
        }
        i++;
    }
    buf[i] = 0;
    CreateDirectoryW(buf, 0);
}

typedef struct {
    void* vt_item;
    void* vt_folder;
    u16 path[512];
} FolderObj;

static FolderObj g_fld_install, g_fld_local, g_fld_roaming, g_fld_temp, g_fld_cache, g_fld_shared;
static int g_dirs_init = 0;
static void init_uwp_dirs(void) {
    if (g_dirs_init) return;
    g_dirs_init = 1;
    GetModuleFileNameW(0, g_fld_install.path, 512);
    u32 n = wstr_len(g_fld_install.path);
    while (n > 0 && g_fld_install.path[n - 1] != L'\\' && g_fld_install.path[n - 1] != L'/') n--;
    if (n > 0 && (g_fld_install.path[n - 1] == L'\\' || g_fld_install.path[n - 1] == L'/')) n--;
    g_fld_install.path[n] = 0;

    u16 base[512] = {0};
    if (!GetEnvironmentVariableW(L"MC_UWP_DATA_DIR", base, 480)) {
        if (!GetEnvironmentVariableW(L"LOCALAPPDATA", base, 420)) {
            w_append(base, L"C:\\users\\steamuser\\AppData\\Local", 480);
        }
        w_append(base, L"\\Packages\\Microsoft.MinecraftUWP_8wekyb3d8bbwe", 480);
    }
    ensure_dirs(base);

    struct { FolderObj* f; const u16* sub; } subs[] = {
        { &g_fld_local, L"\\LocalState" },
        { &g_fld_roaming, L"\\RoamingState" },
        { &g_fld_temp, L"\\TempState" },
        { &g_fld_cache, L"\\LocalCache" },
        { &g_fld_shared, L"\\SharedLocal" },
    };
    for (int i = 0; i < 5; i++) {
        subs[i].f->path[0] = 0;
        w_append(subs[i].f->path, base, 512);
        w_append(subs[i].f->path, subs[i].sub, 512);
        ensure_dirs(subs[i].f->path);
    }
    log_wstr("[uwp_compat] Package InstalledLocation=", g_fld_install.path);
    log_wstr("[uwp_compat] ApplicationData LocalFolder=", g_fld_local.path);
}

static FolderObj* fld_from_vt(void* T, int off) { return (FolderObj*)((u8*)T - off * sizeof(void*)); }
static HRESULT __stdcall fld_qi_0(void* T, const GUID* r, void** pp) {
    FolderObj* f = fld_from_vt(T, 0);
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IStorageItem) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &f->vt_item; return S_OK;
    }
    if (guid_eq(r, &IID_IStorageFolder)) { *pp = &f->vt_folder; return S_OK; }
    log_guid("[uwp_compat] StorageFolder unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall fld_qi_1(void* T, const GUID* r, void** pp) { return fld_qi_0((u8*)T - sizeof(void*), r, pp); }
static HRESULT __stdcall fld_get_name(void* T, void** out) {
    FolderObj* f = fld_from_vt(T, 0);
    const u16* p = f->path; const u16* last = p;
    while (*p) { if (*p == L'\\' || *p == L'/') last = p + 1; p++; }
    return mk_hstr(last, out);
}
static HRESULT __stdcall fld_get_path(void* T, void** out) {
    FolderObj* f = fld_from_vt(T, 0);
    log_wstr("[uwp_compat] StorageItem::get_Path -> ", f->path);
    return mk_hstr(f->path, out);
}
static HRESULT __stdcall fld_attrs(void* T, u32* a) { if (a) *a = 0x10 /*FILE_ATTRIBUTE_DIRECTORY*/; return S_OK; }
static HRESULT __stdcall fld_date(void* T, i64* d) { if (d) *d = 0; return S_OK; }
static HRESULT __stdcall fld_istype(void* T, i32 ty, u8* b) { if (b) *b = (ty == 2) ? 1 : 0; return S_OK; }
static HRESULT __stdcall fld_fail_op(void* T, void* a, void** op) { if (op) *op = 0; return E_FAIL; }
static HRESULT __stdcall fld_fail_op2(void* T, void* a, i32 b, void** op) { if (op) *op = 0; return E_FAIL; }
static HRESULT __stdcall fld_fail_op0(void* T, void** op) { if (op) *op = 0; return E_FAIL; }

static void* g_fld_item_vt[] = {
    fld_qi_0, static_addref, static_release, insp_get_iids, insp_get_rc_folder, insp_get_trust,
    fld_fail_op0, fld_fail_op2, fld_fail_op0, fld_fail_op, fld_fail_op0,
    fld_get_name, fld_get_path, fld_attrs, fld_date, fld_istype
};
static void* g_fld_folder_vt[] = {
    fld_qi_1, static_addref, static_release, insp_get_iids, insp_get_rc_folder, insp_get_trust,
    fld_fail_op, fld_fail_op2, fld_fail_op, fld_fail_op2, fld_fail_op, fld_fail_op, fld_fail_op,
    fld_fail_op0, fld_fail_op0, fld_fail_op0
};
static void* get_fld_iface(FolderObj* f) {
    init_uwp_dirs();
    f->vt_item = g_fld_item_vt;
    f->vt_folder = g_fld_folder_vt;
    return &f->vt_folder;
}

/* PackageId & Package */
typedef struct { void* vt_1; } PkgIdObj;
static PkgIdObj g_pkgid;
static HRESULT __stdcall pkgid_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IPackageId) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_pkgid.vt_1; return S_OK;
    }
    log_guid("[uwp_compat] PackageId unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall pid_name(void* T, void** s)   { return mk_hstr(L"Microsoft.MinecraftUWP", s); }
static HRESULT __stdcall pid_ver(void* T, u16* v)      { if (v) { v[0]=1; v[1]=16; v[2]=2; v[3]=0; } return S_OK; }
static HRESULT __stdcall pid_arch(void* T, i32* a)     { if (a) *a = 9 /*X64*/; return S_OK; }
static HRESULT __stdcall pid_res(void* T, void** s)    { return mk_hstr(L"", s); }
static HRESULT __stdcall pid_pub(void* T, void** s)    { return mk_hstr(L"CN=Microsoft Corporation, O=Microsoft Corporation, L=Redmond, S=Washington, C=US", s); }
static HRESULT __stdcall pid_pubid(void* T, void** s)  { return mk_hstr(L"8wekyb3d8bbwe", s); }
static HRESULT __stdcall pid_full(void* T, void** s)   { return mk_hstr(L"Microsoft.MinecraftUWP_1.16.2.0_x64__8wekyb3d8bbwe", s); }
static HRESULT __stdcall pid_fam(void* T, void** s)    { return mk_hstr(L"Microsoft.MinecraftUWP_8wekyb3d8bbwe", s); }
static void* g_pkgid_vt[] = { pkgid_qi, static_addref, static_release, insp_get_iids, insp_get_rc_pkg, insp_get_trust, pid_name, pid_ver, pid_arch, pid_res, pid_pub, pid_pubid, pid_full, pid_fam };
static PkgIdObj g_pkgid = { g_pkgid_vt };

typedef struct { void* vt_1; void* vt_2; } PkgObj;
static PkgObj g_pkg;
static HRESULT __stdcall pkg_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IPackage) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_pkg.vt_1; return S_OK;
    }
    if (guid_eq(r, &IID_IPackage2)) { *pp = &g_pkg.vt_2; return S_OK; }
    log_guid("[uwp_compat] Package unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall pkg_id(void* T, void** out)  { if (out) *out = &g_pkgid.vt_1; return S_OK; }
static HRESULT __stdcall pkg_loc(void* T, void** out) { if (out) *out = get_fld_iface(&g_fld_install); return S_OK; }
static HRESULT __stdcall pkg_deps(void* T, void** out){ if (out) *out = &g_empty_pnp_vec_obj; return S_OK; }
static HRESULT __stdcall pkg_disp(void* T, void** s)  { return mk_hstr(L"Minecraft", s); }
static HRESULT __stdcall pkg_pdisp(void* T, void** s) { return mk_hstr(L"Mojang", s); }
static void* g_pkg1_vt[] = { pkg_qi, static_addref, static_release, insp_get_iids, insp_get_rc_pkg, insp_get_trust, pkg_id, pkg_loc, av_false, pkg_deps };
static void* g_pkg2_vt[] = { pkg_qi, static_addref, static_release, insp_get_iids, insp_get_rc_pkg, insp_get_trust, pkg_disp, pkg_pdisp, pkg_disp, cav_tbar, av_false, av_false, av_false };
static PkgObj g_pkg = { g_pkg1_vt, g_pkg2_vt };
static void* g_pkg_stat_obj;
static HRESULT __stdcall pkgs_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_IPackageStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_pkg_stat_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall pkgs_curr(void* T, void** out) { if (out) *out = &g_pkg.vt_1; return S_OK; }
static void* g_pkgs_vt[] = { pkgs_qi, static_addref, static_release, insp_get_iids, insp_get_rc_pkg, insp_get_trust, pkgs_curr };
static void* g_pkg_stat_obj = g_pkgs_vt;

/* ApplicationDataContainer & ApplicationData */
static void* g_adc_local_obj;
static HRESULT __stdcall adc_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IAppDataContainer) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_adc_local_obj; return S_OK;
    }
    log_guid("[uwp_compat] AppDataContainer unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall adc_name(void* T, void** s) { return mk_hstr(L"", s); }
static HRESULT __stdcall adc_loc(void* T, i32* v)  { if (v) *v = 0; return S_OK; }
static HRESULT __stdcall adc_vals(void* T, void** v) { return cw_get_props(T, v); }
static HRESULT __stdcall adc_conts(void* T, void** v){ if (v) *v = &g_empty_map_view_obj; return S_OK; }
static HRESULT __stdcall adc_create(void* T, void* n, i32 d, void** out) { if (out) *out = &g_adc_local_obj; return S_OK; }
static HRESULT __stdcall adc_del(void* T, void* n) { return S_OK; }
static void* g_adc_vt[] = { adc_qi, static_addref, static_release, insp_get_iids, insp_get_rc_appdata, insp_get_trust, adc_name, adc_loc, adc_vals, adc_conts, adc_create, adc_del };
static void* g_adc_local_obj = g_adc_vt;

typedef struct { void* vt_1; void* vt_2; void* vt_3; } AppDataObj;
static AppDataObj g_ad;
static HRESULT __stdcall ad_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IAppData) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_ad.vt_1; return S_OK;
    }
    if (guid_eq(r, &IID_IAppData2)) { *pp = &g_ad.vt_2; return S_OK; }
    if (guid_eq(r, &IID_IAppData3)) { *pp = &g_ad.vt_3; return S_OK; }
    log_guid("[uwp_compat] AppData unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall ad_ver(void* T, u32* v)    { if (v) *v = 0; return S_OK; }
static HRESULT __stdcall ad_setv(void* T, u32 v, void* h, void** op) { if (op) *op = &g_completed_action_obj; return S_OK; }
static HRESULT __stdcall ad_clall(void* T, void** op) { if (op) *op = &g_completed_action_obj; return S_OK; }
static HRESULT __stdcall ad_cl(void* T, i32 loc, void** op) { if (op) *op = &g_completed_action_obj; return S_OK; }
static HRESULT __stdcall ad_settings(void* T, void** out) { if (out) *out = &g_adc_local_obj; return S_OK; }
static HRESULT __stdcall ad_f_local(void* T, void** out)  { if (out) *out = get_fld_iface(&g_fld_local); return S_OK; }
static HRESULT __stdcall ad_f_roam(void* T, void** out)   { if (out) *out = get_fld_iface(&g_fld_roaming); return S_OK; }
static HRESULT __stdcall ad_f_temp(void* T, void** out)   { if (out) *out = get_fld_iface(&g_fld_temp); return S_OK; }
static HRESULT __stdcall ad_f_cache(void* T, void** out)  { if (out) *out = get_fld_iface(&g_fld_cache); return S_OK; }
static HRESULT __stdcall ad_f_shared(void* T, void** out) { if (out) *out = get_fld_iface(&g_fld_shared); return S_OK; }
static HRESULT __stdcall ad_f_pub(void* T, void* nm, void** out) { if (out) *out = get_fld_iface(&g_fld_shared); return S_OK; }
static HRESULT __stdcall ad_quota(void* T, u64* q) { if (q) *q = 100ULL * 1024 * 1024; return S_OK; }
static void* g_ad1_vt[] = { ad_qi, static_addref, static_release, insp_get_iids, insp_get_rc_appdata, insp_get_trust, ad_ver, ad_setv, ad_clall, ad_cl, ad_settings, ad_settings, ad_f_local, ad_f_roam, ad_f_temp, cw_add_noop, cw_rem_noop, cw_noop, ad_quota };
static void* g_ad2_vt[] = { ad_qi, static_addref, static_release, insp_get_iids, insp_get_rc_appdata, insp_get_trust, ad_f_cache };
static void* g_ad3_vt[] = { ad_qi, static_addref, static_release, insp_get_iids, insp_get_rc_appdata, insp_get_trust, ad_f_pub, fld_fail_op, ad_f_shared };
static AppDataObj g_ad = { g_ad1_vt, g_ad2_vt, g_ad3_vt };
static void* g_ad_stat_obj;
static HRESULT __stdcall ads_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_IAppDataStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_ad_stat_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall ads_curr(void* T, void** out) { if (out) *out = &g_ad.vt_1; return S_OK; }
static void* g_ads_vt[] = { ads_qi, static_addref, static_release, insp_get_iids, insp_get_rc_appdata, insp_get_trust, ads_curr };
static void* g_ad_stat_obj = g_ads_vt;

/* ======================== HardwareIdentification & NetworkInformation ======================== */
static HRESULT __stdcall insp_get_rc_hwid(void* T, void** s) { return mk_hstr(L"Windows.System.Profile.HardwareIdentification", s); }
static HRESULT __stdcall insp_get_rc_net(void* T, void** s)  { return mk_hstr(L"Windows.Networking.Connectivity.NetworkInformation", s); }

static u8 g_hw_bytes[16] = { 0x01,0x00,0x04,0x00,0x55,0x4E,0x49,0x46,0x49,0x45,0x44,0x01,0x02,0x03,0x04,0x05 };
static u32 g_hw_len = 16;
typedef struct { void* vt_buf; void* vt_ba; } BufObj;
static BufObj g_hw_buf;
static HRESULT __stdcall hwbuf_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IBuffer) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_hw_buf.vt_buf; return S_OK;
    }
    if (guid_eq(r, &IID_IBufferByteAccess)) { *pp = &g_hw_buf.vt_ba; return S_OK; }
    log_guid("[uwp_compat] HWBuffer unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall buf_cap(void* T, u32* v) { if (v) *v = 16; return S_OK; }
static HRESULT __stdcall buf_len(void* T, u32* v) { if (v) *v = g_hw_len; return S_OK; }
static HRESULT __stdcall buf_put_len(void* T, u32 v) { g_hw_len = v <= 16 ? v : 16; return S_OK; }
static HRESULT __stdcall buf_ptr(void* T, u8** p) { if (p) *p = g_hw_bytes; return S_OK; }
static void* g_hwbuf_vt[] = { hwbuf_qi, static_addref, static_release, insp_get_iids, insp_get_rc_hwid, insp_get_trust, buf_cap, buf_len, buf_put_len };
static void* g_hwba_vt[]  = { hwbuf_qi, static_addref, static_release, buf_ptr };
static BufObj g_hw_buf = { g_hwbuf_vt, g_hwba_vt };

static void* g_hwtok_obj;
static HRESULT __stdcall hwtok_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IHardwareToken) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_hwtok_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall hwtok_buf(void* T, void** out) { if (out) *out = &g_hw_buf.vt_buf; return S_OK; }
static void* g_hwtok_vt[] = { hwtok_qi, static_addref, static_release, insp_get_iids, insp_get_rc_hwid, insp_get_trust, hwtok_buf, hwtok_buf, hwtok_buf };
static void* g_hwtok_obj = g_hwtok_vt;

static void* g_hwid_stat_obj;
static HRESULT __stdcall hwids_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_IHardwareIdStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_hwid_stat_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall hwids_tok(void* T, void* nonce, void** out) { if (out) *out = &g_hwtok_obj; return S_OK; }
static void* g_hwids_vt[] = { hwids_qi, static_addref, static_release, insp_get_iids, insp_get_rc_hwid, insp_get_trust, hwids_tok };
static void* g_hwid_stat_obj = g_hwids_vt;

/* NetworkInformation */
typedef struct { void* vt_1; void* vt_2; } ConnCostObj;
static ConnCostObj g_ccost;
static HRESULT __stdcall cc_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IConnectionCost) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_ccost.vt_1; return S_OK;
    }
    if (guid_eq(r, &IID_IConnectionCost2)) { *pp = &g_ccost.vt_2; return S_OK; }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall cc_type(void* T, i32* v) { if (v) *v = 1 /*Unrestricted*/; return S_OK; }
static void* g_cc1_vt[] = { cc_qi, static_addref, static_release, insp_get_iids, insp_get_rc_net, insp_get_trust, cc_type, av_false, av_false, av_false };
static void* g_cc2_vt[] = { cc_qi, static_addref, static_release, insp_get_iids, insp_get_rc_net, insp_get_trust, av_false };
static ConnCostObj g_ccost = { g_cc1_vt, g_cc2_vt };

typedef struct { void* vt_1; void* vt_2; } ConnProfObj;
static ConnProfObj g_cprof;
static HRESULT __stdcall cp_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IConnectionProfile) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_cprof.vt_1; return S_OK;
    }
    if (guid_eq(r, &IID_IConnectionProfile2)) { *pp = &g_cprof.vt_2; return S_OK; }
    log_guid("[uwp_compat] ConnProfile unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall cp_name(void* T, void** s) { return mk_hstr(L"Ethernet", s); }
static HRESULT __stdcall cp_level(void* T, i32* v) { if (v) *v = 3 /*InternetAccess*/; return S_OK; }
static HRESULT __stdcall cp_names(void* T, void** v){ if (v) *v = &g_empty_pnp_vec_obj; return S_OK; }
static HRESULT __stdcall cp_cost(void* T, void** v) { if (v) *v = &g_ccost.vt_1; return S_OK; }
static void* g_cp1_vt[] = { cp_qi, static_addref, static_release, insp_get_iids, insp_get_rc_net, insp_get_trust, cp_name, cp_level, cp_names, cp_cost, cav_tbar, cav_tbar, cav_tbar, cav_tbar, cav_tbar };
static void* g_cp2_vt[] = { cp_qi, static_addref, static_release, insp_get_iids, insp_get_rc_net, insp_get_trust, av_false, av_false, cav_tbar, cav_tbar, cav_tbar, cav_tbar, cw_get_i32_0, cav_tbar, cav_tbar };
static ConnProfObj g_cprof = { g_cp1_vt, g_cp2_vt };

static void* g_net_stat_obj;
static HRESULT __stdcall net_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_INetInfoStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_net_stat_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall net_profs(void* T, void** v) { if (v) *v = &g_empty_pnp_vec_obj; return S_OK; }
static HRESULT __stdcall net_inet(void* T, void** v)  { if (v) *v = &g_cprof.vt_1; return S_OK; }
static HRESULT __stdcall net_fail(void* T, void* a, void* b, void** c) { if (c) *c = 0; return E_FAIL; }
static void* g_net_vt[] = { net_qi, static_addref, static_release, insp_get_iids, insp_get_rc_net, insp_get_trust, net_profs, net_inet, net_profs, net_profs, net_fail, net_profs, cw_add_noop, cw_rem_noop };
static void* g_net_stat_obj = g_net_vt;

/* ======================== DataReader & Heap Buffer ======================== */
typedef struct {
    void* vt_buf;
    void* vt_ba;
    u32 cap;
    u32 len;
    u8* data;
} HeapBufObj;
static HRESULT __stdcall hbuf_qi(void* T, const GUID* r, void** pp) {
    HeapBufObj* b = (HeapBufObj*)T;
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IBuffer) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &b->vt_buf; return S_OK;
    }
    if (guid_eq(r, &IID_IBufferByteAccess)) { *pp = &b->vt_ba; return S_OK; }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall hbuf_qi1(void* T, const GUID* r, void** pp) { return hbuf_qi((u8*)T - sizeof(void*), r, pp); }
static HRESULT __stdcall hbuf_cap(void* T, u32* v) { HeapBufObj* b=(HeapBufObj*)T; if(v)*v=b->cap; return S_OK; }
static HRESULT __stdcall hbuf_len(void* T, u32* v) { HeapBufObj* b=(HeapBufObj*)T; if(v)*v=b->len; return S_OK; }
static HRESULT __stdcall hbuf_plen(void* T, u32 v) { HeapBufObj* b=(HeapBufObj*)T; b->len=(v<=b->cap)?v:b->cap; return S_OK; }
static HRESULT __stdcall hbuf_ptr(void* T, u8** p) { HeapBufObj* b=(HeapBufObj*)((u8*)T - sizeof(void*)); if(p)*p=b->data; return S_OK; }
static void* g_hbuf_vt[] = { hbuf_qi, static_addref, static_release, insp_get_iids, insp_get_rc_hwid, insp_get_trust, hbuf_cap, hbuf_len, hbuf_plen };
static void* g_hba_vt[]  = { hbuf_qi1, static_addref, static_release, hbuf_ptr };
static void* make_heap_buf(const u8* src, u32 len) {
    HeapBufObj* b = (HeapBufObj*)HeapAlloc(GetProcessHeap(), 8, sizeof(HeapBufObj));
    b->vt_buf = g_hbuf_vt; b->vt_ba = g_hba_vt;
    b->cap = len ? len : 1; b->len = len;
    b->data = (u8*)HeapAlloc(GetProcessHeap(), 8, b->cap);
    if (src && len) memcpy(b->data, src, len);
    return &b->vt_buf;
}

typedef struct {
    void* lpVtbl;
    u8* data;
    u32 len;
    u32 pos;
    u32 bo;
    u32 enc;
    u32 opts;
} DataReaderObj;
static HRESULT __stdcall dr_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IDataReader) || guid_eq(r, &IID_IClosable) || guid_eq(r, &IID_IAgileObject)) {
        *pp = T; return S_OK;
    }
    log_guid("[uwp_compat] DataReader unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall dr_uncons(void* T, u32* v) { DataReaderObj* d=(DataReaderObj*)T; if(v)*v = (d->len > d->pos)?(d->len-d->pos):0; return S_OK; }
static HRESULT __stdcall dr_get_enc(void* T, u32* v) { if(v)*v=((DataReaderObj*)T)->enc; return S_OK; }
static HRESULT __stdcall dr_put_enc(void* T, u32 v)  { ((DataReaderObj*)T)->enc=v; return S_OK; }
static HRESULT __stdcall dr_get_bo(void* T, u32* v)  { if(v)*v=((DataReaderObj*)T)->bo; return S_OK; }
static HRESULT __stdcall dr_put_bo(void* T, u32 v)   { ((DataReaderObj*)T)->bo=v; return S_OK; }
static HRESULT __stdcall dr_get_opt(void* T, u32* v) { if(v)*v=((DataReaderObj*)T)->opts; return S_OK; }
static HRESULT __stdcall dr_put_opt(void* T, u32 v)  { ((DataReaderObj*)T)->opts=v; return S_OK; }
static HRESULT __stdcall dr_rbyte(void* T, u8* v) {
    DataReaderObj* d=(DataReaderObj*)T;
    if (d->pos >= d->len) return E_BOUNDS;
    if (v) *v = d->data[d->pos++];
    return S_OK;
}
static HRESULT __stdcall dr_rbytes(void* T, u32 cnt, u8* val) {
    DataReaderObj* d=(DataReaderObj*)T;
    if (d->pos + cnt > d->len) return E_BOUNDS;
    if (val && cnt) memcpy(val, d->data + d->pos, cnt);
    d->pos += cnt;
    return S_OK;
}
static HRESULT __stdcall dr_rbuf(void* T, u32 cnt, void** out) {
    DataReaderObj* d=(DataReaderObj*)T;
    if (d->pos + cnt > d->len) return E_BOUNDS;
    if (out) *out = make_heap_buf(d->data + d->pos, cnt);
    d->pos += cnt;
    return S_OK;
}
static HRESULT __stdcall dr_rbool(void* T, u8* v) { return dr_rbyte(T, v); }
static HRESULT __stdcall dr_rguid(void* T, GUID* g) { return dr_rbytes(T, 16, (u8*)g); }
static HRESULT __stdcall dr_ri16(void* T, u16* v) { return dr_rbytes(T, 2, (u8*)v); }
static HRESULT __stdcall dr_ri32(void* T, u32* v) { return dr_rbytes(T, 4, (u8*)v); }
static HRESULT __stdcall dr_ri64(void* T, u64* v) { return dr_rbytes(T, 8, (u8*)v); }
static HRESULT __stdcall dr_rstr(void* T, u32 c, void** s) { return mk_hstr(L"", s); }
static HRESULT __stdcall dr_load(void* T, u32 c, void** op) { if(op)*op=0; return E_FAIL; }
static HRESULT __stdcall dr_detb(void* T, void** out) { DataReaderObj* d=(DataReaderObj*)T; if(out)*out=make_heap_buf(d->data, d->len); return S_OK; }
static HRESULT __stdcall dr_dets(void* T, void** out) { if(out)*out=0; return S_OK; }
static void* g_dr_vt[] = {
    dr_qi, static_addref, static_release, insp_get_iids, insp_get_rc_appdata, insp_get_trust,
    dr_uncons, dr_get_enc, dr_put_enc, dr_get_bo, dr_put_bo, dr_get_opt, dr_put_opt,
    dr_rbyte, dr_rbytes, dr_rbuf, dr_rbool, dr_rguid,
    dr_ri16, dr_ri32, dr_ri64, dr_ri16, dr_ri32, dr_ri64, dr_ri32, dr_ri64,
    dr_rstr, dr_ri64, dr_ri64, dr_load, dr_detb, dr_dets
};
static void* g_drs_obj;
static HRESULT __stdcall drs_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_IDataReaderStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_drs_obj; return S_OK;
    }
    log_guid("[uwp_compat] DataReaderStatics unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall drs_from_buf(void* T, void* buf, void** out) {
    if (!buf || !out) return E_POINTER;
    DataReaderObj* d = (DataReaderObj*)HeapAlloc(GetProcessHeap(), 8, sizeof(DataReaderObj));
    d->lpVtbl = g_dr_vt;
    void* ba = 0;
    if (((HRESULT (__stdcall *)(void*, const GUID*, void**))(*(void***)buf)[0])(buf, &IID_IBufferByteAccess, &ba) == S_OK && ba) {
        u8* ptr = 0; u32 len = 0;
        ((HRESULT (__stdcall *)(void*, u8**))(*(void***)ba)[3])(ba, &ptr);
        ((HRESULT (__stdcall *)(void*, u32*))(*(void***)buf)[7])(buf, &len);
        ((u32 (__stdcall *)(void*))(*(void***)ba)[2])(ba);
        d->data = ptr; d->len = len;
    }
    *out = d;
    return S_OK;
}
static void* g_drs_vt[] = { drs_qi, static_addref, static_release, insp_get_iids, insp_get_rc_appdata, insp_get_trust, drs_from_buf };
static void* g_drs_obj = g_drs_vt;

/* ======================== Cryptography (MacAlgorithmNames/Provider, CryptographicEngine, DataProtectionProvider) ======================== */
static void* g_mac_names_obj;
static HRESULT __stdcall mn_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_IMacAlgNamesStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_mac_names_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall mn_md5(void* T, void** s)    { return mk_hstr(L"HMAC_MD5", s); }
static HRESULT __stdcall mn_sha1(void* T, void** s)   { return mk_hstr(L"HMAC_SHA1", s); }
static HRESULT __stdcall mn_sha256(void* T, void** s) { return mk_hstr(L"HMAC_SHA256", s); }
static HRESULT __stdcall mn_sha384(void* T, void** s) { return mk_hstr(L"HMAC_SHA384", s); }
static HRESULT __stdcall mn_sha512(void* T, void** s) { return mk_hstr(L"HMAC_SHA512", s); }
static HRESULT __stdcall mn_aes(void* T, void** s)    { return mk_hstr(L"AES_CMAC", s); }
static void* g_mn_vt[] = { mn_qi, static_addref, static_release, insp_get_iids, insp_get_rc_hwid, insp_get_trust, mn_md5, mn_sha1, mn_sha256, mn_sha384, mn_sha512, mn_aes };
static void* g_mac_names_obj = g_mn_vt;

static void* g_ckey_obj;
static HRESULT __stdcall ck_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_ICryptoKey) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_ckey_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall ck_sz(void* T, u32* v) { if(v)*v=32; return S_OK; }
static HRESULT __stdcall ck_exp(void* T, void** out) { if(out)*out=make_heap_buf(g_hw_bytes, 16); return S_OK; }
static HRESULT __stdcall ck_exp2(void* T, i32 bt, void** out) { return ck_exp(T, out); }
static void* g_ck_vt[] = { ck_qi, static_addref, static_release, insp_get_iids, insp_get_rc_hwid, insp_get_trust, ck_sz, ck_exp, ck_exp2, ck_exp, ck_exp2 };
static void* g_ckey_obj = g_ck_vt;

static void* g_macp_obj;
static HRESULT __stdcall mp_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IMacAlgProv) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_macp_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall mp_len(void* T, u32* v) { if(v)*v=32; return S_OK; }
static HRESULT __stdcall mp_key(void* T, void* keymat, void** out) { if(out)*out=&g_ckey_obj; return S_OK; }
static void* g_mp_vt[] = { mp_qi, static_addref, static_release, insp_get_iids, insp_get_rc_hwid, insp_get_trust, mn_sha256, mp_len, mp_key };
static void* g_macp_obj = g_mp_vt;

static void* g_macp_stat_obj;
static HRESULT __stdcall mps_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_IMacAlgProvStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_macp_stat_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall mps_open(void* T, void* alg, void** out) { if(out)*out=&g_macp_obj; return S_OK; }
static void* g_mps_vt[] = { mps_qi, static_addref, static_release, insp_get_iids, insp_get_rc_hwid, insp_get_trust, mps_open };
static void* g_macp_stat_obj = g_mps_vt;

static void* g_ceng_obj;
static HRESULT __stdcall ce_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_ICryptoEngineStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_ceng_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static u8 g_sig_zero[32] = {0};
static HRESULT __stdcall ce_enc(void* T, void* k, void* d, void* iv, void** out) { if(out)*out=make_heap_buf(d?g_sig_zero:g_hw_bytes, 32); return S_OK; }
static HRESULT __stdcall ce_ea(void* T, void* k, void* d, void* n, void* ad, void** out) { if(out)*out=0; return E_FAIL; }
static HRESULT __stdcall ce_sign(void* T, void* k, void* d, void** out) { if(out)*out=make_heap_buf(g_sig_zero, 32); return S_OK; }
static HRESULT __stdcall ce_ver(void* T, void* k, void* d, void* s, u8* ok) { if(ok)*ok=0; return S_OK; }
static void* g_ce_vt[] = { ce_qi, static_addref, static_release, insp_get_iids, insp_get_rc_hwid, insp_get_trust, ce_enc, ce_enc, ce_ea, ce_ea, ce_sign, ce_ver, ce_sign };
static void* g_ceng_obj = g_ce_vt;

/* DataProtectionProvider -> identity passthrough in IAsyncOperation<IBuffer> */
typedef struct { void* lpVtbl; void* lpAsyncInfo; void* buf; } AsyncBufOp;
static HRESULT __stdcall ab_qi(void* T, const GUID* r, void** pp) {
    AsyncBufOp* a = (AsyncBufOp*)T;
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IAsyncOp_IBuffer) || guid_eq(r, &IID_IAgileObject)) {
        *pp = a; return S_OK;
    }
    if (guid_eq(r, &IID_IAsyncInfo)) { *pp = &a->lpAsyncInfo; return S_OK; }
    log_guid("[uwp_compat] AsyncBufOp unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall ab_put_comp(void* T, void* h) {
    if (h) { typedef HRESULT (__stdcall *Fn)(void*, void*, i32); void*** vt=(void***)h; ((Fn)(*vt)[3])(h, T, 1); }
    return S_OK;
}
static HRESULT __stdcall ab_get_res(void* T, void** out) { AsyncBufOp* a=(AsyncBufOp*)T; if(out)*out=a->buf; return S_OK; }
static void* g_ab_vt[] = { ab_qi, static_addref, static_release, insp_get_iids, insp_get_rc_hwid, insp_get_trust, ab_put_comp, async_pnp_get_comp, ab_get_res };

static void* g_dpp_obj;
static HRESULT __stdcall dpp_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IDataProtProv) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_dpp_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall dpp_op(void* T, void* data, void** out) {
    AsyncBufOp* a = (AsyncBufOp*)HeapAlloc(GetProcessHeap(), 8, sizeof(AsyncBufOp));
    a->lpVtbl = g_ab_vt; a->lpAsyncInfo = g_async_info_vt; a->buf = data;
    if (out) *out = a;
    return S_OK;
}
static void* g_dpp_vt[] = { dpp_qi, static_addref, static_release, insp_get_iids, insp_get_rc_hwid, insp_get_trust, dpp_op, dpp_op, net_fail, net_fail };
static void* g_dpp_obj = g_dpp_vt;
static void* g_dppf_obj;
static HRESULT __stdcall dppf_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_IDataProtProvFactory) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_dppf_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall dppf_act(void* T, void** out) { if(out)*out=&g_dpp_obj; return S_OK; }
static void* g_dppf_vt[] = { dppf_qi, static_addref, static_release, insp_get_iids, insp_get_rc_hwid, insp_get_trust, dppf_act };
static void* g_dppf_obj = g_dppf_vt;

/* CryptographicBuffer (implements full ICryptographicBufferStatics, overriding Wine's GenerateRandom stub) */
static HRESULT get_buf_bytes(void* buf, u8** ptr, u32* len) {
    if (!buf) return E_POINTER;
    void* ba = 0;
    HRESULT hr = ((HRESULT (__stdcall *)(void*, const GUID*, void**))(*(void***)buf)[0])(buf, &IID_IBufferByteAccess, &ba);
    if (hr != S_OK || !ba) return hr ? hr : E_NOINTERFACE;
    u8* p = 0; u32 l = 0;
    ((HRESULT (__stdcall *)(void*, u8**))(*(void***)ba)[3])(ba, &p);
    ((HRESULT (__stdcall *)(void*, u32*))(*(void***)buf)[7])(buf, &l);
    ((u32 (__stdcall *)(void*))(*(void***)ba)[2])(ba);
    if (ptr) *ptr = p;
    if (len) *len = l;
    return S_OK;
}
static void fill_random_bytes(u8* dst, u32 len) {
    if (!dst || !len) return;
    typedef long (__stdcall *BCryptFn)(void*, u8*, u32, u32);
    static BCryptFn fn = 0;
    static int tried = 0;
    if (!tried) {
        tried = 1;
        void* m = LoadLibraryA("bcrypt.dll");
        if (m) fn = (BCryptFn)GetProcAddress(m, "BCryptGenRandom");
    }
    if (fn && fn(0, dst, len, 2 /*BCRYPT_USE_SYSTEM_PREFERRED_RNG*/) == 0) return;
    u64 x = ((u64)GetTickCount() << 32) ^ (u64)(u64*)dst ^ 0x9E3779B97F4A7C15ULL;
    for (u32 i = 0; i < len; i++) {
        x ^= x >> 12; x ^= x << 25; x ^= x >> 27;
        dst[i] = (u8)((x * 0x2545F4914F6CDD1DULL) >> 56);
    }
}
static void* g_cbuf_obj;
static HRESULT __stdcall cbuf_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_ICryptoBufferStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_cbuf_obj; return S_OK;
    }
    log_guid("[uwp_compat] CryptoBuffer unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall cbuf_cmp(void* T, void* b1, void* b2, u8* eq) {
    u8 *p1=0, *p2=0; u32 l1=0, l2=0;
    if (!eq) return E_POINTER;
    *eq = 0;
    if (get_buf_bytes(b1, &p1, &l1) != S_OK || get_buf_bytes(b2, &p2, &l2) != S_OK) return S_OK;
    if (l1 != l2) return S_OK;
    for (u32 i = 0; i < l1; i++) if (p1[i] != p2[i]) return S_OK;
    *eq = 1; return S_OK;
}
static HRESULT __stdcall cbuf_gen_rand(void* T, u32 len, void** out) {
    if (!out) return E_POINTER;
    void* buf = make_heap_buf(0, len);
    u8* p = 0; u32 l = 0;
    if (get_buf_bytes(buf, &p, &l) == S_OK && p && len) fill_random_bytes(p, len);
    *out = buf;
    return S_OK;
}
static HRESULT __stdcall cbuf_gen_rand_num(void* T, u32* val) {
    if (!val) return E_POINTER;
    fill_random_bytes((u8*)val, 4);
    return S_OK;
}
static HRESULT __stdcall cbuf_from_bytes(void* T, u32 sz, u8* val, void** out) {
    if (!out) return E_POINTER;
    *out = make_heap_buf(val, sz);
    return S_OK;
}
static HRESULT __stdcall cbuf_to_bytes(void* T, void* buf, u32* sz, u8** val) {
    u8* p = 0; u32 l = 0;
    HRESULT hr = get_buf_bytes(buf, &p, &l);
    if (hr != S_OK) return hr;
    if (sz) *sz = l;
    if (val) {
        u8* dst = (u8*)CoTaskMemAlloc(l ? l : 1);
        if (l && p) memcpy(dst, p, l);
        *val = dst;
    }
    return S_OK;
}
static int hex_val(u16 c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}
static HRESULT __stdcall cbuf_dec_hex(void* T, void* hs, void** out) {
    u32 slen = 0; const u16* s = hs ? WindowsGetStringRawBuffer(hs, &slen) : L"";
    u32 blen = slen / 2;
    void* buf = make_heap_buf(0, blen);
    u8* p = 0; u32 l = 0;
    if (get_buf_bytes(buf, &p, &l) == S_OK && p) {
        for (u32 i = 0; i < blen; i++) {
            int hi = hex_val(s[i*2]), lo = hex_val(s[i*2+1]);
            p[i] = (u8)(((hi < 0 ? 0 : hi) << 4) | (lo < 0 ? 0 : lo));
        }
    }
    if (out) *out = buf;
    return S_OK;
}
static HRESULT __stdcall cbuf_enc_hex(void* T, void* buf, void** out) {
    static const char H[] = "0123456789abcdef";
    u8* p = 0; u32 l = 0;
    if (get_buf_bytes(buf, &p, &l) != S_OK) return mk_hstr(L"", out);
    u16* w = (u16*)HeapAlloc(GetProcessHeap(), 8, ((u64)l * 2 + 1) * 2);
    for (u32 i = 0; i < l; i++) { w[i*2] = H[(p[i]>>4)&0xF]; w[i*2+1] = H[p[i]&0xF]; }
    w[l*2] = 0;
    HRESULT hr = WindowsCreateString(w, l * 2, out);
    HeapFree(GetProcessHeap(), 0, w);
    return hr;
}
static int b64_val(u16 c) {
    if (c >= 'A' && c <= 'Z') return c - 'A';
    if (c >= 'a' && c <= 'z') return c - 'a' + 26;
    if (c >= '0' && c <= '9') return c - '0' + 52;
    if (c == '+') return 62;
    if (c == '/') return 63;
    return -1;
}
static HRESULT __stdcall cbuf_dec_b64(void* T, void* hs, void** out) {
    u32 slen = 0; const u16* s = hs ? WindowsGetStringRawBuffer(hs, &slen) : L"";
    u8* tmp = (u8*)HeapAlloc(GetProcessHeap(), 8, slen + 4);
    u32 n = 0; u32 acc = 0; int bits = 0;
    for (u32 i = 0; i < slen; i++) {
        if (s[i] == '=') break;
        int v = b64_val(s[i]);
        if (v < 0) continue;
        acc = (acc << 6) | (u32)v; bits += 6;
        if (bits >= 8) { bits -= 8; tmp[n++] = (u8)((acc >> bits) & 0xFF); }
    }
    if (out) *out = make_heap_buf(tmp, n);
    HeapFree(GetProcessHeap(), 0, tmp);
    return S_OK;
}
static HRESULT __stdcall cbuf_enc_b64(void* T, void* buf, void** out) {
    static const char B[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    u8* p = 0; u32 l = 0;
    if (get_buf_bytes(buf, &p, &l) != S_OK) return mk_hstr(L"", out);
    u32 cap = ((l + 2) / 3) * 4;
    u16* w = (u16*)HeapAlloc(GetProcessHeap(), 8, ((u64)cap + 1) * 2);
    u32 o = 0;
    for (u32 i = 0; i < l; i += 3) {
        u32 v = ((u32)p[i] << 16) | (i+1 < l ? ((u32)p[i+1] << 8) : 0) | (i+2 < l ? p[i+2] : 0);
        w[o++] = B[(v>>18)&63];
        w[o++] = B[(v>>12)&63];
        w[o++] = (i+1 < l) ? B[(v>>6)&63] : '=';
        w[o++] = (i+2 < l) ? B[v&63] : '=';
    }
    w[o] = 0;
    HRESULT hr = WindowsCreateString(w, o, out);
    HeapFree(GetProcessHeap(), 0, w);
    return hr;
}
static HRESULT __stdcall cbuf_str_to_bin(void* T, void* hs, i32 enc, void** out) {
    u32 slen = 0; const u16* s = hs ? WindowsGetStringRawBuffer(hs, &slen) : L"";
    u8* tmp = (u8*)HeapAlloc(GetProcessHeap(), 8, (u64)slen * 3 + 4);
    u32 n = 0;
    if (enc == 0 /*Utf8*/) {
        for (u32 i = 0; i < slen; i++) {
            u32 ch = s[i];
            if (ch < 0x80) tmp[n++] = (u8)ch;
            else if (ch < 0x800) { tmp[n++] = (u8)(0xC0 | (ch>>6)); tmp[n++] = (u8)(0x80 | (ch&0x3F)); }
            else { tmp[n++] = (u8)(0xE0 | (ch>>12)); tmp[n++] = (u8)(0x80 | ((ch>>6)&0x3F)); tmp[n++] = (u8)(0x80 | (ch&0x3F)); }
        }
    } else if (enc == 1 /*Utf16LE*/) {
        for (u32 i = 0; i < slen; i++) { tmp[n++] = (u8)(s[i] & 0xFF); tmp[n++] = (u8)(s[i] >> 8); }
    } else {
        for (u32 i = 0; i < slen; i++) { tmp[n++] = (u8)(s[i] >> 8); tmp[n++] = (u8)(s[i] & 0xFF); }
    }
    if (out) *out = make_heap_buf(tmp, n);
    HeapFree(GetProcessHeap(), 0, tmp);
    return S_OK;
}
static HRESULT __stdcall cbuf_bin_to_str(void* T, i32 enc, void* buf, void** out) {
    u8* p = 0; u32 l = 0;
    if (get_buf_bytes(buf, &p, &l) != S_OK) return mk_hstr(L"", out);
    u16* w = (u16*)HeapAlloc(GetProcessHeap(), 8, ((u64)l + 2) * 2);
    u32 o = 0;
    if (enc == 0) {
        for (u32 i = 0; i < l; i++) w[o++] = p[i] < 0x80 ? p[i] : '?';
    } else if (enc == 1) {
        for (u32 i = 0; i + 1 < l; i += 2) w[o++] = (u16)(p[i] | (p[i+1] << 8));
    } else {
        for (u32 i = 0; i + 1 < l; i += 2) w[o++] = (u16)((p[i] << 8) | p[i+1]);
    }
    w[o] = 0;
    HRESULT hr = WindowsCreateString(w, o, out);
    HeapFree(GetProcessHeap(), 0, w);
    return hr;
}
static void* g_cbuf_vt[] = {
    cbuf_qi, static_addref, static_release, insp_get_iids, insp_get_rc_hwid, insp_get_trust,
    cbuf_cmp, cbuf_gen_rand, cbuf_gen_rand_num, cbuf_from_bytes, cbuf_to_bytes,
    cbuf_dec_hex, cbuf_enc_hex, cbuf_dec_b64, cbuf_enc_b64, cbuf_str_to_bin, cbuf_bin_to_str
};
static void* g_cbuf_obj = g_cbuf_vt;

/* ======================== Windows.System.User & UserPicker ======================== */
static void* g_user_watcher_obj;
static HRESULT __stdcall uw_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IUserWatcher) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_user_watcher_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static void* g_uw_vt[] = {
    uw_qi, static_addref, static_release, insp_get_iids, insp_get_rc_coreapp, insp_get_trust,
    w_get_status, cw_noop, cw_noop,
    cw_add_noop, cw_rem_noop, cw_add_noop, cw_rem_noop, cw_add_noop, cw_rem_noop,
    cw_add_noop, cw_rem_noop, cw_add_noop, cw_rem_noop, cw_add_noop, cw_rem_noop, cw_add_noop, cw_rem_noop
};
static void* g_user_watcher_obj = g_uw_vt;

static void* g_usr_stat_obj;
static HRESULT __stdcall usrs_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_IUserStatics) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_usr_stat_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall usrs_watch(void* T, void** out) { if(out)*out=&g_user_watcher_obj; return S_OK; }
static HRESULT __stdcall usrs_find(void* T, void** out)  { if(out)*out=&g_empty_pnp_async; return S_OK; }
static HRESULT __stdcall usrs_find1(void* T, i32 a, void** out) { if(out)*out=&g_empty_pnp_async; return S_OK; }
static HRESULT __stdcall usrs_find2(void* T, i32 a, i32 b, void** out) { if(out)*out=&g_empty_pnp_async; return S_OK; }
static HRESULT __stdcall usrs_get(void* T, void* id, void** out) { if(out)*out=0; return E_FAIL; }
static void* g_usrs_vt[] = { usrs_qi, static_addref, static_release, insp_get_iids, insp_get_rc_coreapp, insp_get_trust, usrs_watch, usrs_find, usrs_find1, usrs_find2, usrs_get };
static void* g_usr_stat_obj = g_usrs_vt;

/* ======================== Honest Unlicensed Store CurrentApp ======================== */
static HRESULT __stdcall insp_get_rc_store(void* T, void** s) { return mk_hstr(L"Windows.ApplicationModel.Store.CurrentApp", s); }

static void* g_empty_lic_iter_obj;
static HRESULT __stdcall lic_iter_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_empty_lic_iter_obj; return S_OK;
    }
    log_guid("[uwp_compat] EmptyLicIter unknown QI: ", r);
    *pp = &g_empty_lic_iter_obj; return S_OK;
}
static HRESULT __stdcall lic_iter_cur(void* T, void** p) { if(p)*p=0; return E_BOUNDS; }
static HRESULT __stdcall lic_iter_hascur(void* T, u8* v) { if(v)*v=0; return S_OK; }
static HRESULT __stdcall lic_iter_movenext(void* T, u8* v) { if(v)*v=0; return S_OK; }
static HRESULT __stdcall lic_iter_getmany(void* T, u32 cap, void* out, u32* act) { if(act)*act=0; return S_OK; }
static void* g_empty_lic_iter_vt[] = {
    lic_iter_qi, static_addref, static_release, insp_get_iids, insp_get_rc_store, insp_get_trust,
    lic_iter_cur, lic_iter_hascur, lic_iter_movenext, lic_iter_getmany
};
static void* g_empty_lic_iter_obj = g_empty_lic_iter_vt;

typedef struct { void* vt_mv; void* vt_it; } EmptyLicMapObj;
static EmptyLicMapObj g_lic_mv;
static HRESULT __stdcall lmv_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IMapView_StrProdLic) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_lic_mv.vt_mv; return S_OK;
    }
    if (guid_eq(r, &IID_IIterable_StrProdLic)) { *pp = &g_lic_mv.vt_it; return S_OK; }
    log_guid("[uwp_compat] ProductLicenses MapView unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall lmv_first(void* T, void** it) { if(it)*it=&g_empty_lic_iter_obj; return S_OK; }
static void* g_lmv_vt[]  = { lmv_qi, static_addref, static_release, insp_get_iids, insp_get_rc_store, insp_get_trust, mv_lookup, mv_size, mv_haskey, mv_split };
static void* g_lmv_it[]  = { lmv_qi, static_addref, static_release, insp_get_iids, insp_get_rc_store, insp_get_trust, lmv_first };
static EmptyLicMapObj g_lic_mv = { g_lmv_vt, g_lmv_it };

static void* g_lic_info_obj;
static HRESULT __stdcall li_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_ILicenseInformation) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_lic_info_obj; return S_OK;
    }
    log_guid("[uwp_compat] LicenseInformation unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall li_prod_lic(void* T, void** mv) {
    log_raw("[uwp_compat] LicenseInformation::get_ProductLicenses -> empty\r\n");
    if (mv) *mv = &g_lic_mv.vt_mv;
    return S_OK;
}
static HRESULT __stdcall li_is_active(void* T, u8* v) {
    static int logged = 0;
    if (!logged) { logged = 1; log_raw("[uwp_compat] LicenseInformation::get_IsActive -> 0 (unlicensed)\r\n"); }
    if (v) *v = 0;
    return S_OK;
}
static HRESULT __stdcall li_is_trial(void* T, u8* v) {
    static int logged = 0;
    if (!logged) { logged = 1; log_raw("[uwp_compat] LicenseInformation::get_IsTrial -> 1 (trial/unlicensed)\r\n"); }
    if (v) *v = 1;
    return S_OK;
}
static HRESULT __stdcall li_exp_date(void* T, i64* dt) { if (dt) *dt = 0; return S_OK; }
static void* g_li_vt[] = {
    li_qi, static_addref, static_release, insp_get_iids, insp_get_rc_store, insp_get_trust,
    li_prod_lic, li_is_active, li_is_trial, li_exp_date, cw_add_noop, cw_rem_noop
};
static void* g_lic_info_obj = g_li_vt;

static void* g_current_app_obj;
static HRESULT __stdcall ca_store_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) || guid_eq(r, &IID_IActivationFactory) ||
        guid_eq(r, &IID_ICurrentApp) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_current_app_obj; return S_OK;
    }
    log_guid("[uwp_compat] CurrentApp unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall ca_store_lic(void* T, void** out) {
    static int logged = 0;
    if (!logged) { logged = 1; log_raw("[uwp_compat] CurrentApp::get_LicenseInformation -> trial/unlicensed\r\n"); }
    if (out) *out = &g_lic_info_obj;
    return S_OK;
}
static HRESULT __stdcall ca_store_link(void* T, void** out) {
    log_raw("[uwp_compat] CurrentApp::get_LinkUri -> E_FAIL\r\n");
    if (out) *out = 0;
    return E_FAIL;
}
static HRESULT __stdcall ca_store_appid(void* T, GUID* g) {
    if (g) memset(g, 0, sizeof(GUID));
    return S_OK;
}
static HRESULT __stdcall ca_store_req_app(void* T, u8 inc, void** op) {
    log_raw("[uwp_compat] CurrentApp::RequestAppPurchaseAsync -> E_FAIL\r\n");
    if (op) *op = 0;
    return E_FAIL;
}
static HRESULT __stdcall ca_store_req_prod(void* T, void* pid, u8 inc, void** op) {
    log_raw("[uwp_compat] CurrentApp::RequestProductPurchaseAsync -> E_FAIL\r\n");
    if (op) *op = 0;
    return E_FAIL;
}
static HRESULT __stdcall ca_store_load_list(void* T, void** op) {
    log_raw("[uwp_compat] CurrentApp::LoadListingInformationAsync -> E_FAIL\r\n");
    if (op) *op = 0;
    return E_FAIL;
}
static HRESULT __stdcall ca_store_app_rcpt(void* T, void** op) {
    log_raw("[uwp_compat] CurrentApp::GetAppReceiptAsync -> E_FAIL\r\n");
    if (op) *op = 0;
    return E_FAIL;
}
static HRESULT __stdcall ca_store_prod_rcpt(void* T, void* pid, void** op) {
    log_raw("[uwp_compat] CurrentApp::GetProductReceiptAsync -> E_FAIL\r\n");
    if (op) *op = 0;
    return E_FAIL;
}
static void* g_current_app_vt[] = {
    ca_store_qi, static_addref, static_release, insp_get_iids, insp_get_rc_store, insp_get_trust,
    ca_store_lic, ca_store_link, ca_store_appid,
    ca_store_req_app, ca_store_req_prod, ca_store_load_list, ca_store_app_rcpt, ca_store_prod_rcpt
};
static void* g_current_app_obj = g_current_app_vt;

/* ======================== WAM / Xbox Live Sign-In ======================== */
static i32 wam_atom_inc(volatile i32* p) { return __sync_add_and_fetch(p, 1); }
static i32 wam_atom_dec(volatile i32* p) { return __sync_sub_and_fetch(p, 1); }
static void* wam_alloc(u64 sz) { return HeapAlloc(GetProcessHeap(), 8 /*HEAP_ZERO_MEMORY*/, sz); }
static void  wam_free(void* p) { if (p) HeapFree(GetProcessHeap(), 0, p); }
static HRESULT __stdcall insp_get_rc_wam(void* T, void** s) {
    return mk_hstr(L"Windows.Security.Authentication.Web.Core.WebAuthenticationCoreManager", s);
}

static void wam_utf8_to_hstr(const char* src, void** out) {
    if (!out) return;
    *out = 0;
    if (!src || !src[0]) {
        WindowsCreateString(L"", 0, out);
        return;
    }
    int len = MultiByteToWideChar(65001, 0, src, -1, 0, 0);
    if (len <= 0) {
        WindowsCreateString(L"", 0, out);
        return;
    }
    u16* wbuf = (u16*)wam_alloc((u64)len * sizeof(u16));
    if (!wbuf) return;
    MultiByteToWideChar(65001, 0, src, -1, wbuf, len);
    WindowsCreateString(wbuf, (u32)(len - 1), out);
    wam_free(wbuf);
}

static void wam_hstr_to_utf8(void* hstr, char* dst, int cap) {
    if (!dst || cap <= 0) return;
    dst[0] = 0;
    if (!hstr) return;
    u32 wlen = 0;
    const u16* w = WindowsGetStringRawBuffer(hstr, &wlen);
    if (!w || wlen == 0) return;
    int n = WideCharToMultiByte(65001, 0, w, (int)wlen, dst, cap - 1, 0, 0);
    if (n > 0 && n < cap) dst[n] = 0;
}

static void wam_copy_kv_ascii(char* dst, int cap, const char* src, int slen) {
    int n = slen < cap - 1 ? slen : cap - 1;
    for (int i = 0; i < n; i++) dst[i] = src[i];
    dst[n] = 0;
}

static int wam_streq_ascii(const char* a, int alen, const char* b) {
    int i = 0;
    while (i < alen && b[i]) {
        if (a[i] != b[i]) return 0;
        i++;
    }
    return i == alen && b[i] == 0;
}

typedef struct {
    char token[4096];
    char xuid[64];
    char gamertag[64];
    char age_group[32];
    char privileges[256];
    char sandbox[32];
    char environment[32];
} WamBrokerReply;

/* Loopback HTTP POST via ws2_32.dll to 127.0.0.1:<port>/xbl-token */
static int wam_fetch_broker_token(const char* target_url, WamBrokerReply* reply) {
    memset(reply, 0, sizeof(*reply));
    char auth_url[512], auth_tok[256];
    u32 n_url = GetEnvironmentVariableA("MC_UWP_AUTH_URL", auth_url, sizeof(auth_url));
    u32 n_tok = GetEnvironmentVariableA("MC_UWP_AUTH_TOKEN", auth_tok, sizeof(auth_tok));
    if (n_url == 0 || n_url >= sizeof(auth_url) || n_tok == 0 || n_tok >= sizeof(auth_tok)) {
        return 0;
    }

    const char* pfx = "http://127.0.0.1:";
    int idx = 0;
    while (pfx[idx]) {
        if (auth_url[idx] != pfx[idx]) return 0;
        idx++;
    }
    u16 port = 0;
    int digits = 0;
    while (auth_url[idx] >= '0' && auth_url[idx] <= '9') {
        port = (u16)(port * 10 + (auth_url[idx] - '0'));
        digits++;
        idx++;
    }
    if (digits == 0 || port == 0) return 0;
    const char* path = auth_url[idx] == '/' ? &auth_url[idx] : "/xbl-token";

    void* ws2 = LoadLibraryA("ws2_32.dll");
    if (!ws2) return 0;
    typedef int    (__stdcall *WSAStartupFn)(u16, void*);
    typedef u64    (__stdcall *SocketFn)(int, int, int);
    typedef int    (__stdcall *ConnectFn)(u64, const void*, int);
    typedef int    (__stdcall *SendFn)(u64, const char*, int, int);
    typedef int    (__stdcall *RecvFn)(u64, char*, int, int);
    typedef int    (__stdcall *CloseSockFn)(u64);
    typedef u16    (__stdcall *HtonsFn)(u16);
    WSAStartupFn fn_wsa_start = (WSAStartupFn)GetProcAddress(ws2, "WSAStartup");
    SocketFn     fn_socket    = (SocketFn)GetProcAddress(ws2, "socket");
    ConnectFn    fn_connect   = (ConnectFn)GetProcAddress(ws2, "connect");
    SendFn       fn_send      = (SendFn)GetProcAddress(ws2, "send");
    RecvFn       fn_recv      = (RecvFn)GetProcAddress(ws2, "recv");
    CloseSockFn  fn_close     = (CloseSockFn)GetProcAddress(ws2, "closesocket");
    HtonsFn      fn_htons     = (HtonsFn)GetProcAddress(ws2, "htons");
    if (!fn_wsa_start || !fn_socket || !fn_connect || !fn_send || !fn_recv || !fn_close || !fn_htons) {
        return 0;
    }

    u8 wsa_data[512];
    memset(wsa_data, 0, sizeof(wsa_data));
    if (fn_wsa_start(0x0202, wsa_data) != 0) return 0;

    u64 sock = fn_socket(2 /*AF_INET*/, 1 /*SOCK_STREAM*/, 6 /*IPPROTO_TCP*/);
    if (sock == ~(u64)0) return 0;

    typedef struct { i16 sin_family; u16 sin_port; u32 sin_addr; u8 sin_zero[8]; } SOCKADDR_IN;
    SOCKADDR_IN sa;
    memset(&sa, 0, sizeof(sa));
    sa.sin_family = 2;
    sa.sin_port = fn_htons(port);
    sa.sin_addr = 0x0100007fU; /* 127.0.0.1 */
    if (fn_connect(sock, &sa, (int)sizeof(sa)) != 0) {
        fn_close(sock);
        return 0;
    }

    char body[1088];
    int blen = 0;
    const char* u_key = "url=";
    for (int i = 0; u_key[i]; i++) body[blen++] = u_key[i];
    if (target_url) {
        for (int i = 0; target_url[i] && blen < (int)sizeof(body) - 2; i++) {
            if (target_url[i] != '\r' && target_url[i] != '\n') body[blen++] = target_url[i];
        }
    }
    body[blen++] = '\n';

    char cl_str[16];
    int cl_i = 0;
    {
        char tmp[16];
        int ti = 0, v = blen;
        if (v == 0) tmp[ti++] = '0';
        while (v > 0) { tmp[ti++] = (char)('0' + (v % 10)); v /= 10; }
        while (ti > 0) cl_str[cl_i++] = tmp[--ti];
        cl_str[cl_i] = 0;
    }

    char req[2048];
    int rlen = 0;
    const char* parts[] = {
        "POST ", path, " HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer ",
        auth_tok, "\r\nContent-Type: text/plain\r\nContent-Length: ", cl_str,
        "\r\nConnection: close\r\n\r\n"
    };
    for (int p = 0; p < 7; p++) {
        for (int i = 0; parts[p][i] && rlen < (int)sizeof(req) - 1; i++) {
            req[rlen++] = parts[p][i];
        }
    }
    if (rlen + blen >= (int)sizeof(req)) {
        fn_close(sock);
        return 0;
    }
    memcpy(req + rlen, body, (u64)blen);
    rlen += blen;

    int sent = 0;
    while (sent < rlen) {
        int s = fn_send(sock, req + sent, rlen - sent, 0);
        if (s <= 0) { fn_close(sock); return 0; }
        sent += s;
    }

    char resp_buf[8192];
    int resp_len = 0;
    while (resp_len < (int)sizeof(resp_buf) - 1) {
        int r = fn_recv(sock, resp_buf + resp_len, (int)sizeof(resp_buf) - 1 - resp_len, 0);
        if (r <= 0) break;
        resp_len += r;
    }
    fn_close(sock);
    resp_buf[resp_len] = 0;

    /* Check HTTP/1.x 200 status and find header/body boundary */
    int body_off = -1;
    for (int i = 0; i + 3 < resp_len; i++) {
        if (resp_buf[i] == '\r' && resp_buf[i + 1] == '\n' &&
            resp_buf[i + 2] == '\r' && resp_buf[i + 3] == '\n') {
            body_off = i + 4;
            break;
        }
    }
    if (body_off < 0) return 0;
    int status_ok = 0;
    for (int i = 0; i + 3 < body_off; i++) {
        if (resp_buf[i] == ' ' && resp_buf[i + 1] == '2' &&
            resp_buf[i + 2] == '0' && resp_buf[i + 3] == '0') {
            status_ok = 1;
            break;
        }
        if (resp_buf[i] == '\r') break;
    }
    if (!status_ok) return 0;

    int pos = body_off;
    while (pos < resp_len) {
        int line_end = pos;
        while (line_end < resp_len && resp_buf[line_end] != '\n' && resp_buf[line_end] != '\r') {
            line_end++;
        }
        int eq = -1;
        for (int i = pos; i < line_end; i++) {
            if (resp_buf[i] == '=') { eq = i; break; }
        }
        if (eq > pos) {
            const char* k = resp_buf + pos;
            int klen = eq - pos;
            const char* v = resp_buf + eq + 1;
            int vlen = line_end - (eq + 1);
            if (wam_streq_ascii(k, klen, "token")) {
                wam_copy_kv_ascii(reply->token, sizeof(reply->token), v, vlen);
            } else if (wam_streq_ascii(k, klen, "xuid")) {
                wam_copy_kv_ascii(reply->xuid, sizeof(reply->xuid), v, vlen);
            } else if (wam_streq_ascii(k, klen, "gamertag")) {
                wam_copy_kv_ascii(reply->gamertag, sizeof(reply->gamertag), v, vlen);
            } else if (wam_streq_ascii(k, klen, "age_group")) {
                wam_copy_kv_ascii(reply->age_group, sizeof(reply->age_group), v, vlen);
            } else if (wam_streq_ascii(k, klen, "privileges")) {
                wam_copy_kv_ascii(reply->privileges, sizeof(reply->privileges), v, vlen);
            } else if (wam_streq_ascii(k, klen, "sandbox")) {
                wam_copy_kv_ascii(reply->sandbox, sizeof(reply->sandbox), v, vlen);
            } else if (wam_streq_ascii(k, klen, "environment")) {
                wam_copy_kv_ascii(reply->environment, sizeof(reply->environment), v, vlen);
            }
        }
        pos = line_end + 1;
    }
    return reply->token[0] != 0;
}

/* Heap-backed IMap<HSTRING, HSTRING> + IMapView<HSTRING, HSTRING> + IIterable<KVP> */
#define WAM_MAP_CAP 32
typedef struct {
    void* vt_map;
    void* vt_mv;
    void* vt_it;
    volatile i32 ref;
    u32 count;
    void* keys[WAM_MAP_CAP];
    void* vals[WAM_MAP_CAP];
} WamStrMap;

static WamStrMap* wam_map_from_ptr(void* T) {
    u64 addr = (u64)T;
    void* vt = *(void**)T;
    extern void* g_wam_map_vt[];
    extern void* g_wam_mv_vt[];
    extern void* g_wam_mit_vt[];
    if (vt == g_wam_map_vt) return (WamStrMap*)addr;
    if (vt == g_wam_mv_vt)  return (WamStrMap*)(addr - sizeof(void*));
    if (vt == g_wam_mit_vt) return (WamStrMap*)(addr - 2 * sizeof(void*));
    return (WamStrMap*)addr;
}

static u32 __stdcall wam_map_addref(void* T) {
    return (u32)wam_atom_inc(&wam_map_from_ptr(T)->ref);
}
static u32 __stdcall wam_map_rel(void* T) {
    WamStrMap* m = wam_map_from_ptr(T);
    i32 r = wam_atom_dec(&m->ref);
    if (r <= 0) {
        for (u32 i = 0; i < m->count; i++) {
            if (m->keys[i]) WindowsDeleteString(m->keys[i]);
            if (m->vals[i]) WindowsDeleteString(m->vals[i]);
        }
        wam_free(m);
        return 0;
    }
    return (u32)r;
}
static HRESULT __stdcall wam_map_qi(void* T, const GUID* r, void** pp) {
    WamStrMap* m = wam_map_from_ptr(T);
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) ||
        guid_eq(r, &IID_IMap_StrStr) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &m->vt_map; wam_map_addref(&m->vt_map); return S_OK;
    }
    if (guid_eq(r, &IID_IMapView_SS) || guid_eq(r, &IID_IMapView_StrStr)) {
        *pp = &m->vt_mv; wam_map_addref(&m->vt_map); return S_OK;
    }
    if (guid_eq(r, &IID_IIterable_KVP_SS)) {
        *pp = &m->vt_it; wam_map_addref(&m->vt_map); return S_OK;
    }
    log_guid("[uwp_compat] WamStrMap unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static int wam_map_find(WamStrMap* m, void* key) {
    const u16* ks = key ? WindowsGetStringRawBuffer(key, 0) : L"";
    for (u32 i = 0; i < m->count; i++) {
        const u16* cur = m->keys[i] ? WindowsGetStringRawBuffer(m->keys[i], 0) : L"";
        if (wstr_eq(cur, ks)) return (int)i;
    }
    return -1;
}
static HRESULT __stdcall wam_map_lookup(void* T, void* key, void** val) {
    if (!val) return E_POINTER;
    *val = 0;
    WamStrMap* m = wam_map_from_ptr(T);
    int idx = wam_map_find(m, key);
    if (idx < 0) return E_BOUNDS;
    return WindowsDuplicateString(m->vals[idx], val);
}
static HRESULT __stdcall wam_map_size(void* T, u32* sz) {
    if (!sz) return E_POINTER;
    *sz = wam_map_from_ptr(T)->count;
    return S_OK;
}
static HRESULT __stdcall wam_map_haskey(void* T, void* key, u8* f) {
    if (!f) return E_POINTER;
    *f = wam_map_find(wam_map_from_ptr(T), key) >= 0 ? 1 : 0;
    return S_OK;
}
static HRESULT __stdcall wam_map_getview(void* T, void** view) {
    if (!view) return E_POINTER;
    WamStrMap* m = wam_map_from_ptr(T);
    *view = &m->vt_mv;
    wam_map_addref(&m->vt_map);
    return S_OK;
}
static HRESULT __stdcall wam_map_insert(void* T, void* k, void* v, u8* rep) {
    WamStrMap* m = wam_map_from_ptr(T);
    int idx = wam_map_find(m, k);
    void* dv = 0;
    if (v) WindowsDuplicateString(v, &dv); else WindowsCreateString(L"", 0, &dv);
    if (idx >= 0) {
        if (m->vals[idx]) WindowsDeleteString(m->vals[idx]);
        m->vals[idx] = dv;
        if (rep) *rep = 1;
        return S_OK;
    }
    if (m->count >= WAM_MAP_CAP) {
        if (dv) WindowsDeleteString(dv);
        if (rep) *rep = 0;
        return E_FAIL;
    }
    void* dk = 0;
    if (k) WindowsDuplicateString(k, &dk); else WindowsCreateString(L"", 0, &dk);
    m->keys[m->count] = dk;
    m->vals[m->count] = dv;
    m->count++;
    if (rep) *rep = 0;
    return S_OK;
}
static HRESULT __stdcall wam_map_remove(void* T, void* k) {
    WamStrMap* m = wam_map_from_ptr(T);
    int idx = wam_map_find(m, k);
    if (idx < 0) return E_BOUNDS;
    if (m->keys[idx]) WindowsDeleteString(m->keys[idx]);
    if (m->vals[idx]) WindowsDeleteString(m->vals[idx]);
    for (u32 i = (u32)idx; i + 1 < m->count; i++) {
        m->keys[i] = m->keys[i + 1];
        m->vals[i] = m->vals[i + 1];
    }
    m->count--;
    return S_OK;
}
static HRESULT __stdcall wam_map_clear(void* T) {
    WamStrMap* m = wam_map_from_ptr(T);
    for (u32 i = 0; i < m->count; i++) {
        if (m->keys[i]) WindowsDeleteString(m->keys[i]);
        if (m->vals[i]) WindowsDeleteString(m->vals[i]);
    }
    m->count = 0;
    return S_OK;
}
static HRESULT __stdcall wam_map_split(void* T, void** a, void** b) {
    if (a) *a = 0;
    if (b) *b = 0;
    return S_OK;
}

typedef struct {
    void* vt;
    volatile i32 ref;
    void* key;
    void* val;
} WamKvpObj;

static u32 __stdcall wam_kvp_addref(void* T) { return (u32)wam_atom_inc(&((WamKvpObj*)T)->ref); }
static u32 __stdcall wam_kvp_rel(void* T) {
    WamKvpObj* kv = (WamKvpObj*)T;
    i32 r = wam_atom_dec(&kv->ref);
    if (r <= 0) {
        if (kv->key) WindowsDeleteString(kv->key);
        if (kv->val) WindowsDeleteString(kv->val);
        wam_free(kv);
        return 0;
    }
    return (u32)r;
}
static HRESULT __stdcall wam_kvp_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) ||
        guid_eq(r, &IID_IKVP_SS) || guid_eq(r, &IID_IAgileObject)) {
        *pp = T; wam_kvp_addref(T); return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall wam_kvp_key(void* T, void** out) {
    if (!out) return E_POINTER;
    return WindowsDuplicateString(((WamKvpObj*)T)->key, out);
}
static HRESULT __stdcall wam_kvp_val(void* T, void** out) {
    if (!out) return E_POINTER;
    return WindowsDuplicateString(((WamKvpObj*)T)->val, out);
}
static void* g_wam_kvp_vt[] = {
    wam_kvp_qi, wam_kvp_addref, wam_kvp_rel, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_kvp_key, wam_kvp_val
};
static void* wam_kvp_new(void* k, void* v) {
    WamKvpObj* kv = (WamKvpObj*)wam_alloc(sizeof(WamKvpObj));
    if (!kv) return 0;
    kv->vt = g_wam_kvp_vt;
    kv->ref = 1;
    if (k) WindowsDuplicateString(k, &kv->key);
    if (v) WindowsDuplicateString(v, &kv->val);
    return kv;
}

typedef struct {
    void* vt;
    volatile i32 ref;
    WamStrMap* map;
    u32 idx;
} WamMapIterObj;

static u32 __stdcall wam_miter_addref(void* T) { return (u32)wam_atom_inc(&((WamMapIterObj*)T)->ref); }
static u32 __stdcall wam_miter_rel(void* T) {
    WamMapIterObj* it = (WamMapIterObj*)T;
    i32 r = wam_atom_dec(&it->ref);
    if (r <= 0) {
        if (it->map) wam_map_rel(&it->map->vt_map);
        wam_free(it);
        return 0;
    }
    return (u32)r;
}
static HRESULT __stdcall wam_miter_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) ||
        guid_eq(r, &IID_IIterator_KVP_SS) || guid_eq(r, &IID_IAgileObject)) {
        *pp = T; wam_miter_addref(T); return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall wam_miter_curr(void* T, void** out) {
    if (!out) return E_POINTER;
    WamMapIterObj* it = (WamMapIterObj*)T;
    if (it->idx >= it->map->count) { *out = 0; return E_BOUNDS; }
    *out = wam_kvp_new(it->map->keys[it->idx], it->map->vals[it->idx]);
    return *out ? S_OK : E_FAIL;
}
static HRESULT __stdcall wam_miter_hascurr(void* T, u8* has) {
    if (!has) return E_POINTER;
    WamMapIterObj* it = (WamMapIterObj*)T;
    *has = it->idx < it->map->count ? 1 : 0;
    return S_OK;
}
static HRESULT __stdcall wam_miter_movenext(void* T, u8* has) {
    WamMapIterObj* it = (WamMapIterObj*)T;
    if (it->idx < it->map->count) it->idx++;
    if (has) *has = it->idx < it->map->count ? 1 : 0;
    return S_OK;
}
static HRESULT __stdcall wam_miter_getmany(void* T, u32 cap, void** items, u32* actual) {
    WamMapIterObj* it = (WamMapIterObj*)T;
    u32 n = 0;
    while (n < cap && it->idx < it->map->count && items) {
        items[n++] = wam_kvp_new(it->map->keys[it->idx], it->map->vals[it->idx]);
        it->idx++;
    }
    if (actual) *actual = n;
    return S_OK;
}
static void* g_wam_miter_vt[] = {
    wam_miter_qi, wam_miter_addref, wam_miter_rel, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_miter_curr, wam_miter_hascurr, wam_miter_movenext, wam_miter_getmany
};
static HRESULT __stdcall wam_map_first(void* T, void** out) {
    if (!out) return E_POINTER;
    WamStrMap* m = wam_map_from_ptr(T);
    WamMapIterObj* it = (WamMapIterObj*)wam_alloc(sizeof(WamMapIterObj));
    if (!it) return E_FAIL;
    it->vt = g_wam_miter_vt;
    it->ref = 1;
    it->map = m;
    it->idx = 0;
    wam_map_addref(&m->vt_map);
    *out = it;
    return S_OK;
}

void* g_wam_map_vt[] = {
    wam_map_qi, wam_map_addref, wam_map_rel, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_map_lookup, wam_map_size, wam_map_haskey, wam_map_getview, wam_map_insert, wam_map_remove, wam_map_clear
};
void* g_wam_mv_vt[] = {
    wam_map_qi, wam_map_addref, wam_map_rel, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_map_lookup, wam_map_size, wam_map_haskey, wam_map_split
};
void* g_wam_mit_vt[] = {
    wam_map_qi, wam_map_addref, wam_map_rel, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_map_first
};
static WamStrMap* wam_map_new(void) {
    WamStrMap* m = (WamStrMap*)wam_alloc(sizeof(WamStrMap));
    if (!m) return 0;
    m->vt_map = g_wam_map_vt;
    m->vt_mv  = g_wam_mv_vt;
    m->vt_it  = g_wam_mit_vt;
    m->ref = 1;
    return m;
}
static void wam_map_set_utf8(WamStrMap* m, const u16* key_w, const char* val_utf8) {
    if (!m || !key_w) return;
    void* kh = 0;
    void* vh = 0;
    mk_hstr(key_w, &kh);
    wam_utf8_to_hstr(val_utf8, &vh);
    u8 rep = 0;
    wam_map_insert(&m->vt_map, kh, vh, &rep);
    if (kh) WindowsDeleteString(kh);
    if (vh) WindowsDeleteString(vh);
}

/* Generic WAM IAsyncOperation<T> */
typedef struct {
    void* vt_op;
    void* lpAsyncInfo;
    volatile i32 ref;
    const GUID* op_iid;
    void* result;
    void* comp_handler;
} WamAsyncOp;

typedef HRESULT (__stdcall *WamRelFn)(void*);
static u32 __stdcall wam_aop_addref(void* T) { return (u32)wam_atom_inc(&((WamAsyncOp*)T)->ref); }
static u32 __stdcall wam_aop_rel(void* T) {
    WamAsyncOp* op = (WamAsyncOp*)T;
    i32 r = wam_atom_dec(&op->ref);
    if (r <= 0) {
        if (op->result) ((WamRelFn)(*(void***)op->result)[2])(op->result);
        if (op->comp_handler) ((WamRelFn)(*(void***)op->comp_handler)[2])(op->comp_handler);
        wam_free(op);
        return 0;
    }
    return (u32)r;
}
static HRESULT __stdcall wam_aop_qi(void* T, const GUID* r, void** pp) {
    WamAsyncOp* op = (WamAsyncOp*)T;
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) ||
        guid_eq(r, &IID_IAgileObject) || guid_eq(r, op->op_iid)) {
        *pp = &op->vt_op; wam_aop_addref(op); return S_OK;
    }
    if (guid_eq(r, &IID_IAsyncInfo)) {
        *pp = &op->lpAsyncInfo; wam_aop_addref(op); return S_OK;
    }
    log_guid("[uwp_compat] WamAsyncOp unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall wam_aop_put_comp(void* T, void* handler) {
    WamAsyncOp* op = (WamAsyncOp*)T;
    if (handler) {
        typedef u32 (__stdcall *AddFn)(void*);
        typedef HRESULT (__stdcall *InvFn)(void*, void*, i32);
        ((AddFn)(*(void***)handler)[1])(handler);
        if (op->comp_handler) ((WamRelFn)(*(void***)op->comp_handler)[2])(op->comp_handler);
        op->comp_handler = handler;
        ((InvFn)(*(void***)handler)[3])(handler, &op->vt_op, 1 /*Completed*/);
    }
    return S_OK;
}
static HRESULT __stdcall wam_aop_get_comp(void* T, void** handler) {
    if (handler) *handler = 0;
    return S_OK;
}
static HRESULT __stdcall wam_aop_get_res(void* T, void** res) {
    if (!res) return E_POINTER;
    WamAsyncOp* op = (WamAsyncOp*)T;
    *res = op->result;
    if (op->result) {
        typedef u32 (__stdcall *AddFn)(void*);
        ((AddFn)(*(void***)op->result)[1])(op->result);
    }
    return S_OK;
}
static void* g_wam_aop_vt[] = {
    wam_aop_qi, wam_aop_addref, wam_aop_rel, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_aop_put_comp, wam_aop_get_comp, wam_aop_get_res
};
static void* wam_async_new(const GUID* iid, void* result_owned) {
    WamAsyncOp* op = (WamAsyncOp*)wam_alloc(sizeof(WamAsyncOp));
    if (!op) {
        if (result_owned) ((WamRelFn)(*(void***)result_owned)[2])(result_owned);
        return 0;
    }
    op->vt_op = g_wam_aop_vt;
    op->lpAsyncInfo = g_async_info_vt;
    op->ref = 1;
    op->op_iid = iid;
    op->result = result_owned;
    return op;
}

/* WebAccountProvider */
typedef struct {
    void* vt1;
    void* vt2;
    void* vt3;
    void* vt4;
    volatile i32 ref;
    void* id;
    void* authority;
} WamProviderObj;

static WamProviderObj* wam_prov_from(void* T) {
    void* vt = *(void**)T;
    extern void* g_wam_prov_vt1[];
    extern void* g_wam_prov_vt2[];
    extern void* g_wam_prov_vt3[];
    extern void* g_wam_prov_vt4[];
    u64 a = (u64)T;
    if (vt == g_wam_prov_vt1) return (WamProviderObj*)a;
    if (vt == g_wam_prov_vt2) return (WamProviderObj*)(a - sizeof(void*));
    if (vt == g_wam_prov_vt3) return (WamProviderObj*)(a - 2 * sizeof(void*));
    if (vt == g_wam_prov_vt4) return (WamProviderObj*)(a - 3 * sizeof(void*));
    return (WamProviderObj*)a;
}
static u32 __stdcall wam_prov_addref(void* T) { return (u32)wam_atom_inc(&wam_prov_from(T)->ref); }
static u32 __stdcall wam_prov_rel(void* T) {
    WamProviderObj* p = wam_prov_from(T);
    i32 r = wam_atom_dec(&p->ref);
    if (r <= 0) {
        if (p->id) WindowsDeleteString(p->id);
        if (p->authority) WindowsDeleteString(p->authority);
        wam_free(p);
        return 0;
    }
    return (u32)r;
}
static HRESULT __stdcall wam_prov_qi(void* T, const GUID* r, void** pp) {
    WamProviderObj* p = wam_prov_from(T);
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) ||
        guid_eq(r, &IID_IWebAccountProvider) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &p->vt1; wam_prov_addref(&p->vt1); return S_OK;
    }
    if (guid_eq(r, &IID_IWebAccountProvider2)) { *pp = &p->vt2; wam_prov_addref(&p->vt1); return S_OK; }
    if (guid_eq(r, &IID_IWebAccountProvider3)) { *pp = &p->vt3; wam_prov_addref(&p->vt1); return S_OK; }
    if (guid_eq(r, &IID_IWebAccountProvider4)) { *pp = &p->vt4; wam_prov_addref(&p->vt1); return S_OK; }
    log_guid("[uwp_compat] WebAccountProvider unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall wam_prov_id(void* T, void** out) {
    return WindowsDuplicateString(wam_prov_from(T)->id, out);
}
static HRESULT __stdcall wam_prov_disp(void* T, void** out) {
    return mk_hstr(L"Xbox Live", out);
}
static HRESULT __stdcall wam_prov_icon(void* T, void** out) { if (out) *out = 0; return E_NOTIMPL; }
static HRESULT __stdcall wam_prov_purpose(void* T, void** out) { return mk_hstr(L"Xbox Live Authentication", out); }
static HRESULT __stdcall wam_prov_auth(void* T, void** out) {
    return WindowsDuplicateString(wam_prov_from(T)->authority, out);
}
static HRESULT __stdcall wam_prov_user(void* T, void** out) { if (out) *out = 0; return S_OK; }
static HRESULT __stdcall wam_prov_issys(void* T, u8* v) { if (v) *v = 1; return S_OK; }

void* g_wam_prov_vt1[] = {
    wam_prov_qi, wam_prov_addref, wam_prov_rel, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_prov_id, wam_prov_disp, wam_prov_icon
};
void* g_wam_prov_vt2[] = {
    wam_prov_qi, wam_prov_addref, wam_prov_rel, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_prov_purpose, wam_prov_auth
};
void* g_wam_prov_vt3[] = {
    wam_prov_qi, wam_prov_addref, wam_prov_rel, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_prov_user
};
void* g_wam_prov_vt4[] = {
    wam_prov_qi, wam_prov_addref, wam_prov_rel, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_prov_issys
};
static WamProviderObj* wam_prov_new(void* id, void* authority) {
    WamProviderObj* p = (WamProviderObj*)wam_alloc(sizeof(WamProviderObj));
    if (!p) return 0;
    p->vt1 = g_wam_prov_vt1;
    p->vt2 = g_wam_prov_vt2;
    p->vt3 = g_wam_prov_vt3;
    p->vt4 = g_wam_prov_vt4;
    p->ref = 1;
    if (id) WindowsDuplicateString(id, &p->id);
    else mk_hstr(L"https://xsts.auth.xboxlive.com", &p->id);
    if (authority) WindowsDuplicateString(authority, &p->authority);
    else mk_hstr(L"", &p->authority);
    return p;
}

/* WebAccount */
typedef struct {
    void* vt1;
    void* vt2;
    volatile i32 ref;
    WamProviderObj* provider;
    void* username;
    void* id;
    WamStrMap* props;
} WamAccountObj;

static WamAccountObj* wam_acct_from(void* T) {
    void* vt = *(void**)T;
    extern void* g_wam_acct_vt1[];
    extern void* g_wam_acct_vt2[];
    u64 a = (u64)T;
    if (vt == g_wam_acct_vt1) return (WamAccountObj*)a;
    if (vt == g_wam_acct_vt2) return (WamAccountObj*)(a - sizeof(void*));
    return (WamAccountObj*)a;
}
static u32 __stdcall wam_acct_addref(void* T) { return (u32)wam_atom_inc(&wam_acct_from(T)->ref); }
static u32 __stdcall wam_acct_rel(void* T) {
    WamAccountObj* a = wam_acct_from(T);
    i32 r = wam_atom_dec(&a->ref);
    if (r <= 0) {
        if (a->provider) wam_prov_rel(&a->provider->vt1);
        if (a->username) WindowsDeleteString(a->username);
        if (a->id) WindowsDeleteString(a->id);
        if (a->props) wam_map_rel(&a->props->vt_map);
        wam_free(a);
        return 0;
    }
    return (u32)r;
}
static HRESULT __stdcall wam_acct_qi(void* T, const GUID* r, void** pp) {
    WamAccountObj* a = wam_acct_from(T);
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) ||
        guid_eq(r, &IID_IWebAccount) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &a->vt1; wam_acct_addref(&a->vt1); return S_OK;
    }
    if (guid_eq(r, &IID_IWebAccount2)) { *pp = &a->vt2; wam_acct_addref(&a->vt1); return S_OK; }
    log_guid("[uwp_compat] WebAccount unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall wam_acct_prov(void* T, void** out) {
    if (!out) return E_POINTER;
    WamAccountObj* a = wam_acct_from(T);
    *out = a->provider ? &a->provider->vt1 : 0;
    if (a->provider) wam_prov_addref(&a->provider->vt1);
    return S_OK;
}
static HRESULT __stdcall wam_acct_uname(void* T, void** out) {
    return WindowsDuplicateString(wam_acct_from(T)->username, out);
}
static HRESULT __stdcall wam_acct_state(void* T, i32* st) { if (st) *st = 1; return S_OK; }
static HRESULT __stdcall wam_acct_id(void* T, void** out) {
    return WindowsDuplicateString(wam_acct_from(T)->id, out);
}
static HRESULT __stdcall wam_acct_props(void* T, void** out) {
    if (!out) return E_POINTER;
    WamAccountObj* a = wam_acct_from(T);
    *out = &a->props->vt_mv;
    wam_map_addref(&a->props->vt_map);
    return S_OK;
}
static HRESULT __stdcall wam_acct_pic(void* T, i32 sz, void** op) { if (op) *op = 0; return E_NOTIMPL; }
static HRESULT __stdcall wam_acct_so(void* T, void** act) { if (act) *act = 0; return E_NOTIMPL; }
static HRESULT __stdcall wam_acct_so2(void* T, void* cid, void** act) { if (act) *act = 0; return E_NOTIMPL; }

void* g_wam_acct_vt1[] = {
    wam_acct_qi, wam_acct_addref, wam_acct_rel, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_acct_prov, wam_acct_uname, wam_acct_state
};
void* g_wam_acct_vt2[] = {
    wam_acct_qi, wam_acct_addref, wam_acct_rel, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_acct_id, wam_acct_props, wam_acct_pic, wam_acct_so, wam_acct_so2
};
static WamAccountObj* wam_acct_new(WamProviderObj* prov, const char* id_utf8, const char* uname_utf8) {
    WamAccountObj* a = (WamAccountObj*)wam_alloc(sizeof(WamAccountObj));
    if (!a) return 0;
    a->vt1 = g_wam_acct_vt1;
    a->vt2 = g_wam_acct_vt2;
    a->ref = 1;
    a->provider = prov;
    if (prov) wam_prov_addref(&prov->vt1);
    wam_utf8_to_hstr(id_utf8 && id_utf8[0] ? id_utf8 : "xbox-user", &a->id);
    wam_utf8_to_hstr(uname_utf8 && uname_utf8[0] ? uname_utf8 : "Player", &a->username);
    a->props = wam_map_new();
    return a;
}

/* WebTokenRequest */
typedef struct {
    void* vt1;
    void* vt2;
    void* vt3;
    volatile i32 ref;
    WamProviderObj* provider;
    void* scope;
    void* client_id;
    void* corr_id;
    i32 prompt_type;
    WamStrMap* props;
    WamStrMap* app_props;
} WamReqObj;

static WamReqObj* wam_req_from(void* T) {
    void* vt = *(void**)T;
    extern void* g_wam_req_vt1[];
    extern void* g_wam_req_vt2[];
    extern void* g_wam_req_vt3[];
    u64 a = (u64)T;
    if (vt == g_wam_req_vt1) return (WamReqObj*)a;
    if (vt == g_wam_req_vt2) return (WamReqObj*)(a - sizeof(void*));
    if (vt == g_wam_req_vt3) return (WamReqObj*)(a - 2 * sizeof(void*));
    return (WamReqObj*)a;
}
static u32 __stdcall wam_req_addref(void* T) { return (u32)wam_atom_inc(&wam_req_from(T)->ref); }
static u32 __stdcall wam_req_rel(void* T) {
    WamReqObj* q = wam_req_from(T);
    i32 r = wam_atom_dec(&q->ref);
    if (r <= 0) {
        if (q->provider) wam_prov_rel(&q->provider->vt1);
        if (q->scope) WindowsDeleteString(q->scope);
        if (q->client_id) WindowsDeleteString(q->client_id);
        if (q->corr_id) WindowsDeleteString(q->corr_id);
        if (q->props) wam_map_rel(&q->props->vt_map);
        if (q->app_props) wam_map_rel(&q->app_props->vt_map);
        wam_free(q);
        return 0;
    }
    return (u32)r;
}
static HRESULT __stdcall wam_req_qi(void* T, const GUID* r, void** pp) {
    WamReqObj* q = wam_req_from(T);
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) ||
        guid_eq(r, &IID_IWebTokenRequest) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &q->vt1; wam_req_addref(&q->vt1); return S_OK;
    }
    if (guid_eq(r, &IID_IWebTokenRequest2)) { *pp = &q->vt2; wam_req_addref(&q->vt1); return S_OK; }
    if (guid_eq(r, &IID_IWebTokenRequest3)) { *pp = &q->vt3; wam_req_addref(&q->vt1); return S_OK; }
    log_guid("[uwp_compat] WebTokenRequest unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall wam_req_prov(void* T, void** out) {
    if (!out) return E_POINTER;
    WamReqObj* q = wam_req_from(T);
    *out = q->provider ? &q->provider->vt1 : 0;
    if (q->provider) wam_prov_addref(&q->provider->vt1);
    return S_OK;
}
static HRESULT __stdcall wam_req_scope(void* T, void** out) { return WindowsDuplicateString(wam_req_from(T)->scope, out); }
static HRESULT __stdcall wam_req_cid(void* T, void** out) { return WindowsDuplicateString(wam_req_from(T)->client_id, out); }
static HRESULT __stdcall wam_req_prompt(void* T, i32* pt) { if (pt) *pt = wam_req_from(T)->prompt_type; return S_OK; }
static HRESULT __stdcall wam_req_props(void* T, void** out) {
    if (!out) return E_POINTER;
    WamReqObj* q = wam_req_from(T);
    *out = &q->props->vt_map;
    wam_map_addref(&q->props->vt_map);
    return S_OK;
}
static HRESULT __stdcall wam_req_approp(void* T, void** out) {
    if (!out) return E_POINTER;
    WamReqObj* q = wam_req_from(T);
    *out = &q->app_props->vt_map;
    wam_map_addref(&q->app_props->vt_map);
    return S_OK;
}
static HRESULT __stdcall wam_req_getcorr(void* T, void** out) { return WindowsDuplicateString(wam_req_from(T)->corr_id, out); }
static HRESULT __stdcall wam_req_setcorr(void* T, void* s) {
    WamReqObj* q = wam_req_from(T);
    if (q->corr_id) WindowsDeleteString(q->corr_id);
    q->corr_id = 0;
    if (s) WindowsDuplicateString(s, &q->corr_id);
    return S_OK;
}

void* g_wam_req_vt1[] = {
    wam_req_qi, wam_req_addref, wam_req_rel, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_req_prov, wam_req_scope, wam_req_cid, wam_req_prompt, wam_req_props
};
void* g_wam_req_vt2[] = {
    wam_req_qi, wam_req_addref, wam_req_rel, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_req_approp
};
void* g_wam_req_vt3[] = {
    wam_req_qi, wam_req_addref, wam_req_rel, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_req_getcorr, wam_req_setcorr
};
static WamReqObj* wam_req_new(void* prov_iface, void* scope, void* cid, i32 prompt) {
    WamReqObj* q = (WamReqObj*)wam_alloc(sizeof(WamReqObj));
    if (!q) return 0;
    q->vt1 = g_wam_req_vt1;
    q->vt2 = g_wam_req_vt2;
    q->vt3 = g_wam_req_vt3;
    q->ref = 1;
    if (prov_iface) {
        q->provider = wam_prov_from(prov_iface);
        wam_prov_addref(&q->provider->vt1);
    }
    if (scope) WindowsDuplicateString(scope, &q->scope); else mk_hstr(L"", &q->scope);
    if (cid) WindowsDuplicateString(cid, &q->client_id); else mk_hstr(L"", &q->client_id);
    mk_hstr(L"", &q->corr_id);
    q->prompt_type = prompt;
    q->props = wam_map_new();
    q->app_props = wam_map_new();
    return q;
}

typedef struct { void* vt_act; void* vt_fac; } WamReqFactoryObj;
static WamReqFactoryObj g_wam_req_factory;
static HRESULT __stdcall wam_rf_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) ||
        guid_eq(r, &IID_IActivationFactory) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_wam_req_factory.vt_act; return S_OK;
    }
    if (guid_eq(r, &IID_IWebTokenRequestFactory)) {
        *pp = &g_wam_req_factory.vt_fac; return S_OK;
    }
    log_guid("[uwp_compat] WebTokenRequestFactory unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall wam_rf_act(void* T, void** out) { if (out) *out = 0; return E_NOTIMPL; }
static HRESULT __stdcall wam_rf_create(void* T, void* p, void* s, void* c, void** out) {
    if (!out) return E_POINTER;
    WamReqObj* q = wam_req_new(p, s, c, 0);
    *out = q ? &q->vt1 : 0;
    return *out ? S_OK : E_FAIL;
}
static HRESULT __stdcall wam_rf_create_pt(void* T, void* p, void* s, void* c, i32 pt, void** out) {
    if (!out) return E_POINTER;
    WamReqObj* q = wam_req_new(p, s, c, pt);
    *out = q ? &q->vt1 : 0;
    return *out ? S_OK : E_FAIL;
}
static HRESULT __stdcall wam_rf_create_p(void* T, void* p, void** out) {
    return wam_rf_create(T, p, 0, 0, out);
}
static HRESULT __stdcall wam_rf_create_s(void* T, void* p, void* s, void** out) {
    return wam_rf_create(T, p, s, 0, out);
}
static void* g_wam_rf_act_vt[] = {
    wam_rf_qi, static_addref, static_release, insp_get_iids, insp_get_rc_wam, insp_get_trust, wam_rf_act
};
static void* g_wam_rf_fac_vt[] = {
    wam_rf_qi, static_addref, static_release, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_rf_create, wam_rf_create_pt, wam_rf_create_p, wam_rf_create_s
};
static WamReqFactoryObj g_wam_req_factory = { g_wam_rf_act_vt, g_wam_rf_fac_vt };

/* WebTokenResponse + IVectorView<WebTokenResponse> + WebTokenRequestResult */
typedef struct {
    void* vt;
    volatile i32 ref;
    void* token;
    WamAccountObj* account;
    WamStrMap* props;
} WamRespObj;

static u32 __stdcall wam_wresp_addref(void* T) { return (u32)wam_atom_inc(&((WamRespObj*)T)->ref); }
static u32 __stdcall wam_wresp_rel(void* T) {
    WamRespObj* wr = (WamRespObj*)T;
    i32 r = wam_atom_dec(&wr->ref);
    if (r <= 0) {
        if (wr->token) WindowsDeleteString(wr->token);
        if (wr->account) wam_acct_rel(&wr->account->vt1);
        if (wr->props) wam_map_rel(&wr->props->vt_map);
        wam_free(wr);
        return 0;
    }
    return (u32)r;
}
static HRESULT __stdcall wam_wresp_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) ||
        guid_eq(r, &IID_IWebTokenResponse) || guid_eq(r, &IID_IAgileObject)) {
        *pp = T; wam_wresp_addref(T); return S_OK;
    }
    log_guid("[uwp_compat] WebTokenResponse unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall wam_wresp_tok(void* T, void** out) {
    return WindowsDuplicateString(((WamRespObj*)T)->token, out);
}
static HRESULT __stdcall wam_wresp_err(void* T, void** out) { if (out) *out = 0; return S_OK; }
static HRESULT __stdcall wam_wresp_acct(void* T, void** out) {
    if (!out) return E_POINTER;
    WamRespObj* wr = (WamRespObj*)T;
    *out = wr->account ? &wr->account->vt1 : 0;
    if (wr->account) wam_acct_addref(&wr->account->vt1);
    return S_OK;
}
static HRESULT __stdcall wam_wresp_props(void* T, void** out) {
    if (!out) return E_POINTER;
    WamRespObj* wr = (WamRespObj*)T;
    *out = &wr->props->vt_map;
    wam_map_addref(&wr->props->vt_map);
    return S_OK;
}
static void* g_wam_wresp_vt[] = {
    wam_wresp_qi, wam_wresp_addref, wam_wresp_rel, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_wresp_tok, wam_wresp_err, wam_wresp_acct, wam_wresp_props
};

typedef struct {
    void* vt_vv;
    void* vt_it;
    volatile i32 ref;
    WamRespObj* item;
} WamRespVecObj;

typedef struct {
    void* vt;
    volatile i32 ref;
    WamRespVecObj* vec;
    u32 idx;
} WamRespVecIterObj;

static WamRespVecObj* wam_rvec_from(void* T) {
    void* vt = *(void**)T;
    extern void* g_wam_rvec_vt[];
    extern void* g_wam_rvec_it_vt[];
    u64 a = (u64)T;
    if (vt == g_wam_rvec_vt) return (WamRespVecObj*)a;
    if (vt == g_wam_rvec_it_vt) return (WamRespVecObj*)(a - sizeof(void*));
    return (WamRespVecObj*)a;
}
static u32 __stdcall wam_rvec_addref(void* T) { return (u32)wam_atom_inc(&wam_rvec_from(T)->ref); }
static u32 __stdcall wam_rvec_rel(void* T) {
    WamRespVecObj* v = wam_rvec_from(T);
    i32 r = wam_atom_dec(&v->ref);
    if (r <= 0) {
        if (v->item) wam_wresp_rel(v->item);
        wam_free(v);
        return 0;
    }
    return (u32)r;
}
static HRESULT __stdcall wam_rvec_qi(void* T, const GUID* r, void** pp) {
    WamRespVecObj* v = wam_rvec_from(T);
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) ||
        guid_eq(r, &IID_IVectorView_WResp) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &v->vt_vv; wam_rvec_addref(&v->vt_vv); return S_OK;
    }
    if (guid_eq(r, &IID_IIterable_WResp)) { *pp = &v->vt_it; wam_rvec_addref(&v->vt_vv); return S_OK; }
    *pp = 0; return E_NOINTERFACE;
}
static u32 __stdcall wam_rvi_addref(void* T) { return (u32)wam_atom_inc(&((WamRespVecIterObj*)T)->ref); }
static u32 __stdcall wam_rvi_rel(void* T) {
    WamRespVecIterObj* it = (WamRespVecIterObj*)T;
    i32 r = wam_atom_dec(&it->ref);
    if (r <= 0) {
        if (it->vec) wam_rvec_rel(&it->vec->vt_vv);
        wam_free(it);
        return 0;
    }
    return (u32)r;
}
static HRESULT __stdcall wam_rvi_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) ||
        guid_eq(r, &IID_IIterator_WResp) || guid_eq(r, &IID_IAgileObject)) {
        *pp = T; wam_rvi_addref(T); return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall wam_rvi_curr(void* T, void** out) {
    if (!out) return E_POINTER;
    WamRespVecIterObj* it = (WamRespVecIterObj*)T;
    if (!it->vec->item || it->idx != 0) { *out = 0; return E_BOUNDS; }
    *out = it->vec->item;
    wam_wresp_addref(*out);
    return S_OK;
}
static HRESULT __stdcall wam_rvi_has(void* T, u8* b) {
    WamRespVecIterObj* it = (WamRespVecIterObj*)T;
    if (b) *b = (it->vec->item && it->idx == 0) ? 1 : 0;
    return S_OK;
}
static HRESULT __stdcall wam_rvi_next(void* T, u8* b) {
    WamRespVecIterObj* it = (WamRespVecIterObj*)T;
    if (it->vec->item && it->idx == 0) it->idx = 1;
    if (b) *b = 0;
    return S_OK;
}
static HRESULT __stdcall wam_rvi_many(void* T, u32 cap, void** items, u32* act) {
    WamRespVecIterObj* it = (WamRespVecIterObj*)T;
    u32 n = 0;
    if (it->vec->item && it->idx == 0 && cap > 0 && items) {
        items[0] = it->vec->item;
        wam_wresp_addref(items[0]);
        it->idx = 1;
        n = 1;
    }
    if (act) *act = n;
    return S_OK;
}
static void* g_wam_rvi_vt[] = {
    wam_rvi_qi, wam_rvi_addref, wam_rvi_rel, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_rvi_curr, wam_rvi_has, wam_rvi_next, wam_rvi_many
};
static HRESULT __stdcall wam_rvec_getat(void* T, u32 idx, void** out) {
    if (!out) return E_POINTER;
    WamRespVecObj* v = wam_rvec_from(T);
    if (!v->item || idx != 0) { *out = 0; return E_BOUNDS; }
    *out = v->item;
    wam_wresp_addref(*out);
    return S_OK;
}
static HRESULT __stdcall wam_rvec_size(void* T, u32* sz) {
    if (sz) *sz = wam_rvec_from(T)->item ? 1 : 0;
    return S_OK;
}
static HRESULT __stdcall wam_rvec_idxof(void* T, void* item, u32* idx, u8* f) {
    WamRespVecObj* v = wam_rvec_from(T);
    u8 hit = (v->item && item == v->item) ? 1 : 0;
    if (idx) *idx = 0;
    if (f) *f = hit;
    return S_OK;
}
static HRESULT __stdcall wam_rvec_many(void* T, u32 start, u32 cap, void** items, u32* act) {
    WamRespVecObj* v = wam_rvec_from(T);
    u32 n = 0;
    if (v->item && start == 0 && cap > 0 && items) {
        items[0] = v->item;
        wam_wresp_addref(items[0]);
        n = 1;
    }
    if (act) *act = n;
    return S_OK;
}
static HRESULT __stdcall wam_rvec_first(void* T, void** out) {
    if (!out) return E_POINTER;
    WamRespVecObj* v = wam_rvec_from(T);
    WamRespVecIterObj* it = (WamRespVecIterObj*)wam_alloc(sizeof(WamRespVecIterObj));
    if (!it) return E_FAIL;
    it->vt = g_wam_rvi_vt;
    it->ref = 1;
    it->vec = v;
    it->idx = 0;
    wam_rvec_addref(&v->vt_vv);
    *out = it;
    return S_OK;
}
void* g_wam_rvec_vt[] = {
    wam_rvec_qi, wam_rvec_addref, wam_rvec_rel, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_rvec_getat, wam_rvec_size, wam_rvec_idxof, wam_rvec_many
};
void* g_wam_rvec_it_vt[] = {
    wam_rvec_qi, wam_rvec_addref, wam_rvec_rel, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_rvec_first
};

typedef struct {
    void* vt;
    volatile i32 ref;
    i32 status;
    WamRespVecObj* data;
} WamResultObj;

static u32 __stdcall wam_res_addref(void* T) { return (u32)wam_atom_inc(&((WamResultObj*)T)->ref); }
static u32 __stdcall wam_res_rel(void* T) {
    WamResultObj* rs = (WamResultObj*)T;
    i32 r = wam_atom_dec(&rs->ref);
    if (r <= 0) {
        if (rs->data) wam_rvec_rel(&rs->data->vt_vv);
        wam_free(rs);
        return 0;
    }
    return (u32)r;
}
static HRESULT __stdcall wam_res_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) ||
        guid_eq(r, &IID_IWebTokenRequestResult) || guid_eq(r, &IID_IAgileObject)) {
        *pp = T; wam_res_addref(T); return S_OK;
    }
    log_guid("[uwp_compat] WebTokenRequestResult unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall wam_res_data(void* T, void** out) {
    if (!out) return E_POINTER;
    WamResultObj* rs = (WamResultObj*)T;
    *out = rs->data ? &rs->data->vt_vv : 0;
    if (rs->data) wam_rvec_addref(&rs->data->vt_vv);
    return S_OK;
}
static HRESULT __stdcall wam_res_status(void* T, i32* st) {
    if (st) *st = ((WamResultObj*)T)->status;
    return S_OK;
}
static HRESULT __stdcall wam_res_err(void* T, void** out) { if (out) *out = 0; return S_OK; }
static HRESULT __stdcall wam_res_inval(void* T, void** act) { if (act) *act = 0; return S_OK; }
static void* g_wam_res_vt[] = {
    wam_res_qi, wam_res_addref, wam_res_rel, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_res_data, wam_res_status, wam_res_err, wam_res_inval
};

static WamResultObj* wam_build_token_result(void* req_iface) {
    char target_url[768];
    target_url[0] = 0;
    if (req_iface) {
        WamReqObj* q = wam_req_from(req_iface);
        void* uk = 0;
        mk_hstr(L"Url", &uk);
        void* uv = 0;
        if (q && q->props && wam_map_lookup(&q->props->vt_map, uk, &uv) == S_OK && uv) {
            wam_hstr_to_utf8(uv, target_url, sizeof(target_url));
            WindowsDeleteString(uv);
        }
        if (uk) WindowsDeleteString(uk);
    }

    WamBrokerReply rep;
    int ok = wam_fetch_broker_token(target_url, &rep);

    WamResultObj* res = (WamResultObj*)wam_alloc(sizeof(WamResultObj));
    if (!res) return 0;
    res->vt = g_wam_res_vt;
    res->ref = 1;

    WamRespVecObj* vec = (WamRespVecObj*)wam_alloc(sizeof(WamRespVecObj));
    if (!vec) { wam_res_rel(res); return 0; }
    vec->vt_vv = g_wam_rvec_vt;
    vec->vt_it = g_wam_rvec_it_vt;
    vec->ref = 1;
    res->data = vec;

    if (!ok) {
        log_raw("[uwp_compat] WAM token request -> UserInteractionRequired\r\n");
        res->status = 3; /* UserInteractionRequired */
        return res;
    }

    log_raw("[uwp_compat] WAM token request -> Success\r\n");
    res->status = 0; /* Success */

    WamReqObj* q = req_iface ? wam_req_from(req_iface) : 0;
    WamProviderObj* prov = (q && q->provider) ? q->provider : wam_prov_new(0, 0);
    if (q && q->provider) wam_prov_addref(&prov->vt1);

    WamAccountObj* acct = wam_acct_new(prov, rep.xuid, rep.gamertag);
    if (prov) wam_prov_rel(&prov->vt1);

    WamStrMap* props = wam_map_new();
    wam_map_set_utf8(props, L"XboxUserId", rep.xuid);
    wam_map_set_utf8(props, L"Gamertag", rep.gamertag[0] ? rep.gamertag : "Player");
    wam_map_set_utf8(props, L"AgeGroup", rep.age_group[0] ? rep.age_group : "Adult");
    wam_map_set_utf8(props, L"Environment", rep.environment[0] ? rep.environment : "prod");
    wam_map_set_utf8(props, L"Sandbox", rep.sandbox[0] ? rep.sandbox : "RETAIL");
    if (rep.privileges[0]) wam_map_set_utf8(props, L"Privileges", rep.privileges);

    WamRespObj* wr = (WamRespObj*)wam_alloc(sizeof(WamRespObj));
    if (wr) {
        wr->vt = g_wam_wresp_vt;
        wr->ref = 1;
        wam_utf8_to_hstr(rep.token, &wr->token);
        wr->account = acct;
        wr->props = props;
        vec->item = wr;
    } else {
        if (acct) wam_acct_rel(&acct->vt1);
        if (props) wam_map_rel(&props->vt_map);
    }
    return res;
}

/* WebAuthenticationCoreManager statics */
typedef struct {
    void* vt_act;
    void* vt_s1;
    void* vt_s2;
    void* vt_s3;
    void* vt_s4;
} WamMgrFactoryObj;
static WamMgrFactoryObj g_wam_mgr;

static HRESULT __stdcall wam_mgr_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) ||
        guid_eq(r, &IID_IActivationFactory) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_wam_mgr.vt_act; return S_OK;
    }
    if (guid_eq(r, &IID_IWebAuthCoreMgrStatics))  { *pp = &g_wam_mgr.vt_s1; return S_OK; }
    if (guid_eq(r, &IID_IWebAuthCoreMgrStatics2)) { *pp = &g_wam_mgr.vt_s2; return S_OK; }
    if (guid_eq(r, &IID_IWebAuthCoreMgrStatics3)) { *pp = &g_wam_mgr.vt_s3; return S_OK; }
    if (guid_eq(r, &IID_IWebAuthCoreMgrStatics4)) { *pp = &g_wam_mgr.vt_s4; return S_OK; }
    log_guid("[uwp_compat] WebAuthenticationCoreManager unknown QI: ", r);
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall wam_mgr_get_silent(void* T, void* req, void** op) {
    if (!op) return E_POINTER;
    log_raw("[uwp_compat] WebAuthenticationCoreManager::GetTokenSilentlyAsync\r\n");
    *op = wam_async_new(&IID_IAsyncOp_WTR, wam_build_token_result(req));
    return *op ? S_OK : E_FAIL;
}
static HRESULT __stdcall wam_mgr_get_silent_wa(void* T, void* req, void* wa, void** op) {
    if (!op) return E_POINTER;
    log_raw("[uwp_compat] WebAuthenticationCoreManager::GetTokenSilentlyWithWebAccountAsync\r\n");
    *op = wam_async_new(&IID_IAsyncOp_WTR, wam_build_token_result(req));
    return *op ? S_OK : E_FAIL;
}
static HRESULT __stdcall wam_mgr_req_tok(void* T, void* req, void** op) {
    if (!op) return E_POINTER;
    log_raw("[uwp_compat] WebAuthenticationCoreManager::RequestTokenAsync\r\n");
    *op = wam_async_new(&IID_IAsyncOp_WTR, wam_build_token_result(req));
    return *op ? S_OK : E_FAIL;
}
static HRESULT __stdcall wam_mgr_req_tok_wa(void* T, void* req, void* wa, void** op) {
    if (!op) return E_POINTER;
    log_raw("[uwp_compat] WebAuthenticationCoreManager::RequestTokenWithWebAccountAsync\r\n");
    *op = wam_async_new(&IID_IAsyncOp_WTR, wam_build_token_result(req));
    return *op ? S_OK : E_FAIL;
}
static HRESULT __stdcall wam_mgr_find_acct(void* T, void* prov, void* id, void** op) {
    if (!op) return E_POINTER;
    WamAccountObj* acct = 0;
    const u16* wid = id ? WindowsGetStringRawBuffer(id, 0) : L"";
    if (wid && wid[0]) {
        WamBrokerReply rep;
        if (wam_fetch_broker_token("", &rep)) {
            WamProviderObj* wp = prov ? wam_prov_from(prov) : wam_prov_new(0, 0);
            if (prov) wam_prov_addref(&wp->vt1);
            acct = wam_acct_new(wp, rep.xuid, rep.gamertag);
            if (wp) wam_prov_rel(&wp->vt1);
        }
    }
    *op = wam_async_new(&IID_IAsyncOp_WA, acct ? &acct->vt1 : 0);
    return *op ? S_OK : E_FAIL;
}
static HRESULT __stdcall wam_mgr_find_prov(void* T, void* id, void** op) {
    if (!op) return E_POINTER;
    log_wstr("[uwp_compat] WebAuthenticationCoreManager::FindAccountProviderAsync ", id ? WindowsGetStringRawBuffer(id, 0) : L"");
    WamProviderObj* p = wam_prov_new(id, 0);
    *op = wam_async_new(&IID_IAsyncOp_WAP, p ? &p->vt1 : 0);
    return *op ? S_OK : E_FAIL;
}
static HRESULT __stdcall wam_mgr_find_prov_auth(void* T, void* id, void* auth, void** op) {
    if (!op) return E_POINTER;
    WamProviderObj* p = wam_prov_new(id, auth);
    *op = wam_async_new(&IID_IAsyncOp_WAP, p ? &p->vt1 : 0);
    return *op ? S_OK : E_FAIL;
}
static HRESULT __stdcall wam_mgr_find_prov_user(void* T, void* id, void* auth, void* user, void** op) {
    return wam_mgr_find_prov_auth(T, id, auth, op);
}
static HRESULT __stdcall wam_mgr_mon(void* T, void* prov, void** out) { if (out) *out = 0; return E_NOTIMPL; }
static HRESULT __stdcall wam_mgr_findall(void* T, void* prov, void** op) { if (op) *op = 0; return E_NOTIMPL; }
static HRESULT __stdcall wam_mgr_findall_cid(void* T, void* prov, void* cid, void** op) { if (op) *op = 0; return E_NOTIMPL; }

static void* g_wam_mgr_act_vt[] = { wam_mgr_qi, static_addref, static_release, insp_get_iids, insp_get_rc_wam, insp_get_trust, pnp_activate_fail };
static void* g_wam_mgr_s1_vt[]  = {
    wam_mgr_qi, static_addref, static_release, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_mgr_get_silent, wam_mgr_get_silent_wa, wam_mgr_req_tok, wam_mgr_req_tok_wa,
    wam_mgr_find_acct, wam_mgr_find_prov, wam_mgr_find_prov_auth
};
static void* g_wam_mgr_s2_vt[]  = {
    wam_mgr_qi, static_addref, static_release, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_mgr_find_prov_user
};
static void* g_wam_mgr_s3_vt[]  = {
    wam_mgr_qi, static_addref, static_release, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_mgr_mon
};
static void* g_wam_mgr_s4_vt[]  = {
    wam_mgr_qi, static_addref, static_release, insp_get_iids, insp_get_rc_wam, insp_get_trust,
    wam_mgr_findall, wam_mgr_findall_cid, wam_mgr_find_prov, wam_mgr_find_prov_auth, wam_mgr_find_prov_user
};
static WamMgrFactoryObj g_wam_mgr = {
    g_wam_mgr_act_vt, g_wam_mgr_s1_vt, g_wam_mgr_s2_vt, g_wam_mgr_s3_vt, g_wam_mgr_s4_vt
};

/* Windows.Credentials factories + Windows.System.UserPicker */
static void* g_wap_f_obj;
static HRESULT __stdcall wap_f_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) ||
        guid_eq(r, &IID_IActivationFactory) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_wap_f_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static void* g_wap_f_vt[] = { wap_f_qi, static_addref, static_release, insp_get_iids, insp_get_rc_wam, insp_get_trust, pnp_activate_fail };
static void* g_wap_f_obj = g_wap_f_vt;

static void* g_upick_stat_obj;
static HRESULT __stdcall upick_qi(void* T, const GUID* r, void** pp) {
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IInspectable) ||
        guid_eq(r, &IID_IActivationFactory) || guid_eq(r, &IID_IUserPickerStatics) ||
        guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_upick_stat_obj; return S_OK;
    }
    *pp = 0; return E_NOINTERFACE;
}
static HRESULT __stdcall upick_issup(void* T, u8* v) { if (v) *v = 0; return S_OK; }
static void* g_upick_vt[] = { upick_qi, static_addref, static_release, insp_get_iids, insp_get_rc_coreapp, insp_get_trust, upick_issup };
static void* g_upick_stat_obj = g_upick_vt;

/* ======================== CLSID_FreeThreadedXMLHTTP60 (IXMLHTTPRequest2 via WinHTTP) ======================== */
#define S_FALSE_COM ((HRESULT)1L)
#define E_ABORT_COM ((HRESULT)0x80004004L)
#define E_INVALIDARG_COM ((HRESULT)0x80070057L)
#define E_OUTOFMEMORY_COM ((HRESULT)0x8007000EL)

typedef struct { u64 opaque[6]; } WinCritSec;

typedef struct {
    u32  dwStructSize;
    u16* lpszScheme;
    u32  dwSchemeLength;
    i32  nScheme;
    u16* lpszHostName;
    u32  dwHostNameLength;
    u16  nPort;
    u16* lpszUserName;
    u32  dwUserNameLength;
    u16* lpszPassword;
    u32  dwPasswordLength;
    u16* lpszUrlPath;
    u32  dwUrlPathLength;
    u16* lpszExtraInfo;
    u32  dwExtraInfoLength;
} WinHttpUrlComponentsW;

_Static_assert(sizeof(WinHttpUrlComponentsW) == 104, "URL_COMPONENTSW layout mismatch");

typedef void* (__stdcall *FnWinHttpOpen)(const u16*, u32, const u16*, const u16*, u32);
typedef int   (__stdcall *FnWinHttpCloseHandle)(void*);
typedef void* (__stdcall *FnWinHttpConnect)(void*, const u16*, u16, u32);
typedef void* (__stdcall *FnWinHttpOpenRequest)(void*, const u16*, const u16*, const u16*, const u16*, const u16**, u32);
typedef int   (__stdcall *FnWinHttpAddRequestHeaders)(void*, const u16*, u32, u32);
typedef int   (__stdcall *FnWinHttpSendRequest)(void*, const u16*, u32, void*, u32, u32, u64);
typedef int   (__stdcall *FnWinHttpReceiveResponse)(void*, void*);
typedef int   (__stdcall *FnWinHttpQueryHeaders)(void*, u32, const u16*, void*, u32*, u32*);
typedef int   (__stdcall *FnWinHttpReadData)(void*, void*, u32, u32*);
typedef int   (__stdcall *FnWinHttpCrackUrl)(const u16*, u32, u32, WinHttpUrlComponentsW*);
typedef int   (__stdcall *FnWinHttpSetTimeouts)(void*, int, int, int, int);

typedef struct {
    volatile i32 loaded;
    FnWinHttpOpen Open;
    FnWinHttpCloseHandle CloseHandle;
    FnWinHttpConnect Connect;
    FnWinHttpOpenRequest OpenRequest;
    FnWinHttpAddRequestHeaders AddRequestHeaders;
    FnWinHttpSendRequest SendRequest;
    FnWinHttpReceiveResponse ReceiveResponse;
    FnWinHttpQueryHeaders QueryHeaders;
    FnWinHttpReadData ReadData;
    FnWinHttpCrackUrl CrackUrl;
    FnWinHttpSetTimeouts SetTimeouts;
} WinHttpApi;

static WinHttpApi g_wh;

static int wh_ensure(void) {
    if (g_wh.loaded > 0) return 1;
    void* h = LoadLibraryA("winhttp.dll");
    if (!h) return 0;
    g_wh.Open = (FnWinHttpOpen)GetProcAddress(h, "WinHttpOpen");
    g_wh.CloseHandle = (FnWinHttpCloseHandle)GetProcAddress(h, "WinHttpCloseHandle");
    g_wh.Connect = (FnWinHttpConnect)GetProcAddress(h, "WinHttpConnect");
    g_wh.OpenRequest = (FnWinHttpOpenRequest)GetProcAddress(h, "WinHttpOpenRequest");
    g_wh.AddRequestHeaders = (FnWinHttpAddRequestHeaders)GetProcAddress(h, "WinHttpAddRequestHeaders");
    g_wh.SendRequest = (FnWinHttpSendRequest)GetProcAddress(h, "WinHttpSendRequest");
    g_wh.ReceiveResponse = (FnWinHttpReceiveResponse)GetProcAddress(h, "WinHttpReceiveResponse");
    g_wh.QueryHeaders = (FnWinHttpQueryHeaders)GetProcAddress(h, "WinHttpQueryHeaders");
    g_wh.ReadData = (FnWinHttpReadData)GetProcAddress(h, "WinHttpReadData");
    g_wh.CrackUrl = (FnWinHttpCrackUrl)GetProcAddress(h, "WinHttpCrackUrl");
    g_wh.SetTimeouts = (FnWinHttpSetTimeouts)GetProcAddress(h, "WinHttpSetTimeouts");
    if (!g_wh.Open || !g_wh.CloseHandle || !g_wh.Connect || !g_wh.OpenRequest ||
        !g_wh.AddRequestHeaders || !g_wh.SendRequest || !g_wh.ReceiveResponse ||
        !g_wh.QueryHeaders || !g_wh.ReadData || !g_wh.CrackUrl || !g_wh.SetTimeouts) {
        return 0;
    }
    __sync_lock_test_and_set(&g_wh.loaded, 1);
    return 1;
}

static u32 wlen_z(const u16* s) {
    u32 n = 0;
    if (!s) return 0;
    while (s[n]) n++;
    return n;
}

static u16* wdup_heap(const u16* s) {
    u32 n = wlen_z(s);
    u16* out = (u16*)wam_alloc((u64)(n + 1) * sizeof(u16));
    if (!out) return 0;
    if (n) memcpy(out, s, (u64)n * sizeof(u16));
    out[n] = 0;
    return out;
}

static u16 w_lower(u16 c) {
    return (c >= 'A' && c <= 'Z') ? (u16)(c + ('a' - 'A')) : c;
}

static int w_ieq_n(const u16* a, const u16* b, u32 n) {
    for (u32 i = 0; i < n; i++) {
        if (w_lower(a[i]) != w_lower(b[i])) return 0;
    }
    return 1;
}

static void log_xhr_hex(const char* prefix, HRESULT hr) {
    char buf[96];
    const char* hex = "0123456789abcdef";
    int p = 0;
    while (prefix[p] && p < 60) { buf[p] = prefix[p]; p++; }
    u32 v = (u32)hr;
    buf[p++] = '0'; buf[p++] = 'x';
    for (int s = 28; s >= 0; s -= 4) buf[p++] = hex[(v >> s) & 0xf];
    buf[p++] = '\r'; buf[p++] = '\n'; buf[p] = 0;
    log_raw(buf);
}

/* Thread-safe heap-backed ISequentialStream */
typedef struct {
    void* vt;
    volatile i32 ref;
    WinCritSec cs;
    u8* data;
    u32 len;
    u32 cap;
    u32 rpos;
} XhrMemStream;

static HRESULT __stdcall xhr_ms_qi(void* T, const GUID* r, void** pp) {
    if (!pp) return E_POINTER;
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_ISequentialStream) || guid_eq(r, &IID_IAgileObject)) {
        XhrMemStream* s = (XhrMemStream*)T;
        wam_atom_inc(&s->ref);
        *pp = T;
        return S_OK;
    }
    *pp = 0;
    return E_NOINTERFACE;
}
static u32 __stdcall xhr_ms_addref(void* T) {
    return (u32)wam_atom_inc(&((XhrMemStream*)T)->ref);
}
static u32 __stdcall xhr_ms_rel(void* T) {
    XhrMemStream* s = (XhrMemStream*)T;
    i32 r = wam_atom_dec(&s->ref);
    if (r <= 0) {
        DeleteCriticalSection(&s->cs);
        wam_free(s->data);
        wam_free(s);
        return 0;
    }
    return (u32)r;
}
static HRESULT __stdcall xhr_ms_read(void* T, void* pv, u32 cb, u32* pcbRead) {
    if (!pv && cb > 0) return E_POINTER;
    XhrMemStream* s = (XhrMemStream*)T;
    EnterCriticalSection(&s->cs);
    u32 avail = (s->rpos < s->len) ? (s->len - s->rpos) : 0;
    u32 take = (cb < avail) ? cb : avail;
    if (take > 0) {
        memcpy(pv, s->data + s->rpos, take);
        s->rpos += take;
    }
    LeaveCriticalSection(&s->cs);
    if (pcbRead) *pcbRead = take;
    return (take < cb) ? S_FALSE_COM : S_OK;
}
static HRESULT __stdcall xhr_ms_write(void* T, const void* pv, u32 cb, u32* pcbWritten) {
    if (!pv && cb > 0) return E_POINTER;
    XhrMemStream* s = (XhrMemStream*)T;
    if (cb == 0) {
        if (pcbWritten) *pcbWritten = 0;
        return S_OK;
    }
    EnterCriticalSection(&s->cs);
    u32 need = s->len + cb;
    if (need > s->cap) {
        u32 ncap = s->cap ? s->cap * 2 : 4096;
        while (ncap < need) ncap *= 2;
        u8* nb = s->data
            ? (u8*)HeapReAlloc(GetProcessHeap(), 0, s->data, ncap)
            : (u8*)HeapAlloc(GetProcessHeap(), 0, ncap);
        if (!nb) {
            LeaveCriticalSection(&s->cs);
            return E_OUTOFMEMORY_COM;
        }
        s->data = nb;
        s->cap = ncap;
    }
    memcpy(s->data + s->len, pv, cb);
    s->len += cb;
    LeaveCriticalSection(&s->cs);
    if (pcbWritten) *pcbWritten = cb;
    return S_OK;
}
static void* g_xhr_ms_vt[] = {
    xhr_ms_qi, xhr_ms_addref, xhr_ms_rel, xhr_ms_read, xhr_ms_write
};
static XhrMemStream* xhr_ms_new(void) {
    XhrMemStream* s = (XhrMemStream*)wam_alloc(sizeof(XhrMemStream));
    if (!s) return 0;
    s->vt = g_xhr_ms_vt;
    s->ref = 1;
    InitializeCriticalSection(&s->cs);
    return s;
}

#define XHR_MAX_HEADERS 64
typedef struct {
    u16* name;
    u16* value;
} XhrHdr;

typedef struct {
    void* vt;
    volatile i32 ref;
    volatile i32 aborted;
    WinCritSec cs;
    u16* method;
    u16* url;
    void* cb;
    void* custom_stream;
    XhrHdr req_headers[XHR_MAX_HEADERS];
    u32 req_header_count;
    u32 timeout_ms;
    u16* resp_headers;
    void* pending_body_stream;
    u64 pending_body_len;
} Xhr2Obj;

typedef u32      (__stdcall *ComAddRefFn)(void*);
typedef u32      (__stdcall *ComRelFn)(void*);
typedef HRESULT  (__stdcall *SeqReadFn)(void*, void*, u32, u32*);
typedef HRESULT  (__stdcall *SeqWriteFn)(void*, const void*, u32, u32*);
typedef HRESULT  (__stdcall *CbHdrFn)(void*, void*, u32, const u16*);
typedef HRESULT  (__stdcall *CbStreamFn)(void*, void*, void*);
typedef HRESULT  (__stdcall *CbErrFn)(void*, void*, HRESULT);

static u32 __stdcall xhr2_addref(void* T) {
    return (u32)wam_atom_inc(&((Xhr2Obj*)T)->ref);
}
static u32 __stdcall xhr2_rel(void* T) {
    Xhr2Obj* x = (Xhr2Obj*)T;
    i32 r = wam_atom_dec(&x->ref);
    if (r <= 0) {
        if (x->cb) ((ComRelFn)(*(void***)x->cb)[2])(x->cb);
        if (x->custom_stream) ((ComRelFn)(*(void***)x->custom_stream)[2])(x->custom_stream);
        if (x->pending_body_stream) ((ComRelFn)(*(void***)x->pending_body_stream)[2])(x->pending_body_stream);
        wam_free(x->method);
        wam_free(x->url);
        wam_free(x->resp_headers);
        for (u32 i = 0; i < x->req_header_count; i++) {
            wam_free(x->req_headers[i].name);
            wam_free(x->req_headers[i].value);
        }
        DeleteCriticalSection(&x->cs);
        wam_free(x);
        return 0;
    }
    return (u32)r;
}
static HRESULT __stdcall xhr2_qi(void* T, const GUID* r, void** pp) {
    if (!pp) return E_POINTER;
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IXMLHTTPRequest2) || guid_eq(r, &IID_IXMLHTTPRequest3) || guid_eq(r, &IID_IAgileObject)) {
        xhr2_addref(T);
        *pp = T;
        return S_OK;
    }
    log_guid("[uwp_compat] XHR2 unknown QI: ", r);
    *pp = 0;
    return E_NOINTERFACE;
}

static HRESULT __stdcall xhr2_open(
    void* T,
    const u16* method,
    const u16* url,
    void* pStatusCallback,
    const u16* user,
    const u16* pass,
    const u16* puser,
    const u16* ppass
) {
    if (!method || !url) return E_INVALIDARG_COM;
    Xhr2Obj* x = (Xhr2Obj*)T;
    log_wstr("[uwp_compat] XHR2::Open ", url);

    EnterCriticalSection(&x->cs);
    wam_free(x->method);
    wam_free(x->url);
    wam_free(x->resp_headers);
    x->resp_headers = 0;
    x->method = wdup_heap(method);
    x->url = wdup_heap(url);
    for (u32 i = 0; i < x->req_header_count; i++) {
        wam_free(x->req_headers[i].name);
        wam_free(x->req_headers[i].value);
    }
    x->req_header_count = 0;
    __sync_lock_test_and_set(&x->aborted, 0);
    if (x->cb) {
        ((ComRelFn)(*(void***)x->cb)[2])(x->cb);
        x->cb = 0;
    }
    if (pStatusCallback) {
        ((ComAddRefFn)(*(void***)pStatusCallback)[1])(pStatusCallback);
        x->cb = pStatusCallback;
    }
    LeaveCriticalSection(&x->cs);
    return (x->method && x->url) ? S_OK : E_OUTOFMEMORY_COM;
}

static HRESULT __stdcall xhr2_set_header(void* T, const u16* header, const u16* value) {
    if (!header || !value) return E_INVALIDARG_COM;
    Xhr2Obj* x = (Xhr2Obj*)T;
    u32 nlen = wlen_z(header);
    EnterCriticalSection(&x->cs);
    for (u32 i = 0; i < x->req_header_count; i++) {
        if (wlen_z(x->req_headers[i].name) == nlen && w_ieq_n(x->req_headers[i].name, header, nlen)) {
            wam_free(x->req_headers[i].value);
            x->req_headers[i].value = wdup_heap(value);
            LeaveCriticalSection(&x->cs);
            return x->req_headers[i].value ? S_OK : E_OUTOFMEMORY_COM;
        }
    }
    if (x->req_header_count < XHR_MAX_HEADERS) {
        u32 idx = x->req_header_count;
        x->req_headers[idx].name = wdup_heap(header);
        x->req_headers[idx].value = wdup_heap(value);
        if (x->req_headers[idx].name && x->req_headers[idx].value) {
            x->req_header_count++;
            LeaveCriticalSection(&x->cs);
            return S_OK;
        }
        wam_free(x->req_headers[idx].name);
        wam_free(x->req_headers[idx].value);
    }
    LeaveCriticalSection(&x->cs);
    return E_OUTOFMEMORY_COM;
}

static HRESULT __stdcall xhr2_set_prop(void* T, i32 prop, u64 val) {
    Xhr2Obj* x = (Xhr2Obj*)T;
    if (prop == 2 /* XHR_PROP_TIMEOUT */) {
        x->timeout_ms = (u32)(val > 0x7fffffffULL ? 0x7fffffffU : val);
    }
    return S_OK;
}
static HRESULT __stdcall xhr2_abort(void* T) {
    __sync_lock_test_and_set(&((Xhr2Obj*)T)->aborted, 1);
    return S_OK;
}
static HRESULT __stdcall xhr2_set_cookie(void* T, const void* c, u32* st) {
    if (st) *st = 0;
    return S_OK;
}
static HRESULT __stdcall xhr2_get_cookie(void* T, const u16* u, const u16* n, u32 fl, u32* cnt, void** p) {
    if (cnt) *cnt = 0;
    if (p) *p = 0;
    return S_OK;
}
static HRESULT __stdcall xhr2_set_custom_stream(void* T, void* stream) {
    Xhr2Obj* x = (Xhr2Obj*)T;
    EnterCriticalSection(&x->cs);
    if (x->custom_stream) ((ComRelFn)(*(void***)x->custom_stream)[2])(x->custom_stream);
    x->custom_stream = stream;
    if (stream) ((ComAddRefFn)(*(void***)stream)[1])(stream);
    LeaveCriticalSection(&x->cs);
    return S_OK;
}
static HRESULT __stdcall xhr2_get_all_headers(void* T, u16** ppHeaders) {
    if (!ppHeaders) return E_POINTER;
    Xhr2Obj* x = (Xhr2Obj*)T;
    EnterCriticalSection(&x->cs);
    const u16* src = x->resp_headers ? x->resp_headers : L"";
    u32 n = wlen_z(src);
    u16* dst = (u16*)CoTaskMemAlloc((u64)(n + 1) * sizeof(u16));
    if (dst) {
        if (n) memcpy(dst, src, (u64)n * sizeof(u16));
        dst[n] = 0;
    }
    LeaveCriticalSection(&x->cs);
    *ppHeaders = dst;
    return dst ? S_OK : E_OUTOFMEMORY_COM;
}
static HRESULT __stdcall xhr2_get_header(void* T, const u16* header, u16** ppValue) {
    if (!ppValue) return E_POINTER;
    *ppValue = 0;
    if (!header || !header[0]) return E_INVALIDARG_COM;
    Xhr2Obj* x = (Xhr2Obj*)T;
    u32 nlen = wlen_z(header);

    EnterCriticalSection(&x->cs);
    const u16* h = x->resp_headers;
    if (h) {
        while (*h) {
            const u16* line = h;
            while (*h && *h != '\r' && *h != '\n') h++;
            u32 llen = (u32)(h - line);
            if (llen > nlen && line[nlen] == ':' && w_ieq_n(line, header, nlen)) {
                u32 vstart = nlen + 1;
                while (vstart < llen && (line[vstart] == ' ' || line[vstart] == '\t')) vstart++;
                u32 vlen = llen - vstart;
                u16* out = (u16*)CoTaskMemAlloc((u64)(vlen + 1) * sizeof(u16));
                if (!out) {
                    LeaveCriticalSection(&x->cs);
                    return E_OUTOFMEMORY_COM;
                }
                if (vlen) memcpy(out, line + vstart, (u64)vlen * sizeof(u16));
                out[vlen] = 0;
                LeaveCriticalSection(&x->cs);
                *ppValue = out;
                return S_OK;
            }
            while (*h == '\r' || *h == '\n') h++;
        }
    }
    LeaveCriticalSection(&x->cs);
    return (HRESULT)0x80072F76L; /* HRESULT_FROM_WIN32(ERROR_WINHTTP_HEADER_NOT_FOUND) */
}

static HRESULT xhr_win32_err_to_hr(void) {
    u32 err = GetLastError();
    if (!err) return E_FAIL;
    return (HRESULT)(0x80070000U | (err & 0xffffU));
}

static u32 __stdcall xhr2_worker_proc(void* param) {
    Xhr2Obj* x = (Xhr2Obj*)param;
    void* body_stream = 0;
    u64 body_len_hint = 0;
    void* cb = 0;
    void* custom_stream = 0;
    u16* method = 0;
    u16* url = 0;
    XhrHdr hdrs[XHR_MAX_HEADERS];
    u32 hdr_cnt = 0;
    u32 timeout_ms = 0;

    EnterCriticalSection(&x->cs);
    method = wdup_heap(x->method);
    url = wdup_heap(x->url);
    cb = x->cb;
    if (cb) ((ComAddRefFn)(*(void***)cb)[1])(cb);
    custom_stream = x->custom_stream;
    if (custom_stream) ((ComAddRefFn)(*(void***)custom_stream)[1])(custom_stream);
    body_stream = x->pending_body_stream;
    body_len_hint = x->pending_body_len;
    x->pending_body_stream = 0;
    x->pending_body_len = 0;
    hdr_cnt = x->req_header_count;
    for (u32 i = 0; i < hdr_cnt; i++) {
        hdrs[i].name = wdup_heap(x->req_headers[i].name);
        hdrs[i].value = wdup_heap(x->req_headers[i].value);
    }
    timeout_ms = x->timeout_ms;
    LeaveCriticalSection(&x->cs);

    HRESULT fail_hr = E_FAIL;
    void *hSess = 0, *hConn = 0, *hReq = 0;
    u8* req_body = 0;
    u32 req_body_len = 0;
    XhrMemStream* mem_stream = 0;
    u16* full_obj = 0;
    u16* raw_hdrs = 0;

    if (!wh_ensure() || !method || !url) {
        fail_hr = E_FAIL;
        goto fail;
    }
    if (x->aborted) {
        fail_hr = E_ABORT_COM;
        goto fail;
    }

    if (body_stream) {
        u32 cap = (body_len_hint > 0 && body_len_hint <= 32U * 1024U * 1024U) ? (u32)body_len_hint : 4096U;
        req_body = (u8*)HeapAlloc(GetProcessHeap(), 0, cap ? cap : 1);
        if (!req_body) {
            fail_hr = E_OUTOFMEMORY_COM;
            goto fail;
        }
        SeqReadFn read_fn = (SeqReadFn)(*(void***)body_stream)[3];
        for (;;) {
            if (x->aborted) { fail_hr = E_ABORT_COM; goto fail; }
            if (body_len_hint > 0 && req_body_len >= (u32)body_len_hint) break;
            if (req_body_len >= cap) {
                u32 ncap = cap * 2;
                u8* nb = (u8*)HeapReAlloc(GetProcessHeap(), 0, req_body, ncap);
                if (!nb) { fail_hr = E_OUTOFMEMORY_COM; goto fail; }
                req_body = nb;
                cap = ncap;
            }
            u32 chunk = cap - req_body_len;
            u32 got = 0;
            HRESULT rhr = read_fn(body_stream, req_body + req_body_len, chunk, &got);
            req_body_len += got;
            if (rhr != S_OK || got == 0) break;
        }
        ((ComRelFn)(*(void***)body_stream)[2])(body_stream);
        body_stream = 0;
    }

    u16 scheme_buf[16];
    u16 host_buf[512];
    u16 path_buf[4096];
    u16 extra_buf[4096];
    scheme_buf[0] = 0; host_buf[0] = 0; path_buf[0] = 0; extra_buf[0] = 0;

    WinHttpUrlComponentsW uc;
    memset(&uc, 0, sizeof(uc));
    uc.dwStructSize = (u32)sizeof(uc);
    uc.lpszScheme = scheme_buf; uc.dwSchemeLength = 16;
    uc.lpszHostName = host_buf; uc.dwHostNameLength = 512;
    uc.lpszUrlPath = path_buf;  uc.dwUrlPathLength = 4096;
    uc.lpszExtraInfo = extra_buf; uc.dwExtraInfoLength = 4096;

    if (!g_wh.CrackUrl(url, wlen_z(url), 0, &uc)) {
        fail_hr = xhr_win32_err_to_hr();
        goto fail;
    }

    u32 plen = wlen_z(path_buf);
    u32 elen = wlen_z(extra_buf);
    full_obj = (u16*)wam_alloc((u64)(plen + elen + 4) * sizeof(u16));
    if (!full_obj) { fail_hr = E_OUTOFMEMORY_COM; goto fail; }
    if (plen == 0) {
        full_obj[0] = '/';
        if (elen) memcpy(full_obj + 1, extra_buf, (u64)elen * sizeof(u16));
        full_obj[1 + elen] = 0;
    } else {
        memcpy(full_obj, path_buf, (u64)plen * sizeof(u16));
        if (elen) memcpy(full_obj + plen, extra_buf, (u64)elen * sizeof(u16));
        full_obj[plen + elen] = 0;
    }

    hSess = g_wh.Open(L"Minecraft-UWP/1.16", 0 /*WINHTTP_ACCESS_TYPE_DEFAULT_PROXY*/, 0, 0, 0);
    if (!hSess) { fail_hr = xhr_win32_err_to_hr(); goto fail; }
    if (timeout_ms > 0) {
        int t = (int)timeout_ms;
        g_wh.SetTimeouts(hSess, t, t, t, t);
    }

    u16 port = uc.nPort ? uc.nPort : (uc.nScheme == 2 ? 443 : 80);
    hConn = g_wh.Connect(hSess, host_buf, port, 0);
    if (!hConn) { fail_hr = xhr_win32_err_to_hr(); goto fail; }

    u32 req_flags = (uc.nScheme == 2) ? 0x00800000U /*WINHTTP_FLAG_SECURE*/ : 0U;
    hReq = g_wh.OpenRequest(hConn, method, full_obj, 0, 0, 0, req_flags);
    if (!hReq) { fail_hr = xhr_win32_err_to_hr(); goto fail; }

    for (u32 i = 0; i < hdr_cnt; i++) {
        if (!hdrs[i].name || !hdrs[i].value) continue;
        u32 nl = wlen_z(hdrs[i].name);
        u32 vl = wlen_z(hdrs[i].value);
        u16* line = (u16*)wam_alloc((u64)(nl + vl + 8) * sizeof(u16));
        if (line) {
            memcpy(line, hdrs[i].name, (u64)nl * sizeof(u16));
            line[nl] = ':'; line[nl + 1] = ' ';
            memcpy(line + nl + 2, hdrs[i].value, (u64)vl * sizeof(u16));
            line[nl + 2 + vl] = '\r';
            line[nl + 3 + vl] = '\n';
            line[nl + 4 + vl] = 0;
            g_wh.AddRequestHeaders(hReq, line, (u32)-1, 0x20000000U | 0x80000000U);
            wam_free(line);
        }
    }

    if (x->aborted) { fail_hr = E_ABORT_COM; goto fail; }
    if (!g_wh.SendRequest(hReq, 0, 0, req_body_len ? req_body : 0, req_body_len, req_body_len, 0)) {
        fail_hr = xhr_win32_err_to_hr();
        goto fail;
    }
    if (!g_wh.ReceiveResponse(hReq, 0)) {
        fail_hr = xhr_win32_err_to_hr();
        goto fail;
    }

    u32 status_code = 0;
    u32 sc_sz = sizeof(status_code);
    g_wh.QueryHeaders(hReq, 19U | 0x20000000U, 0, &status_code, &sc_sz, 0);

    u16 status_text[128];
    status_text[0] = 0;
    u32 st_sz = sizeof(status_text);
    if (!g_wh.QueryHeaders(hReq, 20U, 0, status_text, &st_sz, 0)) {
        status_text[0] = 'O'; status_text[1] = 'K'; status_text[2] = 0;
    }

    u32 rh_sz = 0;
    g_wh.QueryHeaders(hReq, 22U /*WINHTTP_QUERY_RAW_HEADERS_CRLF*/, 0, 0, &rh_sz, 0);
    if (rh_sz > 0) {
        raw_hdrs = (u16*)wam_alloc(rh_sz + sizeof(u16));
        if (raw_hdrs && g_wh.QueryHeaders(hReq, 22U, 0, raw_hdrs, &rh_sz, 0)) {
            raw_hdrs[rh_sz / sizeof(u16)] = 0;
            u16* body_hdrs = raw_hdrs;
            if (w_ieq_n(body_hdrs, L"HTTP/", 5)) {
                while (*body_hdrs && *body_hdrs != '\n') body_hdrs++;
                if (*body_hdrs == '\n') body_hdrs++;
            }
            u16* stored = wdup_heap(body_hdrs);
            EnterCriticalSection(&x->cs);
            wam_free(x->resp_headers);
            x->resp_headers = stored;
            LeaveCriticalSection(&x->cs);
        }
    }

    if (cb) {
        ((CbHdrFn)(*(void***)cb)[4])(cb, x, status_code, status_text);
    }

    void* active_stream = custom_stream;
    if (!active_stream) {
        mem_stream = xhr_ms_new();
        if (!mem_stream) { fail_hr = E_OUTOFMEMORY_COM; goto fail; }
        active_stream = mem_stream;
    }

    u8 rbuf[16384];
    u64 total_rx = 0;
    for (;;) {
        if (x->aborted) { fail_hr = E_ABORT_COM; goto fail; }
        u32 avail = 0;
        if (!g_wh.ReadData(hReq, rbuf, sizeof(rbuf), &avail)) {
            fail_hr = xhr_win32_err_to_hr();
            goto fail;
        }
        if (avail == 0) break;
        total_rx += avail;
        u32 wr = 0;
        HRESULT whr = ((SeqWriteFn)(*(void***)active_stream)[4])(active_stream, rbuf, avail, &wr);
        if (whr < 0) { fail_hr = whr; goto fail; }
        if (cb) {
            ((CbStreamFn)(*(void***)cb)[5])(cb, x, active_stream);
        }
    }

    log_xhr_hex("[uwp_compat] XHR2::Done status=", (HRESULT)status_code);
    log_xhr_hex("[uwp_compat] XHR2::Done bytes=", (HRESULT)total_rx);
    if (cb) {
        ((CbStreamFn)(*(void***)cb)[6])(cb, x, active_stream);
    }
    goto cleanup;

fail:
    log_xhr_hex("[uwp_compat] XHR2::OnError hr=", fail_hr);
    if (cb) {
        ((CbErrFn)(*(void***)cb)[7])(cb, x, fail_hr);
    }

cleanup:
    if (hReq) g_wh.CloseHandle(hReq);
    if (hConn) g_wh.CloseHandle(hConn);
    if (hSess) g_wh.CloseHandle(hSess);
    if (req_body) HeapFree(GetProcessHeap(), 0, req_body);
    if (mem_stream) xhr_ms_rel(mem_stream);
    if (body_stream) ((ComRelFn)(*(void***)body_stream)[2])(body_stream);
    if (custom_stream) ((ComRelFn)(*(void***)custom_stream)[2])(custom_stream);
    if (cb) ((ComRelFn)(*(void***)cb)[2])(cb);
    wam_free(full_obj);
    wam_free(raw_hdrs);
    wam_free(method);
    wam_free(url);
    for (u32 i = 0; i < hdr_cnt; i++) {
        wam_free(hdrs[i].name);
        wam_free(hdrs[i].value);
    }
    xhr2_rel(x);
    return 0;
}

static HRESULT __stdcall xhr2_send(void* T, void* pBody, u64 cbBody) {
    Xhr2Obj* x = (Xhr2Obj*)T;
    EnterCriticalSection(&x->cs);
    if (x->pending_body_stream) {
        ((ComRelFn)(*(void***)x->pending_body_stream)[2])(x->pending_body_stream);
        x->pending_body_stream = 0;
    }
    x->pending_body_stream = pBody;
    x->pending_body_len = cbBody;
    if (pBody) ((ComAddRefFn)(*(void***)pBody)[1])(pBody);
    LeaveCriticalSection(&x->cs);

    xhr2_addref(x);
    void* th = CreateThread(0, 0, xhr2_worker_proc, x, 0, 0);
    if (!th) {
        xhr2_rel(x);
        return xhr_win32_err_to_hr();
    }
    CloseHandle(th);
    return S_OK;
}

static HRESULT __stdcall xhr2_set_client_cert(void* T, u32 cnt, const void* hashes, const u16* pin) {
    return S_OK;
}

static void* g_xhr2_vt[] = {
    xhr2_qi, xhr2_addref, xhr2_rel,
    xhr2_open, xhr2_send, xhr2_abort,
    xhr2_set_cookie, xhr2_set_custom_stream,
    xhr2_set_prop, xhr2_set_header,
    xhr2_get_all_headers, xhr2_get_cookie, xhr2_get_header,
    xhr2_set_client_cert
};

static Xhr2Obj* xhr2_new(void) {
    Xhr2Obj* x = (Xhr2Obj*)wam_alloc(sizeof(Xhr2Obj));
    if (!x) return 0;
    x->vt = g_xhr2_vt;
    x->ref = 1;
    InitializeCriticalSection(&x->cs);
    return x;
}

/* IClassFactory for CLSID_FreeThreadedXMLHTTP60 */
static void* g_xhr2_cf_obj;
static HRESULT __stdcall xhr2_cf_qi(void* T, const GUID* r, void** pp) {
    if (!pp) return E_POINTER;
    if (guid_eq(r, &IID_IUnknown) || guid_eq(r, &IID_IClassFactory) || guid_eq(r, &IID_IAgileObject)) {
        *pp = &g_xhr2_cf_obj;
        return S_OK;
    }
    *pp = 0;
    return E_NOINTERFACE;
}
static HRESULT __stdcall xhr2_cf_create(void* T, void* pUnkOuter, const GUID* riid, void** ppv) {
    if (!ppv) return E_POINTER;
    *ppv = 0;
    if (pUnkOuter) return (HRESULT)0x80040110L; /* CLASS_E_NOAGGREGATION */
    Xhr2Obj* x = xhr2_new();
    if (!x) return E_OUTOFMEMORY_COM;
    HRESULT hr = xhr2_qi(x, riid, ppv);
    xhr2_rel(x);
    return hr;
}
static HRESULT __stdcall xhr2_cf_lock(void* T, int fLock) { return S_OK; }
static void* g_xhr2_cf_vt[] = {
    xhr2_cf_qi, static_addref, static_release, xhr2_cf_create, xhr2_cf_lock
};
static void* g_xhr2_cf_obj = g_xhr2_cf_vt;

HRESULT __stdcall DllGetClassObject(const GUID* rclsid, const GUID* riid, void** ppv) {
    if (!ppv) return E_POINTER;
    *ppv = 0;
    if (!rclsid || !riid) return E_INVALIDARG_COM;
    if (guid_eq(rclsid, &CLSID_FreeThreadedXMLHTTP60)) {
        log_raw("[uwp_compat] DllGetClassObject: CLSID_FreeThreadedXMLHTTP60\r\n");
        return xhr2_cf_qi(&g_xhr2_cf_obj, riid, ppv);
    }
    log_guid("[uwp_compat] DllGetClassObject unknown CLSID: ", rclsid);
    return CLASS_E_CLASSNOTAVAILABLE;
}

/* ======================== DllGetActivationFactory ======================== */
HRESULT __stdcall DllGetActivationFactory(void* activatableClassId, void** factory) {
    if (!activatableClassId || !factory) return E_POINTER;
    const u16* cls = WindowsGetStringRawBuffer(activatableClassId, 0);
    log_wstr("[uwp_compat] DllGetActivationFactory: ", cls);

    if (wstr_eq(cls, L"Windows.Devices.Enumeration.Pnp.PnpObject")) {
        *factory = &g_pnp_f.vt_act;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.ApplicationModel.Core.CoreApplication")) {
        *factory = &g_ca.vt_1;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.UI.Core.CoreWindow")) {
        *factory = &g_cw_stat_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.UI.Core.CoreCursor")) {
        *factory = &g_ccurf_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.UI.ViewManagement.ApplicationView")) {
        *factory = &g_avs.vt_s2;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.Graphics.Display.DisplayInformation")) {
        *factory = &g_di_stat_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.Foundation.Metadata.ApiInformation")) {
        *factory = &g_api_stat_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.System.Profile.AnalyticsInfo")) {
        *factory = &g_anal_stat_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.UI.Core.SystemNavigationManager")) {
        *factory = &g_snm_stat_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.Devices.Input.MouseDevice")) {
        *factory = &g_mds_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.UI.Input.PointerVisualizationSettings")) {
        *factory = &g_pvs_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.UI.ViewManagement.ApplicationViewScaling")) {
        *factory = &g_avs_scale_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.UI.ViewManagement.InputPane")) {
        *factory = &g_ips_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.ApplicationModel.Preview.Holographic.HolographicApplicationPreview")) {
        *factory = &g_holo_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.ApplicationModel.Resources.Core.ResourceContext")) {
        *factory = &g_rcf.vt_act;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.Devices.Input.MouseCapabilities")) {
        *factory = &g_mcf_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.System.MemoryManager")) {
        *factory = &g_mm.vt1;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.System.Threading.ThreadPoolTimer")) {
        *factory = &g_tps_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.Foundation.Diagnostics.LoggingChannel") ||
        wstr_eq(cls, L"Windows.Foundation.Diagnostics.LoggingFields")) {
        *factory = &g_logf_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.ApplicationModel.DataTransfer.Clipboard") ||
        wstr_eq(cls, L"Windows.ApplicationModel.DataTransfer.StandardDataFormats")) {
        *factory = &g_clip_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.ApplicationModel.Package")) {
        *factory = &g_pkg_stat_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.Storage.ApplicationData")) {
        *factory = &g_ad_stat_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.System.Profile.HardwareIdentification")) {
        *factory = &g_hwid_stat_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.Networking.Connectivity.NetworkInformation")) {
        *factory = &g_net_stat_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.Storage.Streams.DataReader")) {
        *factory = &g_drs_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.Security.Cryptography.Core.MacAlgorithmNames")) {
        *factory = &g_mac_names_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.Security.Cryptography.Core.MacAlgorithmProvider")) {
        *factory = &g_macp_stat_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.Security.Cryptography.Core.CryptographicEngine")) {
        *factory = &g_ceng_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.Security.Cryptography.DataProtection.DataProtectionProvider")) {
        *factory = &g_dppf_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.Security.Cryptography.CryptographicBuffer")) {
        *factory = &g_cbuf_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.System.User")) {
        *factory = &g_usr_stat_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.System.UserPicker")) {
        *factory = &g_upick_stat_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.Security.Authentication.Web.Core.WebAuthenticationCoreManager")) {
        *factory = &g_wam_mgr.vt_act;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.Security.Authentication.Web.Core.WebTokenRequest")) {
        *factory = &g_wam_req_factory.vt_act;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.Security.Credentials.WebAccountProvider") ||
        wstr_eq(cls, L"Windows.Security.Credentials.WebAccount")) {
        *factory = &g_wap_f_obj;
        return S_OK;
    }
    if (wstr_eq(cls, L"Windows.ApplicationModel.Store.CurrentApp")) {
        *factory = &g_current_app_obj;
        return S_OK;
    }
    *factory = 0;
    return CLASS_E_CLASSNOTAVAILABLE;
}

HRESULT __stdcall DllCanUnloadNow(void) { return 1 /*S_FALSE*/; }

int __stdcall DllMain(void* h, u32 r, void* p) { return 1; }
