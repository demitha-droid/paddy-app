#pragma once

#include "db.hpp"
#include "models.hpp"
#include <atomic>
#include <chrono>
#include <condition_variable>
#include <map>
#include <mutex>
#include <queue>
#include <set>
#include <string>
#include <thread>
#include <utility>

namespace ps {

class AutoTranslator {
public:
    explicit AutoTranslator(const StoreDb& db);
    ~AutoTranslator();

    std::string display(Lang lang, const std::string& raw);
    bool poll_results(StoreDb& db);

private:
    struct Job { std::string text, src, dst; };
    struct Result { std::string text, dst, translated; bool ok; };

    std::map<std::pair<std::string, std::string>, std::string> cache_;
    std::set<std::pair<std::string, std::string>> in_flight_;
    std::map<std::pair<std::string, std::string>, std::chrono::steady_clock::time_point> failed_until_;

    std::mutex q_mtx_;
    std::condition_variable q_cv_;
    std::queue<Job> jobs_;
    std::mutex r_mtx_;
    std::queue<Result> results_;
    std::atomic<bool> stop_{false};
    std::thread worker_;
};

} // namespace ps
