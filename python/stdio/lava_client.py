# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors

"""LAVA REST API client. Pure/testable: URL building is a plain function,
and the network call goes through a single `_urlopen` seam that tests can
monkeypatch without touching real sockets.
"""
from __future__ import annotations

import json
import urllib.error
import urllib.parse
import urllib.request


def build_url(base_url: str, path: str, query: dict | None = None) -> str:
    """Construct the full request URL for a given path + query params.

    Pure function: no network I/O, trivially unit-testable.
    """
    base = base_url.rstrip("/")
    if not path.startswith("/"):
        path = "/" + path
    url = base + "/api/v0.2" + path
    if query:
        q = {k: v for k, v in query.items() if v not in (None, "")}
        if q:
            url += "?" + urllib.parse.urlencode(q)
    return url


def format_result(status: int, text: str, err: str | None) -> tuple[str, bool]:
    """Render an HTTP outcome as (text-for-model, is_error). Pure function."""
    if err:
        return f"request error: {err}", True
    return f"HTTP {status}\n{text}", status >= 400


class LavaClient:
    def __init__(self, base_url: str, token: str):
        self.base_url = base_url.rstrip("/")
        self.token = token

    def do(self, method: str, path: str, query: dict | None = None, body=None):
        """Perform a request against /api/v0.2/<path>. Returns (status, text, error)."""
        url = build_url(self.base_url, path, query)

        data = None
        headers = {
            "Authorization": f"Token {self.token}",
            "Accept": "application/json",
        }
        if body is not None:
            data = json.dumps(body).encode("utf-8")
            headers["Content-Type"] = "application/json"

        req = urllib.request.Request(url, data=data, headers=headers, method=method)
        try:
            with self._urlopen(req) as resp:
                return resp.status, resp.read().decode("utf-8", "replace"), None
        except urllib.error.HTTPError as e:
            return e.code, e.read().decode("utf-8", "replace"), None
        except urllib.error.URLError as e:
            return 0, "", str(e.reason)
        except Exception as e:  # noqa: BLE001
            return 0, "", str(e)

    # Separated out so tests can monkeypatch just this seam instead of
    # mocking urllib globally.
    def _urlopen(self, req, timeout: int = 30):
        return urllib.request.urlopen(req, timeout=timeout)
