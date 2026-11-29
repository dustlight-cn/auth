"""Error envelope: malformed requests must answer with the project JSON shape.

    python3 tests/errors.py <base-url>
"""
import json
import socket
import sys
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


def raw(method, path, data=None, headers=None):
    req = urllib.request.Request(BASE + path, data=data, headers=headers or {}, method=method)
    try:
        with urllib.request.urlopen(req, timeout=20) as response:
            return response.status, response.headers.get("content-type") or "", response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.headers.get("content-type") or "", error.read()


def envelope(body):
    try:
        payload = json.loads(body)
    except Exception:
        return None
    return payload if "code" in payload and "message" in payload else None


def main():
    print("== malformed requests ==")
    status, ctype, body = raw("POST", "/v2/auth/login", b"{not json", {"Content-Type": "application/json"})
    check(status == 400 and "json" in ctype and envelope(body), f"invalid JSON -> {status}")

    status, ctype, body = raw("POST", "/v2/auth/login", b"login=root", {"Content-Type": "text/plain"})
    check(status == 400 and envelope(body), f"wrong content type -> {status}")

    status, ctype, body = raw("GET", "/v2/me", None, {"Authorization": "Bearer garbage"})
    check(status == 401 and envelope(body), f"bad bearer token -> {status}")

    status, ctype, body = raw("DELETE", "/v2/auth/login")
    check(status == 405 and envelope(body), f"wrong method -> {status}")

    status, ctype, body = raw("GET", "/definitely-not-here")
    check(status == 404 and envelope(body), f"unknown path -> {status}")

    status, ctype, body = raw("PATCH", "/v2/me", b"x", {"Content-Type": "application/json"})
    check(status == 401 and envelope(body), f"unauthenticated write -> {status}")

    print("== oversized body ==")
    import time
    probe = "errprobe%d" % (int(time.time()) % 1000000)
    raw("POST", "/v2/auth/register",
        json.dumps({"username": probe, "password": "Tq7#vLm2pR"}).encode(),
        {"Content-Type": "application/json"})
    _, _, login_body = raw("POST", "/v2/auth/login",
                           json.dumps({"login": probe, "password": "Tq7#vLm2pR"}).encode(),
                           {"Content-Type": "application/json"})
    token = json.loads(login_body)["access_token"] if login_body[:1] == b"{" else None
    if token:
        parsed = urllib.parse.urlparse(BASE)
        host, port = parsed.hostname, parsed.port or 80
        connection = socket.create_connection((host, port), timeout=10)
        connection.sendall((
            "PATCH /v2/me HTTP/1.1\r\nHost: test\r\nContent-Type: application/json\r\n"
            f"Content-Length: 3000000\r\nAuthorization: Bearer {token}\r\n\r\n"
        ).encode())
        connection.settimeout(5)
        data = b""
        try:
            while b"\r\n\r\n" not in data:
                chunk = connection.recv(4096)
                if not chunk:
                    break
                data += chunk
            data += connection.recv(4096)
        except Exception:
            pass
        connection.close()
        head, _, body = data.partition(b"\r\n\r\n")
        status_line = head.split(b"\r\n")[0].decode(errors="replace")
        ok = ("413" in status_line) and envelope(body) is not None
        check(ok, "3 MB body -> " + status_line)
    else:
        print("  skip (could not sign in)")

    print(f"\nRESULT: pass={PASS} fail={FAIL}")
    return 0 if FAIL == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
