"""Avatar/logo uploads and platform admin endpoints.

    python3 tests/admin_files.py [base_url]
"""
import base64, json, struct, sys, time, urllib.error, urllib.parse, urllib.request, zlib

BASE = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8090"
PASS = FAIL = 0


def png_bytes(size=8):
    def chunk(tag, data):
        body = tag + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)
    raw = b"".join(b"\x00" + b"\xff\x00\x00" * size for _ in range(size))
    return (b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw))
            + chunk(b"IEND", b""))


def check(cond, message):
    global PASS, FAIL
    if cond:
        PASS += 1; print("  ok   " + message)
    else:
        FAIL += 1; print("  FAIL " + message)


def call(method, path, body=None, token=None, raw=None, content_type=None, expect=None):
    url = BASE + path
    headers = {}
    data = None
    if raw is not None:
        data = raw
        if content_type:
            headers["Content-Type"] = content_type
    elif body is not None:
        data = json.dumps(body).encode(); headers["Content-Type"] = "application/json"
    if token:
        headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(url, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req) as r:
            status, payload, ctype = r.status, r.read(), r.headers.get("Content-Type")
    except urllib.error.HTTPError as e:
        status, payload, ctype = e.code, e.read(), e.headers.get("Content-Type")
    if expect is not None and status != expect:
        raise AssertionError(f"{method} {path} expected {expect} got {status}: {payload[:200]}")
    try:
        parsed = json.loads(payload) if payload and (ctype or "").startswith("application/json") else None
    except Exception:
        parsed = None
    return status, parsed, payload, ctype


root = json.loads(call("POST", "/v2/auth/login", body={"login": "root", "password": "123456"}, expect=200)[2])
root_token = root["access_token"]
root_uid = root["user"]["uid"]

print("== avatar ==")
# use a throwaway account: touching uid 0 would delete the real root avatar from the shared bucket
avatar_name = f"avatar{int(time.time()) % 1000000}"
call("POST", "/v2/auth/register", body={"username": avatar_name, "password": "Tq7#vLm2pR"}, expect=200)
avatar_login = json.loads(call("POST", "/v2/auth/login", body={"login": avatar_name, "password": "Tq7#vLm2pR"}, expect=200)[2])
avatar_token = avatar_login["access_token"]
avatar_uid = avatar_login["user"]["uid"]
img = png_bytes()
status, data, _, _ = call("PUT", f"/v2/users/{avatar_uid}/avatar", raw=img, content_type="image/png", token=avatar_token, expect=200)
check(data and data.get("avatar") == f"/v2/users/{avatar_uid}/avatar", "avatar uploaded")
status, _, payload, ctype = call("GET", f"/v2/users/{avatar_uid}/avatar", expect=200)
check(payload == img and ctype == "image/png", "avatar served back byte for byte")
status, _, _, _ = call("PUT", f"/v2/users/{avatar_uid}/avatar", raw=b"not an image", content_type="image/png", token=avatar_token, expect=400)
check(True, "non image body rejected")
status, _, _, _ = call("DELETE", f"/v2/users/{avatar_uid}/avatar", token=avatar_token, expect=200)
check(True, "avatar removed")
call("GET", f"/v2/users/{avatar_uid}/avatar", expect=404)
check(True, "removed avatar returns 404")

print("== admin users ==")
suffix = int(time.time()) % 1000000
username = f"adm{ suffix }"
call("POST", "/v2/auth/register", body={"username": username, "password": "Tq7#vLm2pR", "email": f"{username}@example.com"}, expect=200)
user_login = json.loads(call("POST", "/v2/auth/login", body={"login": username, "password": "Tq7#vLm2pR"}, expect=200)[2])
user_token = user_login["access_token"]
uid = user_login["user"]["uid"]

status, data, _, _ = call("GET", "/v2/admin/users?q=" + urllib.parse.quote(username), token=root_token, expect=200)
check(any(u["uid"] == uid for u in data["items"]), "admin can list users")
listed = next(u for u in data["items"] if u["uid"] == uid)
check(listed["is_platform_admin"] is False, "regular users are not flagged as platform admins")
call("GET", "/v2/admin/users", token=user_token, expect=403)
check(True, "normal user cannot list users")

call("PATCH", f"/v2/admin/users/{uid}", body={"status": "disabled"}, token=root_token, expect=200)
call("POST", "/v2/auth/login", body={"login": username, "password": "Tq7#vLm2pR"}, expect=401)
check(True, "disabled user cannot log in")
call("PATCH", f"/v2/admin/users/{uid}", body={"status": "active"}, token=root_token, expect=200)
call("POST", "/v2/auth/login", body={"login": username, "password": "Tq7#vLm2pR"}, expect=200)
check(True, "re-enabled user can log in again")
call("PATCH", f"/v2/admin/users/{root_uid}", body={"status": "disabled"}, token=root_token, expect=400)
check(True, "admin cannot disable themselves")

print("== delete user ==")
call("DELETE", f"/v2/admin/users/{uid}", token=root_token, expect=200)
check(True, "admin can delete a user")
call("POST", "/v2/auth/login", body={"login": username, "password": "Tq7#vLm2pR"}, expect=401)
check(True, "deleted user can no longer sign in")
call("DELETE", f"/v2/admin/users/{uid}", token=root_token, expect=404)
check(True, "deleting again returns 404")
call("DELETE", f"/v2/admin/users/{root_uid}", token=root_token, expect=400)
check(True, "admin cannot delete themselves")

print("== app logo ==")
group = json.loads(call("POST", "/v2/groups", body={"slug": f"logo-{suffix}", "name": "Logo Team"}, token=root_token, expect=200)[2])
gid = group["gid"]
app = json.loads(call("POST", f"/v2/groups/{gid}/apps", body={
    "name": "logo-app", "redirect_uris": ["http://localhost:9999/cb"], "scopes": ["openid"], "grant_types": ["authorization_code"],
}, token=root_token, expect=200)[2])
aid = app["aid"]
call("PUT", f"/v2/apps/{aid}/logo", raw=png_bytes(4), content_type="image/png", token=root_token, expect=200)
status, _, payload, ctype = call("GET", f"/v2/apps/{aid}/logo", expect=200)
check(ctype == "image/png" and len(payload) > 50, "app logo served")
# a user that exists but is not a member of the owning group still must be refused
other = f"other{suffix}"
call("POST", "/v2/auth/register", body={"username": other, "password": "Tq7#vLm2pR"}, expect=200)
_, other_login, _, _ = call("POST", "/v2/auth/login", body={"login": other, "password": "Tq7#vLm2pR"}, expect=200)
call("PUT", f"/v2/apps/{aid}/logo", raw=png_bytes(4), content_type="image/png", token=other_login["access_token"], expect=403)
check(True, "non member cannot change the logo")
call("PUT", f"/v2/users/{root_uid}/avatar", raw=png_bytes(4), content_type="image/png", token=user_token, expect=401)
check(True, "deleted user's token is rejected with 401")

print("== group logo ==")
call("PUT", f"/v2/groups/{gid}/logo", raw=png_bytes(4), content_type="image/png", token=root_token, expect=200)
status, _, payload, ctype = call("GET", f"/v2/groups/{gid}/logo", expect=200)
check(ctype == "image/png" and len(payload) > 50, "group logo served")
call("PUT", f"/v2/groups/{gid}/logo", raw=png_bytes(4), content_type="image/png", token=other_login["access_token"], expect=403)
check(True, "non member cannot change the group logo")
group_detail = json.loads(call("GET", f"/v2/groups/{gid}", token=root_token, expect=200)[2])
check(group_detail.get("logo") == f"/v2/groups/{gid}/logo", "group payload exposes the logo url")
call("DELETE", f"/v2/groups/{gid}/logo", token=root_token, expect=200)
call("GET", f"/v2/groups/{gid}/logo", expect=404)
check(True, "logo removed")

print("== app settings ==")
call("PATCH", f"/v2/apps/{aid}", body={
    "is_public": True, "access_token_ttl": 1200, "refresh_token_ttl": 86400, "grant_types": ["authorization_code", "refresh_token"],
}, token=root_token, expect=200)
updated = json.loads(call("GET", f"/v2/apps/{aid}", token=root_token, expect=200)[2])
check(updated["is_public"] is True, "is_public is saved")
check(updated["access_token_ttl"] == 1200 and updated["refresh_token_ttl"] == 86400, "token TTLs are saved")
call("PATCH", f"/v2/apps/{aid}", body={"access_token_ttl": 10}, token=root_token, expect=400)
check(True, "out of range TTL is rejected")

print("== audit ==")
status, data, _, _ = call("GET", "/v2/admin/audit-logs?limit=100", token=root_token, expect=200)
actions = [e["action"] for e in data["items"]]
check(any(a == "user.disabled" for a in actions), "ban is audited")
check(any(a == "user.login" for a in actions), "login is audited")
check(all("at" in e for e in data["items"]), "entries carry a timestamp")

print(f"\nRESULT: pass={PASS} fail={FAIL}")
sys.exit(1 if FAIL else 0)