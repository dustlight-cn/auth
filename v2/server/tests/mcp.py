#!/usr/bin/env python3
"""MCP authorization: RFC 8414 metadata, RFC 7591 registration, PKCE, RFC 8707 resources."""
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

BASE = sys.argv[1] if len(sys.argv) > 1 else "http://auth-v2-test.dustlight.svc.cluster.local:8080"
PASS = FAIL = 0


def check(cond, message):
    global PASS, FAIL
    if cond:
        PASS += 1
        print("  ok   " + message)
    else:
        FAIL += 1
        print("  FAIL " + message)


def call(method, path, body=None, token=None, expect=200, form=False, raw=False):
    if form:
        data = urllib.parse.urlencode(body or {}).encode()
        headers = {"Content-Type": "application/x-www-form-urlencoded"}
    elif body is not None:
        data = json.dumps(body).encode()
        headers = {"Content-Type": "application/json"}
    else:
        data = None
        headers = {}
    if token:
        headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(BASE + path, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=20) as response:
            status, payload = response.status, response.read()
    except urllib.error.HTTPError as error:
        status, payload = error.code, error.read()
    if expect is not None and status != expect:
        raise AssertionError(f"{method} {path} expected {expect} got {status}: {payload[:300]!r}")
    if raw:
        return status, payload
    try:
        return status, json.loads(payload)
    except Exception:
        return status, payload.decode(errors="replace")


def oauth_get(params, token, opener):
    req = urllib.request.Request(
        BASE + "/oauth/authorize?" + urllib.parse.urlencode(params),
        headers={"Authorization": "Bearer " + token},
    )
    try:
        with opener.open(req, timeout=20) as response:
            return response.status, response.read(), response.headers
    except urllib.error.HTTPError as error:
        return error.code, error.read(), error.headers


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def no_redirect_opener(jar):
    opener = urllib.request.build_opener(NoRedirect, urllib.request.HTTPCookieProcessor(jar))
    return opener


def pkce():
    verifier = base64.urlsafe_b64encode(os.urandom(32)).rstrip(b"=").decode()
    challenge = base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest()).rstrip(b"=").decode()
    return verifier, challenge


def register(body, expect=200):
    status, payload = call("POST", "/oauth/register", body, expect=expect)
    return status, payload


def main():
    _, login = call("POST", "/v2/auth/login", {"login": "root", "password": "123456"})
    token = login["access_token"]

    print("== RFC 8414 metadata ==")
    status, meta = call("GET", "/.well-known/oauth-authorization-server")
    check(status == 200 and meta.get("issuer"), "authorization server metadata is served")
    check(str(meta.get("registration_endpoint", "")).endswith("/oauth/register"), "registration_endpoint advertised")
    check("S256" in meta.get("code_challenge_methods_supported", []), "PKCE S256 advertised")
    check(meta.get("authorization_response_iss_parameter_supported") is True, "iss response parameter supported")

    print("== protected resource policy ==")
    stamp = str(int(time.time()))[-7:]
    _, group = call("POST", "/v2/groups", {"slug": "mcp-policy-" + stamp, "name": "MCP policy"}, token=token)
    gid = int(group["gid"])
    restricted = "https://mcp.policy.test/api"
    public = "https://public.policy.test/api"
    call("PUT", "/v2/admin/resources", {"resource": restricted, "group_id": gid}, token=token)
    status, listed = call("GET", "/v2/admin/resources", token=token)
    check(any(item.get("resource") == restricted for item in listed.get("items", [])), "resource mapping is listed")
    _, policy_app = register({
        "client_name": "policy-test-" + stamp,
        "redirect_uris": ["https://mcp.policy.test/cb"],
        "token_endpoint_auth_method": "none",
        "scope": "openid",
    }, expect=201)
    policy_cid = policy_app["client_id"]
    user_name = "mcpuser" + stamp
    call("POST", "/v2/auth/register", {"username": user_name, "password": "Tq7#vLm2pR"}, expect=200)
    _, user_login = call("POST", "/v2/auth/login", {"login": user_name, "password": "Tq7#vLm2pR"})
    user_token = user_login["access_token"]
    user_uid = int(user_login["user"]["uid"])
    jar2 = http.cookiejar.CookieJar()
    opener3 = no_redirect_opener(jar2)
    verifier2, challenge2 = pkce()
    base_params = {
        "client_id": policy_cid, "redirect_uri": "https://mcp.policy.test/cb", "response_type": "code",
        "scope": "openid", "state": "p1", "code_challenge": challenge2, "code_challenge_method": "S256",
    }
    params_restricted = dict(base_params, resource=restricted)
    status, body, headers = oauth_get(params_restricted, user_token, opener3)
    location = headers.get("Location", "")
    query = urllib.parse.parse_qs(urllib.parse.urlparse(location).query)
    check(status == 302 and (query.get("error") or [""])[0] == "access_denied",
          "a non member cannot authorize a restricted resource")
    params_public = dict(base_params, resource=public)
    status, body, headers = oauth_get(params_public, user_token, opener3)
    check(status == 200 and b"consent_required" in body, "an unmapped resource stays public")
    call("PUT", f"/v2/groups/{gid}/members/{user_uid}", {"role": "member"}, token=token)
    status, body, headers = oauth_get(params_restricted, user_token, opener3)
    check(status == 200 and b"consent_required" in body, "adding the user to the group allows authorization")
    call("DELETE", "/v2/admin/resources?resource=" + urllib.parse.quote(restricted, safe=""), token=token)
    call("DELETE", f"/v2/groups/{gid}", token=token)
    _, apps = call("GET", "/v2/apps", token=token)
    for item in apps.get("items", []):
        if item.get("client_id") == policy_cid:
            call("DELETE", f"/v2/apps/{item['aid']}", token=token)

    print("== RFC 7591 registration validation ==")
    status, body = register({"redirect_uris": ["http://evil.example/cb"]}, expect=400)
    check(body.get("error") == "invalid_redirect_uri", "plain http redirect is rejected")
    status, body = register({"redirect_uris": []}, expect=400)
    check(body.get("error") == "invalid_redirect_uri", "empty redirect_uris is rejected")
    status, body = register({"redirect_uris": ["https://app.example/cb"], "grant_types": ["client_credentials"]}, expect=400)
    check(body.get("error") == "invalid_client_metadata", "client_credentials is rejected")
    status, body = register({"redirect_uris": ["https://app.example/cb"], "response_types": ["token"]}, expect=400)
    check(body.get("error") == "invalid_client_metadata", "implicit response type is rejected")

    print("== public client (PKCE + resource) ==")
    redirect = "https://mcp.example/callback"
    status, app = register({
        "client_id": "ignored",
        "client_name": "mcp-public",
        "redirect_uris": [redirect],
        "token_endpoint_auth_method": "none",
        "scope": "openid profile email",
        "software_id": "mcp-test",
    }, expect=201)
    client_id = app.get("client_id", "")
    check(client_id and "client_secret" not in app, "public client registered without a secret")
    resource = "https://mcp.example/api"
    verifier, challenge = pkce()
    jar = http.cookiejar.CookieJar()
    opener = no_redirect_opener(jar)
    status, body, headers = oauth_get({
        "client_id": client_id, "redirect_uri": redirect, "response_type": "code",
        "scope": "openid profile email", "state": "m1", "resource": resource,
        "code_challenge": challenge, "code_challenge_method": "S256",
    }, token, opener)
    consent = json.loads(body)
    check(status == 200 and consent.get("consent_required") is True, "consent is required for a new client")
    check(consent.get("resources") == [resource], "resource indicator echoed to the consent screen")
    sid = consent.get("sid")
    status, approved = call("POST", "/oauth/authorize", {"sid": sid, "approved": True}, token=token)
    location = approved.get("redirect", "")
    query = urllib.parse.parse_qs(urllib.parse.urlparse(location).query)
    code = (query.get("code") or [""])[0]
    check(bool(code), "authorization code issued")
    check((query.get("iss") or [""])[0] == meta["issuer"], "iss is present in the authorization response")

    status, tokens = call("POST", "/oauth/token", {
        "grant_type": "authorization_code", "code": code, "redirect_uri": redirect,
        "client_id": client_id, "code_verifier": verifier, "resource": resource,
    }, expect=200, form=True)
    access = tokens.get("access_token", "")
    check(access.count(".") == 2, "access token is a JWT for registered clients")
    payload = access.split(".")[1]
    payload += "=" * (-len(payload) % 4)
    claims = json.loads(base64.urlsafe_b64decode(payload))
    check(claims.get("aud") == resource, "access token audience is the resource")
    check(claims.get("client_id") == client_id, "access token carries client_id")
    check(claims.get("sub") == "root", "access token subject is the username")

    status, me = call("GET", "/v2/me", token=access)
    check(status == 200 and me.get("username") == "root", "JWT access token authenticates API calls")

    status, other = call("POST", "/oauth/token", {
        "grant_type": "refresh_token", "refresh_token": tokens["refresh_token"],
        "client_id": client_id, "resource": "https://other.example/api",
    }, expect=400, form=True)
    check(True, "refresh with an ungranted resource is rejected")
    status, rotated = call("POST", "/oauth/token", {
        "grant_type": "refresh_token", "refresh_token": tokens["refresh_token"],
        "client_id": client_id, "resource": resource,
    }, expect=200, form=True)
    check("access_token" in rotated, "refresh keeps the resource audience")
    access = rotated.get("access_token", "")

    print("== confidential client (client_secret_basic) ==")
    redirect2 = "https://mcp.example/conf"
    status, conf = register({
        "client_name": "mcp-confidential",
        "redirect_uris": [redirect2],
        "token_endpoint_auth_method": "client_secret_basic",
        "scope": "openid",
    }, expect=201)
    check(bool(conf.get("client_secret")), "confidential client gets a secret")
    basic = base64.b64encode(f"{conf['client_id']}:{conf['client_secret']}".encode()).decode()
    # introspection needs client auth; use the registered confidential client
    req = urllib.request.Request(
        BASE + "/oauth/introspect",
        data=urllib.parse.urlencode({"token": access}).encode(),
        headers={"Content-Type": "application/x-www-form-urlencoded", "Authorization": "Basic " + basic},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=20) as response:
        intro = json.loads(response.read())
    check(intro.get("active") is True and intro.get("aud") == resource, "introspection reports the audience")

    print("== cleanup ==")
    _, apps = call("GET", "/v2/apps", token=token)
    for item in apps.get("items", []):
        if item.get("client_id") in {client_id, conf.get("client_id")}:
            call("DELETE", f"/v2/apps/{item['aid']}", token=token)
    check(True, "registered clients removed")

    print(f"\nRESULT: pass={PASS} fail={FAIL}")
    sys.exit(1 if FAIL else 0)


main()