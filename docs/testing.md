# Testing

Every implementation follows the same TDD-flavored shape: pure functions
wherever possible (URL building, argument extraction, JSON-RPC dispatch,
auth-token parsing) tested without any network, plus exactly one genuine
integration test per variant that exercises a real socket / real HTTP
client-server pair end to end. Total: **152 tests across the four
languages**, all passing at time of writing.

| Language | stdio tests | server tests | How to run |
|---|---|---|---|
| Go | 17 | 25 | `cd go/stdio && go test ./... -v` (repeat for `go/server`) |
| Python | 17 | 15 | `cd python/stdio && python3 -m unittest discover -v` (repeat for `python/server`) |
| Rust | 21 | 38 | `cd rust/stdio && cargo test` (repeat for `rust/server`) |
| C++ | 20 | 16 | `cd cpp/stdio && make test` (repeat for `cpp/server`) |

## What's a "pure function" test vs an "integration" test here

**Pure/unit** (the majority): feed a plain value in, assert on a plain value
out. No sockets, no subprocesses, no filesystem (except where the function's
whole job *is* reading a file, e.g. `UserStore`/`parse_user_mappings`, which
use a real temp file rather than mocking `open()`).

- URL/query-string building (`build_url`, `BuildURL`, `build_url` — one per
  language)
- curl argv construction and curl-output parsing (Rust/C++ only, since those
  shell out to curl instead of using a native HTTP client)
- tool-argument validation (missing required args, unknown tool names,
  method allow-listing in `lava_raw_request`)
- JSON-RPC method dispatch (`initialize`, `tools/list`, unknown method →
  `-32601`)
- bearer-token extraction from an `Authorization` header
- `users.json` validation (missing fields, invalid JSON, token→identity
  mapping correctness, including the N:1 MCPUser→LAVAUser case)
- `lava_whoami` never including the LAVA token in its output

**Integration** (exactly one per variant, by design): a real listening
socket is opened on an OS-assigned ephemeral port, a real client connects to
it, and the exact code path `main()` uses is exercised — not a simplified
stand-in.

- Go: `httptest.NewServer` (stdio) stands in for LAVA; `httptest.NewRecorder`
  drives the HTTP handler directly (server).
- Python: `unittest.mock.patch.object` on the `urlopen` seam (stdio);
  `ThreadingHTTPServer` bound to port 0, driven by a real `urllib` client
  (server).
- Rust: a `std::net::TcpListener` mock stands in for LAVA and is driven
  through the *real* `curl` binary (stdio); a second `TcpListener` runs the
  actual `serve_one_connection` function and is driven by a real
  `TcpStream` client (server).
- C++: a raw POSIX socket mock stands in for LAVA, driven through the real
  `curl` binary (stdio); a second raw socket runs the actual `handle()` path
  and is driven by a real client socket (server).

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

None of the four implementations' test suites talk to a real LAVA instance
(`lava.automotivelinux.org` or otherwise) — everything above is mocked
locally. If you want a smoke test against a real instance, `scripts/lava-poll.sh`
and `scripts/lava-submit.sh` are simple enough to run by hand against a real
token as a manual sanity check; they're not part of the automated suite.
