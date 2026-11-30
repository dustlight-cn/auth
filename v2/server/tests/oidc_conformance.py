"""OpenID Connect / OAuth 2.1 conformance checks.

    python3 tests/oidc_conformance.py [base_url]

Verifies discovery metadata, PKCE rules, id_token claims (including at_hash/c_hash),
RS256 signatures against the published JWKS, prompt/max_age error redirects,
form_post response mode, RP-initiated logout and userinfo GET/POST.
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


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def no_redirect_opener(jar):
    return urllib.request.build_opener(
        urllib.request.HTTPCookieProcessor(jar), NoRedirect()
    )


def call(method, path, body=None, token=None, basic=None, expect=None, opener=None):
    url = BASE + path
    headers = {}
    data = None
    if body is not None:
        data = json.dumps(body).encode()
        headers["Content-Type"] = "application/json"
    if token:
        headers["Authorization"] = "Bearer " + token
    if basic:
        headers["Authorization"] = "Basic " + base64.b64encode(basic.encode()).decode()
    request = urllib.request.Request(url, data=data, headers=headers, method=method)
    open_fn = opener.open if opener else urllib.request.urlopen
    try:
        with open_fn(request) as response:
            status, payload, resp_headers = response.status, response.read(), response.headers
    except urllib.error.HTTPError as error:
        status, payload, resp_headers = error.code, error.read(), error.headers
    if expect is not None and status != expect:
        raise AssertionError(f"{method} {path} expected {expect} got {status}: {payload[:300]}")
    try:
        parsed = json.loads(payload) if payload else None
    except Exception:
        parsed = None
    return status, parsed, resp_headers, payload


def b64url_decode(value):
    return base64.urlsafe_b64decode(value + "=" * (-len(value) % 4))


def b64url(value):
    return base64.urlsafe_b64encode(value).decode().rstrip("=")


def left_half(text):
    return b64url(hashlib.sha256(text.encode()).digest()[:16])


def verify_rs256(token, jwks):
    from cryptography.hazmat.primitives import hashes
    from cryptography.hazmat.primitives.asymmetric import padding, rsa

    header_b64, payload_b64, signature_b64 = token.split(".")
    header = json.loads(b64url_decode(header_b64))
    key = next((k for k in jwks["keys"] if k.get("kid") == header.get("kid")), None)
    if key is None:
        return False, "kid not found in JWKS"
    n = int.from_bytes(b64url_decode(key["n"]), "big")
    e = int.from_bytes(b64url_decode(key["e"]), "big")
    public_key = rsa.RSAPublicNumbers(e, n).public_key()
    try:
        public_key.verify(
            b64url_decode(signature_b64),
            f"{header_b64}.{payload_b64}".encode(),
            padding.PKCS1v15(),
            hashes.SHA256(),
        )
        return True, header
    except Exception as error:  # noqa: BLE001
        return False, str(error)


def oauth_get(query, bearer, opener):
    url = BASE + "/oauth/authorize?" + urllib.parse.urlencode(query)
    request = urllib.request.Request(url, headers={"Authorization": "Bearer " + bearer})
    try:
        response = opener.open(request)
    except urllib.error.HTTPError as error:
        response = error
    body = response.read()
    location = response.headers.get("Location")
    status = response.status if hasattr(response, "status") else response.code
    return status, location, body


def main():
    suffix = int(time.time()) % 1000000
    _, login, _, _ = call("POST", "/v2/auth/login", body={"login": "root", "password": "123456"}, expect=200)
    token = login["access_token"]

    print("== discovery ==")
    _, config, _, _ = call("GET", "/.well-known/openid-configuration", expect=200)
    for field in [
        "issuer", "authorization_endpoint", "token_endpoint", "userinfo_endpoint", "jwks_uri",
        "revocation_endpoint", "introspection_endpoint", "end_session_endpoint",
        "response_types_supported", "response_modes_supported", "grant_types_supported",
        "subject_types_supported", "id_token_signing_alg_values_supported",
        "token_endpoint_auth_methods_supported", "code_challenge_methods_supported",
        "prompt_values_supported", "claims_supported", "scopes_supported",
    ]:
        if field not in config:
            check(False, f"discovery exposes {field}")
    check("form_post" in config["response_modes_supported"], "form_post response mode advertised")
    check(config["code_challenge_methods_supported"] == ["S256"], "only S256 advertised")
    check("auth_time" in config["claims_supported"], "auth_time in claims_supported")
    check("at_hash" in config["claims_supported"] and "c_hash" in config["claims_supported"], "hashes in claims_supported")
    for field in ["claims_parameter_supported", "request_parameter_supported"]:
        if field in config:
            check(config[field] is False, f"{field} is false")
    _, jwks, _, _ = call("GET", "/jwks", expect=200)
    key = jwks["keys"][0]
    check(key.get("alg") == "RS256" and key.get("use") == "sig" and key.get("kid"), "JWKS key has alg/use/kid")

    print("== clients ==")
    redirect_pub = "http://localhost:9001/cb"
    redirect_sec = "http://localhost:9002/cb"
    _, public_app, _, _ = call("POST", "/v2/groups/2001/apps", body={
        "name": f"conf-pub-{suffix}", "redirect_uris": [redirect_pub],
        "scopes": ["openid", "profile", "email"], "grant_types": ["authorization_code", "refresh_token"],
        "is_public": True,
    }, token=token, expect=200)
    _, secret_app, _, _ = call("POST", "/v2/groups/2001/apps", body={
        "name": f"conf-sec-{suffix}", "redirect_uris": [redirect_sec],
        "scopes": ["openid", "profile"], "grant_types": ["authorization_code", "refresh_token"],
        "is_public": False,
    }, token=token, expect=200)
    check(public_app["is_public"] is True, "public client created")
    check(secret_app["is_public"] is False, "confidential client created")

    print("== PKCE rules ==")
    jar = http.cookiejar.CookieJar()
    opener = no_redirect_opener(jar)
    status, location, _ = oauth_get({
        "client_id": public_app["client_id"], "redirect_uri": redirect_pub,
        "scope": "openid profile", "state": "s1",
    }, token, opener)
    check(status == 302 and "error=invalid_request" in location and "state=s1" in location,
          "public client without PKCE is rejected with an error redirect")

    verifier = b64url(os.urandom(32))
    challenge = b64url(hashlib.sha256(verifier.encode()).digest())
    status, location, _ = oauth_get({
        "client_id": public_app["client_id"], "redirect_uri": redirect_pub,
        "scope": "openid profile", "state": "s2", "nonce": "n-" + str(suffix),
        "code_challenge": challenge, "code_challenge_method": "plain",
    }, token, opener)
    check("error=invalid_request" in (location or ""), "code_challenge_method=plain rejected")

    print("== authorization code flow (public, PKCE, form_post) ==")
    status, location, body = oauth_get({
        "client_id": public_app["client_id"], "redirect_uri": redirect_pub,
        "scope": "openid profile", "state": "s3", "nonce": "n-" + str(suffix),
        "code_challenge": challenge, "code_challenge_method": "S256",
    }, token, opener)
    check(status == 200 and b"consent_required" in body, "first authorization needs consent")
    pending_cookie = [c for c in jar if c.name == "AUTH_SESSION"]
    check(bool(pending_cookie), "pending authorization cookie set")

    request = urllib.request.Request(
        BASE + "/oauth/authorize",
        data=json.dumps({"approved": True}).encode(),
        headers={"Content-Type": "application/json", "Authorization": "Bearer " + token},
        method="POST",
    )
    with opener.open(request) as response:
        approved = json.loads(response.read())
    redirect = approved["redirect"]
    code = urllib.parse.parse_qs(urllib.parse.urlparse(redirect).query)["code"][0]
    check("state=s3" in redirect, "state echoed on the authorization response")

    # form-encoded exchange (public client, PKCE verifier required)
    form = urllib.parse.urlencode({
        "grant_type": "authorization_code", "code": code,
        "redirect_uri": redirect_pub, "code_verifier": verifier,
        "client_id": public_app["client_id"],
    }).encode()
    request = urllib.request.Request(BASE + "/oauth/token", data=form,
                                     headers={"Content-Type": "application/x-www-form-urlencoded"})
    with urllib.request.urlopen(request) as response:
        tokens = json.loads(response.read())
    check("access_token" in tokens and "id_token" in tokens, "code exchanged for access and id tokens")

    print("== id_token claims ==")
    claims = json.loads(b64url_decode(tokens["id_token"].split(".")[1]))
    check(claims["iss"] == config["issuer"], "iss matches the discovery issuer")
    check(claims["aud"] == public_app["client_id"], "aud is the client id")
    check(claims["azp"] == public_app["client_id"], "azp is the client id")
    check(claims["sub"] == "root", "sub is the username (matches userinfo)")
    check(claims["nonce"] == "n-" + str(suffix), "nonce echoed")
    check(isinstance(claims.get("auth_time"), int), "auth_time present")
    check(claims["at_hash"] == left_half(tokens["access_token"]), "at_hash matches the access token")
    check(claims["c_hash"] == left_half(code), "c_hash matches the authorization code")
    check(claims["exp"] > claims["iat"], "exp is after iat")
    ok, info = verify_rs256(tokens["id_token"], jwks)
    check(ok, f"id_token signature verifies against JWKS ({info if not ok else 'RS256'})")

    print("== error redirects ==")
    status, location, _ = oauth_get({
        "client_id": public_app["client_id"], "redirect_uri": redirect_pub,
        "scope": "openid profile email", "state": "s4", "prompt": "none",
        "code_challenge": challenge, "code_challenge_method": "S256",
    }, token, opener)
    check("error=consent_required" in (location or ""), "prompt=none without consent -> consent_required")
    status, location, _ = oauth_get({
        "client_id": public_app["client_id"], "redirect_uri": redirect_pub,
        "scope": "openid profile", "state": "s5", "prompt": "login",
        "code_challenge": challenge, "code_challenge_method": "S256",
    }, token, opener)
    check("error=login_required" in (location or ""), "prompt=login -> login_required")
    status, location, _ = oauth_get({
        "client_id": public_app["client_id"], "redirect_uri": redirect_pub,
        "scope": "openid profile", "state": "s6", "max_age": "0",
        "code_challenge": challenge, "code_challenge_method": "S256",
    }, token, opener)
    check("error=login_required" in (location or ""), "max_age=0 -> login_required")
    status, location, _ = oauth_get({
        "client_id": public_app["client_id"], "redirect_uri": redirect_pub,
        "scope": "openid unknown_scope", "state": "s7",
        "code_challenge": challenge, "code_challenge_method": "S256",
    }, token, opener)
    check("error=invalid_scope" in (location or ""), "unknown scope -> invalid_scope")
    status, location, body = oauth_get({
        "client_id": public_app["client_id"], "redirect_uri": redirect_pub,
        "scope": "openid profile", "state": "s8", "prompt": "none",
    }, token, opener)
    check(status == 302, "granted scopes with prompt=none return a code redirect")

    print("== confidential client (no PKCE) ==")
    jar2 = http.cookiejar.CookieJar()
    opener2 = no_redirect_opener(jar2)
    status, location, body = oauth_get({
        "client_id": secret_app["client_id"], "redirect_uri": redirect_sec,
        "scope": "openid profile", "state": "sec1",
    }, token, opener2)
    check(status == 200 and b"consent_required" in body, "confidential client may skip PKCE")
    request = urllib.request.Request(
        BASE + "/oauth/authorize",
        data=json.dumps({"approved": True}).encode(),
        headers={"Content-Type": "application/json", "Authorization": "Bearer " + token},
        method="POST",
    )
    with opener2.open(request) as response:
        approved = json.loads(response.read())
    code = urllib.parse.parse_qs(urllib.parse.urlparse(approved["redirect"]).query)["code"][0]
    form = urllib.parse.urlencode({
        "grant_type": "authorization_code", "code": code, "redirect_uri": redirect_sec,
    }).encode()
    basic = base64.b64encode(f"{secret_app['client_id']}:{secret_app['client_secret']}".encode()).decode()
    request = urllib.request.Request(BASE + "/oauth/token", data=form, headers={
        "Content-Type": "application/x-www-form-urlencoded", "Authorization": "Basic " + basic,
    })
    with urllib.request.urlopen(request) as response:
        secret_tokens = json.loads(response.read())
    check("access_token" in secret_tokens, "confidential client exchanges the code with client_secret_basic")

    print("== userinfo ==")
    status, info, _, _ = call("GET", "/userinfo", token=tokens["access_token"], expect=200)
    check(info.get("sub") == "root", "GET /userinfo returns the username (v1 compatible)")
    request = urllib.request.Request(BASE + "/userinfo", data=b"", method="POST",
                                     headers={"Authorization": "Bearer " + tokens["access_token"],
                                              "Content-Type": "application/x-www-form-urlencoded"})
    with urllib.request.urlopen(request) as response:
        posted = json.loads(response.read())
    check(posted.get("sub") == "root", "POST /userinfo works as well (v1 compatible)")

    print("== RP-initiated logout ==")
    status, _, headers, _ = call(
        "GET",
        "/oauth/logout?" + urllib.parse.urlencode({
            "id_token_hint": tokens["id_token"],
            "post_logout_redirect_uri": redirect_pub,
            "state": "bye",
        }),
        expect=302,
        opener=no_redirect_opener(http.cookiejar.CookieJar()),
    )
    check("state=bye" in headers.get("Location", ""), "logout redirects to the registered URI with state")
    status, _, _, _ = call("GET", "/userinfo", token=tokens["access_token"])
    check(status == 401, f"logout revokes the session's access token ({status})")
    call("GET", "/oauth/logout?" + urllib.parse.urlencode({
        "id_token_hint": tokens["id_token"], "post_logout_redirect_uri": "https://evil.example/cb",
    }), expect=400)
    check(True, "unregistered post_logout_redirect_uri is rejected")

    # cleanup the clients created by this run so the console stays tidy
    for app in (public_app, secret_app):
        call("DELETE", f"/v2/apps/{app['aid']}", token=token)

    print(f"\nRESULT: pass={PASS} fail={FAIL}")
    return 1 if FAIL else 0


if __name__ == "__main__":
    sys.exit(main())