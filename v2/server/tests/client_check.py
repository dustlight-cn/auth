"""Self-check for one OAuth client against a v2 deployment.

    python3 client_check.py <base> <client_id> <redirect_uri> [client_secret]

The script logs in as a user (ROOT_USER / ROOT_PASSWORD, default root/123456), walks the
authorization-code flow the way a real application would, verifies the id_token against JWKS
and checks refresh rotation. It is the automated version of the checklist in
docs/CLIENT-INTEGRATION-V2.md.
"""
import base64, hashlib, http.cookiejar, json, os, sys, urllib.error, urllib.parse, urllib.request

BASE = sys.argv[1]
CLIENT_ID = sys.argv[2]
REDIRECT = sys.argv[3]
SECRET = sys.argv[4] if len(sys.argv) > 4 else ""
USER = os.environ.get("ROOT_USER", "root")
PASSWORD = os.environ.get("ROOT_PASSWORD", "123456")
PASS = FAIL = 0


def check(cond, message):
    global PASS, FAIL
    if cond:
        PASS += 1; print("  ok   " + message)
    else:
        FAIL += 1; print("  FAIL " + message)


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


jar = http.cookiejar.CookieJar()
opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar), NoRedirect())


def call(method, path, body=None, token=None, form=False, expect=None, base=None, basic=None):
    url = (base or BASE) + path
    data = None
    headers = {}
    if body is not None:
        if form:
            data = urllib.parse.urlencode(body).encode()
            headers["Content-Type"] = "application/x-www-form-urlencoded"
        else:
            data = json.dumps(body).encode()
            headers["Content-Type"] = "application/json"
    if token:
        headers["Authorization"] = "Bearer " + token
    if basic:
        headers["Authorization"] = "Basic " + basic
    req = urllib.request.Request(url, data=data, headers=headers, method=method)
    try:
        resp = opener.open(req, timeout=20)
        raw = resp.read()
        return resp.status, (json.loads(raw) if raw else None), resp.headers
    except urllib.error.HTTPError as e:
        raw = e.read()
        payload = json.loads(raw) if raw else None
        if expect is not None and e.code != expect:
            raise AssertionError(f"{method} {path} expected {expect} got {e.code}: {raw[:200]}")
        return e.code, payload, e.headers


def verify_id_token(token, jwks):
    header, claims, signature = token.split(".")
    pad = lambda s: s + "=" * (-len(s) % 4)
    head = json.loads(base64.urlsafe_b64decode(pad(header)))
    key = next((k for k in jwks["keys"] if k.get("kid") == head.get("kid")), None)
    if not key:
        return None
    try:
        from cryptography.hazmat.primitives.asymmetric import padding, rsa
        from cryptography.hazmat.primitives import hashes
        n = int.from_bytes(base64.urlsafe_b64decode(pad(key["n"])), "big")
        e = int.from_bytes(base64.urlsafe_b64decode(pad(key["e"])), "big")
        pub = rsa.RSAPublicNumbers(e, n).public_key()
        signed = f"{header}.{claims}".encode()
        pub.verify(base64.urlsafe_b64decode(pad(signature)), signed, padding.PKCS1v15(), hashes.SHA256())
        return json.loads(base64.urlsafe_b64decode(pad(claims)))
    except Exception:
        return None


def main():
    print("== discovery ==")
    _, disc, _ = call("GET", "/.well-known/openid-configuration")
    check(disc and disc.get("issuer"), "discovery publishes an issuer")
    check(disc["authorization_endpoint"].startswith(disc["issuer"]), "authorization endpoint belongs to the issuer")

    print("== login ==")
    _, login, _ = call("POST", "/v2/auth/login", {"login": USER, "password": PASSWORD})
    token = login["access_token"]

    print("== authorization code + PKCE ==")
    verifier = base64.urlsafe_b64encode(os.urandom(32)).decode().rstrip("=")
    challenge = base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest()).decode().rstrip("=")
    state = base64.urlsafe_b64encode(os.urandom(8)).decode().rstrip("=")
    query = {
        "client_id": CLIENT_ID, "response_type": "code", "redirect_uri": REDIRECT,
        "scope": "openid profile email", "state": state,
        "code_challenge": challenge, "code_challenge_method": "S256",
    }
    status, body, headers = call("GET", "/oauth/authorize?" + urllib.parse.urlencode(query), token=token)
    redirect = headers.get("Location") if status in (301, 302, 303, 307) else None
    if not redirect:
        # first time: consent required
        check(status == 200 and body and body.get("consent_required") is True, "first authorization asks for consent")
        status, approved, headers = call("POST", "/oauth/authorize", {"approved": True}, token=token)
        if not approved or "redirect" not in (approved or {}):
            print("      consent response:", status, (approved or {}) if isinstance(approved, dict) else approved)
        redirect = approved.get("redirect")
    check(bool(redirect), "authorization returns a redirect")
    params = urllib.parse.parse_qs(urllib.parse.urlparse(redirect).query)
    if "code" not in params:
        print("      redirect parameters:", {k: v[0] for k, v in params.items()})
    check(params.get("state", [""])[0] == state, "state is echoed")
    code = params.get("code", [None])[0]
    check(bool(code), "authorization code issued")

    print("== token exchange ==")
    form = {
        "grant_type": "authorization_code", "code": code, "redirect_uri": REDIRECT,
        "code_verifier": verifier, "client_id": CLIENT_ID,
    }
    headers = {}
    if SECRET:
        basic = base64.b64encode(f"{CLIENT_ID}:{SECRET}".encode()).decode()
        secret_form = {k: v for k, v in form.items() if k != "client_id"}
        status, tokens, _ = call("POST", "/oauth/token", secret_form, form=True, basic=basic)
    else:
        status, tokens, _ = call("POST", "/oauth/token", form, form=True)
    if not tokens or not tokens.get("access_token"):
        print("      token endpoint response:", status, tokens)
    check(bool(tokens and tokens.get("access_token")), "access token issued")
    check(bool(tokens.get("id_token")), "id_token issued")
    check(bool(tokens.get("refresh_token")), "refresh token issued")

    print("== verify id_token against JWKS ==")
    _, jwks, _ = call("GET", "/jwks")
    claims = verify_id_token(tokens["id_token"], jwks) if tokens.get("id_token") else None
    check(claims is not None, "id_token signature verifies with the published keys")
    if claims:
        check(claims.get("aud") == CLIENT_ID, "aud matches the client id")
        check(claims.get("iss") == disc["issuer"], "iss matches discovery")

    print("== userinfo ==")
    _, info, _ = call("GET", "/userinfo", token=tokens["access_token"])
    check(info and info.get("sub") == claims.get("sub"), "userinfo returns the same subject")

    print("== refresh rotation ==")
    refresh_form = {"grant_type": "refresh_token", "refresh_token": tokens["refresh_token"]}
    if SECRET:
        refresh_basic = base64.b64encode(f"{CLIENT_ID}:{SECRET}".encode()).decode()
        status, refreshed, _ = call("POST", "/oauth/token", refresh_form, form=True, basic=refresh_basic)
    else:
        refresh_form["client_id"] = CLIENT_ID
        status, refreshed, _ = call("POST", "/oauth/token", refresh_form, form=True)
    check(bool(refreshed and refreshed.get("access_token")), "refresh token exchanges for a new access token")
    if refreshed and refreshed.get("refresh_token"):
        check(refreshed["refresh_token"] != tokens["refresh_token"], "refresh token is rotated")

    print(f"\nRESULT: pass={PASS} fail={FAIL}")
    return 0 if FAIL == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
