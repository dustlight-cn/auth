"""Tiny latency probe for a deployment (sequential p50/p95 plus one concurrent burst).

    python3 v2/tools/bench.py http://auth-v2-test.dustlight.svc.cluster.local:8080

It registers a throwaway user, signs in and measures GET /v2/me (a request that touches Redis,
Postgres and the session check) and GET /v2/auth/config (a Redis-only request).
"""
import json
import statistics
import sys
import time
import urllib.request
from concurrent.futures import ThreadPoolExecutor

BASE = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8090"


def call(method, path, body=None, token=None):
    data = json.dumps(body).encode() if body is not None else None
    headers = {"Content-Type": "application/json"} if data else {}
    if token:
        headers["Authorization"] = "Bearer " + token
    request = urllib.request.Request(BASE + path, data=data, headers=headers, method=method)
    with urllib.request.urlopen(request, timeout=15) as response:
        return response.status, response.read()


def main():
    name = "bench%d" % (int(time.time()) % 10000000)
    call("POST", "/v2/auth/register", {"username": name, "password": "Tq7#vLm2pR"})
    _, body = call("POST", "/v2/auth/login", {"login": name, "password": "Tq7#vLm2pR"})
    token = json.loads(body)["access_token"]

    def timed(path):
        start = time.perf_counter()
        status, _ = call("GET", path, token=token)
        return status, (time.perf_counter() - start) * 1000

    for path in ("/v2/me", "/v2/auth/config"):
        samples = [timed(path) for _ in range(60)]
        latency = sorted(ms for _, ms in samples)
        print(f"{path:18} avg={statistics.mean(latency):5.1f}ms  p50={latency[30]:5.1f}ms  "
              f"p95={latency[57]:5.1f}ms  max={latency[-1]:5.1f}ms  status={sorted({s for s, _ in samples})}")

    with ThreadPoolExecutor(max_workers=10) as pool:
        results = list(pool.map(lambda _: timed("/v2/me"), range(100)))
    latency = sorted(ms for _, ms in results)
    print(f"{'concurrency 10':18} avg={statistics.mean(latency):5.1f}ms  p95={latency[95]:5.1f}ms  "
          f"max={latency[-1]:5.1f}ms  status={sorted({s for s, _ in results})}")


if __name__ == "__main__":
    main()
