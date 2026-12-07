// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

package main

import (
	"bytes"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"strings"
	"testing"
)

// --- ParseUserMappings ---

func TestParseUserMappings_ValidMultiUser(t *testing.T) {
	data := []byte(`[
		{"mcp_token":"tok-u1","name":"MCPUser1","lava_url":"https://lava.example.org","lava_token":"L1"},
		{"mcp_token":"tok-u2","name":"MCPUser2","lava_url":"https://lava.example.org","lava_token":"L1"},
		{"mcp_token":"tok-u3","name":"MCPUser3","lava_url":"https://lava.example.org","lava_token":"L2"}
	]`)
	m, err := ParseUserMappings(data)
	if err != nil {
		t.Fatal(err)
	}
	if len(m) != 3 {
		t.Fatalf("expected 3 entries, got %d", len(m))
	}
	if m["tok-u1"].LavaToken != m["tok-u2"].LavaToken {
		t.Error("MCPUser1 and MCPUser2 should share the same LAVA token")
	}
	if m["tok-u3"].LavaToken == m["tok-u1"].LavaToken {
		t.Error("MCPUser3 should map to a different LAVA token")
	}
}

func TestParseUserMappings_RejectsMissingFields(t *testing.T) {
	data := []byte(`[{"mcp_token":"tok","name":"X"}]`) // missing lava_url/lava_token
	_, err := ParseUserMappings(data)
	if err == nil {
		t.Fatal("expected error for incomplete entry")
	}
}

func TestParseUserMappings_RejectsInvalidJSON(t *testing.T) {
	_, err := ParseUserMappings([]byte("not json"))
	if err == nil {
		t.Fatal("expected error for invalid json")
	}
}

func TestUserStore_ReloadAndLookup(t *testing.T) {
	f, err := os.CreateTemp("", "users*.json")
	if err != nil {
		t.Fatal(err)
	}
	defer os.Remove(f.Name())
	f.WriteString(`[{"mcp_token":"abc","name":"Test","lava_url":"https://x","lava_token":"y"}]`)
	f.Close()

	store, err := LoadUserStore(f.Name())
	if err != nil {
		t.Fatal(err)
	}
	u, ok := store.Lookup("abc")
	if !ok || u.Name != "Test" {
		t.Errorf("lookup failed: %v %v", u, ok)
	}
	_, ok = store.Lookup("does-not-exist")
	if ok {
		t.Error("expected lookup miss")
	}
}

// --- BearerToken ---

func TestBearerToken_Valid(t *testing.T) {
	if got := BearerToken("Bearer abc123"); got != "abc123" {
		t.Errorf("got %q", got)
	}
}

func TestBearerToken_MissingPrefix(t *testing.T) {
	if got := BearerToken("abc123"); got != "" {
		t.Errorf("got %q, want empty", got)
	}
}

func TestBearerToken_Empty(t *testing.T) {
	if got := BearerToken(""); got != "" {
		t.Errorf("got %q, want empty", got)
	}
}

// --- CallToolAsUser ---

func TestCallToolAsUser_Whoami_NeverLeaksToken(t *testing.T) {
	u := UserMapping{Name: "MCPUser1", LavaURL: "https://lava.example.org", LavaToken: "super-secret"}
	text, isErr := CallToolAsUser(u, "lava_whoami", nil)
	if isErr {
		t.Fatal("whoami should not error")
	}
	if strings.Contains(text, "super-secret") {
		t.Fatal("whoami result leaked the LAVA token")
	}
	var parsed map[string]string
	json.Unmarshal([]byte(text), &parsed)
	if parsed["mcp_name"] != "MCPUser1" || parsed["lava_url"] != "https://lava.example.org" {
		t.Errorf("unexpected whoami payload: %v", parsed)
	}
}

func TestCallToolAsUser_DelegatesToSharedCallTool(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.WriteHeader(200)
		w.Write([]byte(`[]`))
	}))
	defer srv.Close()
	u := UserMapping{Name: "MCPUser1", LavaURL: srv.URL, LavaToken: "tok"}
	_, isErr := CallToolAsUser(u, "lava_list_jobs", nil)
	if isErr {
		t.Error("expected success delegating to shared CallTool")
	}
}

// --- HandleRPC (multi-user) ---

func TestHandleRPC_ToolsListIncludesWhoami(t *testing.T) {
	u := UserMapping{Name: "X", LavaURL: "https://unused.invalid", LavaToken: "t"}
	result, rpcErr := HandleRPC(u, RPCRequest{Method: "tools/list"})
	if rpcErr != nil {
		t.Fatal(rpcErr)
	}
	m := result.(map[string]interface{})
	tools := m["tools"].([]Tool)
	found := false
	for _, tool := range tools {
		if tool.Name == "lava_whoami" {
			found = true
		}
	}
	if !found {
		t.Error("expected lava_whoami in server tool list")
	}
}

// --- HTTP handler: auth enforcement ---

func TestMcpHandler_RejectsMissingToken(t *testing.T) {
	store := NewUserStore("")
	req := httptest.NewRequest("POST", "/mcp", bytes.NewBufferString("{}"))
	w := httptest.NewRecorder()
	mcpHandler(store)(w, req)
	if w.Code != http.StatusUnauthorized {
		t.Errorf("status = %d, want 401", w.Code)
	}
}

func TestMcpHandler_RejectsUnknownToken(t *testing.T) {
	store := NewUserStore("")
	req := httptest.NewRequest("POST", "/mcp", bytes.NewBufferString("{}"))
	req.Header.Set("Authorization", "Bearer nope")
	w := httptest.NewRecorder()
	mcpHandler(store)(w, req)
	if w.Code != http.StatusUnauthorized {
		t.Errorf("status = %d, want 401", w.Code)
	}
}

func TestMcpHandler_RejectsNonPost(t *testing.T) {
	store := NewUserStore("")
	req := httptest.NewRequest("GET", "/mcp", nil)
	w := httptest.NewRecorder()
	mcpHandler(store)(w, req)
	if w.Code != http.StatusMethodNotAllowed {
		t.Errorf("status = %d, want 405", w.Code)
	}
}

func TestMcpHandler_AcceptsValidTokenAndRoutesPerUser(t *testing.T) {
	f, _ := os.CreateTemp("", "users*.json")
	defer os.Remove(f.Name())
	f.WriteString(`[
		{"mcp_token":"tok-u1","name":"MCPUser1","lava_url":"https://a.invalid","lava_token":"L1"},
		{"mcp_token":"tok-u3","name":"MCPUser3","lava_url":"https://b.invalid","lava_token":"L2"}
	]`)
	f.Close()
	store, err := LoadUserStore(f.Name())
	if err != nil {
		t.Fatal(err)
	}

	body, _ := json.Marshal(map[string]interface{}{
		"jsonrpc": "2.0", "id": 1, "method": "tools/call",
		"params": map[string]interface{}{"name": "lava_whoami", "arguments": map[string]interface{}{}},
	})

	for _, tc := range []struct {
		token   string
		wantURL string
	}{
		{"tok-u1", "https://a.invalid"},
		{"tok-u3", "https://b.invalid"},
	} {
		req := httptest.NewRequest("POST", "/mcp", bytes.NewReader(body))
		req.Header.Set("Authorization", "Bearer "+tc.token)
		w := httptest.NewRecorder()
		mcpHandler(store)(w, req)
		if w.Code != http.StatusOK {
			t.Fatalf("token %s: status = %d", tc.token, w.Code)
		}
		if !strings.Contains(w.Body.String(), tc.wantURL) {
			t.Errorf("token %s: expected response to contain %s, got %s", tc.token, tc.wantURL, w.Body.String())
		}
	}
}
