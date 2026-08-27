#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors

# lava-poll.sh -- poll a LAVA job's state/health and stream its log via curl.
#
# Usage:
#   ./lava-poll.sh <job-id>              # one-shot status check
#   ./lava-poll.sh <job-id> --watch      # poll every 5s until Finished, then dump full log
#
# Requires LAVA_URL + LAVA_TOKEN resolved via lava-env.sh.

set -euo pipefail
cd "$(dirname "$0")"
source ./lava-env.sh

if [ $# -lt 1 ]; then
    echo "usage: $0 <job-id> [--watch]" >&2
    exit 1
fi

job_id="$1"
watch="${2:-}"

fetch_job() {
    curl -sS -H "Authorization: Token $LAVA_TOKEN" "$LAVA_URL/api/v0.2/jobs/$job_id/"
}

fetch_logs() {
    curl -sS -H "Authorization: Token $LAVA_TOKEN" "$LAVA_URL/api/v0.2/jobs/$job_id/logs/"
}

extract_field() {
    # $1 = JSON on stdin, $2 = field name
    python3 -c "
import json, sys
data = json.load(sys.stdin)
print(data.get('$2', ''))
"
}

if [ "$watch" != "--watch" ]; then
    fetch_job | python3 -m json.tool
    exit 0
fi

echo "watching job $job_id (Ctrl-C to stop)..." >&2
while true; do
    job_json="$(fetch_job)"
    state="$(echo "$job_json" | extract_field - state)"
    health="$(echo "$job_json" | extract_field - health)"
    echo "state=$state health=$health" >&2
    if [ "$state" = "Finished" ]; then
        break
    fi
    sleep 5
done

echo "--- final log ---"
fetch_logs
echo
