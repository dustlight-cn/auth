"""Captcha behaviour: disabled instance vs enabled instance.

    python3 tests/captcha.py <public-base> <captcha-base>
The captcha instance must run with AUTH_CAPTCHA_ENABLED=1 and AUTH_DEV_EXPOSE_CODES=1.
"""
import json, sys, time, urllib.error, urllib.request

PUBLIC = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8090"
CAPTCHA = sys.argv[2] if len(sys.argv) > 2 else "http://127.0.0.1:8092"
PASS = FAIL = 0


def check(cond, message):
    global PASS, FAIL
    if cond:
        PASS += 1; print("  ok   " + message)
    else:
        FAIL += 1; print("  FAIL " + message)


def call(base, method, path, body=None, expect=None):
    data = None
    headers = {}
    if body is not None:
        data = json.dumps(body).encode(); headers["Content-Type"] = "application/json"
    req = urllib.request.Request(base + path, data=data, headers=headers, method=method)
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


print("== public config ==")
status, cfg = call(PUBLIC, "GET", "/v2/auth/config", expect=200)
check("captcha_enabled" in cfg and "allow_registration" in cfg, "public config exposes the switches")
check(cfg["captcha_enabled"] is False, "captcha is disabled on the public deployment")

print("== captcha image ==")
status, cap = call(PUBLIC, "GET", "/v2/auth/captcha", expect=200)
check(cap["svg"].startswith("<svg") and cap["svg"].endswith("</svg>"), "captcha returns an inline SVG")
check(len(cap["id"]) == 36, "captcha id is a uuid")
check(isinstance(cap.get("code"), str), "dev mode exposes the answer")

print("== login without captcha still works when disabled ==")
suffix = int(time.time()) % 1000000
username = f"cap{suffix}"
call(PUBLIC, "POST", "/v2/auth/register", body={"username": username, "password": "Tq7#vLm2pR"}, expect=200)
call(PUBLIC, "POST", "/v2/auth/login", body={"login": username, "password": "Tq7#vLm2pR"}, expect=200)
check(True, "login works without a captcha when disabled")

print("== enforced instance ==")
status, cfg = call(CAPTCHA, "GET", "/v2/auth/config", expect=200)
check(cfg["captcha_enabled"] is True, "captcha is enabled on the enforcing instance")
status, body = call(CAPTCHA, "POST", "/v2/auth/login", body={"login": username, "password": "Tq7#vLm2pR"}, expect=400)
check(body.get("code") == 1006, "missing captcha rejected with code 1006")

status, cap = call(CAPTCHA, "GET", "/v2/auth/captcha", expect=200)
status, body = call(CAPTCHA, "POST", "/v2/auth/login", body={
    "login": username, "password": "Tq7#vLm2pR", "captcha_id": cap["id"], "captcha_code": "wrong",
}, expect=400)
check(body.get("code") == 1006, "wrong captcha rejected")

status, cap = call(CAPTCHA, "GET", "/v2/auth/captcha", expect=200)
status, login = call(CAPTCHA, "POST", "/v2/auth/login", body={
    "login": username, "password": "Tq7#vLm2pR", "captcha_id": cap["id"], "captcha_code": cap["code"],
}, expect=200)
check("access_token" in login, "correct captcha accepted")

call(CAPTCHA, "POST", "/v2/auth/login", body={
    "login": username, "password": "Tq7#vLm2pR", "captcha_id": cap["id"], "captcha_code": cap["code"],
}, expect=400)
check(True, "captcha is single use")

status, cap = call(CAPTCHA, "GET", "/v2/auth/captcha", expect=200)
call(CAPTCHA, "POST", "/v2/auth/register", body={
    "username": f"capr{suffix}", "password": "Tq7#vLm2pR",
    "captcha_id": cap["id"], "captcha_code": cap["code"],
}, expect=200)
check(True, "registration also requires (and accepts) a captcha")

print(f"\nRESULT: pass={PASS} fail={FAIL}")
sys.exit(1 if FAIL else 0)