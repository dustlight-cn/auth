"""End-to-end smoke test for the v2 server (organizations + OAuth 2.1 + OIDC).

    python3 tests/smoke.py [base_url]
"""
import base64
import hashlib
import http.cookiejar
import json
import os
import sys
import time
import urllib.error
import urllib.parse
import os
import urllib.request

BASE = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8090"
PASS = 0
FAIL = 0


def call(method, path, params=None, body=None, token=None, basic=None, headers=None, expect=None):
    url = BASE + path + ("?" + urllib.parse.urlencode(params, doseq=True) if params else "")
    data, hdrs = None, dict(headers or {})
    if body is not None:
        data = json.dumps(body).encode()
        hdrs["Content-Type"] = "application/json"
    elif params is not None and method in ("POST", "PUT") and "form" in (headers or {}).get("X-Mode", ""):
        pass
    if token:
        hdrs["Authorization"] = "Bearer " + token
    if basic:
        hdrs["Authorization"] = "Basic " + base64.b64encode(basic.encode()).decode()
    req = urllib.request.Request(url, data=data, headers=hdrs, method=method)
    try:
        with urllib.request.urlopen(req) as resp:
            status, payload, rh = resp.status, resp.read(), dict(resp.headers)
    except urllib.error.HTTPError as e:
        status, payload, rh = e.code, e.read(), dict(e.headers)
    if expect is not None and status != expect:
        raise AssertionError("%s %s expected %s got %s: %s" % (method, path, expect, status, payload[:300]))
    return status, payload, rh


def form(path, fields, basic=None, token=None, expect=200):
    url = BASE + path
    data = urllib.parse.urlencode(fields).encode()
    hdrs = {"Content-Type": "application/x-www-form-urlencoded"}
    if basic:
        hdrs["Authorization"] = "Basic " + base64.b64encode(basic.encode()).decode()
    if token:
        hdrs["Authorization"] = "Bearer " + token
    req = urllib.request.Request(url, data=data, headers=hdrs, method="POST")
    try:
        with urllib.request.urlopen(req) as resp:
            status, payload = resp.status, resp.read()
    except urllib.error.HTTPError as e:
        status, payload = e.code, e.read()
    if status != expect:
        raise AssertionError("POST %s expected %s got %s: %s" % (path, expect, status, payload[:300]))
    return json.loads(payload) if payload else None


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def jget(path, token=None, params=None, expect=200):
    status, payload, _ = call("GET", path, params=params, token=token, expect=expect)
    return json.loads(payload) if payload else None


def check(cond, message):
    global PASS, FAIL
    if cond:
        PASS += 1
        print("  ok   " + message)
    else:
        FAIL += 1
        print("  FAIL " + message)


def main():
    suffix = int(time.time()) % 1000000
    username = "v2user%06d" % suffix
    group_slug = "team-%d" % suffix

    print("== auth ==")
    status, payload, _ = call("POST", "/v2/auth/register", body={
        "username": username, "password": "Tq7#vLm2pR", "email": username + "@example.com",
    }, expect=200)
    user = json.loads(payload)["user"]
    check(user["username"] == username, "register creates the user")
    check(user["uid"].isdigit(), "uid is a string")

    login = json.loads(call("POST", "/v2/auth/login", body={"login": os.environ.get("ROOT_USER", "root"), "password": os.environ.get("ROOT_PASSWORD", "123456")}, expect=200)[1])
    token = login["access_token"]
    check(login["user"]["is_platform_admin"] is True, "root is platform admin")
    check("refresh_token" in login, "login issues a refresh token")

    me = jget("/v2/me", token=token)
    check(me["username"] == "root", "GET /v2/me")
    check(isinstance(me["groups"], list), "me returns group memberships")

    print("== groups ==")
    group = json.loads(call("POST", "/v2/groups", body={
        "slug": group_slug, "name": "Team " + group_slug, "description": "smoke test",
    }, token=token, expect=200)[1])
    gid = int(group["gid"])
    check(group["role"] == "owner", "creator becomes group owner")
    check(group["slug"] == group_slug, "group slug")

    groups = jget("/v2/groups", token=token)["items"]
    check(any(g["gid"] == str(gid) for g in groups), "group listed")

    member = json.loads(call("GET", "/v2/groups/%d/members" % gid, token=token, expect=200)[1])
    check(len(member) == 1 and member[0]["role"] == "owner", "owner is a member")

    # add the freshly registered user as a member
    uid = int(user["uid"])
    call("PUT", "/v2/groups/%d/members/%d" % (gid, uid), body={"role": "member"}, token=token, expect=200)
    members = json.loads(call("GET", "/v2/groups/%d/members" % gid, token=token, expect=200)[1])
    check(any(m["username"] == username for m in members), "member added")

    user_login = json.loads(call("POST", "/v2/auth/login", body={"login": username, "password": "Tq7#vLm2pR"}, expect=200)[1])
    user_token = user_login["access_token"]
    check(any(g["slug"] == group_slug for g in user_login["user"]["groups"]), "member sees the group on login")
    jget("/v2/groups/%d" % gid, token=user_token)
    check(True, "member can read the group")
    call("DELETE", "/v2/groups/%d" % gid, token=user_token, expect=403)
    check(True, "member cannot delete the group")

    print("== apps ==")
    redirect_uri = "http://localhost:9999/cb"
    created = json.loads(call("POST", "/v2/groups/%d/apps" % gid, body={
        "name": "smoke-app",
        "description": "smoke test app",
        "redirect_uris": [redirect_uri],
        "scopes": ["openid", "profile", "email"],
        "grant_types": ["authorization_code", "refresh_token"],
    }, token=token, expect=200)[1])
    client_id = created["client_id"]
    client_secret = created["client_secret"]
    aid = int(created["aid"])
    check(len(client_secret) == 40, "client secret returned once on creation")
    check(created["owner"]["type"] == "group" and created["owner"]["id"] == str(gid), "app owned by the group")
    check(created["has_secret"] is True, "has_secret flag")

    apps = jget("/v2/apps", token=token)["items"]
    check(any(a["aid"] == str(aid) for a in apps), "app listed for the owner")
    jget("/v2/apps/%d" % aid, token=user_token)
    check(True, "group member can read the app")

    rotated = json.loads(call("PUT", "/v2/apps/%d/secret" % aid, token=token, expect=200)[1])
    check(rotated["client_secret"] != client_secret, "secret rotation")
    client_secret = rotated["client_secret"]

    print("== oauth (authorization code + PKCE) ==")
    verifier = base64.urlsafe_b64encode(os.urandom(32)).decode().rstrip("=")
    challenge = base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest()).decode().rstrip("=")
    cookies = http.cookiejar.CookieJar()
    opener = urllib.request.build_opener(
        urllib.request.HTTPCookieProcessor(cookies), NoRedirect()
    )

    def oauth_get(query, bearer):
        """Returns (payload or None, location) - a 302 means the scopes were already granted."""
        url = BASE + "/oauth/authorize?" + urllib.parse.urlencode(query)
        req = urllib.request.Request(url, headers={"Authorization": "Bearer " + bearer})
        try:
            with opener.open(req) as resp:
                body = resp.read()
                return (json.loads(body) if body else None), resp.headers.get("Location")
        except urllib.error.HTTPError as error:
            body = error.read()
            return (json.loads(body) if body else None), error.headers.get("Location")

    authorize, location = oauth_get({
        "client_id": client_id, "response_type": "code", "redirect_uri": redirect_uri,
        "scope": "openid profile email", "state": "xyz",
        "code_challenge": challenge, "code_challenge_method": "S256",
    }, user_token)
    if location and "code=" in location:
        # the scopes were granted in an earlier run, so the server answered with a redirect
        check(True, "authorization auto-approved")
        redirect = location
    else:
        check(authorize["consent_required"] is True, "first authorization needs consent")
        check(authorize["app"]["client_id"] == client_id, "consent screen shows the app")
        approve_body = json.dumps({"approved": True}).encode()
        req = urllib.request.Request(BASE + "/oauth/authorize", data=approve_body, method="POST")
        req.add_header("Content-Type", "application/json")
        req.add_header("Authorization", "Bearer " + user_token)
        with opener.open(req) as resp:
            approved = json.loads(resp.read())
        check(approved["approved"] is True, "consent approved")
        redirect = approved["redirect"]
    code = urllib.parse.parse_qs(urllib.parse.urlparse(redirect).query)["code"][0]
    check("state=xyz" in redirect, "state echoed back")

    tokens = form("/oauth/token", {
        "grant_type": "authorization_code", "code": code,
        "redirect_uri": redirect_uri, "code_verifier": verifier,
    }, basic="%s:%s" % (client_id, client_secret))
    access = tokens["access_token"]
    check(bool(access) and tokens["token_type"] == "Bearer", "authorization code exchanged")
    check("refresh_token" in tokens, "refresh token issued")
    check("id_token" in tokens, "id_token issued for openid scope")

    claims = json.loads(base64.urlsafe_b64decode(tokens["id_token"].split(".")[1] + "=="))
    check(claims["sub"] == username, "id_token sub is the username (matches userinfo)")
    check(claims["aud"] == client_id, "id_token aud is the client id")

    info = jget("/userinfo", token=access)
    # v1 returned the username here while the id_token carried the numeric id; Rancher maps its
    # principals from the userinfo subject, so keep that behaviour.
    check(info["sub"] == username, "userinfo sub is the username (v1 compatible)")
    check(info.get("email") == username + "@example.com", "userinfo email from scope")

    intro = form("/oauth/introspect", {"token": access}, basic="%s:%s" % (client_id, client_secret))
    check(intro["active"] is True and intro["client_id"] == client_id, "introspection")

    grants = jget("/v2/me/grants", token=user_token)
    check(any(g["client_id"] == client_id for g in grants), "grant recorded for the user")

    second, second_location = oauth_get({
        "client_id": client_id, "response_type": "code", "redirect_uri": redirect_uri,
        "scope": "openid profile", "state": "s2",
        "code_challenge": challenge, "code_challenge_method": "S256",
    }, user_token)
    check(bool(second_location) and "code=" in second_location, "second authorization auto-approved")

    # PKCE must be enforced on codes that were issued with a challenge
    _, pkce_location = oauth_get({
        "client_id": client_id, "response_type": "code", "redirect_uri": redirect_uri,
        "scope": "openid profile", "code_challenge": challenge, "code_challenge_method": "S256",
    }, user_token)
    pkce_code = urllib.parse.parse_qs(urllib.parse.urlparse(pkce_location).query)["code"][0]
    form("/oauth/token", {
        "grant_type": "authorization_code", "code": pkce_code,
        "redirect_uri": redirect_uri, "code_verifier": "wrong",
    }, basic="%s:%s" % (client_id, client_secret), expect=400)
    check(True, "wrong PKCE verifier rejected")

    refreshed = form("/oauth/token", {
        "grant_type": "refresh_token", "refresh_token": tokens["refresh_token"],
    }, basic="%s:%s" % (client_id, client_secret))
    check(refreshed["access_token"] != access, "refresh rotates the access token")

    # within the 60s grace window a concurrently refreshing tab gets the same token pair back
    replay = form("/oauth/token", {"grant_type": "refresh_token", "refresh_token": tokens["refresh_token"]},
                  basic="%s:%s" % (client_id, client_secret), expect=200)
    check(replay["access_token"] == refreshed["access_token"],
          "replaying the old refresh token returns the same access token")

    # client credentials must be rejected for this client (grant type not enabled)
    call("POST", "/oauth/token", params={"grant_type": "client_credentials"}, basic="%s:%s" % (client_id, client_secret), expect=400)
    check(True, "client_credentials rejected when not enabled")

    print("== revoke ==")
    form("/oauth/revoke", {"token": refreshed["access_token"]}, basic="%s:%s" % (client_id, client_secret))
    after = form("/oauth/introspect", {"token": refreshed["access_token"]},
                 basic="%s:%s" % (client_id, client_secret))
    check(after["active"] is False, "revoked token is inactive")

    grants = jget("/v2/me/grants", token=user_token)
    grant_id = next(g["id"] for g in grants if g["client_id"] == client_id)
    # get a fresh pair before revoking consent, so the effect can be observed
    _, consent_location = oauth_get({
        "client_id": client_id, "response_type": "code", "redirect_uri": redirect_uri,
        "scope": "openid profile", "code_challenge": challenge, "code_challenge_method": "S256",
    }, user_token)
    consent_code = urllib.parse.parse_qs(urllib.parse.urlparse(consent_location).query)["code"][0]
    fresh = form("/oauth/token", {
        "grant_type": "authorization_code", "code": consent_code,
        "redirect_uri": redirect_uri, "code_verifier": verifier,
    }, basic="%s:%s" % (client_id, client_secret))
    call("DELETE", "/v2/me/grants/%s" % grant_id, token=user_token, expect=200)
    grants = jget("/v2/me/grants", token=user_token)
    check(not any(g["client_id"] == client_id for g in grants), "grant revoked")
    form("/oauth/token", {"grant_type": "refresh_token", "refresh_token": fresh["refresh_token"]},
         basic="%s:%s" % (client_id, client_secret), expect=400)
    check(True, "consent revocation stops the refresh token")
    call("GET", "/userinfo", token=fresh["access_token"], expect=401)
    check(True, "consent revocation ends the client session")

    # cleanup the application created by this run
    call("DELETE", "/v2/apps/%d" % aid, token=token)

    print("\nRESULT: pass=%d fail=%d" % (PASS, FAIL))
    return 1 if FAIL else 0


if __name__ == "__main__":
    sys.exit(main())