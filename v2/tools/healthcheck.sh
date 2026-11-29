#!/bin/sh
# One-shot health snapshot for the Dustlight auth deployment.
#
#   kubectl -n agent exec deploy/devbox -- sh /workspace/auth/v2/tools/healthcheck.sh
#
# Only needs curl + openssl. When a working kubectl and kubeconfig are available it also
# reports pods and cron jobs; otherwise those sections are skipped.

BASE="${AUTH_BASE:-https://auth.dustlight.cn}"
HOST="${BASE#https://}"
NS="${AUTH_NAMESPACE:-dustlight}"
KC="${KUBECONFIG:-/tmp/kubeconfig}"
fail=0

section() { printf '\n== %s ==\n' "$1"; }
ok() { printf '  ok    %s\n' "$1"; }
bad() { printf '  FAIL  %s\n' "$1"; fail=$((fail + 1)); }
note() { printf '  note  %s\n' "$1"; }

has_kubectl=0
if command -v kubectl >/dev/null 2>&1 && [ -s "$KC" ]; then
  if kubectl --kubeconfig "$KC" get ns "$NS" >/dev/null 2>&1; then has_kubectl=1; fi
fi

section "endpoints"
code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 10 "$BASE/readyz")
if [ "$code" = "200" ]; then ok "readyz 200"; else bad "readyz $code"; fi

code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 10 "$BASE/login")
if [ "$code" = "200" ]; then ok "console 200"; else bad "console $code"; fi

code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 10 "http://$HOST/login")
if [ "$code" = "301" ] || [ "$code" = "308" ]; then ok "http redirects ($code)"; else bad "http returned $code"; fi

section "tls"
cert=$(echo | openssl s_client -connect "$HOST:443" -servername "$HOST" 2>/dev/null | openssl x509 -noout -enddate -subject 2>/dev/null)
if [ -n "$cert" ]; then
  printf '%s\n' "$cert" | sed 's/^/  note  /'
else
  bad "cannot read the serving certificate"
fi

section "api probes"
code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 10 "$BASE/.well-known/openid-configuration")
if [ "$code" = "200" ]; then ok "discovery 200"; else bad "discovery $code"; fi

code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 10 "$BASE/v2/admin/users")
if [ "$code" = "401" ]; then ok "admin endpoint requires auth (401)"; else bad "admin endpoint returned $code"; fi

if [ "$has_kubectl" = "1" ]; then
  section "pods"
  kubectl --kubeconfig "$KC" -n "$NS" get pods --no-headers 2>/dev/null | awk '{print $1, $2}' | while read -r name ready; do
    case "$name" in
      *-test) continue ;;
    esac
    if [ "$ready" = "1/1" ]; then printf '  ok    %s %s\n' "$name" "$ready"; else printf '  FAIL  %s %s\n' "$name" "$ready"; fi
  done

  section "cronjobs"
  kubectl --kubeconfig "$KC" -n "$NS" get cronjob --no-headers 2>/dev/null | awk '{printf "  note  %-24s schedule=%-16s last=%s\n", $1, $2, $5}'

  section "failed jobs"
  failed=$(kubectl --kubeconfig "$KC" -n "$NS" get jobs --no-headers 2>/dev/null | awk '$3 ~ /0\/1|1\/2/ {print $1}')
  if [ -z "$failed" ]; then ok "no failed jobs"; else bad "failed jobs: $failed"; fi
else
  section "cluster checks"
  note "skipped: kubectl or a usable kubeconfig is not available here"
fi

if [ "$fail" -eq 0 ]; then printf '\nHEALTH: ok\n'; else printf '\nHEALTH: %s problem(s)\n' "$fail"; fi
exit "$fail"
