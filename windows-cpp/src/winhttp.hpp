#pragma once

#include <string>

namespace ps::winhttp {

struct HttpResponse {
    bool ok = false;
    int status = 0;
    std::string body;
    std::string error;
};

HttpResponse http_request(
    const std::string& method,
    const std::string& url,
    const std::string& bearer_token = "",
    const std::string& json_body = "",
    int timeout_ms = 12000
);

std::string url_encode(const std::string& s);

} // namespace ps::winhttp
