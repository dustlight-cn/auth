"""Session lifecycle: refresh rotation, logout revocation and session listing.

    python3 tests/sessions.py <base> [console_client_id]
"""
import json
import sys
import time
import urllib.error
import urllib.request

BASE = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8090"
CLIENT_ID = sys.argv[2] if len(sys.argv) > 2 else None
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


def items_of(payload):
    if isinstance(payload, list):
        return payload
    if isinstance(payload, dict):
        return payload.get("items") or payload.get("sessions") or []
    return []


def json_of(body):
    try:
        return json.loads(body)
    except Exception:
        return {}


def main():
    stamp = str(int(time.time()))[-7:]
    user = "sess" + stamp
    password = "Tq7#vLm2pR"
    status, _ = call("POST", "/v2/auth/register", {"username": user, "password": password})
    check(status == 200, "register")

    status, body = call("POST", "/v2/auth/login", {"login": user, "password": password})
    first = json_of(body)
    check(status == 200 and "access_token" in first, "login returns tokens")

    print("== sessions ==")
    status, body = call("GET", "/v2/me/sessions", token=first["access_token"])
    items = items_of(json_of(body)) if status == 200 else []
    check(status == 200 and len(items) >= 1, "session is listed")
    if items:
        check(any(item.get("current") in (True, 1) for item in items), "current session is marked")

    status, body = call("POST", "/v2/auth/login", {"login": user, "password": password})
    second = json_of(body)
    status, body = call("GET", "/v2/me/sessions", token=second["access_token"])
    items2 = items_of(json_of(body))
    check(len(items2) >= 2, "second sign-in adds a session")

    print("== refresh rotation ==")
    refresh = first.get("refresh_token")
    active = first
    if CLIENT_ID and refresh:
        status, body = call("POST", "/oauth/token", {
            "grant_type": "refresh_token", "refresh_token": refresh, "client_id": CLIENT_ID,
        }, form=True)
        rotated = json_of(body)
        check(status == 200 and "access_token" in rotated, "refresh token can be exchanged")
        status, body = call("POST", "/oauth/token", {
            "grant_type": "refresh_token", "refresh_token": refresh, "client_id": CLIENT_ID,
        }, form=True)
        # a second tab can post the same token within the 60s grace window: it gets the same pair
        check(status == 200 and json_of(body).get("access_token") == rotated.get("access_token"),
              f"immediate replay of the old refresh token returns the same tokens ({status})")
        # rotation replaces the session: the previous access token must stop working
        status, _ = call("GET", "/v2/me", token=first["access_token"])
        check(status == 401, f"old access token is rejected after rotation ({status})")
        active = rotated
    else:
        print("  skip no console client id provided")

    print("== logout revokes the session ==")
    status, _ = call("POST", "/v2/auth/logout", token=second["access_token"])
    check(status in (200, 204), "logout succeeds")
    status, _ = call("GET", "/v2/me", token=second["access_token"])
    check(status == 401, f"access token is rejected after logout ({status})")
    if CLIENT_ID and second.get("refresh_token"):
        status, _ = call("POST", "/oauth/token", {
            "grant_type": "refresh_token", "refresh_token": second["refresh_token"],
            "client_id": CLIENT_ID,
        }, form=True)
        check(status >= 400, f"refresh token of a revoked session is refused ({status})")

    print("== revoke by id ==")
    status, body = call("GET", "/v2/me/sessions", token=active["access_token"])
    items3 = items_of(json_of(body))
    check(len(items3) == 1, f"logout removed only its own session (left {len(items3)})")
    if items3:
        sid = items3[0].get("sid") or items3[0].get("id")
        status, _ = call("DELETE", f"/v2/me/sessions/{sid}", token=active["access_token"])
        check(status in (200, 204), "session can be revoked by id")
        status, _ = call("GET", "/v2/me", token=active["access_token"])
        check(status == 401, f"revoked session's token is rejected ({status})")

    print("== password change ==")
    status, body = call("POST", "/v2/auth/login", {"login": user, "password": password})
    a = json_of(body)
    status, body = call("POST", "/v2/auth/login", {"login": user, "password": password})
    b = json_of(body)
    status, _ = call("PUT", "/v2/me/password",
                     {"old_password": password, "new_password": "Nw8$kLp3Qz"},
                     token=a.get("access_token"))
    check(status == 200, f"password can be changed ({status})")
    status, _ = call("GET", "/v2/me", token=a.get("access_token"))
    check(status == 200, "current session keeps working")
    status, _ = call("GET", "/v2/me", token=b.get("access_token"))
    check(status == 401, f"other sessions are signed out ({status})")
    status, _ = call("POST", "/v2/auth/login", {"login": user, "password": "Nw8$kLp3Qz"})
    check(status == 200, "the new password works")

    print(f"\nRESULT: pass={PASS} fail={FAIL}")
    return 0 if FAIL == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
