"""Phone verification and password reset by SMS code (dev mode exposes the code)."""
import json, sys, time, urllib.error, urllib.request

BASE = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8090"
PASS = FAIL = 0


def check(cond, message):
    global PASS, FAIL
    if cond:
        PASS += 1; print("  ok   " + message)
    else:
        FAIL += 1; print("  FAIL " + message)


def call(method, path, body=None, token=None, expect=200):
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(BASE + path, data=data, method=method)
    if data is not None:
        req.add_header("Content-Type", "application/json")
    if token:
        req.add_header("Authorization", "Bearer " + token)
    try:
        with urllib.request.urlopen(req, timeout=20) as response:
            raw = response.read()
            return response.status, json.loads(raw) if raw else None
    except urllib.error.HTTPError as error:
        raw = error.read()
        payload = json.loads(raw) if raw else None
        if error.code != expect:
            raise AssertionError(f"{method} {path} expected {expect} got {error.code}: {raw[:200]}")
        return error.code, payload


def main():
    suffix = str(int(time.time()))
    username = f"phone{suffix}"
    phone = "139" + suffix[-8:]
    _, reg = call("POST", "/v2/auth/register", {"username": username, "password": "Passw0rd!"})
    check(bool(reg), "user registered")
    _, login = call("POST", "/v2/auth/login", {"login": username, "password": "Passw0rd!"})
    token = login["access_token"]

    print("== send code ==")
    _, sent = call("POST", "/v2/auth/phone/code", {"phone": phone}, token=token)
    check(sent.get("sent") is True, "code sent")
    code = sent.get("code")
    check(bool(code) and len(code) == 6, "dev mode exposes a 6 digit code")

    print("== verify ==")
    _, bad = call("POST", "/v2/auth/phone/verify", {"phone": phone, "code": "000000"}, token=token, expect=400)
    check(bad.get("code") == 1005, "wrong code rejected")
    _, verified = call("POST", "/v2/auth/phone/verify", {"phone": phone, "code": code}, token=token)
    check(verified.get("ok") is True, "phone verified")
    _, me = call("GET", "/v2/me", token=token)
    check(me.get("phone") == phone and me.get("phone_verified") is True, "profile shows the verified phone")

    print("== reset password ==")
    _, reset_code = call("POST", "/v2/auth/phone/code", {"phone": phone, "purpose": "reset"}, token=token)
    _, reset = call("POST", "/v2/auth/phone/reset", {"phone": phone, "code": reset_code["code"], "password": "NewPassw0rd!"})
    check(reset.get("ok") is True, "password reset through SMS")
    call("POST", "/v2/auth/login", {"login": username, "password": "NewPassw0rd!"})
    check(True, "login works with the new password")

    print(f"\nRESULT: pass={PASS} fail={FAIL}")
    return 0 if FAIL == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
