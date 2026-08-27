// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

#pragma once

#include <nlohmann/json.hpp>
#include <string>

#include "lava_client.hpp"

using json = nlohmann::json;

namespace lava {

json tool_list();

// (text-for-model, is_error)
std::pair<std::string, bool> call_tool(const LavaClient& client, const std::string& name,
                                        const json& args);

}  // namespace lava
