"""Verification-code flows (registration / password reset / phone change).

The server stores every issued code in Redis (`CAPTCHA_CODE:<name>` /
`CAPTCHA_CODE:<uid>:<name>`) together with the email/phone it was sent to, so this test reads
the code back from Redis instead of relying on the SMS/email transport.

    python3 tests/code_flows.py            # runs all three flows
    python3 tests/code_flows.py cleanup    # removes the created user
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
STATE = "/tmp/code_flows_state.json"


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


def redis_get(key):
    host, port = REDIS.split(":")
    payload = ("*2\r\n$3\r\nGET\r\n$%d\r\n%s\r\n" % (len(key), key)).encode()
    with socket.create_connection((host, int(port)), timeout=5) as sock:
        sock.sendall(payload)
        data = b""
        while not data.endswith(b"\r\n") or data.startswith(b"$") and b"\r\n" not in data[1:]:
            chunk = sock.recv(4096)
            if not chunk:
                break
            data += chunk
            if data.startswith(b"$") and data.count(b"\r\n") >= 2:
                break
    if not data.startswith(b"$") or data.startswith(b"$-1"):
        return None
    size = int(data[1:data.index(b"\r\n")])
    body = data[data.index(b"\r\n") + 2:]
    while len(body) < size:
        with socket.create_connection((host, int(port)), timeout=5) as sock:
            sock.sendall(b"*1\r\n$4\r\nPING\r\n")
        break
    return body[:size].decode()


def code_from_redis(key):
    raw = redis_get(key)
    if not raw:
        raise AssertionError("no code stored under %s" % key)
    return json.loads(raw)


def admin_token():
    body = urllib.parse.urlencode({"grant_type": "client_credentials"}).encode()
    req = urllib.request.Request(BASE + "/v1/oauth/token", data=body, method="POST")
    req.add_header("Content-Type", "application/x-www-form-urlencoded")
    req.add_header("Authorization", "Basic " + base64.b64encode(b"default:").decode())
    with urllib.request.urlopen(req) as resp:
        return json.loads(resp.read())["access_token"]


def run():
    username = "phone%06d" % (int(time.time()) % 1000000)
    phone = "+86138001380%02d" % (int(time.time()) % 100)
    print("username:", username, "phone:", phone)

    # 1. registration: send code, read it from Redis, register
    expect("POST", "/v1/code/registration/phone", {"phone": phone, "g-recaptcha-response": "x"})
    stored = code_from_redis("CAPTCHA_CODE:Register")
    assert stored["target"] == phone, stored
    user = json.loads(expect("POST", "/v1/user",
                             {"username": username, "password": "123456", "code": stored["code"]}))
    uid = int(user["uid"])
    assert user["phone"] == phone and user["email"] is None, user
    assert json.loads(expect("GET", "/v1/phone/" + urllib.parse.quote(phone))) is True
    print("registration flow ok, uid", uid)

    # 2. password reset by phone code
    expect("POST", "/v1/code/password/phone", {"phone": phone, "g-recaptcha-response": "x"})
    stored = code_from_redis("CAPTCHA_CODE:ResetPassword")
    expect("PUT", "/v1/password", {"password": "reset123456", "code": stored["code"]})
    status, _ = http("POST", "/v1/token", {"username": username, "password": "reset123456",
                                           "g-recaptcha-response": "x"})
    assert status == 200, status
    print("password reset flow ok")

    # 3. change phone from the account page
    status, body = http("POST", "/v1/token", {"username": username, "password": "reset123456",
                                              "g-recaptcha-response": "x"})
    token = json.loads(body)["access_token"]
    new_phone = phone + "9"
    expect("POST", "/v1/code/phone", {"phone": new_phone, "g-recaptcha-response": "x"}, token=token)
    stored = code_from_redis("CAPTCHA_CODE:%d:ChangePhone" % uid)
    # Self-service change goes through /v1/user/phone (client authority + password + code);
    # /v1/users/{uid}/phone requires the *user* to hold WRITE_USER_PHONE (admin flow).
    expect("PUT", "/v1/user/phone", {"password": "reset123456", "code": stored["code"]}, token=token)
    assert json.loads(expect("GET", "/v1/phone/" + urllib.parse.quote(new_phone))) is True
    print("change phone flow ok")

    # 4. wrong code must be rejected and consumed
    expect("PUT", "/v1/password", {"password": "whatever", "code": "000000"}, want=400)
    print("invalid code rejected")

    json.dump({"uid": uid, "username": username}, open(STATE, "w"))
    print("RESULT: ok")


def cleanup():
    state = json.load(open(STATE))
    token = admin_token()
    expect("DELETE", "/v1/users/%d" % state["uid"], token=token)
    os.remove(STATE)
    print("cleanup ok")


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "cleanup":
        cleanup()
    else:
        run()