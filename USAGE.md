# Fluidise Clint V1 — Local development and usage

Standalone commit-message validation, designed for AI agents. JSON schema 2 is the default. The binary never installs hooks, changes a commit message, stages files or creates commits. Every validation requires an explicit policy selection; the linter does not execute Git or discover configuration files.

## Local development

### Precompiled 0.1.0 candidate runtime requirements

No Rust, Node.js or Python installation is needed to run a precompiled candidate.
Linux musl candidates are statically linked. The inspected macOS candidates
(ARM64 and Intel) link exclusively to the system-provided `/usr/lib/libSystem.B.dylib`;
no Apple SDK or third-party system library is bundled.

The Windows x86-64 candidate imports `VCRUNTIME140.dll` and Universal CRT APIs.
It therefore requires the supported Microsoft Visual C++ x64 Redistributable and
the corresponding Windows system runtime. No Microsoft redistributable DLL or
installer is included. Obtain prerequisites directly from
[Microsoft](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist).
Passing on a development runner does not prove availability on a clean Windows
installation. These findings concern the 0.1.0 candidates built with Rust 1.99.1,
not arbitrary future builds or older operating systems.

### Source builds

Rust 1.99.1 or newer is required to build from source, not to run the future precompiled binary. Development and CI use Rust 1.99.1, pinned in `rust-toolchain.toml`. Dependencies are locked in `Cargo.lock`. Historical verification before this toolchain update covered macOS 26.6.2 ARM64 natively and x86_64 under Rosetta, plus Linux ARM64 and x86_64 (the latter under Docker emulation) with glibc and musl. Rust 1.85.0 was tested on Linux ARM64 glibc; Rust 1.94.1 was used for the six release artifacts. Those historical results do not establish Rust 1.99.1 compatibility on those platforms, nor guarantee older OS versions or native Intel execution.

```sh
cargo test --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
```

## CLI

```sh
./target/debug/fluidise-clint --file message.txt --defaults
printf '%s\n' 'feat: add search' | ./target/debug/fluidise-clint --stdin --defaults
./target/debug/fluidise-clint --file message.txt --config fluidise.toml
./target/debug/fluidise-clint --file message.txt --defaults --strip-comments --human
./target/debug/fluidise-clint --help
```

Exactly one message source and exactly one policy source (`--config <path>` or `--defaults`) are required. `--strip-comments` is an optional input-preprocessing flag (compatible with both `--defaults` and `--config`, combined by logical OR with `[commit] strip-comments`) that ignores `#` comments, treats lines containing only ASCII spaces or tabs as blank, drops leading and trailing blank lines, and truncates from Git's exact scissors line (`# ------------------------ >8 ------------------------`) onward in memory while preserving original byte spans. `--file -` reads a file literally named `-`. Paths beginning with a hyphen use `--file=--name` or `--file ./--name`. Native path bytes are preserved, subject to filesystem support. Empty values, short aliases, repeated/unknown options and positional messages are rejected. Argument errors always use JSON, even with `--human`. Help and version each work only alone.

Exit codes: `0` for `valid` or `ignored`, `1` for `invalid`, `2` for operational errors. Only `ignored` has a `reason`. A `valid` result may carry `warning` diagnostics (JSON `schema_version: 2`); only `error` diagnostics make a message `invalid`. Consumers must check the process outcome AND decode a complete JSON object; interruptions or failed output transport cannot guarantee JSON. Success is never reported for a detected output failure. Human output is opt-in English text: status on stdout, severity (`error`/`warning`), diagnostic codes/messages and optional byte spans on stderr; no colors, paths or complete input copies.

## Configuration

Use `--config <path>` to read only the intended file, relative to the invocation's working directory, or `--defaults` to use built-in rules without a file. No Git, parent or home discovery occurs. Missing, unreadable or invalid explicit files are errors. Only the `commit` section is semantically validated; all TOML must be syntactically valid. No imports, expressions or personal configuration overlays.

**Breaking change:** invocations previously relying on discovery or implicit defaults must select one mode. `--defaults` deliberately ignores even a root `fluidise.toml`; select `--config` to use that policy. Both choices or neither produce argument errors before input is read. See [ADR 0002](docs/adr/0002-explicit-policy-selection.md).

```toml
[commit]
version = 1
allowed-types = ["feat", "fix", "docs", "deps"]
allowed-scopes = ["cli", "parser"]
max-title-length = 72
min-title-length = 10
subject-case = "lowercase"
forbid-trailing-period = true
max-body-line-length = 100
min-body-length = 1
require-signed-off-by = true
require-ticket-prefixes = ["PROJ-"]
forbidden-title-words = ["WIP", "TODO"]
require-scope = false
ignore-merges = true
ignore-reverts = true
ignore-prefixes = ["Bump ", "Release "]
strip-comments = false

[commit.severity]
"commit.title.too_long" = "warning"
```

All fields except the configured section's version are optional. Types replace the default list rather than extending it; scopes are exact and optional; there is no default title-length limit. Length is measured in Unicode code points; diagnostic spans are original zero-based, half-open byte ranges. Default types: feat, fix, docs, style, refactor, perf, test, build, ci, chore, revert. Only approved exact merge/revert templates are ignored, with no proof of provenance. `ignore-prefixes` matches exact, case-sensitive literal title prefixes and returns `status: "ignored"` with `reason: "prefix"` (exit `0`). Exemptions are evaluated after optional `strip-comments` in the order: `ignore-merges` / `ignore-reverts` → `ignore-prefixes` → temporary commits (`fixup!`, `squash!`, `amend!`). `fixup!`, `squash!` and `amend!` messages are refused by default.

Optional textual policy rules (all disabled unless configured):
- **Style rules (default `"warning"`)**: `subject-case` (`"lowercase"` or `"any"`, `commit.description.case`), `forbid-trailing-period` (`commit.description.trailing_period`), `min-title-length` (`commit.title.too_short`, must not exceed `max-title-length`), `max-body-line-length` (`commit.body.line_too_long`, `http://` and `https://` lines exempt), and `min-body-length` (`commit.body.too_short`, trimmed body excluding footers; `1` requires a non-empty body).
- **Governance rules (default `"error"`)**: `require-signed-off-by` (`commit.footer.signed_off_by_missing`), `require-ticket-prefixes` (`commit.ticket.missing`, `<PREFIX><1+ ASCII digits>` at word boundary anywhere in the stripped message), `forbidden-title-words` (`commit.title.forbidden_word`, ASCII case-insensitive whole-word match on the title line), and `require-scope` (`commit.scope.missing`).

`[commit.severity]` sets any of the 13 policy rules to `"error"`, `"warning"` or `"off"`: `commit.type.not_allowed`, `commit.scope.not_allowed`, `commit.title.too_long`, `commit.temporary.not_allowed` (all default `"error"`), the 5 style codes above (default `"warning"`), and the 4 governance codes above (default `"error"`). For temporary messages, `"off"` reports `ignored` with reason `temporary`. Conventional Commits specification rules cannot be relaxed. A local hook can use a relaxed file while CI keeps `--defaults`. See [ADR 0004](docs/adr/0004-warning-severity-and-temporary-commits.md).

Message and entire TOML: 1,048,576 bytes each. JSON including LF: 262,144 bytes. At most 20 diagnostics; collection stops at the cap and reports `diagnostics_complete: false`; errors displace warnings at the cap. Diagnostic text is capped at 512 code points. Pattern lists (`ignore-prefixes`, `require-ticket-prefixes`, `forbidden-title-words`) are capped at 64 unique, non-empty entries of at most 128 bytes each with no control characters. JSON is encoded in a bounded buffer before emission; oversize reports are replaced with `tool.output.limit_exceeded`. Files must be regular (symlinks to regular files allowed); explicit stdin is the stream interface. No general memory or wall-clock bound is promised. The TOML reader's native recursion guard covers arrays/inline tables, not arbitrary dotted/explicit table depths.

## Repeated agent CLI calls

Select the policy once in the calling workflow, then pass `--config` or
`--defaults` on each invocation. Do not launch `git rev-parse` for every message
merely to reconstruct a known configuration path, or create an empty file just
to use the built-in rules. Both modes retain JSON output and bounded input.
See the [local throughput report](docs/agent-throughput.md) for measurements and
the deliberate compatibility change.

## Rust library

`prepare_policy(Option<&str>)` prepares immutable validated rules (or returns configuration diagnostics). `check_message(&str, &Policy)` returns a structured result without filesystem/Git access, process exits or JSON. The engine validates the supplied UTF-8 text without normalizing it. Public types belong to Fluidise, not its parsers.

## Hook limitation

By default, `fluidise-clint` validates the exact raw bytes provided. Pass `--strip-comments` (or set `[commit] strip-comments = true`) when calling `fluidise-clint` from a `commit-msg` hook so Git `#` comments and `git commit -v` scissors blocks (`# ------------------------ >8 ------------------------`) are stripped in memory without mutating the file. Raw 1 MiB, UTF-8, and NUL/bare-CR validation still runs before stripping. Custom `core.commentChar` values are not read from `.git/config`. Because a `commit-msg` hook cannot detect whether `git commit` was run with `-m` (where Git's default `whitespace` cleanup keeps `#` lines) or with an editor/`-v`, passing `--strip-comments` in the hook will also strip `#` lines from `git commit -m` messages. Server-side Entire/GitHub operations are not intercepted by a local hook. Installing hooks or automatic server-side checks is out of scope.

The development wrapper generated by `scripts/install-hooks.sh` is intended only
for Git-invoked `commit-msg` calls in non-bare repositories. It uses Git's
guaranteed working-tree-root working directory to locate the linter, without a
second root-discovery command. For manual validation, invoke `fluidise-clint`
directly rather than running that wrapper from an arbitrary directory. This
optimization preserves clint's explicit policy-selection API and does not change
standalone CLI latency. This development wrapper passes `--defaults --strip-comments`
and ignores a root `fluidise.toml`; use the CLI with `--config` for a custom policy.
The installer's own discovery and installation behavior are unchanged.

## Evidence boundaries

This local implementation is not a published release. These local commands do not install hooks, run remote CI, prove a distribution matrix or provide performance benchmarks. Detailed original acceptance evidence is recorded in the approved implementation contract in the Fluidise core repository.

A separate candidate distribution workflow, documented in the source repository at `docs/distribution.md`, prepares archives for five native targets and rehearses the existing macOS Homebrew recipe. It is manual-only and retains test artifacts, not GitHub Releases or registry packages. Its presence is not evidence that the remote matrix has run. Candidate license/runtime coverage and publisher signing policy remain public-distribution gates; no new public installation command is advertised.

## Local distribution rehearsal

The local 0.1.0 archives are rehearsal artifacts, not a published or signed release. Choose the exact OS, architecture and (on Linux) libc variant. Current glibc artifacts reference GLIBC_2.34 and require the system loader, libc and libgcc_s. Musl artifacts were run on Alpine 3.23 and Debian bookworm; no universal Linux kernel compatibility is claimed. macOS deployment targets are not evidence of tests on older macOS releases. No signing or notarization has been performed; do not disable Gatekeeper to bypass a distribution problem.

Verify the selected archive against SHA256SUMS before extracting it into a new empty directory. Check that its inventory contains only its named top-level directory and ordinary relative files, without links or parent traversal. SHA-256 detects corruption but does not authenticate an archive against a compromised download host. No download URL is available yet.

Installation means explicitly copying the verified executable to a destination you choose. No installer, shell changes, global installation, hooks or automatic updates are provided. Refuse an existing destination rather than silently overwriting it. The rehearsal tests installation and removal only under a temporary prefix. Consumers need no Rust, Cargo or Node runtime. The linter requires no Git executable at runtime; caller-owned Git hooks and development scripts have their own requirements.

## License

Fluidise Clint is licensed under MIT: Copyright (c) 2026 Acrazie. See LICENSE. Third-party components retain their own terms; archive notices include the locked Cargo packages and Rust library notices. Local packaging is not a legal certification of complete platform-runtime notice coverage; outstanding checks must be resolved before public distribution.
