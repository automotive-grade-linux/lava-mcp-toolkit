# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors

"""LAVA REST API client. Pure/testable: URL building is a plain function,
and the network call goes through a single `_urlopen` seam that tests can
monkeypatch without touching real sockets.

Same safety properties as the Rust client (rust/*/src/lava_client.rs):
  - redirects are NOT followed: urllib would resend the Authorization header
    to the redirect target, which could be another host;
  - every call times out after TIMEOUT seconds;
  - at most MAX_BODY_BYTES of a response body are read;
  - the token is scrubbed from transport error messages.
"""
from __future__ import annotations

import json
import urllib.error
import urllib.parse
import urllib.request

# Upper bound for one request (connect + send + receive), in seconds.
TIMEOUT = 60

# Largest response body we read. LAVA job logs can be big, but an unbounded
# read would let a bad server exhaust memory.
MAX_BODY_BYTES = 32 * 1024 * 1024


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    """Refuse to follow redirects: returning None makes urllib raise
    HTTPError for the 3xx, which `LavaClient.do` returns as a normal result."""

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


_OPENER = urllib.request.build_opener(_NoRedirect)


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
                return resp.status, self._read(resp), None
        except urllib.error.HTTPError as e:
            # 4xx/5xx (and unfollowed 3xx) are results, not transport errors.
            return e.code, self._read(e), None
        except urllib.error.URLError as e:
            return 0, "", self._scrub(str(e.reason))
        except Exception as e:  # noqa: BLE001
            return 0, "", self._scrub(str(e))

    @staticmethod
    def _read(resp) -> str:
        """Read at most MAX_BODY_BYTES of the body and decode it."""
        return resp.read(MAX_BODY_BYTES).decode("utf-8", "replace")

    def _scrub(self, msg: str) -> str:
        """Remove the token from an error message, in case a lower layer ever
        echoes request headers. Defense in depth; costs nothing."""
        return msg.replace(self.token, "<redacted>") if self.token else msg

    # Separated out so tests can monkeypatch just this seam instead of
    # mocking urllib globally.
    def _urlopen(self, req, timeout: int = TIMEOUT):
        return _OPENER.open(req, timeout=timeout)
