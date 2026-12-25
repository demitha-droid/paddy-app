#pragma once

#include "models.hpp"
#include <cstdint>
#include <optional>
#include <string>

namespace ps::fmt {

std::string today_iso();
std::string now_timestamp_iso();
int64_t now_epoch_ms();
std::string format_header_date(Lang lang, int year, int month, int day, int weekday_sun0);
std::string format_header_date_today(Lang lang);
const char* month_short(Lang lang, int month);
const char* month_full(Lang lang, int month);
std::string format_commas_int(int64_t n);
std::string format_kg(double kg);
std::string format_signed_kg(double kg);
std::string format_tons(double kg);
std::string format_kg_unit(double kg);
std::string format_signed_kg_unit(double kg);
std::string format_bags(int64_t bags);
std::string format_signed_bags(int64_t bags);
std::string format_plain_kg_input(double kg);
std::string format_date_range(const std::optional<std::string>& start, const std::optional<std::string>& end);
int64_t format_approx_bags(double kg);
std::string format_kwh(double kwh);
std::string format_epoch_millis(int64_t ms);

// Date arithmetic helpers
bool parse_ymd(const std::string& iso, int& y, int& m, int& d);
std::string make_ymd(int y, int m, int d);
std::string add_days_iso(const std::string& iso, int days);
int64_t days_between_iso(const std::string& from_iso, const std::string& to_iso);
std::pair<std::string, std::string> week_bounds_iso(const std::string& iso);
std::pair<std::string, std::string> month_bounds_iso(int year, int month);
std::pair<std::string, std::string> year_bounds_iso(int year);
std::string trim_copy(const std::string& s);
std::string to_lower_ascii(const std::string& s);
size_t utf8_char_count(const std::string& s);
std::string utf8_take_chars(const std::string& s, size_t max_chars);

} // namespace ps::fmt
