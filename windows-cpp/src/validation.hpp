#pragma once

#include "models.hpp"
#include <cstdint>
#include <optional>
#include <string>

namespace ps::validation {

constexpr double MAX_KG = 1000000.0;
constexpr int64_t MAX_BAGS = 100000;
constexpr double MAX_KWH = 10000000.0;
constexpr double EPSILON = 1e-6;

double round_kg(double value);
bool is_valid_iso_date(const std::string& raw);
std::optional<std::string> parse_optional_text(const std::string& raw, size_t max_len);
std::optional<double> parse_optional_double(const std::string& raw, double min_val, double max_val);
std::optional<int64_t> parse_optional_int64(const std::string& raw, int64_t min_val, int64_t max_val);
bool try_parse_strict_double(const std::string& raw, double& out);
bool try_parse_strict_int64(const std::string& raw, int64_t& out);

} // namespace ps::validation
