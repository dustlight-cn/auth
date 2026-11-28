"""Token revocation and introspection (RFC 7009 / RFC 7662).

    python3 tests/tokens.py <base>
"""
import json
import sys
import time
import urllib.error
import urllib.parse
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


def call(method, path, body=None, token=None, form=False):
    if form:
        data = urllib.parse.urlencode(body or {}).encode()
        headers = {"Content-Type": "application/x-www-form-urlencoded"}
    else:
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


def json_of(body):
    try:
        return json.loads(body)
    except Exception:
        return {}


def main():
    stamp = str(int(time.time()))[-7:]
    user = "tok" + stamp
    password = "Tq7#vLm2pR"
    call("POST", "/v2/auth/register", {"username": user, "password": password})
    status, body = call("POST", "/v2/auth/login", {"login": user, "password": password})
    tokens = json_of(body)
    check(status == 200 and "access_token" in tokens, "login returns tokens")
    access, refresh = tokens.get("access_token"), tokens.get("refresh_token")

    print("== introspection ==")
    status, _ = call("POST", "/oauth/introspect", {"token": access}, form=True)
    check(status == 401, f"introspection requires client authentication ({status})")

    def introspect(token, client="console", secret=""):
        import base64
        cred = base64.b64encode(f"{client}:{secret}".encode()).decode()
        req = urllib.request.Request(
            BASE + "/oauth/introspect",
            data=urllib.parse.urlencode({"token": token}).encode(),
            headers={"Content-Type": "application/x-www-form-urlencoded",
                     "Authorization": "Basic " + cred},
            method="POST")
        try:
            with urllib.request.urlopen(req, timeout=15) as r:
                return r.status, json.loads(r.read())
        except urllib.error.HTTPError as e:
            return e.code, {}

    status, info = introspect(access)
    check(status == 200 and info.get("active") is True, "a live access token is active")
    status, info = introspect("not-a-token")
    check(status == 200 and info.get("active") is False, "an unknown token is inactive")

    print("== revocation ==")
    status, _ = call("POST", "/oauth/revoke", {"token": refresh, "token_type_hint": "refresh_token"}, form=True)
    check(status in (200, 400), f"revoke answers ({status})")
    status, body = call("POST", "/oauth/token", {
        "grant_type": "refresh_token", "refresh_token": refresh, "client_id": "console",
    }, form=True)
    check(status >= 400, f"the revoked refresh token is refused ({status})")

    status, _ = call("POST", "/oauth/revoke", {"token": access}, form=True)
    check(status in (200, 400), f"revoke accepts an access token ({status})")
    status, _ = call("GET", "/v2/me", token=access)
    check(status == 401, f"the revoked access token is refused ({status})")

    status, body = call("POST", "/oauth/revoke", {"token": "unknown"}, form=True)
    check(status in (200, 400), f"revoking an unknown token does not fail hard ({status})")

    print(f"\nRESULT: pass={PASS} fail={FAIL}")
    return 0 if FAIL == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
