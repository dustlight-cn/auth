#!/bin/bash
# Run the whole API suite against a deployment.
#
#   ./sweep.sh [base] [captcha-base]
#
# Defaults target the in-cluster test instances. The captcha suite only runs when the second
# base actually enforces captcha; otherwise it is reported as skipped.
set -u
DIR="$(cd "$(dirname "$0")" && pwd)"
BASE="${1:-http://auth-v2-test.dustlight.svc.cluster.local:8080}"
CAPTCHA="${2:-http://auth-v2-captcha.dustlight.svc.cluster.local:8080}"
status=0

run() {
    name="$1"; shift
    out=$(python3 "$DIR/$name.py" "$@" 2>&1 | tail -n 1)
    echo "$name: $out"
    case "$out" in
        *"fail=0"*) ;;
        *) status=1 ;;
    esac
}

run smoke "$BASE"
run admin_files "$BASE"
run settings "$BASE"
run password_reset "$BASE"
run app_transfer "$BASE"
run mcp "$BASE"
run oidc_conformance "$BASE"
run phone "$BASE"
run security "$BASE"
run authorization "$BASE"
run sessions "$BASE" "${CONSOLE_CLIENT_ID:-console}"
run tokens "$BASE"
run errors "$BASE"

captcha_on=$(python3 - "$CAPTCHA" <<'PY'
import json, sys, urllib.request
try:
    with urllib.request.urlopen(sys.argv[1] + "/v2/auth/config", timeout=10) as r:
        print(1 if json.load(r).get("captcha_enabled") else 0)
except Exception:
    print(0)
PY
)
if [ "${captcha_on:-0}" -ge 1 ]; then
    run captcha "$BASE" "$CAPTCHA"
else
    echo "captcha: skipped (no enforcing instance at $CAPTCHA)"
fi

if [ "$status" -eq 0 ]; then echo "SWEEP: all suites passed"; else echo "SWEEP: failures above"; fi
exit "$status"
