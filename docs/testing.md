# Testing

Every implementation follows the same TDD-flavored shape: pure functions
wherever possible (URL building, argument extraction, JSON-RPC dispatch,
auth-token parsing) tested without any network, plus exactly one genuine
integration test per variant that exercises a real socket / real HTTP
client-server pair end to end. Total: **120 tests across the two
languages** (Python 50 and Rust 70 were both run and pass: `cargo test`,
Rust 1.100.1, repeated to check for flakiness). A script that sends the
same 17 requests to both servers confirmed identical status codes.

| Language | stdio tests | server tests | How to run |
|---|---|---|---|
| Python | 20 | 30 | `cd python/stdio && python3 -m unittest discover -v` (repeat for `python/server`) |
| Rust | 21 | 49 | `cd rust/stdio && cargo test` (repeat for `rust/server`) |

## What's a "pure function" test vs an "integration" test here

**Pure/unit** (the majority): feed a plain value in, assert on a plain value
out. No sockets, no subprocesses, no filesystem (except where the function's
whole job *is* reading a file, e.g. `UserStore`/`parse_user_mappings`, which
use a real temp file rather than mocking `open()`).

- URL/query-string building (`build_url` in each language)
- tool-argument validation (missing required args, unknown tool names,
  method allow-listing in `lava_raw_request`)
- JSON-RPC method dispatch (`initialize`, `tools/list`, unknown method →
  `-32601`)
- bearer-token extraction from an `Authorization` header
- `users.json` validation (missing fields, invalid JSON, token→identity
  mapping correctness, including the N:1 MCPUser→LAVAUser case)
- `lava_whoami` never including the LAVA token in its output

**Integration** (a few per variant): a real listening
socket is opened on an OS-assigned ephemeral port, a real client connects to
it, and the exact code path `main()` uses is exercised — not a simplified
stand-in.

- Python: `unittest.mock.patch.object` on the `urlopen` seam (stdio);
  `ThreadingHTTPServer` bound to port 0, driven by a real `urllib` client
  (server).
- Rust: a one-shot `std::net::TcpListener` mock stands in for LAVA and is
  driven through the real `ureq` client (auth header, JSON body, 404,
  no-redirect, connection refused); a second `TcpListener` runs the
  actual `serve_one_connection` function and is driven by a real
  `TcpStream` client (server).

## Adding a test

Each language's test file already groups tests by the module/function under
test — add new cases next to the existing ones for that function rather than
appending to the end of the file. If you add a new MCP tool, the minimum bar
before it's considered done in this toolkit:
1. A test for the "missing required argument" error path, if it has one.
2. A test that it's present in `tools/list` output (and, for the `server`
   variant, that it doesn't accidentally leak a LAVA token the way
   `lava_whoami` is tested not to).
3. If it constructs a URL/query/body, a test asserting the constructed
   request shape (via the mock backend, not a live LAVA instance).

## What's deliberately not tested

Neither implementation's test suite talk to a real LAVA instance
(`lava.automotivelinux.org` or otherwise) — everything above is mocked
locally. If you want a smoke test against a real instance, `scripts/lava-poll.sh`
and `scripts/lava-submit.sh` are simple enough to run by hand against a real
token as a manual sanity check; they're not part of the automated suite.
