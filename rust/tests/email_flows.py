"""Email verification-code flows, exercised without an SMTP server.

The API stores the code together with the target address in Redis; the transport is only
used to deliver it. These tests seed the Redis records directly, which validates the exact
server-side logic used by `PUT /v1/user/email`, `POST /v1/user` and `PUT /v1/password`
without needing a mail server.

    python3 tests/email_flows.py
"""
import base64
import json
import os
import socket
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

BASE = os.environ.get("AUTH_BASE", "http://auth-rust.agent.svc.cluster.local")
REDIS = os.environ.get("REDIS_ADDR", "redis:6379")


def redis_cmd(*args):
    payload = ("*%d\r\n" % len(args)).encode()
    for arg in args:
        data = arg.encode()
        payload += b"$%d\r\n%s\r\n" % (len(data), data)
    host, port = REDIS.split(":")
    with socket.create_connection((host, int(port)), timeout=5) as sock:
        sock.sendall(payload)
        return sock.recv(65536)


def seed_code(key, code, target, ttl_ms=300000):
    value = json.dumps({"code": code, "target": target,
                        "expires_at": int(time.time() * 1000) + ttl_ms})
    redis_cmd("SET", key, value, "PX", str(ttl_ms))


def http(method, path, params=None, token=None):
    url = BASE + path + ("?" + urllib.parse.urlencode(params, doseq=True) if params else "")
    headers = {"Authorization": "Bearer " + token} if token else {}
    req = urllib.request.Request(url, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req) as resp:
            return resp.status, resp.read()
    except urllib.error.HTTPError as e:
        return e.code, e.read()


def expect(method, path, params=None, token=None, want=200):
    status, body = http(method, path, params, token)
    if status != want:
        raise AssertionError("%s %s -> %s %s" % (method, path, status, body[:300]))
    return body


def admin_token():
    body = urllib.parse.urlencode({"grant_type": "client_credentials"}).encode()
    req = urllib.request.Request(BASE + "/v1/oauth/token", data=body, method="POST")
    req.add_header("Content-Type", "application/x-www-form-urlencoded")
    req.add_header("Authorization", "Basic " + base64.b64encode(b"default:").decode())
    with urllib.request.urlopen(req) as resp:
        return json.loads(resp.read())["access_token"]


def main():
    token = admin_token()
    suffix = int(time.time()) % 1000000
    email = "mail%d@example.com" % suffix
    new_email = "mail%d-new@example.com" % suffix
    username = "mail%06d" % suffix

    # 1. registration with an email code
    seed_code("CAPTCHA_CODE:Register", "222222", email)
    user = json.loads(expect("POST", "/v1/user",
                             {"username": username, "password": "123456", "code": "222222"}))
    uid = int(user["uid"])
    assert user["email"] == email and user["phone"] is None, user
    assert json.loads(expect("GET", "/v1/email/" + urllib.parse.quote(email))) is True
    print("email registration ok, uid", uid)

    # 2. change the e-mail from the account page (password + user scoped code)
    status, body = http("POST", "/v1/token", {"username": username, "password": "123456",
                                              "g-recaptcha-response": "x"})
    utoken = json.loads(body)["access_token"]
    seed_code("CAPTCHA_CODE:%d:ChangeEmail" % uid, "111111", new_email)
    expect("PUT", "/v1/user/email", {"password": "123456", "code": "111111"}, token=utoken)
    assert json.loads(expect("GET", "/v1/email/" + urllib.parse.quote(new_email))) is True
    print("change email ok")

    # 3. reset the password with an email code
    seed_code("CAPTCHA_CODE:ResetPassword", "333333", new_email)
    expect("PUT", "/v1/password", {"password": "zzz123456", "code": "333333"})
    status, _ = http("POST", "/v1/token", {"username": username, "password": "zzz123456",
                                           "g-recaptcha-response": "x"})
    assert status == 200, status
    print("reset password by email ok")

    # 4. a code issued for another address must not work
    seed_code("CAPTCHA_CODE:ResetPassword", "444444", "someone-else@example.com")
    expect("PUT", "/v1/password", {"password": "nope123456", "code": "444444"}, want=400)
    print("code/target binding enforced")

    expect("DELETE", "/v1/users/%d" % uid, token=token)
    print("RESULT: ok")


if __name__ == "__main__":
    sys.exit(main())