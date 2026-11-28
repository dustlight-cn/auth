"""Authorization matrix: admin endpoints must reject normal users, and invalid input must not 500.

    python3 tests/authorization.py <base>
"""
import json
import sys
import time
import urllib.error
import urllib.request

BASE = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8090"
PASS = FAIL = 0


def check(cond, message):
    global PASS, FAIL
    if cond:
        PASS += 1
        print("  ok   " + message)
    else:
        FAIL += 1
        print("  FAIL " + message)


def call(method, path, body=None, token=None):
    data = json.dumps(body).encode() if body is not None else None
    headers = {"Content-Type": "application/json"} if data else {}
    if token:
        headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(BASE + path, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=15) as r:
            return r.status, r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.read()


def main():
    stamp = str(int(time.time()))[-7:]
    user = "authz" + stamp
    password = "Tq7#vLm2pR"
    status, _ = call("POST", "/v2/auth/register", {"username": user, "password": password})
    check(status == 200, "normal user can register")
    status, body = call("POST", "/v2/auth/login", {"login": user, "password": password})
    check(status == 200, "normal user can sign in")
    token = json.loads(body)["access_token"]

    print("== admin endpoints (expect 403) ==")
    admin_calls = [
        ("GET", "/v2/admin/users", None),
        ("GET", "/v2/admin/groups", None),
        ("GET", "/v2/admin/audit-logs", None),
        ("GET", "/v2/admin/settings", None),
        ("PATCH", "/v2/admin/settings", {"site_name": "hacked"}),
        ("DELETE", "/v2/admin/site-icon", None),
    ]
    for method, path, body in admin_calls:
        status, _ = call(method, path, body, token=token)
        check(status == 403, f"{method} {path} -> {status} (want 403)")
        status, _ = call(method, path, body)
        check(status == 401, f"{method} {path} without token -> {status} (want 401)")

    print("== invalid input must be 4xx, never 5xx ==")
    cases = [
        ("GET", "/v2/auth/available?field=bogus&value=x", None),
        ("POST", "/v2/auth/register", {"username": "", "password": ""}),
        ("POST", "/v2/auth/login", {"login": "", "password": ""}),
        ("PATCH", "/v2/me", {"display_name": "x" * 5000}),
    ]
    for method, path, body in cases:
        status, _ = call(method, path, body)
        check(400 <= status < 500, f"{method} {path} -> {status} (want 4xx)")

    print("== invalid input with a valid token ==")
    for method, path, body, want in [
        ("GET", "/v2/users/not-a-number", None, 400),
        ("GET", "/v2/users/999999999", None, 404),
        ("GET", "/v2/apps/by-client-id/does-not-exist", None, 404),
    ]:
        status, _ = call(method, path, body, token=token)
        check(status == want, f"{method} {path} -> {status} (want {want})")

    print(f"\nRESULT: pass={PASS} fail={FAIL}")
    return 0 if FAIL == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
