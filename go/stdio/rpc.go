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

const ServerName = "lava-mcp-stdio"
const ServerVersion = "0.1.0"

// HandleRPC dispatches one already-parsed JSON-RPC request against client c
// and returns (result, error). No I/O here beyond what CallTool/LavaClient do
// - this function is what the unit tests exercise directly.
func HandleRPC(c *LavaClient, req RPCRequest) (interface{}, *RPCError) {
	switch req.Method {
	case "initialize":
		return map[string]interface{}{
			"protocolVersion": "2024-11-05",
			"capabilities":    map[string]interface{}{"tools": map[string]interface{}{}},
			"serverInfo":      map[string]interface{}{"name": ServerName, "version": ServerVersion},
		}, nil

	case "tools/list":
		return map[string]interface{}{"tools": Tools}, nil

	case "tools/call":
		var params struct {
			Name      string                 `json:"name"`
			Arguments map[string]interface{} `json:"arguments"`
		}
		_ = json.Unmarshal(req.Params, &params)
		text, isErr := CallTool(c, params.Name, params.Arguments)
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
