#include "validation.hpp"
#include "formatters.hpp"

#include <cerrno>
#include <cmath>
#include <cstdlib>

namespace ps::validation {

double round_kg(double value) {
    if (!std::isfinite(value)) return 0.0;
    double rounded = std::llround(value * 1000.0) / 1000.0;
    return (std::fabs(rounded) < EPSILON) ? 0.0 : rounded;
}

bool is_valid_iso_date(const std::string& raw) {
    int y, m, d;
    return fmt::parse_ymd(raw, y, m, d);
}

std::optional<std::string> parse_optional_text(const std::string& raw, size_t max_len) {
    std::string trimmed = fmt::trim_copy(raw);
    if (trimmed.empty()) return std::nullopt;
    return fmt::utf8_take_chars(trimmed, max_len);
}

bool try_parse_strict_double(const std::string& raw, double& out) {
    std::string t = fmt::trim_copy(raw);
    if (t.empty()) return false;
    errno = 0;
    char* end = nullptr;
    double v = std::strtod(t.c_str(), &end);
    if (errno != 0 || end == t.c_str() || *end != '\0' || !std::isfinite(v)) return false;
    out = v;
    return true;
}

bool try_parse_strict_int64(const std::string& raw, int64_t& out) {
    std::string t = fmt::trim_copy(raw);
    if (t.empty()) return false;
    errno = 0;
    char* end = nullptr;
    long long v = std::strtoll(t.c_str(), &end, 10);
    if (errno != 0 || end == t.c_str() || *end != '\0') return false;
    out = static_cast<int64_t>(v);
    return true;
}

std::optional<double> parse_optional_double(const std::string& raw, double min_val, double max_val) {
    std::string t = fmt::trim_copy(raw);
    if (t.empty()) return std::nullopt;
    double v = 0.0;
    if (!try_parse_strict_double(t, v) || v < min_val || v > max_val + EPSILON) return std::nullopt;
    return round_kg(v);
}

std::optional<int64_t> parse_optional_int64(const std::string& raw, int64_t min_val, int64_t max_val) {
    std::string t = fmt::trim_copy(raw);
    if (t.empty()) return std::nullopt;
    int64_t v = 0;
    if (!try_parse_strict_int64(t, v) || v < min_val || v > max_val) return std::nullopt;
    return v;
}

} // namespace ps::validation
