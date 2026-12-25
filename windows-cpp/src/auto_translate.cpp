#include "auto_translate.hpp"
#include "formatters.hpp"
#include "winhttp.hpp"
#include <nlohmann/json.hpp>

using json = nlohmann::json;

namespace ps {

static const std::pair<const char*, const char*> EXACT_PAIRS[] = {
    {"Aramaya", "ආරාමය"},
    {"Arama", "ආරාමය"},
    {"Kitchen", "මුළුතැන්ගෙය"},
    {"Store needs masks", "ගබඩාවට මුඛ ආවරණ (Masks) අවශ්‍යයි"},
    {"Need paddy bags", "වී මලු අවශ්‍යයි"},
    {"Need bag stitching thread", "මලු මහන නූල් අවශ්‍යයි"},
    {"Need machine oil / grease", "යන්ත්‍ර තෙල් / ග්‍රීස් අවශ්‍යයි"},
    {"Need cleaning supplies", "පිරිසිදු කිරීමේ ද්‍රව්‍ය අවශ්‍යයි"},
    {"Morning offering", "උදෑසන දානය"},
    {"Sent to Aramaya", "ආරාමයට යැව්වා"},
    {"Sent to Kitchen", "මුළුතැන්ගෙයට යැව්වා"},
    {"Spoiled / damaged", "නරක් වූ / හානි"},
    {"Given away", "ලබා දුන්නා"},
    {"Monthly alms", "මාසික දානය"},
    {"Katina", "කඨින පින්කම"},
    {"Poya day", "පෝය දිනය"},
    {"Special dana", "විශේෂ දානය"},
    {"Dakkhineyyo", "දක්ඛිණෙය්‍යෝ"},
};

static bool has_sinhala_utf8(const std::string& s) {
    // Sinhala U+0D80..U+0DFF encodes in UTF-8 as E0 B6 80 .. E0 B7 BF
    for (size_t i = 0; i + 2 < s.size(); ++i) {
        unsigned char b0 = static_cast<unsigned char>(s[i]);
        unsigned char b1 = static_cast<unsigned char>(s[i + 1]);
        if (b0 == 0xE0 && (b1 == 0xB6 || b1 == 0xB7)) return true;
    }
    return false;
}

static const char* lookup_preset(const std::string& text, const std::string& dst) {
    for (const auto& [en, si] : EXACT_PAIRS) {
        if (dst == "si" && fmt::to_lower_ascii(text) == fmt::to_lower_ascii(en)) return si;
        if (dst == "en" && text == si) return en;
    }
    return nullptr;
}

static std::string fetch_online(const std::string& text, const std::string& src, const std::string& dst) {
    std::string url = "https://translate.googleapis.com/translate_a/single?client=gtx&sl=" + src + "&tl=" + dst + "&dt=t&q=" + winhttp::url_encode(text);
    auto r = winhttp::http_request("GET", url, "", "", 6000);
    if (r.ok && r.status == 200) {
        try {
            auto v = json::parse(r.body);
            if (v.is_array() && !v.empty() && v[0].is_array()) {
                std::string out;
                for (const auto& seg : v[0]) {
                    if (seg.is_array() && !seg.empty() && seg[0].is_string()) out += seg[0].get<std::string>();
                }
                if (!out.empty()) return out;
            }
        } catch (...) {}
    }
    return "";
}

AutoTranslator::AutoTranslator(const StoreDb& db) {
    for (const auto& [src, tl, tr] : db.load_translation_cache()) {
        if (!tr.empty()) cache_[{tl, src}] = tr;
    }
    worker_ = std::thread([this]() {
        while (!stop_.load()) {
            Job job;
            {
                std::unique_lock<std::mutex> lk(q_mtx_);
                q_cv_.wait(lk, [this]{ return stop_.load() || !jobs_.empty(); });
                if (stop_.load()) break;
                job = std::move(jobs_.front());
                jobs_.pop();
            }
            std::string tr = fetch_online(job.text, job.src, job.dst);
            std::lock_guard<std::mutex> lk(r_mtx_);
            results_.push({job.text, job.dst, tr, !tr.empty() && tr != job.text});
        }
    });
}

AutoTranslator::~AutoTranslator() {
    stop_.store(true);
    q_cv_.notify_all();
    if (worker_.joinable()) worker_.join();
}

std::string AutoTranslator::display(Lang lang, const std::string& raw) {
    std::string t = fmt::trim_copy(raw);
    if (t.empty() || t.size() > 500) return t;
    std::string dst = (lang == Lang::Si) ? "si" : "en";
    if (const char* hit = lookup_preset(t, dst)) return hit;

    bool si = has_sinhala_utf8(t);
    if ((lang == Lang::Si && si) || (lang == Lang::En && !si)) return t;
    std::string src = si ? "si" : "en";

    auto key = std::make_pair(dst, t);
    auto it = cache_.find(key);
    if (it != cache_.end()) return it->second;

    auto fit = failed_until_.find(key);
    if (fit != failed_until_.end() && std::chrono::steady_clock::now() < fit->second) return t;

    if (in_flight_.insert(key).second) {
        std::lock_guard<std::mutex> lk(q_mtx_);
        jobs_.push({t, src, dst});
        q_cv_.notify_one();
    }
    return t;
}

bool AutoTranslator::poll_results(StoreDb& db) {
    bool changed = false;
    std::queue<Result> batch;
    {
        std::lock_guard<std::mutex> lk(r_mtx_);
        std::swap(batch, results_);
    }
    while (!batch.empty()) {
        auto r = std::move(batch.front());
        batch.pop();
        auto key = std::make_pair(r.dst, r.text);
        in_flight_.erase(key);
        if (r.ok) {
            failed_until_.erase(key);
            cache_[key] = r.translated;
            db.save_translation_cache(r.text, r.dst, r.translated, fmt::now_epoch_ms());
            changed = true;
        } else {
            failed_until_[key] = std::chrono::steady_clock::now() + std::chrono::seconds(60);
        }
    }
    return changed;
}

} // namespace ps
