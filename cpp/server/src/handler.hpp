// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

// Routes a parsed HttpRequest to a (status, content_type, body) response.
// Kept separate from socket I/O so it's testable by constructing HttpRequest
// values directly, with no listening socket involved.
#pragma once

#include <string>
#include <tuple>

#include "http.hpp"
#include "users.hpp"

namespace lava {

std::tuple<int, std::string, std::string> handle(const UserStore& store, const HttpRequest& req);

}  // namespace lava
