#!/usr/bin/env bash
# Packages an NSH app with this checkout's platform and pushes the AIUI
# project it writes to a branch of this repository (default `aiui`), for
# AIUI Studio's "GitHub 导入": repository = this repo, branch = that branch,
# directory = the root (where app.json is).
#
# Studio packs, previews and submits AIUI projects but does not build Rust:
# the project pushed here carries the app's prebuilt module
# (assets/nsh/app.wasm), so Studio can pack it as it is.
#
#   scripts/push-aiui.sh [APP_DIR] [BRANCH]     # defaults: examples/counter aiui
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
app=${1:-examples/counter}
branch=${2:-aiui}
remote=$(git -C "$root" remote get-url origin)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# This checkout's platform binary, where nsh finds it for --target rokid.
cargo install --quiet --path "$root" --locked --root "$root/target/nsh-platform-bin"
export PATH="$root/target/nsh-platform-bin/bin:$PATH"
export NSH_ROKID_SOURCE="$root"

nsh package "$app" --target rokid --out "$work/project"

# The branch's history continues when it exists; otherwise it starts here.
if git ls-remote --exit-code --heads "$remote" "$branch" >/dev/null 2>&1; then
  git clone --quiet --depth 1 --branch "$branch" "$remote" "$work/repo"
else
  git init --quiet -b "$branch" "$work/repo"
  git -C "$work/repo" remote add origin "$remote"
fi
find "$work/repo" -mindepth 1 -maxdepth 1 ! -name .git -exec rm -rf {} +
cp -R "$work/project/." "$work/repo/"

cd "$work/repo"
git add -A
if git diff --cached --quiet; then
  echo "✓ $branch is already up to date"
  exit 0
fi
source_rev=$(git -C "$root" rev-parse --short HEAD)
git commit --quiet -m "AIUI project of $app (nsh-platform-rokid $source_rev)"
git push --quiet origin "HEAD:$branch"
echo "✓ pushed the AIUI project of $app to $branch"
echo "  AIUI Studio → 新建智能体 → GitHub 导入: $remote, branch $branch, directory /"
