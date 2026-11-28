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
run oidc_conformance "$BASE"
run phone "$BASE"

captcha_on=$(curl -s --max-time 10 "$CAPTCHA/v2/auth/config" | grep -c '"captcha_enabled":true' || true)
if [ "${captcha_on:-0}" -ge 1 ]; then
    run captcha "$BASE" "$CAPTCHA"
else
    echo "captcha: skipped (no enforcing instance at $CAPTCHA)"
fi

if [ "$status" -eq 0 ]; then echo "SWEEP: all suites passed"; else echo "SWEEP: failures above"; fi
exit "$status"
