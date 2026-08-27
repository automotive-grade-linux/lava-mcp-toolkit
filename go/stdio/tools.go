// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

package main

import (
	"encoding/json"
	"strings"
)

type Tool struct {
	Name        string                 `json:"name"`
	Description string                 `json:"description"`
	InputSchema map[string]interface{} `json:"inputSchema"`
}

func schemaObj(props map[string]interface{}, required []string) map[string]interface{} {
	s := map[string]interface{}{"type": "object", "properties": props}
	if len(required) > 0 {
		s["required"] = required
	}
	return s
}

func strProp(desc string) map[string]interface{} {
	return map[string]interface{}{"type": "string", "description": desc}
}

var Tools = []Tool{
	{
		Name:        "lava_list_jobs",
		Description: "List LAVA test jobs. Optional filters: state, health, device_type, submitter, ordering, limit, offset.",
		InputSchema: schemaObj(map[string]interface{}{
			"state":       strProp("Submitted|Scheduling|Scheduled|Running|Canceling|Finished"),
			"health":      strProp("Unknown|Complete|Incomplete|Canceled"),
			"device_type": strProp("device type name"),
			"submitter":   strProp("username"),
			"ordering":    strProp("e.g. -submit_time"),
			"limit":       strProp("page size"),
			"offset":      strProp("page offset"),
		}, nil),
	},
	{
		Name:        "lava_get_job",
		Description: "Get details of a single LAVA job by id.",
		InputSchema: schemaObj(map[string]interface{}{"job_id": strProp("job id")}, []string{"job_id"}),
	},
	{
		Name:        "lava_job_logs",
		Description: "Fetch log lines for a job, optionally starting at a given line offset.",
		InputSchema: schemaObj(map[string]interface{}{
			"job_id": strProp("job id"),
			"start":  strProp("line offset to start from, default 0"),
		}, []string{"job_id"}),
	},
	{
		Name:        "lava_submit_job",
		Description: "Submit a new LAVA job. definition must be a complete LAVA job YAML string.",
		InputSchema: schemaObj(map[string]interface{}{"definition": strProp("full job definition YAML")}, []string{"definition"}),
	},
	{
		Name:        "lava_cancel_job",
		Description: "Cancel a running or queued LAVA job.",
		InputSchema: schemaObj(map[string]interface{}{"job_id": strProp("job id")}, []string{"job_id"}),
	},
	{
		Name:        "lava_list_devices",
		Description: "List LAVA devices. Optional filters: device_type, health, state.",
		InputSchema: schemaObj(map[string]interface{}{
			"device_type": strProp("device type name"),
			"health":      strProp("Good|Unknown|Looping|Bad|Maintenance|Retired"),
			"state":       strProp("Idle|Reserved|Running"),
		}, nil),
	},
	{
		Name:        "lava_get_device",
		Description: "Get details of a single device by hostname.",
		InputSchema: schemaObj(map[string]interface{}{"hostname": strProp("device hostname")}, []string{"hostname"}),
	},
	{
		Name: "lava_raw_request",
		Description: "Escape hatch: raw REST call under /api/v0.2/. Use only when no other tool covers the need. " +
			"method: GET|POST|PUT. path: relative path under /api/v0.2/, e.g. 'devicetypes/'.",
		InputSchema: schemaObj(map[string]interface{}{
			"method": strProp("GET, POST, or PUT"),
			"path":   strProp("path relative to /api/v0.2/, e.g. 'devicetypes/'"),
			"query":  strProp("optional JSON object of query params, as a JSON string"),
			"body":   strProp("optional JSON body, as a JSON string"),
		}, []string{"method", "path"}),
	},
}

func argStr(args map[string]interface{}, key string) string {
	if v, ok := args[key]; ok {
		if s, ok := v.(string); ok {
			return s
		}
	}
	return ""
}

// CallTool dispatches a tool invocation against the given client. Kept
// separate from JSON-RPC/transport plumbing so it can be unit tested against
// an httptest.Server-backed LavaClient.
func CallTool(c *LavaClient, name string, args map[string]interface{}) (string, bool) {
	switch name {
	case "lava_list_jobs":
		q := map[string]string{
			"state":       argStr(args, "state"),
			"health":      argStr(args, "health"),
			"device_type": argStr(args, "device_type"),
			"submitter":   argStr(args, "submitter"),
			"ordering":    argStr(args, "ordering"),
			"limit":       argStr(args, "limit"),
			"offset":      argStr(args, "offset"),
		}
		return FormatResult(c.Do("GET", "/jobs/", q, nil))

	case "lava_get_job":
		id := argStr(args, "job_id")
		if id == "" {
			return "error: job_id required", true
		}
		return FormatResult(c.Do("GET", "/jobs/"+id+"/", nil, nil))

	case "lava_job_logs":
		id := argStr(args, "job_id")
		if id == "" {
			return "error: job_id required", true
		}
		q := map[string]string{"start": argStr(args, "start")}
		return FormatResult(c.Do("GET", "/jobs/"+id+"/logs/", q, nil))

	case "lava_submit_job":
		def := argStr(args, "definition")
		if def == "" {
			return "error: definition required", true
		}
		return FormatResult(c.Do("POST", "/jobs/", nil, map[string]string{"definition": def}))

	case "lava_cancel_job":
		id := argStr(args, "job_id")
		if id == "" {
			return "error: job_id required", true
		}
		return FormatResult(c.Do("POST", "/jobs/"+id+"/cancel/", nil, map[string]string{}))

	case "lava_list_devices":
		q := map[string]string{
			"device_type": argStr(args, "device_type"),
			"health":      argStr(args, "health"),
			"state":       argStr(args, "state"),
		}
		return FormatResult(c.Do("GET", "/devices/", q, nil))

	case "lava_get_device":
		h := argStr(args, "hostname")
		if h == "" {
			return "error: hostname required", true
		}
		return FormatResult(c.Do("GET", "/devices/"+h+"/", nil, nil))

	case "lava_raw_request":
		method := strings.ToUpper(argStr(args, "method"))
		path := argStr(args, "path")
		if method != "GET" && method != "POST" && method != "PUT" {
			return "error: method must be GET, POST, or PUT", true
		}
		if path == "" {
			return "error: path required", true
		}
		var query map[string]string
		if qs := argStr(args, "query"); qs != "" {
			_ = json.Unmarshal([]byte(qs), &query)
		}
		var body interface{}
		if bs := argStr(args, "body"); bs != "" {
			var b interface{}
			if err := json.Unmarshal([]byte(bs), &b); err == nil {
				body = b
			}
		}
		return FormatResult(c.Do(method, path, query, body))

	default:
		return "error: unknown tool " + name, true
	}
}
