// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

// lava-mcp-server: MCP (Model Context Protocol) server, HTTP transport, stdlib only.
// Multi-tenant: each caller authenticates with its own MCP token (Bearer); the
// server looks that token up in a mapping file and uses the associated LAVA
// user's token to talk to the LAVA REST API. LAVA tokens never reach the
// caller or the model.
//
// Env:
//
//	LAVA_MCP_USERS_FILE  path to JSON mapping file (default: ./users.json)
//	LAVA_MCP_ADDR        listen address (default: 127.0.0.1:8787)
//
// Build: go build -o lava-mcp-server .
// Test:  go test ./...
package main

import (
	"encoding/json"
	"io"
	"log"
	"net/http"
	"os"
	"strings"
)

// BearerToken extracts a bearer token from an Authorization header value.
// Pure string function, easy to unit test.
func BearerToken(authHeader string) string {
	const prefix = "Bearer "
	if strings.HasPrefix(authHeader, prefix) {
		return strings.TrimSpace(strings.TrimPrefix(authHeader, prefix))
	}
	return ""
}

func mcpHandler(store *UserStore) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPost {
			http.Error(w, "method not allowed", http.StatusMethodNotAllowed)
			return
		}
		token := BearerToken(r.Header.Get("Authorization"))
		if token == "" {
			w.Header().Set("WWW-Authenticate", `Bearer realm="lava-mcp"`)
			http.Error(w, "missing bearer token", http.StatusUnauthorized)
			return
		}
		u, ok := store.Lookup(token)
		if !ok {
			log.Printf("auth reject: unknown mcp token from %s", r.RemoteAddr)
			http.Error(w, "invalid token", http.StatusUnauthorized)
			return
		}

		body, err := io.ReadAll(r.Body)
		if err != nil {
			http.Error(w, "read error", http.StatusBadRequest)
			return
		}
		var req RPCRequest
		if err := json.Unmarshal(body, &req); err != nil {
			http.Error(w, "invalid json-rpc", http.StatusBadRequest)
			return
		}

		result, rpcErr := HandleRPC(u, req)
		resp := RPCResponse{JSONRPC: "2.0", ID: req.ID}
		if rpcErr != nil {
			resp.Error = rpcErr
		} else {
			resp.Result = result
		}
		if req.Method == "tools/call" {
			var params struct {
				Name string `json:"name"`
			}
			_ = json.Unmarshal(req.Params, &params)
			log.Printf("call user=%s tool=%s", u.Name, params.Name)
		}

		w.Header().Set("Content-Type", "application/json")
		b, _ := json.Marshal(resp)
		w.Write(b)
	}
}

func main() {
	log.SetOutput(os.Stderr)

	usersFile := os.Getenv("LAVA_MCP_USERS_FILE")
	if usersFile == "" {
		usersFile = "users.json"
	}
	store, err := LoadUserStore(usersFile)
	if err != nil {
		log.Fatalf("lava-mcp-server: %v", err)
	}

	addr := os.Getenv("LAVA_MCP_ADDR")
	if addr == "" {
		addr = "127.0.0.1:8787"
	}

	mux := http.NewServeMux()
	mux.HandleFunc("/healthz", func(w http.ResponseWriter, r *http.Request) {
		w.WriteHeader(http.StatusOK)
		w.Write([]byte("ok"))
	})
	mux.HandleFunc("/mcp", mcpHandler(store))

	log.Printf("lava-mcp-server listening on %s (users file: %s)", addr, store.path)
	if err := http.ListenAndServe(addr, mux); err != nil {
		log.Fatal(err)
	}
}
