#!/usr/bin/env bash
# Run the official upstream Web Platform Tests against Mango.
#
# The checkout is fetched directly from GitHub (never a vendored snapshot).
# The product adapter is copied into the checkout and registered in
# wptrunner's built-in product list, because that is where wptrunner looks.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
WPT="${WPT_DIR:-$ROOT/.wpt}"

if [ ! -d "$WPT/.git" ]; then
    git clone --depth 1 --single-branch \
        https://github.com/web-platform-tests/wpt.git "$WPT"
fi

cp "$ROOT/tools/wpt/mango_product.py" \
   "$WPT/tools/wptrunner/wptrunner/browsers/mango.py"

# wptrunner only resolves products listed in BUILTIN_PRODUCTS.
python3 - "$WPT" <<'PY'
import pathlib
import sys

path = pathlib.Path(sys.argv[1]) / "tools/wptrunner/wptrunner/products.py"
source = path.read_text()
if '"mango",' not in source:
    marker = "BUILTIN_PRODUCTS = frozenset(\n    (\n"
    if marker not in source:
        raise SystemExit(f"cannot register mango: marker missing from {path}")
    source = source.replace(marker, marker + '        "mango",\n', 1)
    path.write_text(source)
PY

# wptserve needs the web-platform.test names to resolve locally.
if ! grep -qE '(^|[[:space:]])web-platform\.test([[:space:]]|$)' /etc/hosts 2>/dev/null; then
    (cd "$WPT" && ./wpt make-hosts-file) | sudo tee -a /etc/hosts >/dev/null
fi

BINARY="${MANGO_BINARY:-$ROOT/target/release/headless}"
cargo build --release --bin headless --manifest-path "$ROOT/Cargo.toml"

cd "$WPT"
exec ./wpt run mango \
    --binary "$BINARY" \
    --headless \
    --test-types ${WPT_TEST_TYPES:-testharness reftest crashtest} \
    --processes "${WPT_PROCESSES:-1}" \
    --no-fail-on-unexpected \
    "$@"
