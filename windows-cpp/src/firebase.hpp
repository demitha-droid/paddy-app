#pragma once

#include "models.hpp"
#include <atomic>
#include <mutex>
#include <optional>
#include <queue>
#include <string>
#include <thread>
#include <vector>

namespace ps {

struct SharedFirebaseConfig {
    std::string project_id;
    std::string api_key;
    std::string app_id;
    std::string messaging_sender_id;
    std::string storage_bucket;

    static std::optional<SharedFirebaseConfig> from_json_str(const std::string& raw);
    static std::optional<SharedFirebaseConfig> load(const std::string& data_dir = "");
    static const char* embedded_config_json();

    bool is_configured() const;
};

struct ActiveEditor {
    std::string uid;
    std::string email;
    std::string id_token;
    std::string refresh_token;
};

struct SyncEvent {
    enum class Kind {
        AuthUpdated,
        SignInResult,
        PasswordResetResult,
        RemoteSnapshot,
        RemoteNotices,
        NoticeOpResult,
        RemoteMeterReadings,
        MeterReadingOpResult,
        RemoteAramayaNeeds,
        AramayaNeedOpResult
    };

    Kind kind = Kind::AuthUpdated;
    bool ok = false;
    bool is_editor = false;
    bool unauthorized = false;
    bool remote_initialized = false;
    std::string email;
    std::string error;
    BackupSnapshot snapshot;
    std::vector<StoreNotice> notices;
    std::vector<MeterReading> meter_readings;
    std::vector<AramayaRiceNeed> aramaya_needs;
};

namespace firebase_helpers {
// Exposed for unit tests to verify exact Firestore REST payload format matching Rust
std::string make_server_time_write_json(const std::string& doc_name, const std::string& updated_by);
} // namespace firebase_helpers

class FirebaseSyncClient {
public:
    FirebaseSyncClient() = default;
    ~FirebaseSyncClient();

    void start(const std::string& data_dir);
    void stop();

    bool is_configured() const { return configured_.load(); }
    bool is_editor() const;
    std::string editor_email() const;

    void sign_in_async(const std::string& email, const std::string& password);
    void send_password_reset_async(const std::string& email);
    void sign_out();

    void queue_editor_push(
        const BackupSnapshot& snapshot,
        const StockBalances& balances,
        double milled_since_service_kg
    );

    void upsert_notice_async(const StoreNotice& notice, size_t open_count);
    void delete_notice_async(const std::string& notice_id, size_t open_count);

    void upsert_meter_reading_async(const MeterReading& reading, size_t count);
    void delete_meter_reading_async(const std::string& id, size_t count);

    void upsert_aramaya_need_async(const AramayaRiceNeed& need, size_t count);
    void delete_aramaya_need_async(const std::string& id, size_t count);

    std::vector<SyncEvent> poll_events();

private:
    std::optional<SharedFirebaseConfig> cfg_;
    std::atomic<bool> configured_{false};
    std::string data_dir_;

    mutable std::mutex editor_mtx_;
    std::optional<ActiveEditor> editor_;

    std::mutex ev_mtx_;
    std::queue<SyncEvent> events_;

    std::atomic<bool> push_signal_{false};
    std::atomic<bool> stop_flag_{false};
    std::thread sync_thread_;

    void push_event(SyncEvent ev);
    std::string pending_sync_path() const;
    void verify_startup_auth(const SharedFirebaseConfig& cfg);
    void flush_pending_sync(const SharedFirebaseConfig& cfg);
    void pull_once(const SharedFirebaseConfig& cfg);
    void pull_notices_once(const SharedFirebaseConfig& cfg);
    void pull_meter_readings_once(const SharedFirebaseConfig& cfg);
    void pull_aramaya_needs_once(const SharedFirebaseConfig& cfg);
    void realtime_sync_loop(const SharedFirebaseConfig& cfg);
};

} // namespace ps
