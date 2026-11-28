"""Security checks that do not need credentials.

    python3 tests/security.py <base>

Covers the brute-force guard on /v2/auth/login and, when the base is https, the response
security headers.
"""
import json, sys, time, urllib.error, urllib.request

BASE = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8090"
PASS = FAIL = 0


def check(cond, message):
    global PASS, FAIL
    if cond:
        PASS += 1; print("  ok   " + message)
    else:
        FAIL += 1; print("  FAIL " + message)


def call(method, path, body=None):
    data = json.dumps(body).encode() if body is not None else None
    headers = {"Content-Type": "application/json"} if data else {}
    req = urllib.request.Request(BASE + path, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=15) as r:
            return r.status, r.read(), r.headers
    except urllib.error.HTTPError as e:
        return e.code, e.read(), e.headers


def main():
    probe = "bruteforce%s" % int(time.time())
    print("== brute-force guard ==")
    codes = []
    for _ in range(12):
        status, _, _ = call("POST", "/v2/auth/login", {"login": probe, "password": "wrong-password"})
        codes.append(status)
    check(codes[0] == 401, "wrong credentials are rejected with 401")
    check(429 in codes, "repeated failures are throttled with 429")
    check(codes.count(429) >= 1 and codes.index(429) >= 8, "throttle kicks in after several tries")

    print("== weak passwords ==")
    suffix = str(int(time.time()))[-6:]
    _, body, _ = call("POST", "/v2/auth/register", {"username": "weak" + suffix, "password": "password"})
    status, raw, _ = call("POST", "/v2/auth/register", {"username": "weak1" + suffix, "password": "password"})
    check(status == 400, "a common password is rejected")
    status, _, _ = call("POST", "/v2/auth/register", {"username": "weak2" + suffix, "password": "aaaaaaaa"})
    check(status == 400, "a too-simple password is rejected")
    status, _, _ = call("POST", "/v2/auth/register", {"username": "weak3" + suffix, "password": "weak3" + suffix + "123"})
    check(status == 400, "a password containing the username is rejected")

    if BASE.startswith("https://"):
        print("== security headers ==")
        _, _, headers = call("GET", "/")
        for name in ("strict-transport-security", "x-content-type-options", "x-frame-options",
                     "referrer-policy", "content-security-policy"):
            check(headers.get(name) is not None, f"{name} is set")

    print(f"\nRESULT: pass={PASS} fail={FAIL}")
    return 0 if FAIL == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
