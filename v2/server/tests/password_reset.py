"""Password reset and email verification.

    python3 tests/password_reset.py [base_url]
Requires AUTH_DEV_EXPOSE_CODES=1 on the server so the code can be read from the response.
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


def call(method, path, body=None, token=None, expect=None):
    headers = {}
    data = None
    if body is not None:
        data = json.dumps(body).encode(); headers["Content-Type"] = "application/json"
    if token:
        headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(BASE + path, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req) as r:
            status, payload = r.status, r.read()
    except urllib.error.HTTPError as e:
        status, payload = e.code, e.read()
    if expect is not None and status != expect:
        raise AssertionError(f"{method} {path} expected {expect} got {status}: {payload[:200]}")
    try:
        return status, json.loads(payload) if payload else None
    except Exception:
        return status, None


suffix = int(time.time()) % 1000000
username = f"pwreset{suffix}"
email = f"{username}@example.com"
old_password = "OldTq7#vLm2pR"
new_password = "Nw8$kLp3Qz"

call("POST", "/v2/auth/register", body={"username": username, "password": old_password, "email": email}, expect=200)
_status, _pre = call("POST", "/v2/auth/login", body={"login": username, "password": old_password}, expect=200)
pre_token = _pre["access_token"]

print("== forgot / reset ==")
status, sent = call("POST", "/v2/auth/password/forgot", body={"email": email}, expect=200)
check(sent.get("sent") is True, "forgot returns sent")
code = sent.get("code")
check(isinstance(code, str) and len(code) == 6, "dev mode exposes a 6 digit code")
call("POST", "/v2/auth/password/forgot", body={"email": f"nobody{suffix}@example.com"}, expect=200)
check(True, "unknown address answers the same way (no account probing)")
call("POST", "/v2/auth/password/reset", body={"email": email, "code": "000000", "password": new_password}, expect=400)
check(True, "wrong code rejected")
call("POST", "/v2/auth/password/reset", body={"email": email, "code": code, "password": "short"}, expect=400)
check(True, "weak password rejected")
call("POST", "/v2/auth/password/reset", body={"email": email, "code": code, "password": new_password}, expect=200)
check(True, "reset accepted")
call("POST", "/v2/auth/login", body={"login": username, "password": old_password}, expect=401)
check(True, "old password no longer works")
call("GET", "/v2/me", token=pre_token, expect=401)
check(True, "reset signs out existing sessions")
status, login = call("POST", "/v2/auth/login", body={"login": username, "password": new_password}, expect=200)
check(True, "new password works")
token = login["access_token"]
call("POST", "/v2/auth/password/reset", body={"email": email, "code": code, "password": new_password}, expect=400)
check(True, "code is single use")

print("== rate limit ==")
limited = False
for _ in range(8):
    status, _ = call("POST", "/v2/auth/password/forgot", body={"email": email})
    if status == 429:
        limited = True
        break
check(limited, "code requests are rate limited (429)")

print("== email verification ==")
new_email = f"{username}+new@example.com"
status, sent = call("POST", "/v2/auth/email/code", body={"email": new_email}, token=token, expect=200)
check(sent.get("sent") is True, "verification code requested")
code = sent.get("code")
call("POST", "/v2/auth/email/verify", body={"code": "000000"}, token=token, expect=400)
check(True, "wrong code rejected")
status, user = call("POST", "/v2/auth/email/verify", body={"code": code}, token=token, expect=200)
check(user["email"] == new_email and user["email_verified"] is True, "email updated and verified")

print(f"\nRESULT: pass={PASS} fail={FAIL}")
sys.exit(1 if FAIL else 0)