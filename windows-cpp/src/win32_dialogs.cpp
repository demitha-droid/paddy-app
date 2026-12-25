#include "win32_dialogs.hpp"
#include <commdlg.h>
#include <algorithm>

namespace ps::ui {

std::wstring utf8_to_wide(const std::string& s) {
    if (s.empty()) return L"";
    int n = MultiByteToWideChar(CP_UTF8, 0, s.c_str(), static_cast<int>(s.size()), nullptr, 0);
    std::wstring out(n, L'\0');
    MultiByteToWideChar(CP_UTF8, 0, s.c_str(), static_cast<int>(s.size()), out.data(), n);
    return out;
}

std::string wide_to_utf8(const std::wstring& s) {
    if (s.empty()) return "";
    int n = WideCharToMultiByte(CP_UTF8, 0, s.c_str(), static_cast<int>(s.size()), nullptr, 0, nullptr, nullptr);
    std::string out(n, '\0');
    WideCharToMultiByte(CP_UTF8, 0, s.c_str(), static_cast<int>(s.size()), out.data(), n, nullptr, nullptr);
    return out;
}

struct ChipBinding {
    std::string text;
    int field_index = 0;
    bool is_combo = false;
};

struct ModalCtx {
    bool done = false;
    std::vector<HWND> controls;
    std::vector<bool> is_combo;
    std::vector<std::vector<std::string>> combo_lists;
    HWND checkbox = nullptr;
    HWND top_combo = nullptr;
    std::vector<ChipBinding> chips;
    FormResult result;
};

static std::string get_hwnd_text(HWND h) {
    int len = GetWindowTextLengthW(h);
    std::wstring buf(len + 1, L'\0');
    GetWindowTextW(h, buf.data(), len + 1);
    buf.resize(len);
    return wide_to_utf8(buf);
}

static void collect_values(ModalCtx* ctx) {
    ctx->result.values.clear();
    ctx->result.combo_indices.clear();
    for (size_t i = 0; i < ctx->controls.size(); ++i) {
        HWND h = ctx->controls[i];
        if (ctx->is_combo[i]) {
            int sel = static_cast<int>(SendMessageW(h, CB_GETCURSEL, 0, 0));
            ctx->result.combo_indices.push_back(sel);
            std::string txt = get_hwnd_text(h);
            if (txt.empty() && sel >= 0 && sel < static_cast<int>(ctx->combo_lists[i].size())) {
                txt = ctx->combo_lists[i][sel];
            }
            ctx->result.values.push_back(txt);
        } else {
            ctx->result.combo_indices.push_back(-1);
            ctx->result.values.push_back(get_hwnd_text(h));
        }
    }
    if (ctx->checkbox) ctx->result.checkbox = (SendMessageW(ctx->checkbox, BM_GETCHECK, 0, 0) == BST_CHECKED);
    if (ctx->top_combo) ctx->result.combo_index = static_cast<int>(SendMessageW(ctx->top_combo, CB_GETCURSEL, 0, 0));
}

static LRESULT CALLBACK FormWndProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    ModalCtx* ctx = reinterpret_cast<ModalCtx*>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));
    switch (msg) {
        case WM_CREATE: {
            auto* cs = reinterpret_cast<CREATESTRUCTW*>(lp);
            ctx = reinterpret_cast<ModalCtx*>(cs->lpCreateParams);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(ctx));
            return 0;
        }
        case WM_COMMAND: {
            if (!ctx) break;
            int id = LOWORD(wp);
            if (id == IDOK || id == 2001) {
                ctx->result.ok = true;
                collect_values(ctx);
                ctx->done = true;
                DestroyWindow(hwnd);
                return 0;
            }
            if (id == IDCANCEL || id == 2002) {
                ctx->result.ok = false;
                ctx->done = true;
                DestroyWindow(hwnd);
                return 0;
            }
            if (id == 2003) {
                ctx->result.extra_action = true;
                collect_values(ctx);
                ctx->done = true;
                DestroyWindow(hwnd);
                return 0;
            }
            if (id >= 3000 && id < 3000 + static_cast<int>(ctx->chips.size())) {
                const auto& b = ctx->chips[id - 3000];
                if (b.field_index >= 0 && b.field_index < static_cast<int>(ctx->controls.size())) {
                    std::string val = b.text;
                    if (!b.is_combo && val.size() > 3 && val.substr(val.size() - 3) == " kg") {
                        val = val.substr(0, val.size() - 3);
                    }
                    HWND target = ctx->controls[b.field_index];
                    if (b.is_combo) {
                        const auto& lst = ctx->combo_lists[b.field_index];
                        auto it = std::find(lst.begin(), lst.end(), val);
                        if (it != lst.end()) {
                            SendMessageW(target, CB_SETCURSEL, static_cast<WPARAM>(it - lst.begin()), 0);
                        } else {
                            SetWindowTextW(target, utf8_to_wide(val).c_str());
                        }
                    } else {
                        SetWindowTextW(target, utf8_to_wide(val).c_str());
                    }
                }
                return 0;
            }
            break;
        }
        case WM_CLOSE:
            if (ctx) { ctx->result.ok = false; ctx->done = true; }
            DestroyWindow(hwnd);
            return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

static void ensure_form_class() {
    static bool registered = false;
    if (registered) return;
    WNDCLASSW wc{};
    wc.lpfnWndProc = FormWndProc;
    wc.hInstance = GetModuleHandleW(nullptr);
    wc.lpszClassName = L"PaddyStoreFormDlg";
    wc.hbrBackground = reinterpret_cast<HBRUSH>(COLOR_WINDOW + 1);
    wc.hCursor = LoadCursorW(nullptr, IDC_ARROW);
    RegisterClassW(&wc);
    registered = true;
}

FormResult show_form_dialog(
    HWND owner,
    const std::string& title,
    const std::vector<FormField>& fields,
    const std::string& ok_label,
    const std::string& cancel_label,
    const std::string& checkbox_label,
    bool checkbox_default,
    const std::string& combo_label,
    const std::vector<std::string>& combo_items,
    int combo_default,
    const std::string& extra_btn_label,
    const std::vector<std::pair<std::string, int>>& quick_fill_buttons
) {
    ensure_form_class();
    ModalCtx ctx;

    const int W = 540;
    const int content_w = W - 52;
    int y = 16;

    RECT pr{};
    GetWindowRect(owner, &pr);
    int x = pr.left + ((pr.right - pr.left) - W) / 2;
    int py = std::max<LONG>(20, pr.top + 30);

    HWND dlg = CreateWindowExW(
        WS_EX_DLGMODALFRAME | WS_EX_CONTROLPARENT,
        L"PaddyStoreFormDlg",
        utf8_to_wide(title).c_str(),
        WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
        x, py, W, 420,
        owner, nullptr, GetModuleHandleW(nullptr), &ctx
    );

    HFONT font = CreateFontW(-15, 0, 0, 0, FW_NORMAL, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, L"Nirmala UI");
    HFONT chip_font = CreateFontW(-13, 0, 0, 0, FW_SEMIBOLD, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, L"Nirmala UI");
    auto set_font = [&](HWND h) { SendMessageW(h, WM_SETFONT, reinterpret_cast<WPARAM>(font), TRUE); };
    auto set_chip_font = [&](HWND h) { SendMessageW(h, WM_SETFONT, reinterpret_cast<WPARAM>(chip_font), TRUE); };

    auto measure_text_px = [&](const std::string& label, HFONT f, int pad, int min_w) {
        HDC hdc = GetDC(dlg);
        HGDIOBJ old = SelectObject(hdc, f);
        std::wstring wl = utf8_to_wide(label);
        SIZE sz{};
        GetTextExtentPoint32W(hdc, wl.c_str(), static_cast<int>(wl.size()), &sz);
        SelectObject(hdc, old);
        ReleaseDC(dlg, hdc);
        return std::max(min_w, static_cast<int>(sz.cx) + pad);
    };

    auto add_chip_row = [&](const std::vector<std::string>& labels, int target_idx, bool is_cmb) {
        if (labels.empty()) return;
        int qx = 18;
        const int row_h = 28;
        for (const auto& lbl : labels) {
            int bw = std::min(content_w, measure_text_px(lbl, chip_font, 22, 56));
            if (qx > 18 && qx + bw > 18 + content_w) {
                qx = 18;
                y += row_h;
            }
            int chip_id = 3000 + static_cast<int>(ctx.chips.size());
            ctx.chips.push_back({lbl, target_idx, is_cmb});
            HWND hb = CreateWindowW(L"BUTTON", utf8_to_wide(lbl).c_str(),
                                    WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON | WS_TABSTOP,
                                    qx, y, bw, 24, dlg, reinterpret_cast<HMENU>(chip_id), nullptr, nullptr);
            set_chip_font(hb);
            qx += bw + 6;
        }
        y += 30;
    };

    // Legacy top quick-fill chips row
    if (!quick_fill_buttons.empty()) {
        int qx = 18;
        const int row_h = 28;
        for (const auto& [lbl, target_idx] : quick_fill_buttons) {
            bool is_cmb = (target_idx >= 0 && target_idx < static_cast<int>(fields.size()) && !fields[target_idx].combo_items.empty());
            int bw = std::min(content_w, measure_text_px(lbl, chip_font, 22, 60));
            if (qx > 18 && qx + bw > 18 + content_w) {
                qx = 18;
                y += row_h;
            }
            int chip_id = 3000 + static_cast<int>(ctx.chips.size());
            ctx.chips.push_back({lbl, target_idx, is_cmb});
            HWND hb = CreateWindowW(L"BUTTON", utf8_to_wide(lbl).c_str(),
                                    WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON | WS_TABSTOP,
                                    qx, y, bw, 24, dlg, reinterpret_cast<HMENU>(chip_id), nullptr, nullptr);
            set_chip_font(hb);
            qx += bw + 6;
        }
        y += 34;
    }

    // Legacy top combo box
    if (!combo_label.empty() && !combo_items.empty()) {
        HWND lbl = CreateWindowW(L"STATIC", utf8_to_wide(combo_label).c_str(), WS_CHILD | WS_VISIBLE,
                                 18, y, content_w, 20, dlg, nullptr, nullptr, nullptr);
        set_font(lbl); y += 22;
        ctx.top_combo = CreateWindowW(L"COMBOBOX", nullptr, WS_CHILD | WS_VISIBLE | CBS_DROPDOWNLIST | WS_VSCROLL | WS_TABSTOP,
                                      18, y, content_w, 220, dlg, nullptr, nullptr, nullptr);
        set_font(ctx.top_combo);
        for (const auto& item : combo_items) {
            SendMessageW(ctx.top_combo, CB_ADDSTRING, 0, reinterpret_cast<LPARAM>(utf8_to_wide(item).c_str()));
        }
        SendMessageW(ctx.top_combo, CB_SETCURSEL, std::clamp(combo_default, 0, static_cast<int>(combo_items.size()) - 1), 0);
        y += 34;
    }

    // Dynamic per-field labels + quick-pick tags/chips + input (EDIT or COMBOBOX)
    for (size_t fi = 0; fi < fields.size(); ++fi) {
        const auto& f = fields[fi];
        bool is_cmb = !f.combo_items.empty();

        HWND lbl = CreateWindowW(L"STATIC", utf8_to_wide(f.label).c_str(), WS_CHILD | WS_VISIBLE,
                                 18, y, content_w, 20, dlg, nullptr, nullptr, nullptr);
        set_font(lbl); y += 22;

        // Per-field quick-pick chips directly beneath the label & above the input!
        if (!f.chips.empty()) {
            add_chip_row(f.chips, static_cast<int>(fi), is_cmb);
        }

        if (is_cmb) {
            DWORD cstyle = WS_CHILD | WS_VISIBLE | WS_VSCROLL | WS_TABSTOP |
                           (f.combo_editable ? CBS_DROPDOWN : CBS_DROPDOWNLIST);
            HWND cb = CreateWindowW(L"COMBOBOX", nullptr, cstyle,
                                    18, y, content_w, 220, dlg, nullptr, nullptr, nullptr);
            set_font(cb);
            for (const auto& item : f.combo_items) {
                SendMessageW(cb, CB_ADDSTRING, 0, reinterpret_cast<LPARAM>(utf8_to_wide(item).c_str()));
            }
            if (f.combo_editable && !f.value.empty()) {
                SetWindowTextW(cb, utf8_to_wide(f.value).c_str());
            } else {
                SendMessageW(cb, CB_SETCURSEL, std::clamp(f.combo_default, 0, static_cast<int>(f.combo_items.size()) - 1), 0);
            }
            ctx.controls.push_back(cb);
            ctx.is_combo.push_back(true);
            ctx.combo_lists.push_back(f.combo_items);
            y += 32;
        } else {
            DWORD style = WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL;
            if (f.password) style |= ES_PASSWORD;
            int eh = 28;
            if (f.multiline) {
                style = WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_MULTILINE | ES_AUTOVSCROLL | WS_VSCROLL;
                eh = 64;
            }
            HWND ed = CreateWindowW(L"EDIT", utf8_to_wide(f.value).c_str(), style,
                                    18, y, content_w, eh, dlg, nullptr, nullptr, nullptr);
            set_font(ed);
            ctx.controls.push_back(ed);
            ctx.is_combo.push_back(false);
            ctx.combo_lists.push_back({});
            y += eh + 10;
        }
    }

    if (!checkbox_label.empty()) {
        ctx.checkbox = CreateWindowW(L"BUTTON", utf8_to_wide(checkbox_label).c_str(),
                                     WS_CHILD | WS_VISIBLE | BS_AUTOCHECKBOX | WS_TABSTOP,
                                     18, y, content_w, 24, dlg, nullptr, nullptr, nullptr);
        set_font(ctx.checkbox);
        SendMessageW(ctx.checkbox, BM_SETCHECK, checkbox_default ? BST_CHECKED : BST_UNCHECKED, 0);
        y += 32;
    }

    y += 8;
    if (!extra_btn_label.empty()) {
        int xw = std::min(190, measure_text_px(extra_btn_label, font, 26, 110));
        HWND hx = CreateWindowW(L"BUTTON", utf8_to_wide(extra_btn_label).c_str(),
                                WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON | WS_TABSTOP,
                                18, y, xw, 34, dlg, reinterpret_cast<HMENU>(2003), nullptr, nullptr);
        set_font(hx);
    }
    int ok_w = std::min(210, measure_text_px(ok_label, font, 28, 96));
    int can_w = std::min(150, measure_text_px(cancel_label, font, 26, 92));
    int ok_x = 18 + content_w - ok_w;
    int can_x = ok_x - 8 - can_w;
    HWND hc = CreateWindowW(L"BUTTON", utf8_to_wide(cancel_label).c_str(),
                            WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON | WS_TABSTOP,
                            can_x, y, can_w, 34, dlg, reinterpret_cast<HMENU>(2002), nullptr, nullptr);
    HWND ho = CreateWindowW(L"BUTTON", utf8_to_wide(ok_label).c_str(),
                            WS_CHILD | WS_VISIBLE | BS_DEFPUSHBUTTON | WS_TABSTOP,
                            ok_x, y, ok_w, 34, dlg, reinterpret_cast<HMENU>(2001), nullptr, nullptr);
    set_font(hc); set_font(ho);

    // Tightly size & vertically center dialog on owner (clamped to screen work area)
    RECT cr{}, wr{}, work{};
    GetClientRect(dlg, &cr);
    GetWindowRect(dlg, &wr);
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &work, 0);
    int chrome_h = (wr.bottom - wr.top) - (cr.bottom - cr.top);
    int final_h = std::min(static_cast<int>(work.bottom - work.top - 20), y + 52 + chrome_h);
    int final_y = std::max(static_cast<int>(work.top + 10),
                           static_cast<int>(pr.top + ((pr.bottom - pr.top) - final_h) / 2));
    int final_x = std::max(static_cast<int>(work.left + 10), x);
    SetWindowPos(dlg, nullptr, final_x, final_y, W, final_h, SWP_NOZORDER);

    EnableWindow(owner, FALSE);
    if (!ctx.controls.empty()) SetFocus(ctx.controls[0]);

    MSG msg{};
    while (!ctx.done && GetMessageW(&msg, nullptr, 0, 0)) {
        if (!IsDialogMessageW(dlg, &msg)) {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    EnableWindow(owner, TRUE);
    SetForegroundWindow(owner);
    DeleteObject(font);
    DeleteObject(chip_font);
    return ctx.result;
}

std::string show_save_file_dialog(HWND owner, const wchar_t* filter, const wchar_t* default_ext, const std::string& default_name) {
    wchar_t buf[MAX_PATH]{};
    std::wstring def = utf8_to_wide(default_name);
    wcsncpy_s(buf, def.c_str(), MAX_PATH - 1);
    OPENFILENAMEW ofn{};
    ofn.lStructSize = sizeof(ofn);
    ofn.hwndOwner = owner;
    ofn.lpstrFilter = filter;
    ofn.lpstrFile = buf;
    ofn.nMaxFile = MAX_PATH;
    ofn.lpstrDefExt = default_ext;
    ofn.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST;
    if (GetSaveFileNameW(&ofn)) return wide_to_utf8(buf);
    return "";
}

std::string show_open_file_dialog(HWND owner, const wchar_t* filter) {
    wchar_t buf[MAX_PATH]{};
    OPENFILENAMEW ofn{};
    ofn.lStructSize = sizeof(ofn);
    ofn.hwndOwner = owner;
    ofn.lpstrFilter = filter;
    ofn.lpstrFile = buf;
    ofn.nMaxFile = MAX_PATH;
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST;
    if (GetOpenFileNameW(&ofn)) return wide_to_utf8(buf);
    return "";
}

bool copy_text_to_clipboard(HWND owner, const std::string& utf8) {
    std::wstring w = utf8_to_wide(utf8);
    if (!OpenClipboard(owner)) return false;
    EmptyClipboard();
    size_t bytes = (w.size() + 1) * sizeof(wchar_t);
    HGLOBAL hg = GlobalAlloc(GMEM_MOVEABLE, bytes);
    if (!hg) { CloseClipboard(); return false; }
    void* ptr = GlobalLock(hg);
    memcpy(ptr, w.c_str(), bytes);
    GlobalUnlock(hg);
    SetClipboardData(CF_UNICODETEXT, hg);
    CloseClipboard();
    return true;
}

void show_info_box(HWND owner, const std::string& title, const std::string& msg) {
    MessageBoxW(owner, utf8_to_wide(msg).c_str(), utf8_to_wide(title).c_str(), MB_OK | MB_ICONINFORMATION);
}

bool show_confirm_box(HWND owner, const std::string& title, const std::string& msg) {
    return MessageBoxW(owner, utf8_to_wide(msg).c_str(), utf8_to_wide(title).c_str(), MB_YESNO | MB_ICONWARNING) == IDYES;
}

} // namespace ps::ui
