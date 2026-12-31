# Spec: `strip-comments`, `ignore-prefixes`, and Textual Policy Rules

Date: 2026-12-05
Repository: `Fluidise/clint` (base `HEAD`: `9946438`)
Related ADRs: [ADR 0001](../docs/adr/0001-competitor-feature-gaps-and-evolution-tracks.md), [ADR 0002](../docs/adr/0002-explicit-policy-selection.md), [ADR 0004](../docs/adr/0004-warning-severity-and-temporary-commits.md)

---

## 1. Starting point

### Why
`fluidise-clint` currently covers Conventional Commits syntax, allowed types/scopes, max title length, merge/revert exemptions, and configurable severity/temporary commits (`schema_version: 2`, PR #69). Three purely textual feature gaps identified against competing linters (`commitlint`, `gitlint`, `committed`, `conform`, `cocogitto`) remain unimplemented:

1. **Git comment and scissors cleanup**: `git commit -v` writes `#` comments and a `# ------------------------ >8 ------------------------` diff block into `.git/COMMIT_EDITMSG` before `commit-msg` runs; `fluidise-clint` validates raw bytes and produces false diagnostics on verbose commits (`README.md:320`, `src/main.rs:6`).
2. **Literal prefix exemptions**: bot commits (e.g. Renovate, Dependabot) cannot be ignored by title prefix (`docs/adr/0004-warning-severity-and-temporary-commits.md:93,117`).
3. **Configurable textual style and governance rules**: teams migrating from `commitlint`/`gitlint`/`committed`/`conform` lack declarative checks for title casing/punctuation/min-length, body line length, body presence/min-length, `Signed-off-by` (DCO), ticket references, forbidden title words, and required scope (`docs/adr/0001-competitor-feature-gaps-and-evolution-tracks.md:64-75`, `docs/adr/0004-warning-severity-and-temporary-commits.md:83-95`).

### Current state (verified 2026-12-05)
- **Baseline checks**: `cargo test --locked --quiet` (47 tests + doctests), `cargo clippy --locked --all-targets -- -D warnings`, and `cargo fmt --all -- --check` all exit `0` on `HEAD` (`9946438`).
- **Runtime & dependencies** (`Cargo.toml:1-41`, 2026-12-05): Rust edition 2024, MSRV 1.99.1, `unsafe_code = "forbid"`, runtime deps `lexopt =0.3.2`, `toml =1.2.1`, `serde_json =1.0.154` (no regex crate).
- **CLI** (`src/cli.rs:10-133`, `src/main.rs:6-43`, 2026-12-05): accepts only exact long flags `--file`, `--stdin`, `--config`, `--defaults`, `--human`, `--help`, `--version`; no Git discovery or subprocesses (ADR 0002). Argument errors always emit JSON with exit `2`.
- **Configuration** (`src/configuration.rs:15-265`, `src/lib.rs:177-200`, 2026-12-05): `[commit]` requires `version = 1`; supports `allowed-types`, `allowed-scopes`, `max-title-length`, `ignore-merges` (default `true`), `ignore-reverts` (default `true`), and `[commit.severity]` over 4 `TUNABLE_CODES`. Unknown keys fail with `config.key.unknown` (exit `2`).
- **Validation engine** (`src/message.rs:8-309`, `src/lib.rs:20-23`, 2026-12-05): `INPUT_LIMIT = 1_048_576`, `OUTPUT_LIMIT = 262_144`, `DIAGNOSTIC_LIMIT = 20`, `DIAGNOSTIC_TEXT_LIMIT = 512`. Rejects NUL (`\0`) and bare CR (`\r` not followed by `\n`) upfront (`src/message.rs:20-35`). Emits zero-based half-open byte spans in original input. Errors displace warnings at the 20-diagnostic cap (`src/lib.rs:235-247`).
- **Hook wrapper** (`scripts/install-hooks.sh:36`, 2026-12-05): runs `"$LINTER" --file "$COMMIT_MSG_FILE" --defaults --human`.
- **Git reference behavior** (`git version 2.56.0`, probed 2026-12-05): `git stripspace --strip-comments` removes `#` lines, treats lines containing only ASCII spaces or tabs as blank, and drops leading and trailing blank lines. Git scissors (`cleanup=scissors`, `wt_status_locate_end`) truncates only from the exact line `# ------------------------ >8 ------------------------` onward.

### First task, before any code
Re-run `cargo test --locked`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo fmt --all -- --check`, and verify `src/cli.rs`, `src/configuration.rs`, `src/message.rs`, `src/lib.rs`, and `scripts/install-hooks.sh` match the facts above. If any load-bearing fact changed, stop and report before editing.

---

## 2. Goals and non-goals

### Goals (delivered in 3 incremental PRs)
1. **PR 1 — `strip-comments` (Git comment & scissors cleanup)**
   - Support `[commit] strip-comments = <bool>` (default `false`) in `fluidise.toml` and `--strip-comments` on the CLI as an input-preprocessing flag (compatible with both `--defaults` and `--config`; logical OR when both are set).
   - When enabled, ignore lines starting with `#` at column 0, truncate everything from Git's exact scissors line (`# ------------------------ >8 ------------------------`) onward, and treat lines containing only ASCII spaces or tabs as blank. Drop leading and trailing blank lines and keep interior blank lines. Preserve all diagnostic spans as zero-based byte offsets into the **original** raw input.
   - Update `scripts/install-hooks.sh` to pass `--strip-comments` so local `git commit -v` works out of the box with `--defaults`.
2. **PR 2 — `ignore-prefixes` (literal prefix exemptions)**
   - Support `[commit] ignore-prefixes = ["..."]` (case-sensitive literal title prefixes).
   - Matching messages return `status: "ignored"`, `reason: "prefix"`, exit `0`, evaluated in the order: `ignore-merges` / `ignore-reverts` → `ignore-prefixes` → temporary commits (`fixup!`/`squash!`/`amend!`).
3. **PR 3 — 9 configurable textual policy rules**
   - Support 9 optional rules under `[commit]`, all disabled unless configured and all tunable in `[commit.severity]` (`"error"` / `"warning"` / `"off"`):
     - **Style rules (default `"warning"` once enabled)**:
       - `subject-case` (`"lowercase"` | `"any"`, default `"any"`): first character of description must not be uppercase → `commit.description.case`.
       - `forbid-trailing-period` (`bool`): trimmed description must not end with `.` → `commit.description.trailing_period`.
       - `min-title-length` (`integer > 0`, Unicode code points on the title line; invalid if `> max-title-length`) → `commit.title.too_short`.
       - `max-body-line-length` (`integer > 0`, Unicode code points on body and footer lines; lines containing `http://` or `https://` are exempt; one diagnostic per offending line) → `commit.body.line_too_long`.
       - `min-body-length` (`integer > 0`, Unicode code points of trimmed body excluding footers; `1` requires a non-empty body) → `commit.body.too_short`.
     - **Governance rules (default `"error"` once enabled)**:
       - `require-signed-off-by` (`bool`): requires a valid Conventional Commits footer `Signed-off-by: <non-blank>` → `commit.footer.signed_off_by_missing`.
       - `require-ticket-prefixes` (`array` of literal prefixes): requires `<PREFIX><1+ ASCII digits>` preceded by start-of-string/line or a non-ASCII-alphanumeric character anywhere in the stripped message (title, body, or footers) → `commit.ticket.missing`.
       - `forbidden-title-words` (`array` of literal words): ASCII case-insensitive whole-word match (bounded by start/end or non-ASCII-alphanumeric characters) on the title line, reporting exact original byte spans → `commit.title.forbidden_word`.
       - `require-scope` (`bool`): requires a scope in the header (skipped when `commit.header.invalid` fires; span `[kind.len()..kind.len())`) → `commit.scope.missing`.

### Non-goals
- No new runtime dependencies (no `regex`, no `aho-corasick`) — preserves minimal binary and supply-chain footprint.
- No Git subprocesses or reading `.git/config` for `core.commentChar` — prohibited by ADR 0002.
- No configurable `comment-char` key — `#` at column 0 covers standard Git usage without extra surface.
- No separate `require-body` boolean — `min-body-length = 1` covers body presence without redundant keys.
- No `--rev-range` or `[commit.scopes-by-path]` — **deferred** to separate specs.
- No GitHub Action, `pre-commit` hook, or npm/PyPI packaging — **deferred** to distribution work (`docs/distribution-contract.md`).
- No mutation of files on disk, no breaking change to `schema_version: 2`, `commit.version = 1`, or `--defaults` verdicts.

---

## 3. Constraints

### Invariants

| Invariant | Where enforced / detected | Check type |
| :--- | :--- | :--- |
| `INPUT_LIMIT` (1 MiB), `OUTPUT_LIMIT` (256 KiB), `DIAGNOSTIC_LIMIT` (20), `DIAGNOSTIC_TEXT_LIMIT` (512) | `src/input.rs`, `src/message.rs`, `src/output.rs`, `tests/properties.rs` | Machine-runnable |
| `unsafe_code = "forbid"`, zero network, zero subprocesses, read-only execution | `Cargo.toml:19`, `cargo clippy`, `tests/cli.rs` | Machine-runnable |
| Raw `INPUT_LIMIT` (1 MiB), UTF-8, and NUL/bare-CR validation run **before** `strip-comments` (strict CLI = crate parity) | `src/input.rs`, `src/message.rs`, `tests/cli.rs`, `tests/engine.rs` | Machine-runnable |
| Streaming line iteration with no per-line `Vec` allocation and no duplication of the 1 MiB input buffer | `src/message.rs`, 1 MiB `\n`-only test in `tests/engine.rs` | Machine-runnable |
| Pattern lists (`ignore-prefixes`, `forbidden-title-words`, `require-ticket-prefixes`) capped at **max 64 entries × max 128 bytes**; non-empty, unique, no control chars or `\n`/`\r` | `src/configuration.rs` (`config.value.invalid`), `tests/engine.rs` | Machine-runnable |
| Diagnostic spans are always valid UTF-8 zero-based half-open byte offsets in `0..=input.len()` of the original raw input | `src/message.rs`, `tests/properties.rs` | Machine-runnable |
| Errors displace warnings at the 20-diagnostic cap; post-loop governance errors (`require-signed-off-by`, `require-ticket-prefixes`) and `min-body-length` are never masked by 20 `max-body-line-length` warnings | `src/lib.rs`, `src/message.rs`, `tests/engine.rs` | Machine-runnable |
| Diagnostic messages remain static/bounded (never echoing user input or config lists) | `src/message.rs`, `src/configuration.rs`, `tests/properties.rs` | Machine-runnable |
| Under `prepare_policy(None)` / `--defaults` (without `--strip-comments`), verdicts match existing v2 behavior and `Status::Valid => diagnostics.is_empty()` holds | `tests/properties.rs:23-25`, `tests/cli.rs` | Machine-runnable |

### Compatibility
Additive changes only: `commit.version = 1` and JSON `schema_version: 2` remain unchanged.

| Surface | Before | After |
| :--- | :--- | :--- |
| CLI `--defaults` / `--config` without `--strip-comments` | Exact raw-byte validation | Identical |
| CLI with `--strip-comments` | Rejected (`cli.arguments.invalid`) | Strips `#` comments & `>8` scissors in memory before validation |
| `fluidise.toml` `[commit]` | 6 keys + `[commit.severity]` (4 codes) | +11 optional keys + 9 new codes in `[commit.severity]` |
| `scripts/install-hooks.sh` | Runs `--file "$COMMIT_MSG_FILE" --defaults --human` | Adds `--strip-comments` |

### Entrypoints
- **CLI `--strip-comments`** (`src/cli.rs`): flag without value. Refuses attached values (`--strip-comments=true`), repetition, or combination with `--help`/`--version` → `cli.arguments.invalid` (JSON, exit `2`).
- **Config `[commit]`** (`src/configuration.rs`):
  - `strip-comments`, `forbid-trailing-period`, `require-signed-off-by`, `require-scope`: booleans; non-bool → `config.value.invalid`.
  - `subject-case`: `"lowercase"` or `"any"`; anything else → `config.value.invalid`.
  - `min-title-length`, `max-body-line-length`, `min-body-length`: positive integer (`> 0`, fits `i64`); `min-title-length > max-title-length` → `config.value.invalid`.
  - `ignore-prefixes`, `forbidden-title-words`, `require-ticket-prefixes`: non-empty array of unique non-empty strings without control chars or `\n`/`\r`, max 64 entries, max 128 bytes each → `config.value.invalid`.
- **Engine `check_message`** (`src/message.rs`) — edge cases:
  - Input of only `#` comments and/or scissors with `strip-comments` enabled → empty stripped message → `commit.header.invalid` at `[0..0)`.
  - `#` line between a footer and its continuation → skipped; footer span spans `[first_footer_byte..last_kept_continuation_byte)` in original text.
  - Diff > 1 MiB, non-UTF-8, or containing `\0`/bare `\r` after `>8` → rejected upfront (`input.limit_exceeded` / `input.encoding.invalid` / `input.content.unsupported`, exit `2`).
  - `Merge branch 'main'` with `ignore-merges = true` and `ignore-prefixes = ["Merge "]` → `reason: "merge.git"`.
  - `fixup! feat: x` with `ignore-prefixes = ["fixup!"]` → `status: "ignored"`, `reason: "prefix"`.
  - `commit.header.invalid` skips `subject-case`, `forbid-trailing-period`, and `require-scope`.
  - Temporary commit (`fixup!`/`squash!`/`amend!`) with `commit.temporary.not_allowed = "warning"` preserves early return (9 textual rules skipped).
- **Persistent effect owner**: `scripts/install-hooks.sh` template update is owned solely by PR 1; the `fluidise-clint` binary has zero persistent/irreversible effects.

### Ordering
Implement in 3 sequential PRs:
1. **PR 1 (`strip-comments`)**: establishes streaming filtered line iteration with original byte offsets, plus CLI flag and `scripts/install-hooks.sh`.
2. **PR 2 (`ignore-prefixes`)**: introduces the shared 64×128 pattern-list validator and prefix-ignore precedence after stripping.
3. **PR 3 (9 textual rules)**: reuses both the streaming line iterator and the 64×128 pattern-list validator, plus per-rule default severity (`warning` for style, `error` for governance).

### Promote on merge
- **PR 1**: amend [ADR 0004](../docs/adr/0004-warning-severity-and-temporary-commits.md) to clarify `--strip-comments` as an input-preprocessing flag (distinct from policy-rule overrides), and update `README.md`, `USAGE.md`, and `HELP` (`src/main.rs:6`).
- **PR 2**: document the 64×128 pattern-list operational bound and `ignore-prefixes` in `README.md`, `USAGE.md`, and ADR 0004.
- **PR 3**: document the 9 textual rules and their default severities (style = `warning`, governance = `error`) in `README.md`, `USAGE.md`, and ADR 0004.

### Stop and ask / Left to the agent
- **Stop and ask**: if any rule requires a new runtime dependency, changes `schema_version` or `commit.version`, or alters `--defaults` verdicts on existing `tests/catalogue.json` cases.
- **Left to the agent**: internal module/helper layout in `src/`, exact diagnostic message wording (within `DIAGNOSTIC_TEXT_LIMIT = 512`, no input echoing), and test helper structure.

---

## 4. Proof

### Verifies on
Local Rust toolchain (`rustc 1.99.1+`), compiled `fluidise-clint` binary, and local `git` (for PR 1 hook test). No external services or accounts required.

| # | Proves | Surface | Check | Where it runs | Pass signal |
| :---: | :--- | :--- | :--- | :--- | :--- |
| 1 | Formatting & strict lints (incl. `unsafe_code = "forbid"`) | Source & tests | `cargo fmt --all -- --check && cargo clippy --locked --all-targets -- -D warnings` | Local & CI | Exit `0`, 0 warnings |
| 2 | PR 1: `strip-comments` (CLI flag, config key, OR semantics, `#` & `>8` scissors, leading blanks, original spans, empty-after-strip, raw 1 MiB / UTF-8 / NUL-CR upfront, 1 MiB `\n` streaming) | Library (`check_message`/`prepare_policy`) & compiled CLI (`--stdin`/`--file`, JSON & `--human`) | `cargo test --locked --all-targets` (`tests/engine.rs`, `tests/cli.rs`) | Local & CI | All PR 1 tests pass, exit `0` |
| 3 | PR 1: `scripts/install-hooks.sh` works with `git commit -v` | Generated `.git/hooks/commit-msg` in temp Git repo | Run generated hook on a `git commit -v` message with `#` comments + `>8` diff (valid and invalid cases) | Local / integration test | Exit `0` on valid verbose commit, exit `1` on invalid |
| 4 | PR 2: `ignore-prefixes` (matching, `reason: "prefix"`, precedence `merges/reverts → ignore-prefixes → temporaires`, case-sensitivity, 64×128 cap & validation) | Library & compiled CLI JSON output | `cargo test --locked --all-targets` (`tests/engine.rs`, `tests/cli.rs`) | Local & CI | All PR 2 tests pass, exit `0` |
| 5 | PR 3: All 9 textual rules, style=`warning` vs governance=`error` defaults, `[commit.severity]` overrides, URL exemption, DCO footer separation, ticket boundaries, ASCII case-insensitive word boundaries, `min > max` error, 20-warning saturation never masking post-loop errors | Library & compiled CLI JSON/`--human` output | `cargo test --locked --all-targets` (`tests/engine.rs`, `tests/cli.rs`) | Local & CI | All PR 3 tests pass, exit `0` |
| 6 | Global invariants & fuzzing: valid UTF-8 byte spans in `0..=input.len()`, `<= 20` diagnostics, `<= 512` chars, zero panics across all new options, `--defaults` compatibility | Library (`check_message`) | `cargo test --locked --test properties` (`tests/properties.rs`) | Local & CI | All property tests pass, exit `0` |
