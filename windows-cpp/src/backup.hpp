#pragma once

#include "models.hpp"
#include <string>

namespace ps::backup {

constexpr const char* APP_ID = "PaddyStore";
constexpr int64_t FORMAT_VERSION = 9;
constexpr size_t MAX_BACKUP_BYTES = 16 * 1024 * 1024;

std::string sha256_hex(const std::string& input);

std::string compute_checksum(
    int64_t version,
    const std::vector<MillingRecord>& millings,
    const std::vector<LedgerEntry>& ledger,
    const std::vector<StoreNotice>& notices,
    const std::vector<MeterReading>& meter_readings,
    const std::vector<AramayaRiceNeed>& aramaya_needs
);

std::string encode_snapshot(const BackupSnapshot& snapshot);

bool decode_and_validate(const std::string& raw_json, BackupSnapshot& out, std::string& err);

bool write_atomic_backup_file(const std::string& path, const BackupSnapshot& snapshot, std::string& err);

} // namespace ps::backup
