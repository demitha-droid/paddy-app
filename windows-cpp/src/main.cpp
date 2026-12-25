#include "d2d_app.hpp"
#include "win32_dialogs.hpp"

#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <shlobj.h>
#include <windowsx.h>
#include <string>

static ps::PaddyStoreD2DApp* g_app = nullptr;

static std::string get_data_dir() {
    wchar_t* path = nullptr;
    if (SUCCEEDED(SHGetKnownFolderPath(FOLDERID_LocalAppData, 0, nullptr, &path)) && path) {
        std::string s = ps::ui::wide_to_utf8(path) + "\\PaddyStoreCpp";
        CoTaskMemFree(path);
        return s;
    }
    return "data";
}

static LRESULT CALLBACK MainWndProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    switch (msg) {
        case WM_SIZE:
            if (g_app) g_app->on_resize(LOWORD(lp), HIWORD(lp));
            return 0;
        case WM_PAINT: {
            PAINTSTRUCT ps_paint{};
            BeginPaint(hwnd, &ps_paint);
            if (g_app) g_app->on_paint();
            EndPaint(hwnd, &ps_paint);
            return 0;
        }
        case WM_MOUSEMOVE:
            if (g_app) g_app->on_mouse_move(GET_X_LPARAM(lp), GET_Y_LPARAM(lp));
            return 0;
        case WM_LBUTTONDOWN:
            if (g_app) g_app->on_lbutton_down(GET_X_LPARAM(lp), GET_Y_LPARAM(lp));
            return 0;
        case WM_MOUSEWHEEL:
            if (g_app) g_app->on_mouse_wheel(GET_WHEEL_DELTA_WPARAM(wp));
            return 0;
        case WM_TIMER:
            if (g_app) g_app->on_timer();
            return 0;
        case WM_COMMAND:
            if (g_app) g_app->on_command(wp, lp);
            return 0;
        case WM_CTLCOLOREDIT:
            if (g_app) return g_app->on_ctlcoloredit(reinterpret_cast<HDC>(wp));
            break;
        case WM_DESTROY:
            PostQuitMessage(0);
            return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

int WINAPI WinMain(HINSTANCE hInst, HINSTANCE, LPSTR, int nCmdShow) {
    CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);

    WNDCLASSEXW wc{};
    wc.cbSize = sizeof(wc);
    wc.lpfnWndProc = MainWndProc;
    wc.hInstance = hInst;
    wc.lpszClassName = L"PaddyStoreCppWindow";
    wc.hCursor = LoadCursorW(nullptr, IDC_ARROW);
    wc.hIcon = LoadIconW(hInst, MAKEINTRESOURCEW(1));
    wc.hIconSm = wc.hIcon;
    RegisterClassExW(&wc);

    HWND hwnd = CreateWindowExW(
        0,
        L"PaddyStoreCppWindow",
        L"Paddy Store (C++)",
        WS_OVERLAPPEDWINDOW,
        CW_USEDEFAULT, CW_USEDEFAULT,
        1220, 780,
        nullptr, nullptr, hInst, nullptr
    );
    if (!hwnd) return 1;

    ps::PaddyStoreD2DApp app;
    g_app = &app;
    if (!app.init(hwnd, get_data_dir())) {
        MessageBoxW(hwnd, L"Failed to initialize Direct2D / SQLite.", L"Paddy Store (C++)", MB_ICONERROR);
        return 1;
    }

    ShowWindow(hwnd, nCmdShow);
    UpdateWindow(hwnd);

    MSG msg{};
    while (GetMessageW(&msg, nullptr, 0, 0)) {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    g_app = nullptr;
    CoUninitialize();
    return 0;
}
