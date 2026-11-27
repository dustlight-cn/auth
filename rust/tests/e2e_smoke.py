import json, urllib.request, urllib.parse, base64, sys, time

BASE = "http://auth-rust.agent.svc.cluster.local"
ok = 0
fail = 0

def req(method, path, params=None, body=None, token=None, basic=None, headers=None, raw=None, expect=200):
    global ok, fail
    url = BASE + path
    if params:
        url += ("&" if "?" in url else "?") + urllib.parse.urlencode(params, doseq=True)
    data = None
    hdrs = dict(headers or {})
    if body is not None:
        data = json.dumps(body).encode()
        hdrs["Content-Type"] = "application/json"
    if raw is not None:
        data = raw
    if token:
        hdrs["Authorization"] = "Bearer " + token
    if basic:
        hdrs["Authorization"] = "Basic " + base64.b64encode(basic.encode()).decode()
    r = urllib.request.Request(url, data=data, headers=hdrs, method=method)
    try:
        with urllib.request.urlopen(r) as resp:
            code = resp.status
            payload = resp.read()
            hdrs_out = dict(resp.headers)
    except urllib.error.HTTPError as e:
        code = e.code
        payload = e.read()
        hdrs_out = dict(e.headers)
    if code != expect:
        print("FAIL", method, path, "expected", expect, "got", code, payload[:300])
        fail += 1
        return None
    ok += 1
    try:
        return json.loads(payload) if payload else None
    except Exception:
        return payload.decode(errors="replace")

# 1 discovery
d = req("GET", "/.well-known/openid-configuration")
assert d and d["issuer"], d
print("discovery issuer:", d["issuer"], "| endpoints ok:", sorted(d.keys())[:5])

# 2 jwk
jwk = req("GET", "/v1/jwk")
assert jwk and jwk["keys"][0]["kty"] == "RSA", jwk
print("jwk n-bytes:", len(jwk["keys"][0]["n"]))

# 3 username exists
req("GET", "/v1/username/root", expect=400)  # "root" violates the username pattern, same as the legacy service
print("username validation ok")

# 4 client credentials with the default application (no secret configured)
tok = req("POST", "/v1/oauth/token", params={"grant_type": "client_credentials"}, basic="default:")
print("client_credentials token:", (tok or {}).get("access_token", "")[:12], "scope:", tok.get("scope"))
ctoken = tok["access_token"]

# 5 authorised call
types = req("GET", "/v1/types", token=ctoken)
print("types:", [t["name"] for t in types])

# 6 create a user
uname = "tester%d" % int(time.time() % 100000)
u = req("POST", "/v1/users", params={"username": uname, "password": "123456", "email": uname + "@example.com"}, token=ctoken)
print("created user uid:", u["uid"], "type:", type(u["uid"]).__name__, "authorities:", u["authorities"])
uid = int(u["uid"])

# 7 login (captcha disabled)
t = req("POST", "/v1/token", params={"username": uname, "password": "123456", "g-recaptcha-response": "x"})
utoken = t["access_token"]
print("login token type:", t["token_type"], "expires_in:", t["expires_in"], "scope:", t.get("scope"))

# 8 current user
me = req("GET", "/v1/user", token=utoken)
print("me:", me["username"], "roles:", [r["roleName"] for r in me["roles"]], "avatar:", me["avatar"])

# 9 create an application
c = req("POST", "/v1/clients", params={
    "uid": uid, "name": "app" + uname, "description": "demo", "redirectUri": "http://localhost:9999/cb",
    "scopes": [0, 1], "grantTypes": [0, 1], "accessTokenValidity": 7200, "refreshTokenValidity": 86400,
}, token=ctoken)
cid = c["cid"]
print("client:", cid, "grantTypes:", c["grantTypes"], "redirectUri:", c["redirectUri"], "members:", c["members"])

# 10 rotate the secret
secret = req("PUT", "/v1/clients/%s/secret" % cid, token=ctoken)
print("new secret length:", len(secret), "hex:", all(ch in "0123456789abcdef" for ch in secret))

# 11 authorization request (user session)
auth_resp = req("GET", "/v1/oauth/authorization", params={
    "client_id": cid, "response_type": "code", "redirect_uri": "http://localhost:9999/cb", "scope": "read:user",
}, token=utoken)
print("authorize approved:", auth_resp["approved"], "scopes:", [s["name"] for s in auth_resp["client"]["scopes"]])
assert auth_resp["redirect"] is None

# 12 approve (session cookie is set by the GET; fetch it again with a cookie aware request)
import http.cookiejar
cj = http.cookiejar.CookieJar()
opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(cj))
def oreq(method, path, params=None, token=None):
    url = BASE + path + ("?" + urllib.parse.urlencode(params, doseq=True) if params else "")
    r = urllib.request.Request(url, headers={"Authorization": "Bearer " + token}, method=method)
    with opener.open(r) as resp:
        return json.loads(resp.read())
oa = oreq("GET", "/v1/oauth/authorization", {"client_id": cid, "response_type": "code", "redirect_uri": "http://localhost:9999/cb", "scope": "read:user", "state": "xyz"}, utoken)
op = oreq("POST", "/v1/oauth/authorization", {"approved": "true", "scope": "read:user"}, utoken)
print("approve result:", op["approved"], "redirect:", op["redirect"])
code = urllib.parse.parse_qs(urllib.parse.urlparse(op["redirect"]).query)["code"][0]

# 13 exchange the code
t2 = req("POST", "/v1/oauth/token", params={"grant_type": "authorization_code", "code": code, "redirect_uri": "http://localhost:9999/cb"}, basic="%s:%s" % (cid, secret))
print("code exchange ok, scope:", t2.get("scope"), "has refresh:", bool(t2.get("refresh_token")))

# 14 reuse the code must fail
req("POST", "/v1/oauth/token", params={"grant_type": "authorization_code", "code": code}, basic="%s:%s" % (cid, secret), expect=400)
print("code reuse rejected: ok")

# 15 refresh
t3 = req("POST", "/v1/oauth/token", params={"grant_type": "refresh_token", "refresh_token": t2["refresh_token"]}, basic="%s:%s" % (cid, secret))
print("refresh ok, new token differs:", t3["access_token"] != t2["access_token"])

# 16 userinfo
ui = req("GET", "/v1/userinfo", token=t3["access_token"], expect=200)
print("userinfo:", ui)

# 17 token validity
v = req("GET", "/v1/token/validity", params={"token": t3["access_token"]})
print("validity active:", v.get("active"), "client_id:", v.get("client_id"), "sub:", v.get("sub"))

# 18 self service nickname
req("PUT", "/v1/users/%d/nickname" % uid, params={"nickname": "Bob"}, token=utoken)
me = req("GET", "/v1/user", token=utoken)
print("nickname updated:", me["nickname"])

# 19 error envelope
req("GET", "/v1/users/999999999", token=utoken, expect=404)
print("not-found envelope ok")


# 21 PKCE authorization code flow
import hashlib, os
verifier = base64.urlsafe_b64encode(os.urandom(32)).decode().rstrip("=")
challenge = base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest()).decode().rstrip("=")
oa2 = oreq("GET", "/v1/oauth/authorization", {"client_id": cid, "response_type": "code", "redirect_uri": "http://localhost:9999/cb", "scope": "read:user", "code_challenge": challenge, "code_challenge_method": "S256"}, utoken)
op2 = oreq("POST", "/v1/oauth/authorization", {"approved": "true", "scope": "read:user"}, utoken)
code2 = urllib.parse.parse_qs(urllib.parse.urlparse(op2["redirect"]).query)["code"][0]
req("POST", "/v1/oauth/token", params={"grant_type": "authorization_code", "code": code2, "code_verifier": "wrong"}, basic="%s:%s" % (cid, secret), expect=400)
print("PKCE wrong verifier rejected: ok")
oa3 = oreq("GET", "/v1/oauth/authorization", {"client_id": cid, "response_type": "code", "redirect_uri": "http://localhost:9999/cb", "scope": "read:user", "code_challenge": challenge, "code_challenge_method": "S256"}, utoken)
op3 = oreq("POST", "/v1/oauth/authorization", {"approved": "true", "scope": "read:user"}, utoken)
code3 = urllib.parse.parse_qs(urllib.parse.urlparse(op3["redirect"]).query)["code"][0]
t4 = req("POST", "/v1/oauth/token", params={"grant_type": "authorization_code", "code": code3, "code_verifier": verifier}, basic="%s:%s" % (cid, secret))
print("PKCE exchange ok:", bool(t4.get("access_token")))

# 22 OIDC id_token with the openid scope (register the standard scopes first)
req("PUT", "/v1/scopes", body=[
    {"sid": 10, "name": "openid", "subtitle": "OpenID", "description": "OpenID Connect"},
    {"sid": 11, "name": "profile", "subtitle": "Profile", "description": "Basic profile"},
    {"sid": 12, "name": "email", "subtitle": "Email", "description": "Email address"},
], token=ctoken)
all_scopes = req("GET", "/v1/scopes", token=ctoken)
std = [int(x["sid"]) for x in all_scopes if x["name"] in ("openid", "profile", "email")]
req("PUT", "/v1/clients/%s/scopes" % cid, params={"sid": std}, token=ctoken)
oa4 = oreq("GET", "/v1/oauth/authorization", {"client_id": cid, "response_type": "code", "redirect_uri": "http://localhost:9999/cb", "scope": "openid profile email"}, utoken)
op4 = oreq("POST", "/v1/oauth/authorization", {"approved": "true", "scope": "openid profile email"}, utoken)
code4 = urllib.parse.parse_qs(urllib.parse.urlparse(op4["redirect"]).query)["code"][0]
t5 = req("POST", "/v1/oauth/token", params={"grant_type": "authorization_code", "code": code4, "redirect_uri": "http://localhost:9999/cb"}, basic="%s:%s" % (cid, secret))
print("id_token present:", bool(t5.get("id_token")), "scope:", t5.get("scope"))
ui2 = req("GET", "/v1/userinfo", token=t5["access_token"])
print("userinfo claims:", sorted(ui2.keys()))

# 23 JWS (JWT access token)
jws = req("POST", "/v1/jws", params={"grant_type": "client_credentials"}, basic="%s:%s" % (cid, secret))
print("jws token segments:", len(jws["access_token"].split(".")), "type:", jws["token_type"])
me2 = req("GET", "/v1/token/validity", params={"token": jws["access_token"]})
print("jwt introspection active:", me2.get("active"), "client:", me2.get("client_id"))

# 24 implicit flow
imp = oreq("GET", "/v1/oauth/authorization", {"client_id": cid, "response_type": "token", "redirect_uri": "http://localhost:9999/cb", "scope": "read:user", "state": "s1"}, utoken)
imp2 = oreq("POST", "/v1/oauth/authorization", {"approved": "true", "scope": "read:user"}, utoken)
frag = urllib.parse.parse_qs(urllib.parse.urlparse(imp2["redirect"]).fragment)
print("implicit token in fragment:", "access_token" in frag, "state:", frag.get("state"))

# 25 roles: assign the Developer role inside the application
roles = req("GET", "/v1/roles", params={"clientId": cid}, token=ctoken)
print("roles of client:", roles)
rid = req("PUT", "/v1/roles", params={"clientId": cid}, body=[{"rid": None, "roleName": "Tester", "roleDescription": "test role"}], token=ctoken)[0]["rid"]
req("PUT", "/v1/users/%d/clients/%s/roles" % (uid, cid), body=[{"rid": rid}], token=ctoken)
ur = req("GET", "/v1/users/%d/clients/%s/roles" % (uid, cid), token=ctoken)
print("user client roles:", [r["roleName"] for r in ur])

# 26 pagination envelope
page = req("GET", "/v1/users", params={"limit": 2, "offset": 0}, token=ctoken)
print("users page count:", page["count"], "data:", len(page["data"]))

# 20 revoke
req("DELETE", "/v1/token", token=utoken)
req("GET", "/v1/user", token=utoken, expect=403)
print("token revoked ok")

print("\nRESULT: ok=%d fail=%d" % (ok, fail))
sys.exit(1 if fail else 0)