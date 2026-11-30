#!/usr/bin/env python3
"""Transfer an application between the groups a user owns (and back to personal)."""
import json
import os
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

BASE = sys.argv[1] if len(sys.argv) > 1 else "http://auth-v2-test.dustlight.svc.cluster.local:8080"
PASS = 0
FAIL = 0


def check(ok, name):
    global PASS, FAIL
    if ok:
        PASS += 1
        print(f"  ok   {name}")
    else:
        FAIL += 1
        print(f"  FAIL {name}")


def call(method, path, body=None, token=None, expect=200):
    data = None
    headers = {}
    if body is not None:
        data = json.dumps(body).encode()
        headers["Content-Type"] = "application/json"
    if token:
        headers["Authorization"] = f"Bearer {token}"
    req = urllib.request.Request(BASE + path, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=20) as response:
            status, payload = response.status, response.read()
    except urllib.error.HTTPError as error:
        status, payload = error.code, error.read()
    text = payload.decode(errors="replace")
    if status != expect:
        raise AssertionError(f"{method} {path} expected {expect} got {status}: {text[:200]}")
    return status, text


def register(name):
    call("POST", "/v2/auth/register", {"username": name, "password": "Tq7#vLm2pR"})
    _, body = call("POST", "/v2/auth/login", {"login": name, "password": "Tq7#vLm2pR"})
    return json.loads(body)


def main():
    stamp = str(int(time.time()))[-7:]
    owner = register("move" + stamp)
    other = register("moveb" + stamp)
    owner_token = owner["access_token"]
    other_token = other["access_token"]

    def make_group(slug):
        _, body = call("POST", "/v2/groups", {"slug": slug, "name": slug}, token=owner_token)
        return int(json.loads(body)["gid"])

    g1 = make_group("move-a-" + stamp)
    g2 = make_group("move-b-" + stamp)
    g3 = make_group("move-c-" + stamp)

    print("== create in a group, move to another ==")
    _, body = call(
        "POST",
        f"/v2/groups/{g1}/apps",
        {"name": "moving", "redirect_uris": ["https://example.com/cb"], "scopes": ["openid"]},
        token=owner_token,
    )
    app = json.loads(body)
    aid = app["aid"]
    check(app["owner"]["type"] == "group" and int(app["owner"]["id"]) == g1, "app starts in the first group")

    call("PATCH", f"/v2/apps/{aid}", {"group_id": g2}, token=owner_token)
    _, body = call("GET", f"/v2/apps/{aid}", token=owner_token)
    moved = json.loads(body)
    check(moved["owner"]["type"] == "group" and int(moved["owner"]["id"]) == g2, "app moved to the second group")

    _, body = call("GET", f"/v2/groups/{g1}/apps", token=owner_token)
    check(all(item["aid"] != aid for item in json.loads(body)["items"]), "app gone from the old group")
    _, body = call("GET", f"/v2/groups/{g2}/apps", token=owner_token)
    check(any(item["aid"] == aid for item in json.loads(body)["items"]), "app listed in the new group")

    print("== same group and unknown group are rejected ==")
    call("PATCH", f"/v2/apps/{aid}", {"group_id": g2}, token=owner_token, expect=400)
    check(True, "moving to the same group is rejected")
    call("PATCH", f"/v2/apps/{aid}", {"group_id": 999999999}, token=owner_token, expect=400)
    check(True, "moving to an unknown group is rejected")

    print("== permissions ==")
    _, body = call("GET", "/v2/me", token=other_token)
    other_uid = int(json.loads(body)["uid"])
    call("PUT", f"/v2/groups/{g1}/members/{other_uid}", {"role": "member"}, token=owner_token)
    call("PATCH", f"/v2/apps/{aid}", {"name": "hijack"}, token=other_token, expect=403)
    check(True, "a plain member of the old group cannot edit the app")
    call("PUT", f"/v2/groups/{g3}/members/{other_uid}", {"role": "member"}, token=owner_token)
    call("PATCH", f"/v2/apps/{aid}", {"group_id": g3}, token=other_token, expect=403)
    check(True, "a member (not owner) of the target group cannot move the app")

    print("== personal <-> group ==")
    call("PATCH", f"/v2/apps/{aid}", {"group_id": 0}, token=owner_token)
    _, body = call("GET", f"/v2/apps/{aid}", token=owner_token)
    personal = json.loads(body)
    check(personal["owner"]["type"] == "user" and int(personal["owner"]["id"]) == int(owner["user"]["uid"]), "app moved to the caller")
    _, body = call("GET", "/v2/apps", token=owner_token)
    check(any(item["aid"] == aid for item in json.loads(body)["items"]), "personal app listed under my apps")

    call("PATCH", f"/v2/apps/{aid}", {"group_id": g1}, token=owner_token)
    _, body = call("GET", f"/v2/apps/{aid}", token=owner_token)
    check(json.loads(body)["owner"]["type"] == "group", "personal app can move back into a group")

    print("== cleanup ==")
    call("DELETE", f"/v2/apps/{aid}", token=owner_token)
    for gid in (g1, g2, g3):
        call("DELETE", f"/v2/groups/{gid}", token=owner_token)
    check(True, "cleaned up")

    print(f"\nRESULT: pass={PASS} fail={FAIL}")
    sys.exit(1 if FAIL else 0)


main()