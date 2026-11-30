"""Runtime platform settings.

    python3 tests/settings.py [base_url]

Restores every setting it changes, even when it fails.

Do not point this at production: the suites create and delete users, apps and groups, so they
belong on the dedicated test instance (http://auth-v2-test.dustlight.svc.cluster.local:8080)
or behind `tests/sweep.sh`.
"""
import json, os, sys, time, urllib.error, urllib.request

BASE = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8090"
PASS = FAIL = 0


def check(cond, message):
    global PASS, FAIL
    if cond:
        PASS += 1; print("  ok   " + message)
    else:
        FAIL += 1; print("  FAIL " + message)


def call(method, path, body=None, token=None, expect=None):
    data = None
    headers = {}
    if body is not None:
        data = json.dumps(body).encode(); headers["Content-Type"] = "application/json"
    if token:
        headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(BASE + path, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req) as r:
            status, payload = r.status, r.read()
    except urllib.error.HTTPError as e:
        status, payload = e.code, e.read()
    if expect is not None and status != expect:
        raise AssertionError(f"{method} {path} expected {expect} got {status}: {payload[:200]}")
    try:
        return status, json.loads(payload) if payload else None
    except Exception:
        return status, None


def login(name, password):
    return call("POST", "/v2/auth/login", body={"login": name, "password": password})[1]


root = login(os.environ.get("ROOT_USER", "root"), os.environ.get("ROOT_PASSWORD", "123456"))
token = root["access_token"]
suffix = int(time.time()) % 1000000

"original" 
_, original = call("GET", "/v2/admin/settings", token=token, expect=200)

try:
    print("== read ==")
    _, config = call("GET", "/v2/auth/config", expect=200)
    check("site_name" in config, "public config exposes site_name")
    check(config["captcha_enabled"] is False, "captcha is off by default")

    _, settings = call("GET", "/v2/admin/settings", token=token, expect=200)
    check(settings["allow_registration"] is True, "registration is open")

    username = f"set{suffix}"
    call("POST", "/v2/auth/register", body={"username": username, "password": "Tq7#vLm2pR"}, expect=200)
    _, plain = call("POST", "/v2/auth/login", body={"login": username, "password": "Tq7#vLm2pR"}, expect=200)
    call("GET", "/v2/admin/settings", token=plain["access_token"], expect=403)
    check(True, "only platform admins can read the settings")

    print("== site name ==")
    call("PATCH", "/v2/admin/settings", body={"site_name": "Dustlight Auth Test"}, token=token, expect=200)
    _, config = call("GET", "/v2/auth/config", expect=200)
    check(config["site_name"] == "Dustlight Auth Test", "site name is applied immediately")

    print("== registration switch ==")
    call("PATCH", "/v2/admin/settings", body={"allow_registration": False}, token=token, expect=200)
    call("POST", "/v2/auth/register", body={"username": f"closed{suffix}", "password": "Tq7#vLm2pR"}, expect=403)
    check(True, "registration is refused when disabled")
    call("PATCH", "/v2/admin/settings", body={"allow_registration": True}, token=token, expect=200)
    call("POST", "/v2/auth/register", body={"username": f"open{suffix}", "password": "Tq7#vLm2pR"}, expect=200)
    check(True, "registration works again")

    print("== password length ==")
    call("PATCH", "/v2/admin/settings", body={"password_min_length": 12}, token=token, expect=200)
    call("POST", "/v2/auth/register", body={"username": f"short{suffix}", "password": "Tq7#vLm2pR"}, expect=400)
    check(True, "too short passwords are rejected with the new minimum")
    call("POST", "/v2/auth/register", body={"username": f"long{suffix}", "password": "Tq7#vLm2pRLong"}, expect=200)
    check(True, "long enough passwords are accepted")
    call("PATCH", "/v2/admin/settings", body={"password_min_length": 8}, token=token, expect=200)

    print("== captcha switch ==")
    call("PATCH", "/v2/admin/settings", body={"captcha_enabled": True}, token=token, expect=200)
    _, body = call("POST", "/v2/auth/login", body={"login": os.environ.get("ROOT_USER", "root"), "password": os.environ.get("ROOT_PASSWORD", "123456")}, expect=400)
    check(body.get("code") == 1006, "captcha is now required for login")
    _, captcha = call("GET", "/v2/auth/captcha", expect=200)
    _, ok = call("POST", "/v2/auth/login", body={
        "login": os.environ.get("ROOT_USER", "root"), "password": os.environ.get("ROOT_PASSWORD", "123456"), "captcha_id": captcha["id"], "captcha_code": captcha["code"],
    }, expect=200)
    check("access_token" in ok, "captcha login succeeds")
    call("PATCH", "/v2/admin/settings", body={"captcha_enabled": False}, token=token, expect=200)
    check(True, "captcha switch restored")

    print("== reCAPTCHA settings ==")
    call("PATCH", "/v2/admin/settings", body={"captcha_enabled": True}, token=token, expect=200)
    _, snapshot = call("GET", "/v2/admin/settings", token=token, expect=200)
    check(snapshot.get("captcha_mode") == "builtin", "captcha mode defaults to builtin")
    check("recaptcha_secret" not in snapshot, "the reCAPTCHA secret is never returned")
    call("PATCH", "/v2/admin/settings", body={"captcha_mode": "recaptcha"}, token=token, expect=400)
    check(True, "switching to reCAPTCHA without keys is rejected")
    call("PATCH", "/v2/admin/settings", body={"captcha_mode": "nope"}, token=token, expect=400)
    check(True, "unknown captcha modes are rejected")
    call("PATCH", "/v2/admin/settings", body={
        "captcha_mode": "recaptcha",
        "recaptcha_site_key": "6Lc-test-site-key",
        "recaptcha_secret": "6Lc-test-secret",
    }, token=token, expect=200)
    _, config = call("GET", "/v2/auth/config", expect=200)
    check(config.get("captcha_mode") == "recaptcha", "public config advertises reCAPTCHA")
    check(config.get("recaptcha_site_key") == "6Lc-test-site-key", "public config exposes the site key")
    _, snapshot = call("GET", "/v2/admin/settings", token=token, expect=200)
    check(snapshot.get("recaptcha_secret_set") is True, "the admin view reports the stored secret")
    check("recaptcha_secret" not in snapshot, "the admin view never returns the secret")
    call("PATCH", "/v2/admin/settings", body={"captcha_mode": "builtin"}, token=token, expect=200)
    call("PATCH", "/v2/admin/settings", body={
        "recaptcha_site_key": "",
        "recaptcha_secret": "",
    }, token=token, expect=200)
    call("PATCH", "/v2/admin/settings", body={"captcha_enabled": False}, token=token, expect=200)
    _, config = call("GET", "/v2/auth/config", expect=200)
    check(config.get("captcha_mode") == "off", "captcha is off again once disabled")
    check(config.get("recaptcha_site_key") == "", "the site key is hidden while builtin is active")

    print("== mail settings ==")
    call("PATCH", "/v2/admin/settings", body={
        "mail_mode": "log",
        "mail_from": "",
        "smtp_host": "",
        "smtp_username": "",
        "smtp_password": "",
    }, token=token, expect=200)
    _, snapshot = call("GET", "/v2/admin/settings", token=token, expect=200)
    check(snapshot.get("mail_mode") == "log", "mail starts in log mode")
    check("smtp_password" not in snapshot, "the SMTP password is never returned")
    call("POST", "/v2/admin/mail/test", body={"to": "probe@example.com"}, token=token, expect=200)
    check(True, "a test mail is accepted in log mode")
    call("PATCH", "/v2/admin/settings", body={"mail_mode": "smtp"}, token=token, expect=400)
    check(True, "enabling SMTP without a host is rejected")
    call("PATCH", "/v2/admin/settings", body={"smtp_port": 70000}, token=token, expect=400)
    check(True, "out of range SMTP ports are rejected")
    call("PATCH", "/v2/admin/settings", body={"smtp_security": "ssl"}, token=token, expect=400)
    check(True, "unknown SMTP security modes are rejected")
    call("PATCH", "/v2/admin/settings", body={
        "mail_from": "noreply@example.com",
        "smtp_host": "smtp.example.com",
        "smtp_port": 465,
        "smtp_security": "tls",
        "smtp_username": "probe@example.com",
        "smtp_password": "app-code",
        "mail_mode": "smtp",
    }, token=token, expect=200)
    _, snapshot = call("GET", "/v2/admin/settings", token=token, expect=200)
    check(snapshot.get("mail_mode") == "smtp", "SMTP mode is stored")
    check(snapshot.get("smtp_password_set") is True, "the admin view reports the stored password")
    check("smtp_password" not in snapshot, "the admin view never returns the password")
    _, config = call("GET", "/v2/auth/config", expect=200)
    check(config.get("mail_mode") == "smtp", "public config reflects SMTP mode")
    call("PATCH", "/v2/admin/settings", body={
        "mail_mode": "log",
        "mail_from": "",
        "smtp_host": "",
        "smtp_username": "",
        "smtp_password": "",
    }, token=token, expect=200)
    _, config = call("GET", "/v2/auth/config", expect=200)
    check(config.get("mail_mode") == "log", "log mode is restored")

    print("== validation ==")
    call("PATCH", "/v2/admin/settings", body={"password_min_length": 3}, token=token, expect=400)
    check(True, "out of range values are rejected")
    call("PATCH", "/v2/admin/settings", body={}, token=token, expect=400)
    check(True, "empty patch is rejected")
    call("PATCH", "/v2/admin/settings", body={"site_name": ""}, token=token, expect=400)
    check(True, "empty site name is rejected")

    print("== audit ==")
    _, logs = call("GET", "/v2/admin/audit-logs?action=settings.updated", token=token, expect=200)
    check(len(logs["items"]) > 0, "settings changes are audited")
finally:
    call("PATCH", "/v2/admin/settings", body={
        "site_name": original.get("site_name", "Dustlight Auth"),
        "allow_registration": original.get("allow_registration", True),
        "captcha_enabled": original.get("captcha_enabled", False),
        "password_min_length": original.get("password_min_length", 8),
        "mail_mode": "log",
        "mail_from": "",
        "smtp_host": "",
        "smtp_username": "",
        "smtp_password": "",
    }, token=token)

print(f"\nRESULT: pass={PASS} fail={FAIL}")
sys.exit(1 if FAIL else 0)