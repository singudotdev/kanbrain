#!/usr/bin/env bash
# Upgrade check, on Linux x86_64: brains written by every released `kb` open with this build and lose nothing.
#
# For each release tag (`v*`), its `kb` is downloaded from the GitHub release (checksum checked) and writes a
# varied set of brains in a throwaway home: the central one, a project of two repositories and one of one; tasks
# in every status with sessions, notes and decisions (accepted, rejected, proposed), questions answered and not,
# agents' comments, links within a brain and across repositories, unicode and markdown. Every entry's
# `show --json` is recorded. Then this build, on a copy:
#
# - reads every brain (`list`, `show`, `context`, `status`, `report`) without changing a file, but for the hooks
#   `context` adds to `.claude/settings.local.json` where kanbrain's are already there;
# - shows every entry as the old version did, field by field (new fields may be added);
# - runs `init --all`, which renames the names v0.4.0 stopped taking, and writes (comments, status changes)
#   without an error;
# - logs changes to an entry (`## Activity`, which v0.6.0 added), which the old `kb` keeps when it writes the entry;
# - lists each project's users (`projects/NAME.users`, which v0.9.10 added) from the names the old brains use, the
#   same when run twice, and without bringing back a user deleted since.
#
# And the agent files that release wrote (`agent_files`): its `init` in a scratch repository with the user's own text
# around the section in `CLAUDE.md` and `AGENTS.md` and the user's own hooks and permissions in
# `.claude/settings.local.json` and `.codex/hooks.json`; then this build's `init --all` leaves all of that as it was,
# brings the section to this build's (the one a fresh `init` writes) and adds its hooks, and every hook command runs
# with a sample payload without an error. `kb init --user` (the user-level files) is never run by `init --all`, so
# there is nothing of it to upgrade here: e2e/hooks.sh covers it.
#
# The state the kanban app keeps (`kanbrain-app`: profile, drawer width, minimized columns, sessions) is written by
# this build only; no released `kb` writes those formats, so core's and the app's tests read a fixture of each
# format (`e2e/fixtures/state/`, see docs/data-format.md).
#
# CI runs it on every pull request to `main`, push to `main` and release, and on any change that touches it (the
# `upgrade` job). `UPGRADE_TAGS` (a space-separated list) limits it to those tags, for a quick run by hand. It needs
# cargo, curl, git, python3 and the repository's tags, and touches nothing outside a temporary folder.
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd)
# shellcheck source=e2e/lib.sh
. "$(dirname "$0")/lib.sh"
cargo build -q --manifest-path "$repo/Cargo.toml" --bin kb
head_kb="${CARGO_TARGET_DIR:-$repo/target}/debug/kb"
releases="https://github.com/singudotdev/kanbrain/releases/download"
asset="kb-x86_64-unknown-linux-musl.tar.gz"

work=$(mktemp -d "${TMPDIR:-/tmp}/kb-upgrade.XXXXXX")
trap 'rm -rf -- "$work"' EXIT

# `kb` from $1 in the throwaway home $2, as a person; `agent` runs it as an agent. No agent variable leaks in.
person() {
    local bin=$1 home=$2
    shift 2
    env "${without_agent[@]}" HOME="$home" KANBRAIN_DIR="$home/central" XDG_CACHE_HOME="$home/.cache" \
        XDG_DATA_HOME="$home/.local/share" "$bin" "$@"
}
agent() {
    local bin=$1 home=$2
    shift 2
    KANBRAIN_AUTHOR=agent person "$bin" "$home" "$@"
}
id_of() { grep -o '#[0-9]*' | head -n 1 | tr -d '#'; }

# The brains written by `kb` $1 under $2.
build() {
    local kb=$1 w=$2
    p() { person "$kb" "$w/home" "$@"; }
    a() { agent "$kb" "$w/home" "$@"; }
    mkdir -p "$w/home/central" "$w/src/shop/api" "$w/src/shop/web" "$w/src/solo"
    for d in shop/api shop/web solo; do git -C "$w/src/$d" init -q; done

    cd "$w/home"
    c1=$(p add --tag home "Buy café ☕ beans: naïve résumé 日本語" | id_of)
    p add --note --tag home --body $'# Heading\n\n- **bold** item\n\n```rust\nfn main() {}\n```' "A note" >/dev/null
    c3=$(p add "$(printf 'A long title %.0s' $(seq 12))end" | id_of)
    p link "$c1" "$c3" >/dev/null
    p comment "$c1" "a person's comment with **markdown** 🎉" >/dev/null
    p "done" "$c3" >/dev/null

    cd "$w/src/shop/api" && p init shop >/dev/null
    cd "$w/src/shop/web" && p init shop >/dev/null
    cd "$w/src/shop/api"
    p project describe $'Shop: an **online** store.\nSecond line.' >/dev/null
    p project notes "API: REST and webhooks" >/dev/null
    local a1 a2 a3 a4 d1 d2 w1 w2
    a1=$(p add --tag backend --body $'Implement `/orders`.\n\n1. validate\n2. persist' "Orders endpoint" | id_of)
    a2=$(p add --tag backend "Payments" | id_of)
    a3=$(p add "Fix a flaky test" | id_of)
    a4=$(p add --tag docs "Write the docs" | id_of)
    p add --decision --body "Use JSON:API?" "Response format" >/dev/null
    p start "$a3" >/dev/null && sleep 1 && p park "$a3" >/dev/null && p start "$a3" >/dev/null && p "done" "$a3" >/dev/null
    p comment "$a2" "Waiting on the provider's keys" >/dev/null
    a comment "$a2" "Agent: the SDK needs v3." >/dev/null
    d1=$(a propose "$a1" --body "Use **REST**." "Use REST" | id_of)
    d2=$(a propose "$a1" --body "gRPC inside." "Use gRPC" | id_of)
    a propose "$a4" --body "mdBook." "Docs tool" >/dev/null
    p accept "$d1" "Agreed." >/dev/null
    p reject "$d2" "Too heavy for now." >/dev/null
    a ask "$a2" "Stripe or Adyen?" >/dev/null
    # A named person: releases without `--as` refuse it, and write no such name.
    p comment "$a4" --as Ana "Ana's note" >/dev/null 2>&1 || true
    p comment "$a2" "Stripe." >/dev/null
    cd "$w/src/shop/web"
    p project notes "Web: the front end" >/dev/null
    w1=$(p add --tag frontend "Checkout page" | id_of)
    w2=$(p add --tag frontend "Cart drawer ✨" | id_of)
    p link "$w1" "api#$a1" >/dev/null
    p link "$w2" "$w1" >/dev/null
    a comment "$w1" "agent progress: page scaffolded" >/dev/null
    p start "$w1" >/dev/null
    a start "$w2" >/dev/null 2>&1 || true
    # Names v0.4.0 stopped taking, which `kb init --all` renames: a project starting with `-`, one named as the
    # central brain in other case, and a repository starting with `-`. A release that refuses them writes none.
    mkdir -p "$w/src/dash" "$w/src/upper" "$w/src/docs"
    for d in dash upper docs; do git -C "$w/src/$d" init -q; done
    cd "$w/src/dash" && p init -dash >/dev/null 2>&1 && p add "Dash task" >/dev/null
    cd "$w/src/upper" && p init Central >/dev/null 2>&1 && p add "Upper task" >/dev/null
    cd "$w/src/docs" && p init docs >/dev/null && p add "Docs task" >/dev/null
    p project repo -docs >/dev/null 2>&1 || true
    cd "$w/src/solo" && p init solo >/dev/null
    p project describe "A side project" >/dev/null
    p add --tag misc "Solo todo" >/dev/null
    p "done" "$(p add "Solo done" | id_of)" >/dev/null
}

# After `init --all`, the copy at $2 has renamed the names the old version's data at $1 had, and reaches their tasks.
# Each rename checked counts in `dashes`, `uppers` and `repos`, so that a setup writing none fails below.
renamed() {
    local old=$1 w=$2 reg=$2/home/central/projects.md
    h() { person "$head_kb" "$w/home" "$@"; }
    if grep -q '^- -dash: ' "$old/home/central/projects.md"; then
        grep -q "^- dash: $w/src/dash/.brain$" "$reg" || fail "$tag: project \`-dash\` not renamed to \`dash\`"
        (cd "$w/home" && h --project dash list | grep 'Dash task' >/dev/null) || fail "$tag: \`dash\` lost its task"
        dashes=$((dashes + 1))
    fi
    if grep -q '^- Central: ' "$old/home/central/projects.md"; then
        grep -q "^- Central-project: $w/src/upper/.brain$" "$reg" || fail "$tag: project \`Central\` not renamed"
        (cd "$w/src/upper" && h list | grep 'Upper task' >/dev/null) || fail "$tag: \`Central-project\` lost its task"
        uppers=$((uppers + 1))
    fi
    if grep -qs '^- repo: -docs$' "$old/src/docs/.brain/project.md"; then
        # The folder's name, `docs`, is a repository's name without a `- repo:` line.
        if grep '^- repo: ' "$w/src/docs/.brain/project.md" | grep -v '^- repo: docs$' >/dev/null; then
            fail "$tag: repository \`-docs\` not renamed to \`docs\`"
        fi
        (cd "$w/src/docs" && h list | grep 'Docs task' >/dev/null) || fail "$tag: repository \`docs\` lost its task"
        repos=$((repos + 1))
    fi
}

# Every `.claude/settings.local.json` under $2 is the one under $1, but in the folders after them, where `context` ran:
# there, where $1's had kanbrain's hooks, only its missing ones are added, `kb hook tool` among them.
rehooked() {
    python3 - "$@" <<'PY'
import json, pathlib, sys

old_root, new_root = map(pathlib.Path, sys.argv[1:3])
read = {pathlib.Path(folder) / ".claude/settings.local.json" for folder in sys.argv[3:]}
name = ".claude/settings.local.json"
olds = {p.relative_to(old_root) for p in old_root.rglob(name)}
news = {p.relative_to(new_root) for p in new_root.rglob(name)}
assert olds == news, f"settings files differ: {sorted(map(str, olds ^ news))}"


def commands(settings):
    return [h["command"] for groups in settings.get("hooks", {}).values() for g in groups for h in g["hooks"]]


for rel in sorted(olds):
    old = json.loads((old_root / rel).read_text())
    new = json.loads((new_root / rel).read_text())
    if rel not in read or not any(c.startswith("kb ") for c in commands(old)):
        assert old == new, f"{rel}: changed"
        continue
    assert "kb hook tool" in commands(new), f"{rel}: no `kb hook tool`"
    added = commands(new)
    for c in commands(old):
        added.remove(c)
    assert all(c.startswith("kb ") for c in added), f"{rel}: added {added}"
    kept = {
        event: [g for g in groups if g in old["hooks"][event]]
        for event, groups in new["hooks"].items()
        if event in old["hooks"]
    }
    assert {**new, "hooks": kept} == old, f"{rel}: what was there changed"
PY
}

# Every brain's entries as `kb` $1 shows them, under $3: one JSON file each.
record() {
    local kb=$1 w=$2 out=$3 brain name ids
    mkdir -p "$out"
    for brain in central shop/api shop/web solo; do
        if [ "$brain" = central ]; then cd "$w/home"; else cd "$w/src/$brain"; fi
        name=${brain//\//_}
        ids=$(person "$kb" "$w/home" list all notes decisions --json |
            python3 -I -c 'import json, sys; print(" ".join(str(e["id"]) for e in json.load(sys.stdin)))')
        for id in $ids; do
            person "$kb" "$w/home" show "$id" --json >"$out/$name.$id.json"
        done
    done
}

# What changed between the entries in $1 (the old version's) and $2 (this build's): nothing may be missing or
# different; a field only this build has is fine.
compare() {
    python3 -I - "$1" "$2" <<'EOF'
import json, os, sys

old_dir, new_dir = sys.argv[1], sys.argv[2]
# Minutes are rounded at the time each version ran; the files are a copy's.
ignored = {"tracked_minutes", "path"}
problems = []

def walk(old, new, at):
    if isinstance(old, dict):
        if not isinstance(new, dict):
            problems.append(f"{at}: {old!r} became {new!r}")
            return
        for key, value in old.items():
            if key in ignored:
                continue
            if key not in new:
                problems.append(f"{at}.{key}: missing ({value!r})")
            else:
                walk(value, new[key], f"{at}.{key}")
    elif isinstance(old, list):
        if not isinstance(new, list) or len(old) != len(new):
            problems.append(f"{at}: {old!r} became {new!r}")
            return
        for i, (o, n) in enumerate(zip(old, new)):
            walk(o, n, f"{at}[{i}]")
    elif old != new:
        problems.append(f"{at}: {old!r} became {new!r}")

for name in sorted(os.listdir(old_dir)):
    new_path = os.path.join(new_dir, name)
    if not os.path.exists(new_path):
        problems.append(f"{name}: not shown any more")
        continue
    walk(json.load(open(os.path.join(old_dir, name))), json.load(open(new_path)), name)
if problems:
    print("\n".join(problems))
sys.exit(1 if problems else 0)
EOF
}

# After `init --all`, the project lists of users (`projects/NAME.users`) exist for the central brain and each project,
# hold the names the old data used (Ana, where the release took `--as`), and a second `init --all` changes nothing,
# nor brings back a user taken out in between. $1 is the old data, $2 the copy `init --all` ran in.
users_listed() {
    local old=$1 w=$2 central=$2/home/central names before project
    for project in central shop solo; do
        [ -f "$central/projects/$project.users" ] || fail "$tag: no list of users for \`$project\` after init --all"
    done
    names=$(cd "$w/src/shop/api" && person "$head_kb" "$w/home" user)
    if grep -qsE '^### [^(]*\((as )?Ana[,)]' "$old/src/shop/api/.brain/"*.md; then
        grep -qx 'Ana' <<<"$names" || fail "$tag: Ana, who commented, isn't one of shop's users: $names"
        ana=$((ana + 1))
    fi
    before=$(cd "$central" && find . -type f -not -path './.git/*' | sort | xargs sha256sum)
    (cd "$w/home" && person "$head_kb" "$w/home" init --all >/dev/null) || fail "$tag: a second init --all failed"
    [ "$before" = "$(cd "$central" && find . -type f -not -path './.git/*' | sort | xargs sha256sum)" ] ||
        fail "$tag: a second init --all changed the central brain"
    # `kb user delete` asks on a terminal: the file is edited as it leaves it, without the line.
    grep -v '^- Ana$' "$central/projects/shop.users" >"$central/projects/shop.users.new"
    mv "$central/projects/shop.users.new" "$central/projects/shop.users"
    (cd "$w/home" && person "$head_kb" "$w/home" init --all >/dev/null) || fail "$tag: a third init --all failed"
    if (cd "$w/src/shop/api" && person "$head_kb" "$w/home" user) | grep -qx Ana; then
        fail "$tag: init --all brought back a user taken out"
    fi
}

# The user's own text in the agent files of the scratch repository $1 (see `agent_files`): around what `init` writes.
seed_user_files() {
    printf '# My app\n\nMy own rules: tabs, not spaces.\n' >"$1/CLAUDE.md"
    printf '# Agents\n\nBe kind to the reviewer.\n' >"$1/AGENTS.md"
    printf '%s\n' '{"permissions":{"allow":["Bash(ls:*)"]},"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"echo mine"}]}]}}' \
        >"$1/.claude/settings.local.json"
    printf '%s\n' '{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"echo codex mine"}]}]}}' \
        >"$1/.codex/hooks.json"
}
after_user_files() {
    printf '\n## Mine, after\nkeep me too\n' | tee -a "$1/CLAUDE.md" >>"$1/AGENTS.md"
}

# What the agent files `kb` $2 of release $1 wrote look like after this build's `init --all`, in a scratch repository
# under $3 with the user's own text in them (see the header), against a fresh `init` of this build's in the same.
agent_files() {
    local tag=$1 old=$2 w=$3 payload command
    local home="$w/home" repo_dir="$w/repo" fresh="$w/fresh"
    mkdir -p "$home/central" "$home/bin" "$repo_dir/.claude" "$repo_dir/.codex" "$fresh/.claude" "$fresh/.codex"
    ln -s "$head_kb" "$home/bin/kb"
    seed_user_files "$repo_dir"
    seed_user_files "$fresh"
    git -C "$repo_dir" init -q
    git -C "$fresh" init -q
    # What a release writes is what it writes: one without Codex files (`--agent codex`) just has none to upgrade.
    (cd "$repo_dir" && person "$old" "$home" init agentproj >/dev/null) || fail "$tag: its init failed"
    (cd "$repo_dir" && person "$old" "$home" init --agent codex >/dev/null 2>&1) || true
    after_user_files "$repo_dir"
    (cd "$repo_dir" && person "$head_kb" "$home" init --all >"$w/init-all.out" 2>&1) ||
        fail "$tag: init --all with agent files failed: $(cat "$w/init-all.out")"
    (cd "$fresh" && KANBRAIN_DIR="$w/fresh-central" person "$head_kb" "$home" init agentfresh >/dev/null &&
        KANBRAIN_DIR="$w/fresh-central" person "$head_kb" "$home" init --agent codex >/dev/null) ||
        fail "$tag: this build's init failed"
    after_user_files "$fresh"

    python3 -I - "$repo_dir" "$fresh" <<'PY' || fail "$tag: agent files after init --all (above)"
import json
import pathlib
import re
import sys

repo, fresh = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
START = re.compile(r"<!-- kanbrain:start[^>]*-->")
END = "<!-- kanbrain:end -->"
problems = []


def split(text):
    """(before, section, after) around the one section, or None."""
    if len(START.findall(text)) != 1 or text.count(END) != 1:
        return None
    before, rest = START.split(text, 1)
    section, after = rest.split(END, 1)
    return before, section, after


for name in ("CLAUDE.md", "AGENTS.md"):
    text, want = (repo / name).read_text(), (fresh / name).read_text()
    for mine in ("# My app", "My own rules", "# Agents", "Be kind to the reviewer", "keep me too"):
        if mine in want and mine not in text:
            problems.append(f"{name}: lost the user's `{mine}`")
    old, new = split(text), split(want)
    if old is None:
        # A release that put no section in the file leaves it for `init --all` as the user's alone.
        if START.search(text):
            problems.append(f"{name}: not a single section")
        continue
    if new is None:
        problems.append(f"{name}: a section this build's init doesn't write")
        continue
    if old[1] != new[1]:
        problems.append(f"{name}: the section isn't this build's")
    if not re.search(r"<!-- kanbrain:start v\d+\.\d+\.\d+ -->", text):
        problems.append(f"{name}: the section's marker has no version")
    if (old[0], old[2]) != (new[0], new[2]):
        problems.append(f"{name}: the user's text around the section changed")

claude = json.loads((repo / ".claude/settings.local.json").read_text())
if claude.get("permissions") != {"allow": ["Bash(ls:*)"]}:
    problems.append(f"claude settings: the user's permissions changed: {claude.get('permissions')}")
commands = [h["command"] for gs in claude["hooks"].values() for g in gs for h in g["hooks"]]
if "echo mine" not in commands:
    problems.append("claude settings: the user's own hook is gone")
for need in ("kb context", "kb hook prompt", "kb hook stop", "kb hook edit", "kb hook tool"):
    if commands.count(need) != 1:
        problems.append(f"claude settings: `{need}` is there {commands.count(need)} times")
codex = json.loads((repo / ".codex/hooks.json").read_text())
commands = [h["command"] for gs in codex["hooks"].values() for g in gs for h in g["hooks"]]
if "echo codex mine" not in commands:
    problems.append("codex hooks: the user's own hook is gone")
if len(commands) != len(set(commands)):
    problems.append(f"codex hooks: a hook twice: {commands}")
if problems:
    print("\n".join(problems))
sys.exit(1 if problems else 0)
PY

    # Every kanbrain hook command runs, with a sample payload, and ends without an error.
    payload=$(printf '{"session_id":"upgrade-e2e","cwd":"%s","hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"ls"},"prompt":"hello"}' "$repo_dir")
    while IFS= read -r command; do
        (cd "$repo_dir" && printf '%s' "$payload" | env "${without_agent[@]}" PATH="$home/bin:$PATH" HOME="$home" \
            KANBRAIN_DIR="$home/central" KANBRAIN_STATE_DIR="$home/state" XDG_CACHE_HOME="$home/.cache" \
            XDG_DATA_HOME="$home/.local/share" sh -c "$command" >"$w/hook.out" 2>&1) ||
            fail "$tag: the hook \`$command\` failed: $(cat "$w/hook.out")"
        hooks_run=$((hooks_run + 1))
    done < <(python3 -I - "$repo_dir" <<'PY'
import json
import pathlib
import sys

for name in (".claude/settings.local.json", ".codex/hooks.json"):
    settings = json.loads((pathlib.Path(sys.argv[1]) / name).read_text())
    for groups in settings["hooks"].values():
        for g in groups:
            for h in g["hooks"]:
                if h["command"].startswith("kb "):
                    print(h["command"])
PY
    )
}

tags=${UPGRADE_TAGS:-$(git -C "$repo" tag -l 'v*' --sort=version:refname)}
[ -n "$tags" ] || fail "no release tags: fetch them (git fetch --tags)"
tested=0 dashes=0 uppers=0 repos=0 kept=0 ana=0 hooks_run=0
for tag in $tags; do
    # A tag whose release isn't out (being built, or its run failed) has nothing to download: not a failure here.
    status=$(curl -sSL -o /dev/null -w '%{http_code}' "$releases/$tag/$asset.sha256") || fail "$tag: no answer"
    if [ "$status" = 404 ]; then
        echo "skipped $tag: no release published"
        continue
    fi
    dir="$work/$tag"
    mkdir -p "$dir/bin"
    curl -fsSL -o "$dir/$asset" "$releases/$tag/$asset" || fail "$tag: downloading its kb failed"
    curl -fsSL -o "$dir/$asset.sha256" "$releases/$tag/$asset.sha256" || fail "$tag: no checksum"
    (cd "$dir" && sha256sum -c --quiet "$asset.sha256") || fail "$tag: checksum mismatch"
    tar -xzf "$dir/$asset" -C "$dir/bin"
    old_kb="$dir/bin/kb"

    # A subshell on its own, not in a `||` list, where bash turns `set -e` off for everything it runs: so the first
    # step that fails stops it, instead of only the last counting.
    set +e
    (set -e; build "$old_kb" "$dir/data") 2>"$dir/build.err"
    built=$?
    set -e
    [ "$built" -eq 0 ] || fail "$tag: writing its data failed: $(cat "$dir/build.err")"
    record "$old_kb" "$dir/data" "$dir/old"

    cp -a "$dir/data" "$dir/head"
    # The registry holds absolute paths: pointed at the copy, or this build would read and write the old one's.
    sed -i "s|$dir/data/|$dir/head/|" "$dir/head/home/central/projects.md"
    grep -q "$dir/head/src/shop/api" "$dir/head/home/central/projects.md" || fail "$tag: the copy's registry"
    record "$head_kb" "$dir/head" "$dir/new"
    (cd "$dir/head/home" && person "$head_kb" "$dir/head/home" status >/dev/null) || fail "$tag: status failed"
    read=(home src/shop/api src/shop/web src/solo)
    for brain in "${read[@]}"; do
        (cd "$dir/head/$brain" && person "$head_kb" "$dir/head/home" context >/dev/null &&
            person "$head_kb" "$dir/head/home" report week >/dev/null) || fail "$tag: reading $brain failed"
    done
    # The copy's registry aside, which names its own folders.
    if ! diff -r --exclude=.git --exclude=.cache --exclude=projects.md --exclude=settings.local.json "$dir/data" \
        "$dir/head" >"$dir/read.diff"; then
        cat "$dir/read.diff" >&2
        fail "$tag: reading changed files (above)"
    fi
    rehooked "$dir/data" "$dir/head" "${read[@]}" ||
        fail "$tag: reading changed Claude Code's settings beyond kanbrain's hooks"
    compare "$dir/old" "$dir/new" || fail "$tag: entries read differently (above)"

    (cd "$dir/head/home" && person "$head_kb" "$dir/head/home" init --all >/dev/null) || fail "$tag: init --all failed"
    renamed "$dir/data" "$dir/head"
    users_listed "$dir/data" "$dir/head"
    (cd "$dir/head/src/shop/api" && person "$head_kb" "$dir/head/home" comment 2 "from this build ✓" >/dev/null &&
        agent "$head_kb" "$dir/head/home" comment 1 "an agent, from this build" >/dev/null &&
        person "$head_kb" "$dir/head/home" start 3 >/dev/null && person "$head_kb" "$dir/head/home" park 3 >/dev/null) ||
        fail "$tag: writing with this build failed"
    # An older `kb` writes `## Activity` back as a section it doesn't know; one that refuses the brain leaves it be.
    activity() {
        (cd "$dir/head/src/shop/api" && person "$1" "$dir/head/home" show 2 --json) |
            python3 -I -c 'import json, sys; print(json.dumps(json.load(sys.stdin).get("activity")))'
    }
    (cd "$dir/head/src/shop/api" && agent "$head_kb" "$dir/head/home" rename 2 "Payments v2" >/dev/null &&
        person "$head_kb" "$dir/head/home" tag 2 +billing >/dev/null &&
        agent "$head_kb" "$dir/head/home" describe 2 "Stripe, in cents" >/dev/null) || fail "$tag: logging failed"
    logged=$(activity "$head_kb")
    [ "$(python3 -I -c 'import json, sys; print(len(json.loads(sys.argv[1])))' "$logged")" = 3 ] ||
        fail "$tag: this build logged $logged"
    if (cd "$dir/head/src/shop/api" && person "$old_kb" "$dir/head/home" comment 2 "from $tag" >/dev/null 2>&1); then
        kept=$((kept + 1))
    fi
    [ "$(activity "$head_kb")" = "$logged" ] || fail "$tag: its kb lost this build's activity: $(activity "$head_kb")"
    # References in items are plain markdown links: this build imports an image (stdin) and a document into a project's
    # brain and the central one, and the release's own `kb` still shows, searches and writes those entries.
    (cd "$dir/head/src/shop/api" &&
        printf '\211PNG\r\n\032\nupgrade' | agent "$head_kb" "$dir/head/home" attach 2 - --name shot.png >/dev/null 2>&1 &&
        person "$head_kb" "$dir/head/home" attach 2 --comment ./.brain/tags.md >/dev/null 2>&1 &&
        person "$head_kb" "$dir/head/home" attach 2 --import --name notes.txt ./.brain/last-id >/dev/null 2>&1 &&
        person "$head_kb" "$dir/head/home" attach 2 https://example.com/x.png >/dev/null 2>&1) ||
        fail "$tag: this build's attach failed"
    [ -f "$dir/head/src/shop/api/.brain/assets/images/shot.png" ] || fail "$tag: attach imported no image"
    [ -f "$dir/head/src/shop/api/.brain/assets/documents/notes.txt" ] || fail "$tag: attach imported no document"
    (cd "$dir/head/home" && printf 'central' >"$dir/central.txt" &&
        person "$head_kb" "$dir/head/home" attach 1 "$dir/central.txt" >/dev/null 2>&1) ||
        fail "$tag: attach in the central brain failed"
    [ -f "$dir/head/home/central/assets/documents/central.txt" ] || fail "$tag: the central brain imported no file"
    shown=$(cd "$dir/head/src/shop/api" && person "$old_kb" "$dir/head/home" show 2) || fail "$tag: its kb can't show 2"
    grep -q 'assets/images/shot.png' <<<"$shown" || fail "$tag: its kb doesn't show the image's link: $shown"
    (cd "$dir/head/src/shop/api" && person "$old_kb" "$dir/head/home" search shot.png | grep -q . &&
        person "$old_kb" "$dir/head/home" comment 2 "from $tag, after a link" >/dev/null &&
        person "$old_kb" "$dir/head/home" context >/dev/null) || fail "$tag: its kb can't search or write an entry with a link"
    grep -q 'assets/images/shot.png' "$dir/head/src/shop/api/.brain/"*.md || fail "$tag: its kb lost the link"
    (cd "$dir/head/src/shop/api" && person "$head_kb" "$dir/head/home" show 2 | grep -q 'assets/images/shot.png') ||
        fail "$tag: this build lost the link after the old kb wrote"
    agent_files "$tag" "$old_kb" "$dir/agent"
    echo "PASS $tag"
    tested=$((tested + 1))
done
[ "$tested" -gt 0 ] || fail "no release to upgrade from"
# A run limited to some tags (by hand) can't tell whether the releases there wrote all of these.
if [ -z "${UPGRADE_TAGS:-}" ]; then
    [ "$kept" -gt 0 ] || fail "no release wrote an entry with this build's activity, to keep it"
    # Releases before v0.4.0 took these names and are never deleted, so some always wrote them.
    if [ "$dashes" -eq 0 ] || [ "$uppers" -eq 0 ] || [ "$repos" -eq 0 ]; then
        fail "no release wrote the names v0.4.0 refuses (renamed: $dashes \`-dash\`, $uppers \`Central\`, $repos \`-docs\`)"
    fi
    [ "$ana" -gt 0 ] || fail "no release wrote a named user's comment (\`--as\`)"
    [ "$hooks_run" -gt 0 ] || fail "no hook of any release's agent files ran"
fi
echo "named users kept by $ana releases, $hooks_run hooks run"
echo "PASS upgrade.sh"
