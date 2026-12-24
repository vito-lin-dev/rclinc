#!/usr/bin/env bash
# Checks the syntax of the GNOME Shell extension and runs its unit tests.
# Needs Node.js 22.15 or newer; not part of check.sh because it is optional.
set -euo pipefail
cd "$(dirname "$0")/../gnome-extension"

node --input-type=module --check < extension.js
node -e 'JSON.parse(require("fs").readFileSync("metadata.json"))'
node --test tests/extension.test.mjs
