// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

//! MCP prompts: ready-made requests that walk the model through a common
//! investigation with this server's tools. Transport independent.
//! Mirrors python/*/prompts.py (same texts).
//!
//! `prompt_list()` is the `prompts/list` answer; `get_prompt(name, args)` is
//! the `prompts/get` answer (`None` for an unknown name).

use serde_json::{json, Value};

/// What the server tells every client at initialize time.
pub const INSTRUCTIONS: &str = "LAVA runs test jobs on real and virtual boards.
A job is submitted against a device type (a model of board), runs on one device
(a physical board) attached to a worker (the machine driving it). Jobs, devices
and workers have a state (lifecycle step) and a health (usable? for a finished
job: did it pass?). A job with health Complete ran every step, so its results
say what passed; Incomplete means a step failed to run and results may be missing.

Most tools only read. These change the instance (clients may ask first):
lava_submit_job, lava_resubmit_job, lava_cancel_job, lava_set_device_type_template,
lava_set_device_type_health_check, lava_set_device_dictionary, lava_set_device_health,
lava_set_worker_health, lava_raw_request. A device type template or a device
dictionary is used by every job on those boards: read the current one before
replacing it.

Start with lava_system_info when a call is refused: the tools act with the
permissions of the token's user.";

/// `prompts/list` answer.
pub fn prompt_list() -> Value {
    let hours = json!({"name": "hours", "description": "time window in hours, default 24", "required": false});
    let dt = json!({"name": "device_type", "description": "only this device type", "required": false});
    json!([
        {"name": "devices_status",
         "description": "Report the status of the devices from the jobs of the last hours.",
         "arguments": [hours, dt]},
        {"name": "device_dictionaries_review",
         "description": "Look for mistakes in the device dictionaries.",
         "arguments": [dt]}
    ])
}

/// A string argument, trimmed; "" when missing.
fn text_arg(args: &Value, key: &str) -> String {
    match args.get(key) {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

/// Build the messages of one prompt, or `None` when the name is unknown.
pub fn get_prompt(name: &str, args: &Value) -> Option<Value> {
    let dt = text_arg(args, "device_type");
    let scope = if dt.is_empty() { String::new() } else { format!(" of device type {}", dt) };
    let dt_arg = if dt.is_empty() { String::new() } else { format!(" with device_type=\"{}\"", dt) };
    let text = match name {
        "devices_status" => {
            let hours = Some(text_arg(args, "hours")).filter(|h| !h.is_empty()).unwrap_or_else(|| "24".to_string());
            format!(
                "Report the status of the devices{scope} from the jobs of the last {hours} hours.\n\
1. Call lava_jobs_stats{dt_arg} and hours=\"{hours}\": it ranks the devices by failure rate.\n\
2. For the worst devices, read some failed jobs (lava_get_job, lava_job_logs) and find the root cause of each failure.\n\
3. Group the failures by root cause. For each group say whether it looks like an infrastructure issue (board, network, worker) or a test issue.\n\
4. Check lava_list_devices for devices in a bad health.\n\
Finish with the devices ranked by failure rate and what to do first."
            )
        }
        "device_dictionaries_review" => format!(
            "Review the device dictionaries of the devices{scope} for configuration mistakes.\n\
1. List the devices with lava_list_devices{dt_arg}.\n\
2. Read each dictionary with lava_device_dictionary.\n\
3. Look for a command reaching the port of another device, a resource (serial port, power port, address) assigned to two devices, and values that differ from the other devices of the same type without a reason.\n\
Report each mistake with the device names and the line. Do not change anything."
        ),
        _ => return None,
    };
    let first = text.split('\n').next().unwrap_or("").to_string();
    Some(json!({"description": first,
                "messages": [{"role": "user", "content": {"type": "text", "text": text}}]}))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both prompts are listed; devices_status puts its arguments into the text.
    #[test]
    fn list_and_get() {
        let names: Vec<String> = prompt_list().as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap().to_string()).collect();
        assert_eq!(names, ["devices_status", "device_dictionaries_review"]);
        let p = get_prompt("devices_status", &json!({"hours": "6", "device_type": "qemu"})).unwrap();
        let text = p["messages"][0]["content"]["text"].as_str().unwrap();
        assert!(text.contains("last 6 hours"));
        assert!(text.contains("device_type=\"qemu\""));
    }

    /// Without arguments the window is 24 hours and no device type is named.
    #[test]
    fn defaults() {
        let p = get_prompt("devices_status", &json!({})).unwrap();
        let text = p["messages"][0]["content"]["text"].as_str().unwrap();
        assert!(text.contains("last 24 hours") && !text.contains("device_type="));
    }

    #[test]
    fn unknown_prompt() {
        assert!(get_prompt("nope", &json!({})).is_none());
    }
}
