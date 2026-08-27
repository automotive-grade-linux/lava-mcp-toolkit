// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

package main

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

// --- LavaClient.BuildURL ---

func TestBuildURL_NoQuery(t *testing.T) {
	c := NewLavaClient("https://lava.example.org/", "tok")
	got, err := c.BuildURL("jobs/", nil)
	if err != nil {
		t.Fatal(err)
	}
	want := "https://lava.example.org/api/v0.2/jobs/"
	if got != want {
		t.Errorf("got %q, want %q", got, want)
	}
}

func TestBuildURL_TrimsTrailingSlashOnBase(t *testing.T) {
	c := NewLavaClient("https://lava.example.org///", "tok")
	got, err := c.BuildURL("/devices/", nil)
	if err != nil {
		t.Fatal(err)
	}
	if !strings.HasPrefix(got, "https://lava.example.org/api/v0.2/devices/") {
		t.Errorf("unexpected url: %s", got)
	}
}

func TestBuildURL_DropsEmptyQueryValues(t *testing.T) {
	c := NewLavaClient("https://lava.example.org", "tok")
	got, err := c.BuildURL("/jobs/", map[string]string{"state": "", "health": "Complete"})
	if err != nil {
		t.Fatal(err)
	}
	if strings.Contains(got, "state=") {
		t.Errorf("empty query param should be dropped, got %s", got)
	}
	if !strings.Contains(got, "health=Complete") {
		t.Errorf("expected health=Complete in %s", got)
	}
}

// --- LavaClient.Do / auth header ---

func TestDo_SendsAuthHeaderAndPath(t *testing.T) {
	var gotAuth, gotPath string
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		gotAuth = r.Header.Get("Authorization")
		gotPath = r.URL.Path
		w.WriteHeader(200)
		w.Write([]byte(`{"count": 0, "results": []}`))
	}))
	defer srv.Close()

	c := NewLavaClient(srv.URL, "secret-token")
	status, body, err := c.Do("GET", "/jobs/", nil, nil)
	if err != nil {
		t.Fatal(err)
	}
	if status != 200 {
		t.Errorf("status = %d, want 200", status)
	}
	if gotAuth != "Token secret-token" {
		t.Errorf("Authorization header = %q", gotAuth)
	}
	if gotPath != "/api/v0.2/jobs/" {
		t.Errorf("path = %q", gotPath)
	}
	if !strings.Contains(string(body), "results") {
		t.Errorf("unexpected body: %s", body)
	}
}

func TestDo_SendsJSONBodyOnPost(t *testing.T) {
	var gotBody []byte
	var gotContentType string
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		gotContentType = r.Header.Get("Content-Type")
		buf := make([]byte, r.ContentLength)
		r.Body.Read(buf)
		gotBody = buf
		w.WriteHeader(201)
	}))
	defer srv.Close()

	c := NewLavaClient(srv.URL, "tok")
	status, _, err := c.Do("POST", "/jobs/", nil, map[string]string{"definition": "job: yaml"})
	if err != nil {
		t.Fatal(err)
	}
	if status != 201 {
		t.Errorf("status = %d, want 201", status)
	}
	if gotContentType != "application/json" {
		t.Errorf("content-type = %q", gotContentType)
	}
	var parsed map[string]string
	json.Unmarshal(gotBody, &parsed)
	if parsed["definition"] != "job: yaml" {
		t.Errorf("body not round-tripped: %s", gotBody)
	}
}

// --- FormatResult ---

func TestFormatResult_NetworkError(t *testing.T) {
	text, isErr := FormatResult(0, nil, &testErr{"boom"})
	if !isErr {
		t.Error("expected isErr true on network error")
	}
	if !strings.Contains(text, "boom") {
		t.Errorf("expected error text to mention cause, got %s", text)
	}
}

func TestFormatResult_HTTPErrorStatus(t *testing.T) {
	_, isErr := FormatResult(404, []byte("not found"), nil)
	if !isErr {
		t.Error("404 should be flagged as error")
	}
}

func TestFormatResult_HTTPSuccessStatus(t *testing.T) {
	text, isErr := FormatResult(200, []byte(`{"ok":true}`), nil)
	if isErr {
		t.Error("200 should not be flagged as error")
	}
	if !strings.Contains(text, "HTTP 200") {
		t.Errorf("expected status line, got %s", text)
	}
}

type testErr struct{ msg string }

func (e *testErr) Error() string { return e.msg }

// --- CallTool ---

func TestCallTool_MissingRequiredArg(t *testing.T) {
	c := NewLavaClient("https://unused.invalid", "tok")
	text, isErr := CallTool(c, "lava_get_job", map[string]interface{}{})
	if !isErr {
		t.Error("expected error when job_id missing")
	}
	if !strings.Contains(text, "job_id required") {
		t.Errorf("unexpected message: %s", text)
	}
}

func TestCallTool_UnknownTool(t *testing.T) {
	c := NewLavaClient("https://unused.invalid", "tok")
	text, isErr := CallTool(c, "not_a_real_tool", nil)
	if !isErr || !strings.Contains(text, "unknown tool") {
		t.Errorf("got (%q, %v)", text, isErr)
	}
}

func TestCallTool_ListJobsBuildsFilterQuery(t *testing.T) {
	var gotQuery string
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		gotQuery = r.URL.RawQuery
		w.WriteHeader(200)
		w.Write([]byte(`[]`))
	}))
	defer srv.Close()

	c := NewLavaClient(srv.URL, "tok")
	_, isErr := CallTool(c, "lava_list_jobs", map[string]interface{}{
		"health": "Incomplete", "device_type": "qemux86-64",
	})
	if isErr {
		t.Error("did not expect error")
	}
	if !strings.Contains(gotQuery, "health=Incomplete") || !strings.Contains(gotQuery, "device_type=qemux86-64") {
		t.Errorf("query missing expected filters: %s", gotQuery)
	}
}

func TestCallTool_RawRequestRejectsBadMethod(t *testing.T) {
	c := NewLavaClient("https://unused.invalid", "tok")
	_, isErr := CallTool(c, "lava_raw_request", map[string]interface{}{
		"method": "DELETE", "path": "jobs/1/",
	})
	if !isErr {
		t.Error("DELETE should be rejected")
	}
}

func TestCallTool_SubmitJobPostsDefinition(t *testing.T) {
	var gotBody map[string]string
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		json.NewDecoder(r.Body).Decode(&gotBody)
		w.WriteHeader(201)
		w.Write([]byte(`{"job_ids":["123"]}`))
	}))
	defer srv.Close()

	c := NewLavaClient(srv.URL, "tok")
	text, isErr := CallTool(c, "lava_submit_job", map[string]interface{}{"definition": "device_type: qemu"})
	if isErr {
		t.Errorf("unexpected error: %s", text)
	}
	if gotBody["definition"] != "device_type: qemu" {
		t.Errorf("definition not sent, got %v", gotBody)
	}
}

// --- HandleRPC ---

func TestHandleRPC_Initialize(t *testing.T) {
	c := NewLavaClient("https://unused.invalid", "tok")
	result, rpcErr := HandleRPC(c, RPCRequest{Method: "initialize"})
	if rpcErr != nil {
		t.Fatalf("unexpected error: %v", rpcErr)
	}
	m := result.(map[string]interface{})
	if m["protocolVersion"] != "2024-11-05" {
		t.Errorf("unexpected protocolVersion: %v", m["protocolVersion"])
	}
}

func TestHandleRPC_ToolsList(t *testing.T) {
	c := NewLavaClient("https://unused.invalid", "tok")
	result, rpcErr := HandleRPC(c, RPCRequest{Method: "tools/list"})
	if rpcErr != nil {
		t.Fatalf("unexpected error: %v", rpcErr)
	}
	m := result.(map[string]interface{})
	tools := m["tools"].([]Tool)
	if len(tools) != len(Tools) {
		t.Errorf("expected %d tools, got %d", len(Tools), len(tools))
	}
}

func TestHandleRPC_UnknownMethod(t *testing.T) {
	c := NewLavaClient("https://unused.invalid", "tok")
	_, rpcErr := HandleRPC(c, RPCRequest{Method: "bogus/method"})
	if rpcErr == nil || rpcErr.Code != -32601 {
		t.Errorf("expected -32601, got %v", rpcErr)
	}
}

func TestHandleRPC_ToolsCallRoutesToCallTool(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.WriteHeader(200)
		w.Write([]byte(`{"hostname":"qemux86-64-01"}`))
	}))
	defer srv.Close()
	c := NewLavaClient(srv.URL, "tok")

	params, _ := json.Marshal(map[string]interface{}{
		"name":      "lava_get_device",
		"arguments": map[string]interface{}{"hostname": "qemux86-64-01"},
	})
	result, rpcErr := HandleRPC(c, RPCRequest{Method: "tools/call", Params: params})
	if rpcErr != nil {
		t.Fatalf("unexpected error: %v", rpcErr)
	}
	m := result.(map[string]interface{})
	if m["isError"] != false {
		t.Errorf("expected isError=false, got %v", m["isError"])
	}
}
