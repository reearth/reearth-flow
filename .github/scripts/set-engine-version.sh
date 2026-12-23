#!/usr/bin/env bash
# Usage: set-engine-version.sh <version>, e.g. 0.1.0-beta.4 or v0.1.0-beta.4.
# Sets the engine's workspace version and its Cargo.lock entries. The test crates keep their own versions.
set -euo pipefail

version="${1#v}"
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
  echo "::error::'$1' is not a semver version such as 0.1.0 or 0.1.0-beta.4" >&2
  exit 1
fi

cd "$(dirname "$0")/../../engine"

# The only top-level `version =` line in engine/Cargo.toml is the one under [workspace.package].
if [[ "$(grep -c '^version = ' Cargo.toml)" != 1 ]]; then
  echo "::error::expected exactly one 'version = ' line in engine/Cargo.toml" >&2
  exit 1
fi
sed -i.bak "s/^version = \".*\"/version = \"$version\"/" Cargo.toml
rm Cargo.toml.bak

cargo update --workspace
