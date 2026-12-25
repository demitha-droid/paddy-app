#include "formatters.hpp"
#include "validation.hpp"

#include <algorithm>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <ctime>

namespace ps::fmt {

static std::tm local_tm_now() {
    auto now = std::chrono::system_clock::now();
    std::time_t tt = std::chrono::system_clock::to_time_t(now);
    std::tm tm{};
#ifdef _WIN32
    localtime_s(&tm, &tt);
#else
    localtime_r(&tt, &tm);
#endif
    return tm;
}

std::string today_iso() {
    std::tm tm = local_tm_now();
    char buf[32];
    std::snprintf(buf, sizeof(buf), "%04d-%02d-%02d", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday);
    return buf;
}

std::string now_timestamp_iso() {
    std::tm tm = local_tm_now();
    char buf[32];
    std::snprintf(buf, sizeof(buf), "%04d-%02d-%02dT%02d:%02d:%02d",
                  tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday,
                  tm.tm_hour, tm.tm_min, tm.tm_sec);
    return buf;
}

int64_t now_epoch_ms() {
    using namespace std::chrono;
    return duration_cast<milliseconds>(system_clock::now().time_since_epoch()).count();
}

std::string format_epoch_millis(int64_t ms) {
    if (ms <= 0) return "—";
    std::time_t tt = static_cast<std::time_t>(ms / 1000);
    std::tm tm{};
#ifdef _WIN32
    localtime_s(&tm, &tt);
#else
    localtime_r(&tt, &tm);
#endif
    char buf[32];
    std::snprintf(buf, sizeof(buf), "%04d-%02d-%02d %02d:%02d",
                  tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday,
                  tm.tm_hour, tm.tm_min);
    return buf;
}

const char* month_short(Lang lang, int month) {
    static const char* EN[] = {"", "Jan","Feb","Mar","Apr","May","Jun","Jul","Aug","Sep","Oct","Nov","Dec"};
    static const char* SI[] = {"", "ජන.","පෙබ.","මාර්.","අප්‍රේ.","මැයි","ජූනි","ජූලි","අගෝ.","සැප්.","ඔක්.","නොවැ.","දෙසැ."};
    if (month < 1 || month > 12) return "";
    return lang == Lang::En ? EN[month] : SI[month];
}

const char* month_full(Lang lang, int month) {
    static const char* EN[] = {"", "January","February","March","April","May","June","July","August","September","October","November","December"};
    static const char* SI[] = {"", "ජනවාරි","පෙබරවාරි","මාර්තු","අප්‍රේල්","මැයි","ජූනි","ජූලි","අගෝස්තු","සැප්තැම්බර්","ඔක්තෝබර්","නොවැම්බර්","දෙසැම්බර්"};
    if (month < 1 || month > 12) return "";
    return lang == Lang::En ? EN[month] : SI[month];
}

std::string format_header_date(Lang lang, int year, int month, int day, int wd) {
    static const char* EN_WD[] = {"Sun","Mon","Tue","Wed","Thu","Fri","Sat"};
    static const char* SI_WD[] = {"ඉරි","සඳු","අඟ","බදා","බ්‍රහ","සිකු","සෙන"};
    int idx = (wd >= 0 && wd <= 6) ? wd : 0;
    char buf[128];
    if (lang == Lang::En) {
        std::snprintf(buf, sizeof(buf), "%s, %d %s %04d", EN_WD[idx], day, month_short(lang, month), year);
    } else {
        std::snprintf(buf, sizeof(buf), "%s, %04d %s %d", SI_WD[idx], year, month_short(lang, month), day);
    }
    return buf;
}

std::string format_header_date_today(Lang lang) {
    std::tm tm = local_tm_now();
    return format_header_date(lang, tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_wday);
}

std::string format_commas_int(int64_t n) {
    bool neg = n < 0;
    uint64_t abs_v = neg ? (static_cast<uint64_t>(-(n + 1)) + 1ULL) : static_cast<uint64_t>(n);
    std::string s = std::to_string(abs_v);
    std::string out;
    out.reserve(s.size() + s.size() / 3 + 1);
    for (size_t i = 0; i < s.size(); ++i) {
        if (i > 0 && (s.size() - i) % 3 == 0) out.push_back(',');
        out.push_back(s[i]);
    }
    if (neg) out.insert(out.begin(), '-');
    return out;
}

std::string format_kg(double kg) {
    double clean = validation::round_kg(kg);
    if (clean == 0.0) return "0";
    bool neg = clean < 0.0;
    double abs_v = std::fabs(clean);
    int64_t whole = static_cast<int64_t>(std::trunc(abs_v));
    int64_t millis = static_cast<int64_t>(std::llround((abs_v - whole) * 1000.0));
    if (millis >= 1000) { whole += 1; millis -= 1000; }
    std::string base = (neg ? "-" : "") + format_commas_int(whole);
    if (millis > 0) {
        char fbuf[8];
        std::snprintf(fbuf, sizeof(fbuf), "%03lld", static_cast<long long>(millis));
        std::string frac = fbuf;
        while (!frac.empty() && frac.back() == '0') frac.pop_back();
        base += ".";
        base += frac;
    }
    return base;
}

std::string format_signed_kg(double kg) {
    double clean = validation::round_kg(kg);
    if (clean > 0.0) return "+" + format_kg(clean);
    if (clean < 0.0) return "-" + format_kg(std::fabs(clean));
    return "0";
}

std::string format_tons(double kg) {
    double tons = validation::round_kg(kg) / 1000.0;
    bool neg = tons < 0.0;
    int64_t cents = static_cast<int64_t>(std::llround(std::fabs(tons) * 100.0));
    int64_t whole = cents / 100;
    int64_t frac = cents % 100;
    char buf[64];
    std::snprintf(buf, sizeof(buf), "%s%s.%02lld", neg ? "-" : "", format_commas_int(whole).c_str(), static_cast<long long>(frac));
    return buf;
}

std::string format_kg_unit(double kg) { return format_kg(kg) + " kg"; }
std::string format_signed_kg_unit(double kg) { return format_signed_kg(kg) + " kg"; }
std::string format_bags(int64_t bags) { return format_commas_int(bags); }

std::string format_signed_bags(int64_t bags) {
    if (bags > 0) return "+" + format_bags(bags);
    if (bags < 0) return "-" + format_bags(-bags);
    return "0";
}

std::string format_plain_kg_input(double kg) {
    double clean = validation::round_kg(kg);
    if (clean == 0.0) return "0";
    if (std::fabs(clean - std::trunc(clean)) < 1e-9) {
        return std::to_string(static_cast<int64_t>(std::trunc(clean)));
    }
    char buf[64];
    std::snprintf(buf, sizeof(buf), "%.3f", clean);
    std::string s = buf;
    while (!s.empty() && s.back() == '0') s.pop_back();
    if (!s.empty() && s.back() == '.') s.pop_back();
    return s;
}

std::string format_date_range(const std::optional<std::string>& start, const std::optional<std::string>& end) {
    std::string s = start ? trim_copy(*start) : "";
    std::string e = end ? trim_copy(*end) : "";
    if (s.empty() && e.empty()) return "—";
    if (s.empty()) return e;
    if (e.empty() || s == e) return s;
    return s + " – " + e;
}

int64_t format_approx_bags(double kg) {
    double clean = validation::round_kg(kg);
    return clean <= 0.0 ? 0 : static_cast<int64_t>(std::llround(clean / 50.0));
}

std::string format_kwh(double kwh) { return format_kg(kwh) + " kWh"; }

static bool is_leap(int y) { return (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0); }
static int days_in_month(int y, int m) {
    static const int DIM[] = {0,31,28,31,30,31,30,31,31,30,31,30,31};
    if (m == 2 && is_leap(y)) return 29;
    return (m >= 1 && m <= 12) ? DIM[m] : 30;
}

bool parse_ymd(const std::string& iso, int& y, int& m, int& d) {
    std::string t = trim_copy(iso);
    if (t.size() != 10 || t[4] != '-' || t[7] != '-') return false;
    for (int i : {0,1,2,3,5,6,8,9}) {
        if (t[i] < '0' || t[i] > '9') return false;
    }
    y = std::stoi(t.substr(0, 4));
    m = std::stoi(t.substr(5, 2));
    d = std::stoi(t.substr(8, 2));
    if (y < 1900 || y > 2200 || m < 1 || m > 12) return false;
    return d >= 1 && d <= days_in_month(y, m);
}

std::string make_ymd(int y, int m, int d) {
    char buf[32];
    std::snprintf(buf, sizeof(buf), "%04d-%02d-%02d", y, m, d);
    return buf;
}

// Howard Hinnant civil <-> days since epoch
static int64_t days_from_civil(int y, int m, int d) {
    y -= (m <= 2) ? 1 : 0;
    const int64_t era = (y >= 0 ? y : y - 399) / 400;
    const uint64_t yoe = static_cast<uint64_t>(y - era * 400);
    const uint64_t doy = (153 * (m + (m > 2 ? -3 : 9)) + 2) / 5 + d - 1;
    const uint64_t doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    return era * 146097 + static_cast<int64_t>(doe) - 719468;
}

static void civil_from_days(int64_t z, int& y, int& m, int& d) {
    z += 719468;
    const int64_t era = (z >= 0 ? z : z - 146096) / 146097;
    const uint64_t doe = static_cast<uint64_t>(z - era * 146097);
    const uint64_t yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    y = static_cast<int>(yoe) + static_cast<int>(era * 400);
    const uint64_t doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    const uint64_t mp = (5 * doy + 2) / 153;
    d = static_cast<int>(doy - (153 * mp + 2) / 5 + 1);
    m = static_cast<int>(mp + (mp < 10 ? 3 : -9));
    y += (m <= 2) ? 1 : 0;
}

std::string add_days_iso(const std::string& iso, int days) {
    int y, m, d;
    if (!parse_ymd(iso, y, m, d)) return iso;
    int64_t z = days_from_civil(y, m, d) + days;
    civil_from_days(z, y, m, d);
    return make_ymd(y, m, d);
}

int64_t days_between_iso(const std::string& from_iso, const std::string& to_iso) {
    int y1, m1, d1, y2, m2, d2;
    if (!parse_ymd(from_iso, y1, m1, d1) || !parse_ymd(to_iso, y2, m2, d2)) return 0;
    return days_from_civil(y2, m2, d2) - days_from_civil(y1, m1, d1);
}

std::pair<std::string, std::string> week_bounds_iso(const std::string& iso) {
    int y, m, d;
    if (!parse_ymd(iso, y, m, d)) return {iso, iso};
    int64_t z = days_from_civil(y, m, d);
    // 1970-01-01 was Thursday (3 if Mon=0..Sun=6)
    int dow_mon0 = static_cast<int>(((z + 3) % 7 + 7) % 7);
    int64_t start_z = z - dow_mon0;
    int64_t end_z = start_z + 6;
    int sy, sm, sd, ey, em, ed;
    civil_from_days(start_z, sy, sm, sd);
    civil_from_days(end_z, ey, em, ed);
    return {make_ymd(sy, sm, sd), make_ymd(ey, em, ed)};
}

std::pair<std::string, std::string> month_bounds_iso(int year, int month) {
    return {make_ymd(year, month, 1), make_ymd(year, month, days_in_month(year, month))};
}

std::pair<std::string, std::string> year_bounds_iso(int year) {
    return {make_ymd(year, 1, 1), make_ymd(year, 12, 31)};
}

std::string trim_copy(const std::string& s) {
    size_t a = 0;
    while (a < s.size() && (s[a] == ' ' || s[a] == '\t' || s[a] == '\r' || s[a] == '\n')) ++a;
    size_t b = s.size();
    while (b > a && (s[b - 1] == ' ' || s[b - 1] == '\t' || s[b - 1] == '\r' || s[b - 1] == '\n')) --b;
    return s.substr(a, b - a);
}

std::string to_lower_ascii(const std::string& s) {
    std::string out = s;
    for (char& c : out) {
        if (c >= 'A' && c <= 'Z') c = static_cast<char>(c - 'A' + 'a');
    }
    return out;
}

size_t utf8_char_count(const std::string& s) {
    size_t count = 0;
    for (unsigned char c : s) {
        if ((c & 0xC0) != 0x80) ++count;
    }
    return count;
}

std::string utf8_take_chars(const std::string& s, size_t max_chars) {
    size_t count = 0;
    size_t i = 0;
    while (i < s.size()) {
        unsigned char c = static_cast<unsigned char>(s[i]);
        if ((c & 0xC0) != 0x80) {
            if (count == max_chars) break;
            ++count;
        }
        ++i;
    }
    return s.substr(0, i);
}

} // namespace ps::fmt
