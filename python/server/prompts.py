# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors

"""MCP prompts: ready-made requests that walk the model through a common
investigation with this server's tools. Transport independent.

`PROMPTS` is the `prompts/list` answer; `get_prompt(name, args)` is the
`prompts/get` answer (None for an unknown name).
"""
from __future__ import annotations

# What the server tells every client at initialize time.
INSTRUCTIONS = """LAVA runs test jobs on real and virtual boards.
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
permissions of the token's user."""

_HOURS = {"name": "hours", "description": "time window in hours, default 24", "required": False}
_DT = {"name": "device_type", "description": "only this device type", "required": False}

PROMPTS = [
    {"name": "devices_status",
     "description": "Report the status of the devices from the jobs of the last hours.",
     "arguments": [_HOURS, _DT]},
    {"name": "device_dictionaries_review",
     "description": "Look for mistakes in the device dictionaries.",
     "arguments": [_DT]},
]


def get_prompt(name: str, args: dict | None) -> dict | None:
    """Build the messages of one prompt, or None when the name is unknown."""
    args = args or {}
    dt = str(args.get("device_type") or "").strip()
    scope = f" of device type {dt}" if dt else ""
    dt_arg = f' with device_type="{dt}"' if dt else ""
    if name == "devices_status":
        hours = str(args.get("hours") or "24").strip()
        text = (
            f"Report the status of the devices{scope} from the jobs of the last {hours} hours.\n"
            f'1. Call lava_jobs_stats{dt_arg} and hours="{hours}": it ranks the devices by failure rate.\n'
            "2. For the worst devices, read some failed jobs (lava_get_job, lava_job_logs) and "
            "find the root cause of each failure.\n"
            "3. Group the failures by root cause. For each group say whether it looks like an "
            "infrastructure issue (board, network, worker) or a test issue.\n"
            "4. Check lava_list_devices for devices in a bad health.\n"
            "Finish with the devices ranked by failure rate and what to do first.")
    elif name == "device_dictionaries_review":
        text = (
            f"Review the device dictionaries of the devices{scope} for configuration mistakes.\n"
            f"1. List the devices with lava_list_devices{dt_arg}.\n"
            "2. Read each dictionary with lava_device_dictionary.\n"
            "3. Look for a command reaching the port of another device, a resource (serial port, "
            "power port, address) assigned to two devices, and values that differ from the "
            "other devices of the same type without a reason.\n"
            "Report each mistake with the device names and the line. Do not change anything.")
    else:
        return None
    return {"description": text.split("\n", 1)[0],
            "messages": [{"role": "user", "content": {"type": "text", "text": text}}]}
