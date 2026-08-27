#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors

# lava-submit.sh -- submit a LAVA job definition via direct curl call.
#
# Usage:
#   ./lava-submit.sh path/to/job.yaml
#
# Requires LAVA_URL + LAVA_TOKEN resolved via lava-env.sh (env vars, a
# $LAVA_TOKEN_FILE, or ~/.config/lava/token -- see that file for details).
#
# Prints the raw JSON response from LAVA (contains job_ids) on stdout.

set -euo pipefail
cd "$(dirname "$0")"
source ./lava-env.sh

if [ $# -ne 1 ]; then
    echo "usage: $0 <job-definition.yaml>" >&2
    exit 1
fi

job_file="$1"
if [ ! -f "$job_file" ]; then
    echo "lava-submit.sh: no such file: $job_file" >&2
    exit 1
fi

# jq builds the JSON body so the YAML's embedded quotes/newlines are escaped
# correctly; falls back to python3 if jq isn't installed.
if command -v jq >/dev/null 2>&1; then
    body="$(jq -Rs '{definition: .}' < "$job_file")"
else
    body="$(python3 -c '
import json, sys
print(json.dumps({"definition": sys.stdin.read()}))
' < "$job_file")"
fi

curl -sS -X POST \
    -H "Authorization: Token $LAVA_TOKEN" \
    -H "Content-Type: application/json" \
    --data "$body" \
    "$LAVA_URL/api/v0.2/jobs/"
echo
