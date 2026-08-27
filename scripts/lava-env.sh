#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors

# lava-env.sh -- resolve LAVA_URL and LAVA_TOKEN for the other scripts in this
# directory. Source this file, don't execute it directly:
#   source ./lava-env.sh
#
# Token resolution order (first match wins):
#   1. $LAVA_TOKEN environment variable
#   2. $LAVA_TOKEN_FILE environment variable, pointing at a file whose
#      contents (first line, trimmed) is the token
#   3. ~/.config/lava/token
#
# URL resolution order:
#   1. $LAVA_URL environment variable
#   2. ~/.config/lava/url
#
# The token is never echoed, logged, or written anywhere by this script.

set -euo pipefail

_lava_default_token_file="$HOME/.config/lava/token"
_lava_default_url_file="$HOME/.config/lava/url"

if [ -z "${LAVA_URL:-}" ]; then
    if [ -f "$_lava_default_url_file" ]; then
        LAVA_URL="$(head -n1 "$_lava_default_url_file" | tr -d '[:space:]')"
    fi
fi

if [ -z "${LAVA_TOKEN:-}" ]; then
    token_file="${LAVA_TOKEN_FILE:-$_lava_default_token_file}"
    if [ -f "$token_file" ]; then
        # Warn (to stderr only) if permissions are loose; never print the token itself.
        perms="$(stat -c '%a' "$token_file" 2>/dev/null || stat -f '%Lp' "$token_file" 2>/dev/null || echo '')"
        if [ -n "$perms" ] && [ "$perms" != "600" ] && [ "$perms" != "400" ]; then
            echo "lava-env.sh: warning: $token_file is not chmod 600/400" >&2
        fi
        LAVA_TOKEN="$(head -n1 "$token_file" | tr -d '[:space:]')"
    fi
fi

if [ -z "${LAVA_URL:-}" ]; then
    echo "lava-env.sh: LAVA_URL not set (env var or $_lava_default_url_file)" >&2
    exit 1
fi
if [ -z "${LAVA_TOKEN:-}" ]; then
    echo "lava-env.sh: LAVA_TOKEN not set (env var, \$LAVA_TOKEN_FILE, or $_lava_default_token_file)" >&2
    exit 1
fi

export LAVA_URL LAVA_TOKEN
