# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors

# lava-mcp-stdio (C++)
#
# Requires: g++ (C++17), nlohmann-json3-dev (or vendor json.hpp yourself),
# and the `curl` binary on PATH at runtime.
#
#   Debian/Ubuntu: apt install g++ nlohmann-json3-dev
#   Fedora:        dnf install gcc-c++ json-devel
#   macOS:         brew install nlohmann-json

CXX      ?= g++
CXXFLAGS ?= -std=c++17 -O2 -Wall -Wextra
SRC      := src/lava_client.cpp src/tools.cpp src/rpc.cpp
MAIN     := src/main.cpp
TESTSRC  := tests/test_main.cpp

.PHONY: all test clean

all: lava-mcp-stdio

lava-mcp-stdio: $(MAIN) $(SRC)
	$(CXX) $(CXXFLAGS) -Isrc $^ -o $@

test: lava-mcp-stdio-tests
	./lava-mcp-stdio-tests

lava-mcp-stdio-tests: $(TESTSRC) $(SRC)
	$(CXX) $(CXXFLAGS) -Isrc -Itests $^ -o $@

clean:
	rm -f lava-mcp-stdio lava-mcp-stdio-tests
