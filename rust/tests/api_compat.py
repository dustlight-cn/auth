"""API compatibility suite for the Rust rewrite.

Replays the same requests the Vue front-end (auth-ui) issues through the generated
axios client, plus the remaining endpoints that the basic smoke test does not cover.

    python3 tests/api_compat.py [base_url]
"""
import base64
import json
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

BASE = sys.argv[1] if len(sys.argv) > 1 else "http://auth-rust.agent.svc.cluster.local"
PASS = 0
FAIL = 0
FAILURES = []


def call(method, path, params=None, body=None, token=None, basic=None, headers=None,
         raw=None, expect=None, form=None):
    url = BASE + path
    if params:
        url += ("&" if "?" in url else "?") + urllib.parse.urlencode(params, doseq=True)
    data = None
    hdrs = dict(headers or {})
    if body is not None:
        data = json.dumps(body).encode()
        hdrs["Content-Type"] = "application/json"
    elif form is not None:
        data = urllib.parse.urlencode(form).encode()
        hdrs["Content-Type"] = "application/x-www-form-urlencoded"
    elif raw is not None:
        data = raw
    if token:
        hdrs["Authorization"] = "Bearer " + token
    if basic:
        hdrs["Authorization"] = "Basic " + base64.b64encode(basic.encode()).decode()
    req = urllib.request.Request(url, data=data, headers=hdrs, method=method)
    try:
        with urllib.request.urlopen(req) as resp:
            status, payload, rheaders = resp.status, resp.read(), dict(resp.headers)
    except urllib.error.HTTPError as e:
        status, payload, rheaders = e.code, e.read(), dict(e.headers)
    if expect is not None and status != expect:
        fail(method, path, "expected %s got %s: %s" % (expect, status, payload[:200]))
        return None
    return status, payload, rheaders


def ok(label):
    global PASS
    PASS += 1


def fail(method, path, message):
    global FAIL
    FAIL += 1
    FAILURES.append("%s %s: %s" % (method, path, message))
    print("  FAIL %-6s %-52s %s" % (method, path, message))


def check(condition, method, path, message):
    if condition:
        ok(message)
    else:
        fail(method, path, message)


def jget(method, path, **kw):
    result = call(method, path, **kw)
    if result is None:
        return None
    return json.loads(result[1]) if result[1] else None


# --------------------------------------------------------------------------- setup
def main():
    print("== token / session ==")
    token = jget("POST", "/v1/oauth/token", params={"grant_type": "client_credentials"}, basic="default:",
                 expect=200)["access_token"]
    check(bool(token), "POST", "/v1/oauth/token", "client_credentials")

    username = "ui%06d" % (int(time.time()) % 1000000)
    user = jget("POST", "/v1/users", params={"username": username, "password": "123456",
                                            "email": username + "@example.com"}, token=token, expect=200)
    uid = int(user["uid"])
    ok("create user")

    login = jget("POST", "/v1/token", params={"username": username, "password": "123456",
                                             "g-recaptcha-response": "x"}, expect=200)
    utoken = login["access_token"]
    check(login["token_type"] == "bearer" and login["expires_in"] > 0, "POST", "/v1/token",
          "login token shape")

    # the UI stores {access_token, expires_in, token_type, scope}
    check({"access_token", "expires_in", "token_type"} <= set(login), "POST", "/v1/token",
          "login payload fields")

    print("== users ==")
    me = jget("GET", "/v1/user", token=utoken, expect=200)
    check(me["username"] == username and me["uid"] == str(uid), "GET", "/v1/user", "current user")
    check("ROLE_User" in me["authorities"], "GET", "/v1/user", "authorities include role grants")
    check(me["roles"][0]["roleName"] == "User", "GET", "/v1/user", "role list")

    check(jget("GET", "/v1/username/%s" % username, token=token, expect=200) is True,
          "GET", "/v1/username/{u}", "username exists")
    check(jget("GET", "/v1/email/%s@example.com" % username, token=token, expect=200) is True,
          "GET", "/v1/email/{e}", "email exists")
    check(jget("GET", "/v1/phone/%2B8613800138000", token=token, expect=200) is False,
          "GET", "/v1/phone/{p}", "phone not registered")

    page = jget("GET", "/v1/users", params={"limit": 5, "offset": 0}, token=token, expect=200)
    check("count" in page and "data" in page, "GET", "/v1/users", "pagination envelope")
    found = jget("GET", "/v1/users", params={"q": username}, token=token, expect=200)
    check(any(u["username"] == username for u in found["data"]), "GET", "/v1/users?q=", "search")
    jget("GET", "/v1/users", params={"uid": uid}, token=token, expect=200)
    ok("list by uid")

    jget("GET", "/v1/users/%d" % uid, token=token, expect=200)
    ok("get user")
    jget("PUT", "/v1/users/%d/nickname" % uid, params={"nickname": "UI Tester"}, token=utoken, expect=200)
    ok("update nickname (self)")
    jget("PUT", "/v1/users/%d/gender" % uid, params={"gender": 2}, token=utoken, expect=200)
    ok("update gender (self)")
    check(jget("GET", "/v1/user", token=utoken)["gender"] == 2, "PUT", "/v1/users/{uid}/gender", "gender persisted")

    jget("PUT", "/v1/users/%d/password" % uid, params={"password": "abc123456"}, token=token, expect=200)
    ok("admin set password")
    relogin = jget("POST", "/v1/token", params={"username": username, "password": "abc123456",
                                              "g-recaptcha-response": "x"}, expect=200)
    check(bool(relogin), "POST", "/v1/token", "login with new password")
    utoken = relogin["access_token"]

    jget("PUT", "/v1/user/password", params={"oldPassword": "abc123456", "newPassword": "abc123456"},
         token=utoken, expect=400)
    ok("reject same password")

    jget("PUT", "/v1/users/%d/unlock-at" % uid, params={"unlockAt": "0"}, token=token, expect=200)
    ok("set unlock-at")
    jget("PUT", "/v1/users/%d/expired-at" % uid, params={"expiredAt": ""}, token=token, expect=200)
    ok("clear expired-at")

    # avatar round-trip (binary upload + download, same as the UI avatar picker)
    png = bytes.fromhex(
        "89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c489"
        "0000000d4944415478da63fcffff3f0300050001a5f645400000000049454e44ae426082")
    jget("PUT", "/v1/users/%d/avatar" % uid, raw=png, token=utoken,
         headers={"Content-Type": "image/png"}, expect=200)
    ok("upload avatar")
    result = call("GET", "/v1/users/%d/avatar" % uid, expect=200)
    check(result is not None and result[1] == png, "GET", "/v1/users/{uid}/avatar", "download avatar bytes")

    print("== clients ==")
    cname = "ui-app-%d" % (int(time.time()) % 100000)
    client = jget("POST", "/v1/clients", params={
        "uid": uid, "name": cname, "description": "ui test", "redirectUri": "http://localhost:9999/cb",
        "scopes": [0, 1], "grantTypes": [0, 1], "accessTokenValidity": 7200,
        "refreshTokenValidity": 86400, "additionalInformation": '{"k":"v"}', "status": 0,
    }, token=token, expect=200)
    cid = client["cid"]
    check(client["extra"] == {"k": "v"}, "POST", "/v1/clients", "additional information")
    check(client["logo"].endswith("/v1/clients/%s/logo" % cid), "POST", "/v1/clients", "logo url")
    check("secret" not in client, "POST", "/v1/clients", "secret hidden (matches @JsonIgnore)")

    jget("GET", "/v1/clients", params={"limit": 5}, token=token, expect=200)
    ok("list clients")
    jget("GET", "/v1/clients", params={"q": cname}, token=token, expect=200)
    ok("search clients")
    jget("GET", "/v1/clients/%s" % cid, token=token, expect=200)
    ok("get client")

    for field, value in (("name", cname), ("description", "updated"), ("redirect", "http://localhost:9999/cb2"),
                         ("status", "0"), ("access-token-validity", "3600"), ("refresh-token-validity", "7200")):
        jget("PUT", "/v1/clients/%s/%s" % (cid, field), params={{"name": "name", "description": "description",
                                                                  "redirect": "redirectUri", "status": "status",
                                                                  "access-token-validity": "accessTokenValidity",
                                                                  "refresh-token-validity": "refreshTokenValidity"}[field]: value},
             token=token, expect=200)
        ok("update client %s" % field)

    members = jget("PUT", "/v1/clients/%s/members" % cid, params={"uids": [uid]}, token=token, expect=200)
    ok("add member")
    check(uid in [int(m) for m in jget("GET", "/v1/clients/%s" % cid, token=token)["members"]],
          "PUT", "/v1/clients/{cid}/members", "member listed")
    jget("DELETE", "/v1/clients/%s/members" % cid, params={"uids": [uid]}, token=token, expect=200)
    ok("remove member")

    png2 = png + b"\x00"
    jget("PUT", "/v1/clients/%s/logo" % cid, raw=png2, token=token,
         headers={"Content-Type": "image/png"}, expect=200)
    ok("upload logo")
    result = call("GET", "/v1/clients/%s/logo" % cid, expect=200)
    check(result is not None and result[1] == png2, "GET", "/v1/clients/{cid}/logo", "download logo bytes")

    scopes = jget("GET", "/v1/clients/%s/scopes" % cid, token=token, expect=200)
    check(len(scopes) == 2, "GET", "/v1/clients/{cid}/scopes", "scopes bound")
    jget("PUT", "/v1/clients/%s/scopes" % cid, params={"sid": [0]}, token=token, expect=200)
    ok("add scope")
    jget("DELETE", "/v1/clients/%s/scopes" % cid, params={"sid": [1]}, token=token, expect=200)
    ok("remove scope")
    types = jget("GET", "/v1/clients/%s/types" % cid, token=token, expect=200)
    check(len(types) >= 1, "GET", "/v1/clients/{cid}/types", "grant types bound")
    jget("PUT", "/v1/clients/%s/types" % cid, params={"tid": [2]}, token=token, expect=200)
    ok("add grant type")
    jget("DELETE", "/v1/clients/%s/types" % cid, params={"tid": [2]}, token=token, expect=200)
    ok("remove grant type")
    auths = jget("GET", "/v1/clients/%s/authorities" % cid, token=token, expect=200)
    check(isinstance(auths, list), "GET", "/v1/clients/{cid}/authorities", "client authorities")
    jget("PUT", "/v1/clients/%s/authorities" % cid, params={"authorityId": [500]}, token=token, expect=200)
    ok("grant client authority")
    jget("DELETE", "/v1/clients/%s/authorities" % cid, params={"authorityId": [500]}, token=token, expect=200)
    ok("revoke client authority")
    secret = jget("PUT", "/v1/clients/%s/secret" % cid, token=token, expect=200)
    check(isinstance(secret, str) and len(secret) == 40, "PUT", "/v1/clients/{cid}/secret", "rotate secret")

    print("== user-client mirror endpoints ==")
    jget("GET", "/v1/users/%d/clients" % uid, params={"limit": 5}, token=token, expect=200)
    ok("list user clients")
    jget("GET", "/v1/users/%d/clients/%s" % (uid, cid), token=token, expect=200)
    ok("get user client")
    call("GET", "/v1/users/%d/clients/%s/logo" % (uid, cid), expect=200)
    ok("get user client logo (public)")
    jget("PUT", "/v1/users/%d/clients/%s/name" % (uid, cid), params={"name": cname}, token=token, expect=200)
    ok("user client update name")
    jget("PUT", "/v1/users/%d/clients/%s/description" % (uid, cid), params={"description": "d2"},
         token=token, expect=200)
    ok("user client update description")
    jget("PUT", "/v1/users/%d/clients/%s/redirect" % (uid, cid), params={"redirectUri": "http://localhost:9999/cb4"},
         token=token, expect=200)
    ok("user client update redirect")
    jget("PUT", "/v1/users/%d/clients/%s/secret" % (uid, cid), token=token, expect=200)
    ok("user client rotate secret")
    jget("PUT", "/v1/users/%d/clients/%s/members" % (uid, cid), params={"uids": [uid]}, token=token, expect=200)
    ok("user client add member")
    jget("DELETE", "/v1/users/%d/clients/%s/members" % (uid, cid), params={"uids": [uid]}, token=token,
         expect=200)
    ok("user client remove member")
    jget("GET", "/v1/users/%d/clients/%s/authorities" % (uid, cid), token=token, expect=200)
    ok("user client authorities")
    jget("GET", "/v1/users/%d/clients/%s/scopes" % (uid, cid), token=token, expect=200)
    ok("user client scopes")
    jget("PUT", "/v1/users/%d/clients/%s/scopes" % (uid, cid), params={"sid": [0]}, token=token, expect=200)
    ok("user client add scope")
    jget("DELETE", "/v1/users/%d/clients/%s/scopes" % (uid, cid), params={"sid": [0]}, token=token, expect=200)
    ok("user client remove scope")
    jget("GET", "/v1/users/%d/clients/%s/types" % (uid, cid), token=token, expect=200)
    ok("user client grant types")
    jget("PUT", "/v1/users/%d/clients/%s/types" % (uid, cid), params={"tid": [0]}, token=token, expect=200)
    ok("user client add type")
    jget("DELETE", "/v1/users/%d/clients/%s/types" % (uid, cid), params={"tid": [0]}, token=token, expect=200)
    ok("user client remove type")
    jget("GET", "/v1/users/%d/clients/%s/roles" % (uid, cid), token=token, expect=200)
    ok("user client roles")

    print("== rbac ==")
    role = jget("PUT", "/v1/roles", params={"clientId": cid},
                body=[{"roleName": "UIRole", "roleDescription": "ui role"}], token=token, expect=200)
    rid = int(role[0]["rid"])
    ok("upsert role")
    check(any(r["roleName"] == "UIRole" for r in
              jget("GET", "/v1/roles", params={"clientId": cid}, token=token, expect=200)),
          "PUT", "/v1/roles", "role listed")
    jget("GET", "/v1/roles", params={"id": [rid]}, token=token, expect=200)
    ok("roles by id")
    jget("PUT", "/v1/users/%d/clients/%s/roles" % (uid, cid), body=[{"rid": rid}], token=token, expect=200)
    ok("grant user role")
    check(any(r["roleName"] == "UIRole" for r in
              jget("GET", "/v1/users/%d/clients/%s/roles" % (uid, cid), token=token, expect=200)),
          "PUT", "/v1/users/{uid}/clients/{cid}/roles", "role granted")
    jget("GET", "/v1/users/%d/roles" % uid, token=token, expect=200)
    ok("user roles")
    rc = jget("GET", "/v1/users/%d/role-clients" % uid, token=token, expect=200)
    check(isinstance(rc, list), "GET", "/v1/users/{uid}/role-clients", "role clients")
    jget("GET", "/v1/users/%d/role-clients" % uid, params={"managed": "true"}, token=token, expect=200)
    ok("managed role clients")
    jget("DELETE", "/v1/users/%d/clients/%s/roles" % (uid, cid), params={"id": [rid]}, token=token, expect=200)
    ok("revoke user client role")

    authority = jget("PUT", "/v1/authorities", params={"clientId": cid},
                     body=[{"authorityName": "UI_READ", "authorityDescription": "ui"}], token=token, expect=200)
    aid = int(authority[0]["aid"])
    ok("upsert authority")
    jget("GET", "/v1/authorities", params={"clientId": cid}, token=token, expect=200)
    ok("list authorities")
    jget("GET", "/v1/authorities", params={"id": [aid]}, token=token, expect=200)
    ok("authorities by id")
    jget("PUT", "/v1/roles/%d/authorities" % rid, params={"authorityId": [aid], "clientId": cid}, token=token,
         expect=200)
    ok("grant role authority")
    check("UI_READ" in jget("GET", "/v1/roles/%d/authorities" % rid, token=token, expect=200),
          "PUT", "/v1/roles/{rid}/authorities", "role authority listed")
    jget("DELETE", "/v1/roles/%d/authorities" % rid, params={"authorityId": [aid], "clientId": cid},
         token=token, expect=200)
    ok("revoke role authority")

    jget("PUT", "/v1/scopes", body=[{"sid": 20, "name": "ui:read", "subtitle": "UI", "description": "ui"}],
         token=token, expect=200)
    ok("upsert scope")
    check(any(s["name"] == "ui:read" for s in jget("GET", "/v1/scopes", token=token, expect=200)),
          "PUT", "/v1/scopes", "scope listed")
    check(len(jget("GET", "/v1/scopes", params={"id": [20]}, token=token, expect=200)) == 1,
          "GET", "/v1/scopes?id", "scopes by id")
    jget("PUT", "/v1/types", body=[{"tid": 20, "name": "ui_type", "description": "ui"}], token=token, expect=200)
    ok("upsert grant type")
    check(any(t["name"] == "ui_type" for t in jget("GET", "/v1/types", token=token, expect=200)),
          "PUT", "/v1/types", "grant type listed")
    check(len(jget("GET", "/v1/types", params={"tid": [20]}, token=token, expect=200)) == 1,
          "GET", "/v1/types?tid", "grant types by id")

    print("== authorization / oidc ==")
    oidc = jget("GET", "/realms/demo/.well-known/openid-configuration", expect=200)
    check(oidc["issuer"].endswith("/realms/demo"), "GET", "/realms/{realm}/discovery", "realm issuer")
    jget("POST", "/v1/realms/demo/oauth/token", params={"grant_type": "client_credentials"}, basic="default:",
         expect=200)
    ok("realm token endpoint")

    info = call("POST", "/v1/userinfo", token=utoken, expect=200)
    check(info is not None, "POST", "/v1/userinfo", "userinfo via POST")
    jws = jget("GET", "/v1/jws", token=utoken, expect=200)
    check(len(jws["access_token"].split(".")) == 3, "GET", "/v1/jws", "jws token")
    jget("POST", "/v1/token/validity", form={"token": jws["access_token"]}, expect=200)
    ok("validity via form body")

    print("== codes / docs / cors ==")
    status = call("POST", "/v1/code/registration/email", params={"email": "nobody@example.com",
                                                               "g-recaptcha-response": "x"})
    check(status is not None and status[0] in (200, 500), "POST", "/v1/code/registration/email",
          "code endpoint reachable (smtp unconfigured -> 500 acceptable)")
    status = call("POST", "/v1/code/password/email", params={"email": "missing@example.com",
                                                            "g-recaptcha-response": "x"})
    check(status is not None and status[0] == 404, "POST", "/v1/code/password/email", "unknown email rejected")
    status = call("POST", "/v1/code/registration/phone", params={"phone": "+8613800138000",
                                                                "g-recaptcha-response": "x"})
    check(status is not None and status[0] == 200, "POST", "/v1/code/registration/phone",
          "sms provider 'none' accepts and logs")

    yaml_doc = call("GET", "/v1/api-doc.yaml", expect=200)
    check(yaml_doc is not None and b"openapi" in yaml_doc[1], "GET", "/v1/api-doc.yaml", "yaml document")
    jget("GET", "/v1/api-doc", expect=200)
    ok("json document")
    call("GET", "/v1/swagger-ui", expect=200)
    ok("swagger ui")

    preflight = call("OPTIONS", "/v1/user", headers={
        "Origin": "http://localhost:8081",
        "Access-Control-Request-Method": "GET",
        "Access-Control-Request-Headers": "authorization,content-type",
    })
    check(preflight is not None and preflight[0] in (200, 204), "OPTIONS", "/v1/user", "cors preflight accepted")
    if preflight:
        hdrs = preflight[2]
        check(hdrs.get("access-control-allow-origin") == "http://localhost:8081", "OPTIONS", "/v1/user",
              "cors echoes origin")
        check(hdrs.get("access-control-allow-credentials") == "true", "OPTIONS", "/v1/user",
              "cors allows credentials")

    print("== cleanup ==")
    jget("DELETE", "/v1/roles", params={"id": [rid], "clientId": cid}, token=token, expect=200)
    ok("delete role")
    jget("DELETE", "/v1/authorities", params={"clientId": cid}, body=[aid], token=token, expect=200)
    ok("delete authority")
    jget("DELETE", "/v1/scopes", params={"id": [20]}, token=token, expect=200)
    ok("delete scope")
    jget("DELETE", "/v1/types", params={"tid": [20]}, token=token, expect=200)
    ok("delete grant type")
    jget("DELETE", "/v1/users/%d/clients/%s" % (uid, cid), token=token, expect=200)
    ok("delete user client")
    jget("DELETE", "/v1/users/%d" % uid, token=token, expect=200)
    ok("delete user")

    print("\nRESULT: pass=%d fail=%d" % (PASS, FAIL))
    for f in FAILURES:
        print(" -", f)
    return 1 if FAIL else 0


if __name__ == "__main__":
    sys.exit(main())