#!/usr/bin/env bash
# The workflow hooks, end to end and without a model: this build's `kb hook` is given the JSON a coding agent's hooks
# send ([Claude Code hooks](https://code.claude.com/docs/en/hooks), [Codex hooks](https://learn.chatgpt.com/docs/hooks))
# for the typical turns of an agent, in a scratch repository with its own HOME, XDG folders and `KANBRAIN_*` folders
# (nothing of the user's is read or written), and each answer is checked: an edit with no task, with a task of another
# session, after `kb start`, a chain that starts its task first, `kb done` with and without evidence, a stop with no
# comment, a shell edit, the line each prompt carries, and `kb init --user` and `kb deinit --user`.
#
#   e2e/hooks.sh          the scenarios above (CI runs it)
#   e2e/hooks.sh live     also runs `claude -p` in the scratch repository, if the `claude` command is there, and prints
#                         the board afterwards: it uses your own Claude Code login and costs money, so it is run by
#                         hand (E2E_LIVE_PROMPT sets the request; E2E_MODEL the model)
#
# `KB` names the `kb` to test; by default this checkout's, built here.
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd)
# shellcheck source=e2e/lib.sh
. "$repo/e2e/lib.sh"

if [ -z "${KB:-}" ]; then
    cargo build -q --manifest-path "$repo/Cargo.toml" --bin kb
    KB="${CARGO_TARGET_DIR:-$repo/target}/debug/kb"
fi
[ -x "$KB" ] || fail "no kb at $KB"
kb_dir=$(dirname "$KB")

work=$(mktemp -d "${TMPDIR:-/tmp}/kb-hooks.XXXXXX")
echo "work folder: $work"
# Nothing of the user's: not their home, nor their central brain or state, nor the agents' folders.
export HOME="$work/home" XDG_DATA_HOME="$work/xdg-data" XDG_STATE_HOME="$work/xdg-state" XDG_CONFIG_HOME="$work/xdg-config"
export KANBRAIN_DIR="$work/central" KANBRAIN_STATE_DIR="$work/state"
export CLAUDE_CONFIG_DIR="$work/home/.claude" CODEX_HOME="$work/home/.codex"
mkdir -p "$HOME" "$XDG_DATA_HOME" "$XDG_STATE_HOME" "$XDG_CONFIG_HOME"
# A repository of project `shop`, described so the prompt's request to describe it doesn't mix in. `kb` runs in it, as
# a person or as an agent.
app="$work/shop"
mkdir -p "$app/src"
git -C "$app" init -q
echo "# shop" >"$app/README.md"
as_agent() { (cd "$app" && env KANBRAIN_AUTHOR=agent "$KB" "$@"); }
person() { (cd "$app" && env "${without_agent[@]}" "$KB" "$@"); }
person init shop >/dev/null
person project describe "An online shop." >/dev/null

passed=0
failed=0
ok() { passed=$((passed + 1)); echo "ok   $1"; }
bad() { failed=$((failed + 1)); echo "FAIL $1: $2" >&2; }

# `hook EVENT SESSION JSON-FIELDS`: what `kb hook EVENT` prints for a payload of SESSION in the repository.
hook() {
    local event=$1 session=$2 fields=$3
    (cd "$app" && printf '{"session_id":"%s","cwd":"%s",%s}' "$session" "$app" "$fields" | "$KB" hook "$event")
}
bash_payload() { printf '"tool_name":"Bash","tool_input":{"command":%s}' "$(json_string "$1")"; }
edit_payload() { printf '"tool_name":"Edit","tool_input":{"file_path":"%s/src/main.rs"}' "$app"; }
# A JSON string, with what a command line holds that JSON doesn't allow bare.
json_string() {
    local s=${1//\\/\\\\}
    s=${s//\"/\\\"}
    s=${s//$'\n'/\\n}
    printf '"%s"' "$s"
}

# `check NAME COMMAND...`: ok if COMMAND succeeds.
check() {
    local name=$1
    shift
    if "$@"; then ok "$name"; else bad "$name" "failed: $*"; fi
}

expect_denied() { # NAME OUTPUT FRAGMENT
    case $2 in
        *'"permissionDecision":"deny"'*"$3"*) ok "$1" ;;
        *) bad "$1" "expected a denial with '$3', got: ${2:-nothing}" ;;
    esac
}
expect_silent() { # NAME OUTPUT
    if [ -z "$2" ]; then ok "$1"; else bad "$1" "expected nothing, got: $2"; fi
}
expect_contains() { # NAME OUTPUT FRAGMENT
    case $2 in
        *"$3"*) ok "$1" ;;
        *) bad "$1" "expected '$3', got: ${2:-nothing}" ;;
    esac
}

# --- an edit with no task, and a task of another session --------------------------------------------------------
expect_denied "edit with no task" "$(hook edit s1 "$(edit_payload)")" "no task of this session is in Doing"
other=$(person add --start "The user's own task" | grep -o '[0-9]\+' | head -1)
expect_denied "edit with another's task in Doing" "$(hook edit s1 "$(edit_payload)")" "kb start ID"
expect_denied "git commit with another's task in Doing" "$(hook tool s1 "$(bash_payload 'git commit -m x')")" "kb add --start TITLE"

# --- a chain that starts its task first -------------------------------------------------------------------------
expect_silent "kb start before git merge in one line" "$(hook tool s1 "$(bash_payload "kb start $other && git merge main")")"
expect_denied "git merge before kb start" "$(hook tool s2 "$(bash_payload "git merge main && kb start $other")")" "kb add --start TITLE"
expect_silent "edit after kb start, same session" "$(hook edit s1 "$(edit_payload)")"
expect_denied "edit by a session that started nothing" "$(hook edit s2 "$(edit_payload)")" "no task of this session"
expect_silent "a session's own add --start" "$(hook tool s3 "$(bash_payload "kb add --start 'Fix it' && sed -i s/a/b/ src/main.rs")")"

# --- kb done by an agent ----------------------------------------------------------------------------------------
mine=$(as_agent add --start "Agent's task" | grep -o '[0-9]\+' | head -1)
if out=$(as_agent 'done' "$mine" 2>&1); then bad "kb done without evidence" "it was accepted: $out"; else
    expect_contains "kb done without evidence is refused" "$out" "Done:"
fi
as_agent comment "$mine" "Done: x. Checked: y." >/dev/null
if as_agent 'done' "$mine" >/dev/null 2>&1; then bad "kb done with a partial comment" "accepted"; else ok "kb done with a partial comment is refused"; fi
if as_agent 'done' "$mine" --no-evidence >/dev/null 2>&1; then bad "kb done --no-evidence" "accepted"; else ok "kb done --no-evidence is refused for agents"; fi
expect_denied "hook refuses --no-evidence" "$(hook tool s1 "$(bash_payload "kb done $mine --no-evidence")")" "is for the user"
as_agent comment "$mine" "Done: x. Checked: y. Not checked: z." >/dev/null
check "kb done with the three marks" as_agent 'done' "$mine"
person start "$other" >/dev/null 2>&1 || true

# --- a stop with no comment ---------------------------------------------------------------------------------------
as_agent add --start "Uncommented" >/dev/null
expect_contains "stop with an uncommented task of an agent" "$(hook stop s1 '"hook_event_name":"Stop","stop_hook_active":false')" '"decision":"block"'

# --- a shell edit -------------------------------------------------------------------------------------------------
for id in $(person list doing | grep -o '^- #[0-9]\+' | grep -o '[0-9]\+'); do person park "$id" >/dev/null 2>&1 || true; done
expect_denied "sed -i with no task" "$(hook tool s4 "$(bash_payload 'sed -i s/a/b/ src/main.rs')")" "kb add --start TITLE"
expect_denied "redirect into the project with no task" "$(hook tool s4 "$(bash_payload 'echo x > README.md')")" "kb add --start TITLE"
expect_silent "redirect to /dev/null" "$(hook tool s4 "$(bash_payload 'ls > /dev/null 2>&1')")"
expect_silent "redirect to /tmp" "$(hook tool s4 "$(bash_payload 'echo x > /tmp/kb-hooks-scenario')")"
expect_silent "a read-only command" "$(hook tool s4 "$(bash_payload 'git status')")"
expect_silent "kb is never refused" "$(hook tool s4 "$(bash_payload 'kb comment 1 hi > notes.md')")"

# --- the line each prompt carries ------------------------------------------------------------------------------------
expect_contains "prompt with no task" "$(hook prompt s5 '"prompt_id":"p1"')" "no task in Doing"
expect_silent "the same prompt a second time (the user's hooks too)" "$(hook prompt s5 '"prompt_id":"p1"')"
(cd "$work" && mkdir -p nobrain)
if [ -z "$(cd "$work/nobrain" && printf '{"session_id":"s5","cwd":"%s","prompt_id":"p9"}' "$work/nobrain" | "$KB" hook prompt)" ]; then ok "prompt outside a brain is silent"; else bad "prompt outside a brain" "said something"; fi

# --- kb init --user and kb deinit --user -----------------------------------------------------------------------------
mkdir -p "$CODEX_HOME" "$CLAUDE_CONFIG_DIR"
printf '# Mine\n' >"$CLAUDE_CONFIG_DIR/CLAUDE.md"
person init --user >/dev/null
check "init --user writes the block" grep -q 'kanbrain-user:start' "$CLAUDE_CONFIG_DIR/CLAUDE.md"
check "init --user keeps the rest of the file" grep -q '# Mine' "$CLAUDE_CONFIG_DIR/CLAUDE.md"
check "init --user writes Claude Code's hooks" grep -q 'kb hook tool' "$CLAUDE_CONFIG_DIR/settings.json"
check "init --user writes Codex's hooks" grep -q 'kb hook tool --codex' "$CODEX_HOME/hooks.json"
before=$(cat "$CLAUDE_CONFIG_DIR/CLAUDE.md" "$CLAUDE_CONFIG_DIR/settings.json")
person init --user >/dev/null
after=$(cat "$CLAUDE_CONFIG_DIR/CLAUDE.md" "$CLAUDE_CONFIG_DIR/settings.json")
check "init --user again changes nothing" test "$before" = "$after"
expect_denied "hook refuses kb init --user to an agent" "$(hook tool s1 "$(bash_payload 'kb init --user')")" "for the user to run"
check "kb itself refuses deinit --user to an agent" test -n "$(as_agent deinit --user 2>&1 | grep 'for the user to run')"
check "the refusal leaves what init --user wrote" grep -q 'kanbrain-user:start' "$CLAUDE_CONFIG_DIR/CLAUDE.md"
person deinit --user >/dev/null
check "deinit --user leaves the user's own text" test "$(cat "$CLAUDE_CONFIG_DIR/CLAUDE.md")" = "# Mine"
check "deinit --user removes Claude Code's hooks file" test ! -e "$CLAUDE_CONFIG_DIR/settings.json"
check "deinit --user removes Codex's hooks file" test ! -e "$CODEX_HOME/hooks.json"

# --- a live agent, by hand --------------------------------------------------------------------------------------------
if [ "${1:-}" = live ]; then
    command -v claude >/dev/null || fail "no claude command to run"
    # The real home, for the login; the board and its state stay in the scratch folders.
    prompt=${E2E_LIVE_PROMPT:-"Add a file src/hello.txt containing the word hello."}
    echo "--- claude -p: $prompt"
    (cd "$app" && env HOME="${REAL_HOME:-$(getent passwd "$(id -un)" | cut -d: -f6)}" PATH="$kb_dir:$PATH" \
        claude -p "$prompt" --permission-mode acceptEdits ${E2E_MODEL:+--model "$E2E_MODEL"}) || true
    echo "--- board afterwards"
    person list all
    echo "--- files: $(cd "$app" && git status --short | tr '\n' ' ')"
fi

echo "$passed passed, $failed failed"
[ "$failed" -eq 0 ]
