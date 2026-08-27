# CI/CD pipeline

Two workflows, two different gates, both GitHub-native (no extra CI service
needed):

| Workflow | File | Trigger | Gate |
|---|---|---|---|
| CI | `.github/workflows/ci.yml` | every PR to `main`, every push to `main` | branch protection: required review + required status check |
| Release | `.github/workflows/release.yml` | pushing a tag `v*.*.*` | GitHub Environment `release`: required human reviewer(s) |

## How releases work — by tag, explained end to end

**Yes: releases are tag-triggered.** The workflow's trigger is:
```yaml
on:
  push:
    tags:
      - "v*.*.*"
```
Pushing any tag matching that pattern (`v0.1.0`, `v1.2.3`, `v2.0.0-rc1` does
*not* match this exact pattern — only three dot-separated numbers after
`v`) starts the workflow. Nothing else does — merging a PR to `main` alone
does **not** create a release; someone has to deliberately cut a tag.

### Step by step

1. **Prepare the release on `main` first, through the normal CI-gated PR
   flow.** Update `CHANGELOG.md`'s `[Unreleased]` section into a new
   `## [x.y.z] - YYYY-MM-DD` heading, bump any version strings that need
   it, open a PR, get it reviewed and merged like any other change. At this
   point nothing release-specific has happened yet — this is just a normal
   commit to `main`.

2. **Cut the tag**, from an up-to-date local `main`:
   ```
   git checkout main && git pull
   git tag -a v0.2.0 -m "v0.2.0"
   git push origin v0.2.0
   ```
   (Or, via the GitHub UI: Releases → "Draft a new release" → type a new
   tag name in the tag dropdown → GitHub creates that tag when you publish.
   Either path ends the same way: a `v0.2.0` tag exists and got pushed,
   which is what actually triggers the workflow — the UI's own "release"
   object it optionally creates at that point is *not* what the workflow
   relies on; the workflow creates its own release object once it runs.)

3. **`build-go` / `build-rust` / `build-cpp` run automatically**, in
   parallel, each compiling that language's `stdio`+`server` binaries and
   uploading them as *workflow-run* artifacts — visible only inside that
   Actions run to people with repo access, not published anywhere public
   yet.

4. **`package` runs next**, once all three builds finish: downloads all
   three artifact sets, adds a source tarball for Python (nothing to
   compile there), copies in `sbom/*.cdx.json`, and generates
   `SHA256SUMS.txt` over everything. Still nothing public.

5. **This is the gate.** `publish-github-release` and
   `publish-docker-image` both declare:
   ```yaml
   environment: release
   ```
   If the `release` environment (see setup below) has required reviewers
   configured, **the workflow run pauses here** — both jobs sit in a
   "Waiting" state. Anyone with write access sees a "Review deployments"
   button on the run; a required reviewer has to open it and click
   **Approve** (or **Reject**) before either job executes at all. One
   approval unblocks every job in that run targeting the same environment
   — you don't approve the release and the Docker push separately.

   - **Approved** → both jobs run: `publish-github-release` creates the
     actual GitHub Release object for that tag (via
     `softprops/action-gh-release`), attaching every file from `dist/`
     (binaries, Python tarball, SBOMs, checksums) plus auto-generated
     release notes from the commits since the last tag.
     `publish-docker-image` builds and pushes the `rust/server` image to
     `ghcr.io/<owner>/<repo>/lava-mcp-server`, tagged both with the version
     (`v0.2.0` → tag `0.2.0`) and `latest`.
   - **Rejected** → nothing is published. Fix whatever was wrong and either
     push a new tag (`v0.2.1`) or re-run the workflow against the same tag
     via `workflow_dispatch` once main is fixed. **Don't reuse/force-move a
     tag that might already be public** — treat tags as immutable once
     pushed, the same convention Git itself expects.

### Why an Environment, not just branch protection

Branch protection (required reviews) gates **merging code into `main`** —
it has no concept of gating a workflow *job* that runs later, on a tag,
potentially by someone who already had merge rights. GitHub Environments'
"required reviewers" protection rule is the mechanism specifically designed
for that: pause *this specific job*, regardless of who queued the workflow,
until a designated person approves. That's why the gate lives on the
`publish-*` jobs' `environment: release`, not on branch protection.

## Setting this up on a real GitHub repo (one-time)

1. **Edit `.github/CODEOWNERS`** — replace the placeholder username with
   real reviewer(s)/team(s).
2. **Run the setup script** (needs `gh` CLI, authenticated as a repo admin):
   ```
   REPO=youruser/lava-toolkit REVIEWERS=alice,bob ./scripts/github-setup.sh
   ```
   This applies both gates via the API:
   - Branch protection on `main`: PR required, ≥1 approving review,
     code-owner review required, the `ci-summary` status check required,
     no force-pushes/deletions.
   - The `release` environment, with `alice` and `bob` as required
     reviewers.
3. **No `gh` CLI, or prefer the UI?** Do the same two things by hand:
   - Settings → Branches → Add rule → branch name pattern `main` → check
     "Require a pull request before merging" (require code owner review),
     "Require status checks to pass" (search for and select `ci-summary`
     after CI has run at least once so GitHub knows the check exists).
   - Settings → Environments → New environment → name it exactly `release`
     → check "Required reviewers" → add the same people.
4. **Note on plan availability**: environment protection rules (required
   reviewers) are available on GitHub Free for *public* repositories; a
   *private* repo needs GitHub Team or Enterprise for this specific
   feature. Check GitHub's current plan comparison if step 2/3 fails with
   a plan-related error — this is a GitHub pricing detail, not something
   this toolkit controls.

## What CI actually checks (`ci.yml`)

One job per language (`go`, `python`, `rust`, `cpp`) builds and runs that
language's full test suite (see `docs/testing.md` for what those cover),
plus:
- `docker-and-caddy-config`: `docker compose config` (catches YAML/variable
  errors) and validates `deploy/caddy/Caddyfile` with `caddy validate`.
- `licensing-and-templates`: `scripts/add-spdx-headers.py --check` (fails
  if any source file is missing its license header), every template YAML
  parses with no duplicate keys, every `sbom/*.cdx.json` is valid JSON.
- `ci-summary`: depends on all of the above, fails if any of them failed.
  This is the one job branch protection needs to know about — adding a new
  language or check later means editing `needs:` on this one job, not
  touching branch protection settings again.

## Secrets/permissions this relies on

- `GITHUB_TOKEN` (automatically provided by GitHub Actions, no setup
  needed) — used to create the Release and to authenticate to `ghcr.io`.
  Both jobs request only the specific permission they need
  (`contents: write` / `packages: write`) rather than defaulting to
  everything.
- No other secrets are required. If you later want to publish to Docker
  Hub instead of/in addition to GHCR, that needs a separate
  `DOCKERHUB_TOKEN` secret — not set up here, since it wasn't asked for.

## Local rehearsal

Every build step in `release.yml` is just the same `go build` / `cargo
build --release` / `make` commands documented in each language's own
`README.md` — you can run any of them locally before ever pushing a tag if
you want to sanity-check a change. `make build` at the repo root does all
three in one go (see the top-level `Makefile`).
