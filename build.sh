#!/usr/bin/env bash
# Builds <id>-<version>.zip (omigears-<version>.zip), ready for SolidCraft's Preferences > Plugins > Install plugin…
# Needs: rustup target add wasm32-unknown-unknown; cargo install wasm-tools; Python 3.
# With solidcraft-cli on the PATH (or SOLIDCRAFT_CLI set to it), it also checks the package as
# Install does; `./build.sh --test` then runs plugin-tests/ through the real host too.
set -euo pipefail
cd "$(dirname "$0")"

MODE="${1:-}"
case "$MODE" in
    ""|--test) ;;
    *) echo "usage: ./build.sh [--test]" >&2; exit 2 ;;
esac

# A Python that runs: on Windows `python3` may be the Microsoft Store's placeholder.
PY=""
for candidate in python3 python py; do
    if command -v "$candidate" >/dev/null 2>&1 && "$candidate" -c "import sys; sys.exit(sys.version_info < (3, 8))" >/dev/null 2>&1; then
        PY="$candidate"
        break
    fi
done
[ -n "$PY" ] || { echo "build.sh needs Python 3.8 or later" >&2; exit 1; }

# The manifest is written from the entries' declarations (src/schema.rs, src/entries).
cargo run --quiet --example manifest > package/plugin.json.new
mv package/plugin.json.new package/plugin.json

# The plugin's id names the crate, its component and the zip.
ID=$("$PY" -c "import json; print(json.load(open('package/plugin.json', encoding='utf-8'))['id'])")
VERSION=$("$PY" -c "import json; print(json.load(open('package/plugin.json', encoding='utf-8'))['version'])")
ZIP="$ID-$VERSION.zip"

cargo test --quiet
cargo build --release --target wasm32-unknown-unknown
wasm-tools component new "target/wasm32-unknown-unknown/release/$ID.wasm" -o "package/$ID.wasm"
wasm-tools validate "package/$ID.wasm"

# The package as Install unpacks it: the manifest, the component, the licences and the icons.
STAGE="target/package/$ID"
rm -rf target/package
mkdir -p "$STAGE/icons"
cp package/plugin.json "package/$ID.wasm" LICENSE "$STAGE/"
"$PY" tools/third_party_licenses.py > "$STAGE/THIRD-PARTY-LICENSES.txt"
cp icons/*.svg "$STAGE/icons/"

rm -f "$ID"-*.zip
"$PY" - "$STAGE" "$ZIP" "$ID-$VERSION" <<'PY'
import sys, zipfile
from pathlib import Path
stage, zip_path, top = Path(sys.argv[1]), sys.argv[2], sys.argv[3]
with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED) as z:
    for f in sorted(p for p in stage.rglob("*") if p.is_file()):
        z.write(f, f"{top}/{f.relative_to(stage).as_posix()}")
PY
echo "built $ZIP"

CLI="${SOLIDCRAFT_CLI:-$(command -v solidcraft-cli || true)}"
if [ -n "$CLI" ]; then
    "$CLI" plugin check "$ZIP"
    if [ "$MODE" = --test ]; then
        cp -r plugin-tests "$STAGE/tests"
        "$CLI" plugin test "$STAGE" --require-cases
    fi
else
    echo "solidcraft-cli not found: skipped checking the package in SolidCraft"
fi
