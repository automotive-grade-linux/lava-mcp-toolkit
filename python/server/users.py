# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors

"""MCP-token -> LAVA-identity mapping, loaded from a JSON file."""
from __future__ import annotations

import json
import threading


def parse_user_mappings(raw: str) -> dict[str, dict]:
    """Validate and index the mapping file contents by mcp_token.

    Pure function (no file I/O) so validation rules are directly testable.
    Raises ValueError on malformed or incomplete entries.
    """
    entries = json.loads(raw)
    by_token: dict[str, dict] = {}
    for e in entries:
        token = e.get("mcp_token")
        name = e.get("name", "")
        lava_url = e.get("lava_url")
        lava_token = e.get("lava_token")
        if not token or not lava_url or not lava_token:
            raise ValueError(f"entry {name!r} missing mcp_token/lava_url/lava_token")
        by_token[token] = {"name": name, "lava_url": lava_url, "lava_token": lava_token}
    return by_token


class UserStore:
    def __init__(self, path: str):
        self.path = path
        self._lock = threading.RLock()
        self._by_token: dict[str, dict] = {}

    def reload(self):
        with open(self.path, "r", encoding="utf-8") as f:
            raw = f.read()
        by_token = parse_user_mappings(raw)
        with self._lock:
            self._by_token = by_token

    def lookup(self, mcp_token: str) -> dict | None:
        with self._lock:
            return self._by_token.get(mcp_token)

    def __len__(self) -> int:
        """Number of loaded mappings (reported by /admin/reload)."""
        with self._lock:
            return len(self._by_token)


def load_user_store(path: str) -> UserStore:
    store = UserStore(path)
    store.reload()
    return store
