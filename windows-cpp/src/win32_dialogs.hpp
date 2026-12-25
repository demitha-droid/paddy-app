#pragma once

#include "models.hpp"
#include <windows.h>
#include <string>
#include <vector>

namespace ps::ui {

std::wstring utf8_to_wide(const std::string& s);
std::string wide_to_utf8(const std::wstring& s);

struct FormField {
    std::string label;
    std::string value;
    bool password = false;
    bool multiline = false;
    std::vector<std::string> chips = {};        // Quick-pick tags rendered directly above this field
    std::vector<std::string> combo_items = {};  // If non-empty, renders a dropdown instead of text box
    int combo_default = 0;
    bool combo_editable = false;                // CBS_DROPDOWN vs CBS_DROPDOWNLIST
};

struct FormResult {
    bool ok = false;
    bool extra_action = false; // e.g. Forgot Password
    std::vector<std::string> values;
    std::vector<int> combo_indices; // Selected index for combo fields (-1 if not a combo)
    bool checkbox = false;
    int combo_index = 0;            // Legacy top combo selected index
};

// Reusable native Win32 modal form dialog (full Sinhala IME, clipboard, Tab order, per-field tags & dropdowns)
FormResult show_form_dialog(
    HWND owner,
    const std::string& title,
    const std::vector<FormField>& fields,
    const std::string& ok_label,
    const std::string& cancel_label,
    const std::string& checkbox_label = "",
    bool checkbox_default = false,
    const std::string& combo_label = "",
    const std::vector<std::string>& combo_items = {},
    int combo_default = 0,
    const std::string& extra_btn_label = "",
    const std::vector<std::pair<std::string, int>>& quick_fill_buttons = {} // legacy top row: label -> target field index
);

std::string show_save_file_dialog(HWND owner, const wchar_t* filter, const wchar_t* default_ext, const std::string& default_name);
std::string show_open_file_dialog(HWND owner, const wchar_t* filter);
bool copy_text_to_clipboard(HWND owner, const std::string& utf8);
void show_info_box(HWND owner, const std::string& title, const std::string& msg);
bool show_confirm_box(HWND owner, const std::string& title, const std::string& msg);

} // namespace ps::ui
