// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

package main

import "encoding/json"

type RPCRequest struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      json.RawMessage `json:"id,omitempty"`
	Method  string          `json:"method"`
	Params  json.RawMessage `json:"params,omitempty"`
}

type RPCResponse struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      json.RawMessage `json:"id,omitempty"`
	Result  interface{}     `json:"result,omitempty"`
	Error   *RPCError       `json:"error,omitempty"`
}

type RPCError struct {
	Code    int    `json:"code"`
	Message string `json:"message"`
}

const ServerName = "lava-mcp-server"
const ServerVersion = "0.1.0"

var whoamiTool = Tool{
	Name:        "lava_whoami",
	Description: "Return the LAVA identity (name and instance URL, never the token) that this caller's MCP token is mapped to.",
	InputSchema: schemaObj(map[string]interface{}{}, nil),
}

// ServerTools is the tool list exposed by the multi-user server: the shared
// LAVA tools plus lava_whoami.
var ServerTools = append([]Tool{whoamiTool}, Tools...)

// CallToolAsUser adds the identity-aware lava_whoami tool on top of the
// shared CallTool dispatch used by both variants.
func CallToolAsUser(u UserMapping, name string, args map[string]interface{}) (string, bool) {
	if name == "lava_whoami" {
		b, _ := json.Marshal(map[string]string{"mcp_name": u.Name, "lava_url": u.LavaURL})
		return string(b), false
	}
	client := NewLavaClient(u.LavaURL, u.LavaToken)
	return CallTool(client, name, args)
}

// HandleRPC dispatches one already-parsed JSON-RPC request on behalf of the
// given (already-authenticated) user mapping.
func HandleRPC(u UserMapping, req RPCRequest) (interface{}, *RPCError) {
	switch req.Method {
	case "initialize":
		return map[string]interface{}{
			"protocolVersion": "2024-11-05",
			"capabilities":    map[string]interface{}{"tools": map[string]interface{}{}},
			"serverInfo":      map[string]interface{}{"name": ServerName, "version": ServerVersion},
		}, nil

	case "tools/list":
		return map[string]interface{}{"tools": ServerTools}, nil

	case "tools/call":
		var params struct {
			Name      string                 `json:"name"`
			Arguments map[string]interface{} `json:"arguments"`
		}
		_ = json.Unmarshal(req.Params, &params)
		text, isErr := CallToolAsUser(u, params.Name, params.Arguments)
		return map[string]interface{}{
			"content": []map[string]interface{}{{"type": "text", "text": text}},
			"isError": isErr,
		}, nil

	case "ping":
		return map[string]interface{}{}, nil

	default:
		return nil, &RPCError{Code: -32601, Message: "method not found: " + req.Method}
	}
}
