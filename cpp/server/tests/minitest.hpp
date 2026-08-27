// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

// Minimal header-only test harness. No external dependency: registers test
// functions in a static vector and runs them all, reporting pass/fail counts.
#pragma once

#include <functional>
#include <iostream>
#include <sstream>
#include <string>
#include <vector>

namespace minitest {

struct Test {
    std::string name;
    std::function<void()> fn;
};

inline std::vector<Test>& registry() {
    static std::vector<Test> tests;
    return tests;
}

struct Registrar {
    Registrar(const std::string& name, std::function<void()> fn) {
        registry().push_back({name, std::move(fn)});
    }
};

struct AssertionFailure {
    std::string message;
};

inline int run_all() {
    int passed = 0, failed = 0;
    for (auto& t : registry()) {
        try {
            t.fn();
            std::cout << "[ OK ] " << t.name << "\n";
            passed++;
        } catch (const AssertionFailure& e) {
            std::cout << "[FAIL] " << t.name << ": " << e.message << "\n";
            failed++;
        } catch (const std::exception& e) {
            std::cout << "[FAIL] " << t.name << ": uncaught exception: " << e.what() << "\n";
            failed++;
        }
    }
    std::cout << "\n" << passed << " passed, " << failed << " failed, "
              << registry().size() << " total\n";
    return failed == 0 ? 0 : 1;
}

}  // namespace minitest

#define TEST(name)                                                            \
    void name();                                                              \
    static minitest::Registrar registrar_##name(#name, name);                 \
    void name()

#define ASSERT_TRUE(cond)                                                     \
    do {                                                                      \
        if (!(cond)) {                                                        \
            std::ostringstream oss;                                           \
            oss << "ASSERT_TRUE failed: " #cond " at " << __FILE__ << ":" << __LINE__; \
            throw minitest::AssertionFailure{oss.str()};                      \
        }                                                                     \
    } while (0)

#define ASSERT_FALSE(cond) ASSERT_TRUE(!(cond))

#define ASSERT_EQ(a, b)                                                       \
    do {                                                                      \
        auto va = (a);                                                       \
        auto vb = (b);                                                       \
        if (!(va == vb)) {                                                    \
            std::ostringstream oss;                                           \
            oss << "ASSERT_EQ failed: " #a " != " #b " (" << va << " != " << vb \
                << ") at " << __FILE__ << ":" << __LINE__;                    \
            throw minitest::AssertionFailure{oss.str()};                      \
        }                                                                     \
    } while (0)

#define ASSERT_CONTAINS(haystack, needle)                                     \
    do {                                                                      \
        std::string h = (haystack);                                          \
        std::string n = (needle);                                            \
        if (h.find(n) == std::string::npos) {                                \
            std::ostringstream oss;                                           \
            oss << "ASSERT_CONTAINS failed: \"" << h << "\" does not contain \"" \
                << n << "\" at " << __FILE__ << ":" << __LINE__;              \
            throw minitest::AssertionFailure{oss.str()};                      \
        }                                                                     \
    } while (0)
