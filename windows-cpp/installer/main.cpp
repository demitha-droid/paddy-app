#include <windows.h>
#include <objbase.h>
#include <shlobj.h>
#include <shobjidl.h>
#include <shellapi.h>
#include <filesystem>
#include <string>

namespace fs = std::filesystem;

namespace {

constexpr int ID_BTN_INSTALL = 1001;
constexpr int ID_BTN_UNINSTALL = 1002;
constexpr int ID_BTN_CLOSE = 1003;
constexpr int ID_LBL_STATUS = 1004;

HWND g_status_label = nullptr;
HFONT g_font_title = nullptr;
HFONT g_font_body = nullptr;

std::wstring get_known_dir(int csidl) {
    wchar_t buf[MAX_PATH] = {};
    if (SUCCEEDED(SHGetFolderPathW(nullptr, csidl, nullptr, SHGFP_TYPE_CURRENT, buf))) {
        return std::wstring(buf);
    }
    return L"";
}

std::wstring get_install_dir() {
    std::wstring local = get_known_dir(CSIDL_LOCAL_APPDATA);
    if (local.empty()) return L"";
    return local + L"\\Programs\\PaddyStoreCpp";
}

std::wstring get_self_dir() {
    wchar_t buf[MAX_PATH] = {};
    DWORD len = GetModuleFileNameW(nullptr, buf, MAX_PATH);
    if (len == 0) return L"";
    return fs::path(std::wstring(buf, len)).parent_path().wstring();
}

bool create_shortcut(const std::wstring& lnk_path, const std::wstring& target_exe, const std::wstring& work_dir, const std::wstring& desc) {
    IShellLinkW* psl = nullptr;
    HRESULT hr = CoCreateInstance(CLSID_ShellLink, nullptr, CLSCTX_INPROC_SERVER, IID_IShellLinkW, reinterpret_cast<void**>(&psl));
    if (FAILED(hr) || !psl) return false;

    psl->SetPath(target_exe.c_str());
    psl->SetWorkingDirectory(work_dir.c_str());
    psl->SetDescription(desc.c_str());
    psl->SetIconLocation(target_exe.c_str(), 0);

    IPersistFile* ppf = nullptr;
    hr = psl->QueryInterface(IID_IPersistFile, reinterpret_cast<void**>(&ppf));
    bool ok = false;
    if (SUCCEEDED(hr) && ppf) {
        ok = SUCCEEDED(ppf->Save(lnk_path.c_str(), TRUE));
        ppf->Release();
    }
    psl->Release();
    return ok;
}

void set_status(const wchar_t* msg) {
    if (g_status_label) SetWindowTextW(g_status_label, msg);
}

void do_install(HWND hwnd) {
    std::wstring src_exe = get_self_dir() + L"\\PaddyStoreCpp.exe";
    if (!fs::exists(src_exe)) {
        MessageBoxW(hwnd,
                    L"Could not find PaddyStoreCpp.exe next to this installer.\nKeep both files in the same folder and try again.",
                    L"Paddy Store (C++) Setup", MB_ICONERROR | MB_OK);
        return;
    }

    std::wstring install_dir = get_install_dir();
    if (install_dir.empty()) {
        MessageBoxW(hwnd, L"Unable to resolve LocalAppData folder.", L"Paddy Store (C++) Setup", MB_ICONERROR | MB_OK);
        return;
    }

    std::error_code ec;
    fs::create_directories(install_dir, ec);
    if (ec) {
        MessageBoxW(hwnd, L"Failed to create installation folder.", L"Paddy Store (C++) Setup", MB_ICONERROR | MB_OK);
        return;
    }

    std::wstring dst_exe = install_dir + L"\\PaddyStoreCpp.exe";
    if (!CopyFileW(src_exe.c_str(), dst_exe.c_str(), FALSE)) {
        MessageBoxW(hwnd,
                    L"Could not copy PaddyStoreCpp.exe. If the app is currently running, close it and try again.",
                    L"Paddy Store (C++) Setup", MB_ICONERROR | MB_OK);
        return;
    }

    std::wstring desktop = get_known_dir(CSIDL_DESKTOPDIRECTORY);
    if (!desktop.empty()) {
        create_shortcut(desktop + L"\\Paddy Store (C++).lnk", dst_exe, install_dir, L"Paddy Store Management (C++)");
    }

    std::wstring programs = get_known_dir(CSIDL_PROGRAMS);
    if (!programs.empty()) {
        create_shortcut(programs + L"\\Paddy Store (C++).lnk", dst_exe, install_dir, L"Paddy Store Management (C++)");
    }

    set_status(L"Installed! Shortcuts created on Desktop and Start Menu.");
    int resp = MessageBoxW(hwnd,
                           L"Paddy Store (C++) has been installed.\n\nLaunch it now?",
                           L"Setup Complete", MB_ICONINFORMATION | MB_YESNO);
    if (resp == IDYES) {
        ShellExecuteW(nullptr, L"open", dst_exe.c_str(), nullptr, install_dir.c_str(), SW_SHOWNORMAL);
    }
}

void do_uninstall(HWND hwnd) {
    int resp = MessageBoxW(hwnd,
                           L"Remove Paddy Store (C++) program files and shortcuts?\n\nYour store database (%LOCALAPPDATA%\\PaddyStoreCpp) will NOT be deleted.",
                           L"Confirm Uninstall", MB_ICONQUESTION | MB_YESNO);
    if (resp != IDYES) return;

    std::wstring desktop = get_known_dir(CSIDL_DESKTOPDIRECTORY);
    if (!desktop.empty()) DeleteFileW((desktop + L"\\Paddy Store (C++).lnk").c_str());

    std::wstring programs = get_known_dir(CSIDL_PROGRAMS);
    if (!programs.empty()) DeleteFileW((programs + L"\\Paddy Store (C++).lnk").c_str());

    std::wstring install_dir = get_install_dir();
    if (!install_dir.empty()) {
        std::error_code ec;
        fs::remove_all(install_dir, ec);
    }
    set_status(L"Uninstalled. Your store data folder was kept safe.");
    MessageBoxW(hwnd, L"Paddy Store (C++) has been uninstalled.", L"Uninstall Complete", MB_ICONINFORMATION | MB_OK);
}

LRESULT CALLBACK wnd_proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    switch (msg) {
        case WM_CREATE: {
            g_font_title = CreateFontW(-20, 0, 0, 0, FW_SEMIBOLD, FALSE, FALSE, FALSE, DEFAULT_CHARSET,
                                       OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH, L"Segoe UI");
            g_font_body = CreateFontW(-14, 0, 0, 0, FW_NORMAL, FALSE, FALSE, FALSE, DEFAULT_CHARSET,
                                      OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH, L"Segoe UI");

            HWND title = CreateWindowExW(0, L"STATIC", L"Paddy Store (C++) Setup",
                                         WS_CHILD | WS_VISIBLE, 28, 22, 390, 30, hwnd, nullptr, nullptr, nullptr);
            SendMessageW(title, WM_SETFONT, reinterpret_cast<WPARAM>(g_font_title), TRUE);

            HWND desc = CreateWindowExW(0, L"STATIC",
                                        L"Installs the native C++20 / Direct2D build side-by-side\nwith the Rust app. Uses its own separate data folder:\n%LOCALAPPDATA%\\PaddyStoreCpp\\",
                                        WS_CHILD | WS_VISIBLE, 28, 60, 400, 62, hwnd, nullptr, nullptr, nullptr);
            SendMessageW(desc, WM_SETFONT, reinterpret_cast<WPARAM>(g_font_body), TRUE);

            g_status_label = CreateWindowExW(0, L"STATIC", L"Ready to install to %LOCALAPPDATA%\\Programs\\PaddyStoreCpp",
                                             WS_CHILD | WS_VISIBLE, 28, 128, 400, 24, hwnd,
                                             reinterpret_cast<HMENU>(ID_LBL_STATUS), nullptr, nullptr);
            SendMessageW(g_status_label, WM_SETFONT, reinterpret_cast<WPARAM>(g_font_body), TRUE);

            HWND btn_inst = CreateWindowExW(0, L"BUTTON", L"Install",
                                            WS_CHILD | WS_VISIBLE | BS_DEFPUSHBUTTON, 28, 168, 124, 34, hwnd,
                                            reinterpret_cast<HMENU>(ID_BTN_INSTALL), nullptr, nullptr);
            SendMessageW(btn_inst, WM_SETFONT, reinterpret_cast<WPARAM>(g_font_body), TRUE);

            HWND btn_uninst = CreateWindowExW(0, L"BUTTON", L"Uninstall",
                                              WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON, 164, 168, 124, 34, hwnd,
                                              reinterpret_cast<HMENU>(ID_BTN_UNINSTALL), nullptr, nullptr);
            SendMessageW(btn_uninst, WM_SETFONT, reinterpret_cast<WPARAM>(g_font_body), TRUE);

            HWND btn_close = CreateWindowExW(0, L"BUTTON", L"Close",
                                             WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON, 300, 168, 124, 34, hwnd,
                                             reinterpret_cast<HMENU>(ID_BTN_CLOSE), nullptr, nullptr);
            SendMessageW(btn_close, WM_SETFONT, reinterpret_cast<WPARAM>(g_font_body), TRUE);
            return 0;
        }
        case WM_CTLCOLORSTATIC: {
            HDC hdc = reinterpret_cast<HDC>(wp);
            SetBkMode(hdc, TRANSPARENT);
            return reinterpret_cast<LRESULT>(GetSysColorBrush(COLOR_WINDOW));
        }
        case WM_COMMAND:
            switch (LOWORD(wp)) {
                case ID_BTN_INSTALL:   do_install(hwnd);   return 0;
                case ID_BTN_UNINSTALL: do_uninstall(hwnd); return 0;
                case ID_BTN_CLOSE:     DestroyWindow(hwnd); return 0;
            }
            break;
        case WM_DESTROY:
            if (g_font_title) DeleteObject(g_font_title);
            if (g_font_body) DeleteObject(g_font_body);
            PostQuitMessage(0);
            return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

} // namespace

int WINAPI WinMain(HINSTANCE hInst, HINSTANCE, LPSTR, int nShowCmd) {
    CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);

    const wchar_t* cls_name = L"PaddyStoreCppSetupWnd";
    WNDCLASSEXW wc = {};
    wc.cbSize = sizeof(wc);
    wc.lpfnWndProc = wnd_proc;
    wc.hInstance = hInst;
    wc.hIcon = LoadIconW(hInst, MAKEINTRESOURCEW(1));
    wc.hCursor = LoadCursorW(nullptr, IDC_ARROW);
    wc.hbrBackground = GetSysColorBrush(COLOR_WINDOW);
    wc.lpszClassName = cls_name;
    RegisterClassExW(&wc);

    int w = 468, h = 258;
    int sx = (GetSystemMetrics(SM_CXSCREEN) - w) / 2;
    int sy = (GetSystemMetrics(SM_CYSCREEN) - h) / 2;

    HWND hwnd = CreateWindowExW(0, cls_name, L"Paddy Store (C++) Setup",
                                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                                sx, sy, w, h, nullptr, nullptr, hInst, nullptr);
    ShowWindow(hwnd, nShowCmd);
    UpdateWindow(hwnd);

    MSG msg;
    while (GetMessageW(&msg, nullptr, 0, 0) > 0) {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }

    CoUninitialize();
    return 0;
}
