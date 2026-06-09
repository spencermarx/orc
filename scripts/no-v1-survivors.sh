#!/usr/bin/env bash
# no-v1-survivors gate (ADR-014, clean-slate-cutover spec).
#
# Fails the build if any retired v1 artifact survives — a deleted v1 path, the bash CLI entry, a
# `packages/*` stub, a surviving v1 capability spec directory, or any `v2`-named *product* artifact.
# The temporary `v2-specs/` planning staging is exempt (it names no shipped artifact).
#
# Direct cutover is delete-first, so this gate is ENFORCING from the moment CI exists. Portable:
# bash 3.2+, no `grep -P`, no GNU-only flags.
set -euo pipefail
cd "$(cd "$(dirname "$0")/.." && pwd)"

fail=0
report() { printf '  ✗ %s\n' "$1"; fail=1; }

echo "no-v1-survivors: scanning the working tree…"

# 1) Retired v1 paths must not exist anywhere in the working tree.
v1_paths="
packages
config.toml
config.local.toml
projects.toml
nx.json
.windsurf
.claude/commands/orc
assets/orc-ascii.txt
"
for p in $v1_paths; do
  if [ -e "$p" ]; then
    report "retired v1 path still present: $p"
  fi
done

# 2) The bash CLI entry point specifically.
if [ -e "packages/cli/bin/orc" ]; then
  report "v1 bash CLI entry present: packages/cli/bin/orc"
fi

# 3) Any surviving packages/* stub (the new layout has no packages/ tree at all).
if [ -d "packages" ]; then
  report "legacy monorepo 'packages/' tree present (no packages/* stubs allowed)"
fi

# 4) Surviving v1 capability spec directories.
v1_specs="cli-resolution config-validation delivery-lifecycle goal-workspace-isolation \
notification-system planner-persona planning-lifecycle project-config-setup tui-command-palette \
tui-context-menu tui-keybinding-layer tui-status-enhancements tui-window-chooser update-awareness"
for s in $v1_specs; do
  if [ -d "openspec/specs/$s" ]; then
    report "retired v1 capability spec still present: openspec/specs/$s"
  fi
done
if [ -d "openspec/changes/add-worktree-setup-hook" ]; then
  report "stale v1 change still present: openspec/changes/add-worktree-setup-hook"
fi

# 5) Any v2-named PRODUCT artifact in tracked files (exempt: the v2-specs/ planning staging).
if git rev-parse --git-dir >/dev/null 2>&1; then
  offenders="$(git ls-files | grep -Ei '(^|/)[^/]*v2[^/]*' | grep -v '^v2-specs/' || true)"
  if [ -n "$offenders" ]; then
    while IFS= read -r f; do
      [ -n "$f" ] && report "v2-named product artifact: $f"
    done <<EOF
$offenders
EOF
  fi
fi

if [ "$fail" -ne 0 ]; then
  echo "no-v1-survivors: FAILED — v1 artifacts survive (see above)."
  exit 1
fi
echo "no-v1-survivors: OK — clean tree, no v1 survivors."
