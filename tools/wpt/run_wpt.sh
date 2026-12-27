#!/usr/bin/env bash
# Run the official upstream Web Platform Tests against Mango.
#
# The checkout is fetched directly from GitHub (never a vendored snapshot).
# The product adapter is copied into the checkout and registered in
# wptrunner's built-in product list, because that is where wptrunner looks.
#
# Environment:
#   WPT_DIR          checkout location           (default: <repo>/.wpt)
#   WPT_BINARY       browser binary              (default: target/release/headless)
#   WPT_TEST_TYPES   space-separated test types  (default: testharness reftest crashtest)
#   WPT_PROCESSES    parallel processes          (default: 1)
#   WPT_REPORT       JSON report path            (default: <repo>/wpt_report_fresh.json)
#   WPT_PREFIX       suite to run when none given(default: dom)
#   WPT_SKIP_BUILD   set to 1 to reuse an existing binary
#   WPT_INSTALL_HOSTS set to 1 to append web-platform.test entries to /etc/hosts
#
# The report is the input for tools/wpt/generate_dom_report.py.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
WPT="${WPT_DIR:-$ROOT/.wpt}"
BINARY="${WPT_BINARY:-$ROOT/target/release/headless}"
REPORT="${WPT_REPORT:-$ROOT/wpt_report_fresh.json}"
PREFIX="${WPT_PREFIX:-dom}"

if [ ! -d "$WPT/.git" ]; then
    if [ -e "$WPT" ]; then
        echo "error: $WPT exists but is not a git checkout; remove it and retry" >&2
        exit 1
    fi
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

# wptserve needs the web-platform.test names to resolve locally. Modifying
# /etc/hosts is a one-off, privileged setup step, so it is opt-in: silently
# invoking sudo from a test runner is not acceptable on CI or a shared box.
if grep -qE '(^|[[:space:]])web-platform\.test([[:space:]]|$)' /etc/hosts 2>/dev/null; then
    :
elif [ "${WPT_INSTALL_HOSTS:-0}" = "1" ]; then
    (cd "$WPT" && ./wpt make-hosts-file) | sudo tee -a /etc/hosts >/dev/null
else
    echo "warning: web-platform.test is missing from /etc/hosts." >&2
    echo "         run 'cd $WPT && ./wpt make-hosts-file | sudo tee -a /etc/hosts'" >&2
    echo "         or re-run this script with WPT_INSTALL_HOSTS=1." >&2
fi

if [ "${WPT_SKIP_BUILD:-0}" != "1" ]; then
    cargo build --release --bin headless --manifest-path "$ROOT/Cargo.toml"
fi

cd "$WPT"
ARGS=("$@")
if [ ${#ARGS[@]} -eq 0 ]; then
    ARGS=("$PREFIX")
fi

exec ./wpt run mango \
    --binary "$BINARY" \
    --headless \
    --test-types ${WPT_TEST_TYPES:-testharness reftest crashtest} \
    --processes "${WPT_PROCESSES:-1}" \
    --no-fail-on-unexpected \
    --log-wptreport "$REPORT" \
    "${ARGS[@]}"
