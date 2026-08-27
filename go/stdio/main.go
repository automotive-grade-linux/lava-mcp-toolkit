// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

// lava-mcp-stdio: MCP (Model Context Protocol) server, stdio transport, stdlib only.
// Single identity per process: one LAVA user/token, taken from the environment.
// The OS process boundary is the auth boundary. For multiple independent MCP
// users mapped to possibly-different LAVA users behind one shared,
// network-reachable server, use the sibling `server` variant instead.
//
// Env:
//
//	LAVA_URL    e.g. https://lava.automotivelinux.org   (required)
//	LAVA_TOKEN  API token created in the LAVA web UI     (required)
//
// Build: go build -o lava-mcp-stdio .
// Test:  go test ./...
package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"io"
	"log"
	"os"
	"strings"
)

func main() {
	base := os.Getenv("LAVA_URL")
	token := os.Getenv("LAVA_TOKEN")
	if base == "" || token == "" {
		log.SetOutput(os.Stderr)
		log.Fatalf("lava-mcp-stdio: LAVA_URL and LAVA_TOKEN must be set in the environment")
	}
	client := NewLavaClient(base, token)

	reader := bufio.NewReader(os.Stdin)
	writer := os.Stdout

	for {
		line, err := reader.ReadString('\n')
		if err != nil {
			if err == io.EOF {
				return
			}
			fmt.Fprintln(os.Stderr, "read error:", err)
			return
		}
		line = strings.TrimSpace(line)
		if line == "" {
			continue
		}

		var req RPCRequest
		if err := json.Unmarshal([]byte(line), &req); err != nil {
			continue
		}
		isNotification := len(req.ID) == 0

		if req.Method == "notifications/initialized" {
			continue // no response for notifications
		}
		if isNotification {
			continue
		}

		result, rpcErr := HandleRPC(client, req)
		resp := RPCResponse{JSONRPC: "2.0", ID: req.ID}
		if rpcErr != nil {
			resp.Error = rpcErr
		} else {
			resp.Result = result
		}
		b, _ := json.Marshal(resp)
		writer.Write(b)
		writer.Write([]byte("\n"))
	}
}
