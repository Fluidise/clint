#!/usr/bin/env bash
set -euo pipefail

# install-hooks.sh - Installs local Git hooks dogfooding fluidise-clint

git rev-parse --show-toplevel >/dev/null
CUSTOM_HOOKS_PATH="$(git config --get core.hooksPath || true)"
if [ -n "$CUSTOM_HOOKS_PATH" ]; then
    echo "Error: core.hooksPath is set ($CUSTOM_HOOKS_PATH); refusing to install into ignored default hooks directory or overwrite custom hooks." >&2
    exit 1
fi
COMMON_DIR="$(git rev-parse --git-common-dir)"
HOOKS_DIR="$COMMON_DIR/hooks"

if [ ! -d "$HOOKS_DIR" ]; then
    echo "Error: Git hooks directory not found at $HOOKS_DIR" >&2
    exit 1
fi

COMMIT_MSG_HOOK="$HOOKS_DIR/commit-msg"

cat > "$COMMIT_MSG_HOOK" << 'EOF'
#!/usr/bin/env bash
# Git commit-msg hook dogfooding fluidise-clint
set -euo pipefail

COMMIT_MSG_FILE="$1"
# Git invokes commit-msg from the non-bare worktree root; manual use requires the CLI.
REPO_ROOT="$PWD"

RELEASE_LINTER="$REPO_ROOT/target/release/fluidise-clint"
DEBUG_LINTER="$REPO_ROOT/target/debug/fluidise-clint"
FALLBACK_LINTER=""

# Prefer the newer compiled binary when both exist (release on ties), else build debug
if [ -x "$RELEASE_LINTER" ] && [ -x "$DEBUG_LINTER" ]; then
    if [ "$DEBUG_LINTER" -nt "$RELEASE_LINTER" ]; then
        LINTER="$DEBUG_LINTER"
        FALLBACK_LINTER="$RELEASE_LINTER"
    else
        LINTER="$RELEASE_LINTER"
        FALLBACK_LINTER="$DEBUG_LINTER"
    fi
elif [ -x "$RELEASE_LINTER" ]; then
    LINTER="$RELEASE_LINTER"
elif [ -x "$DEBUG_LINTER" ]; then
    LINTER="$DEBUG_LINTER"
else
    # Build debug binary quietly if not present
    (cd "$REPO_ROOT" && cargo build --quiet --bin fluidise-clint)
    LINTER="$DEBUG_LINTER"
fi

rc=0
"$LINTER" --file "$COMMIT_MSG_FILE" --defaults --strip-comments --human || rc=$?
if [ "$rc" -eq 2 ] && [ -n "$FALLBACK_LINTER" ]; then
    rc=0
    "$FALLBACK_LINTER" --file "$COMMIT_MSG_FILE" --defaults --strip-comments --human || rc=$?
fi
if [ "$rc" -ne 0 ]; then
    echo "" >&2
    echo "❌ Commit rejected by fluidise-clint." >&2
    echo "Please update your commit message to adhere to Conventional Commits." >&2
    exit 1
fi
EOF

chmod -- +x "$COMMIT_MSG_HOOK"
echo "✅ Git commit-msg hook installed successfully at $COMMIT_MSG_HOOK"
