# scripts/

Direct-curl and lavacli helpers — the two non-MCP access methods documented
in `../lava-skill.md`. Use these when you're at a terminal, writing a
one-off CI step, or don't want to run an MCP server at all.

## Token handling (shared by all curl scripts)

`lava-env.sh` resolves `LAVA_URL`/`LAVA_TOKEN` in this order and is meant to
be **sourced**, not executed:
1. `$LAVA_TOKEN` / `$LAVA_URL` environment variables, if already set
2. `$LAVA_TOKEN_FILE` (a path) for the token, plus `~/.config/lava/url` for the URL
3. `~/.config/lava/token` and `~/.config/lava/url` as the final fallback

The token is never printed, logged, or echoed by these scripts. If the token
file's permissions are looser than `600`/`400`, `lava-env.sh` prints a
warning to stderr (not the token itself) and continues.

```
mkdir -p ~/.config/lava
echo "https://lava.automotivelinux.org" > ~/.config/lava/url
echo "<your-token>" > ~/.config/lava/token
chmod 600 ~/.config/lava/token
```

## Scripts

- **`lava-submit.sh <job.yaml>`** — POSTs a job definition to `/api/v0.2/jobs/`,
  prints the raw JSON response (contains `job_ids`). Uses `jq` if available to
  build the JSON body (falls back to `python3 -c` if not), so YAML with
  embedded quotes/newlines is escaped correctly rather than hand-quoted.
  ```
  ./lava-submit.sh ../templates/job-qemu-agl.yaml
  ```

- **`lava-poll.sh <job-id> [--watch]`** — one-shot status (`state`/`health`
  as pretty JSON), or `--watch` to poll every 5s until `state: Finished`
  and then print the full log.
  ```
  ./lava-poll.sh 12345
  ./lava-poll.sh 12345 --watch
  ```

Both were tested against a local mock HTTP server during development (correct
auth header, correct JSON body construction, correct state-polling exit
condition) — not just written and assumed correct.

## lavacli

`lavacli.yaml.example` shows the config format for **lavacli** itself
(`~/.config/lavacli.yaml`) — a separate, widely-used Python CLI for LAVA
that this toolkit doesn't reimplement. lavacli talks **XML-RPC**
(`/RPC2`), not the REST API the MCP servers and curl scripts here use;
`../lava-skill.md` covers when you need XML-RPC specifically.

```
pip install lavacli --break-system-packages   # or apt install lavacli on Debian/Ubuntu
lavacli identities add --token <TOKEN> --uri https://lava.automotivelinux.org/RPC2 \
    --username <USERNAME> agl
lavacli -i agl jobs submit ../templates/job-qemu-agl.yaml
lavacli -i agl jobs show <job-id>
lavacli -i agl jobs logs <job-id>
```
