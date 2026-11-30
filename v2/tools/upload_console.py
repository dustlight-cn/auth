"""Upload a built console (dist/) to S3-compatible object storage.

    AUTH_S3_ACCESS_KEY=... AUTH_S3_SECRET_KEY=... python3 upload_console.py dist console-v2/ https://auth.dustlight.cn

The console is a static SPA: `index.html`, hashed assets under `assets/`, and a runtime
`config.js` that tells it where the API lives. Deep links need the bucket/CDN to fall back to
index.html (COS static website "error document" or a CDN rule), otherwise use the hash router.
"""
import datetime
import hashlib
import hmac
import mimetypes
import os
import pathlib
import sys
import urllib.request

REGION = os.environ.get("AUTH_S3_REGION", "ap-guangzhou")
BUCKET = os.environ.get("AUTH_S3_BUCKET", "auth-1251585190")
HOST = f"cos.{REGION}.myqcloud.com"
ACCESS = os.environ["AUTH_S3_ACCESS_KEY"]
SECRET = os.environ["AUTH_S3_SECRET_KEY"]


def sign(key: bytes, msg: str) -> bytes:
    return hmac.new(key, msg.encode(), hashlib.sha256).digest()


def put(key: str, body: bytes, content_type: str, cache: str) -> int:
    now = datetime.datetime.utcnow()
    amz = now.strftime("%Y%m%dT%H%M%SZ")
    date = now.strftime("%Y%m%d")
    uri = "/" + urllib.parse.quote(key, safe="/-_.~")
    payload_hash = hashlib.sha256(body).hexdigest()
    headers = {
        "cache-control": cache,
        "content-type": content_type,
        "host": f"{BUCKET}.{HOST}",
        "x-amz-content-sha256": payload_hash,
        "x-amz-date": amz,
    }
    signed = ";".join(sorted(headers))
    canonical_headers = "".join(f"{k}:{headers[k]}\n" for k in sorted(headers))
    canonical_request = f"PUT\n{uri}\n\n{canonical_headers}\n{signed}\n{payload_hash}"
    scope = f"{date}/{REGION}/s3/aws4_request"
    string_to_sign = (
        "AWS4-HMAC-SHA256\n" + amz + "\n" + scope + "\n" + hashlib.sha256(canonical_request.encode()).hexdigest()
    )
    k = sign(("AWS4" + SECRET).encode(), date)
    k = sign(k, REGION)
    k = sign(k, "s3")
    k = sign(k, "aws4_request")
    signature = hmac.new(k, string_to_sign.encode(), hashlib.sha256).hexdigest()
    authorization = f"AWS4-HMAC-SHA256 Credential={ACCESS}/{scope}, SignedHeaders={signed}, Signature={signature}"
    request = urllib.request.Request(
        f"https://{BUCKET}.{HOST}{uri}",
        data=body,
        method="PUT",
        headers={
            "Host": headers["host"],
            "x-amz-content-sha256": payload_hash,
            "x-amz-date": amz,
            "Content-Type": content_type,
            "Cache-Control": cache,
            "Authorization": authorization,
        },
    )
    with urllib.request.urlopen(request, timeout=60) as response:
        return response.status


def main() -> int:
    dist = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "dist")
    prefix = (sys.argv[2] if len(sys.argv) > 2 else "").strip("/")
    api_base = sys.argv[3] if len(sys.argv) > 3 else ""
    router = sys.argv[4] if len(sys.argv) > 4 else ""
    if prefix:
        prefix += "/"
    files = [p for p in dist.rglob("*") if p.is_file()]
    uploaded = 0
    for path in sorted(files):
        rel = path.relative_to(dist).as_posix()
        key = prefix + rel
        if rel == "config.js":
            continue
        content_type = mimetypes.guess_type(rel)[0] or "application/octet-stream"
        cache = "no-cache" if rel.endswith(".html") else "public, max-age=31536000, immutable"
        put(key, path.read_bytes(), content_type, cache)
        uploaded += 1
    parts = [f'apiBase: "{api_base}"']
    if router:
        parts.append(f'router: "{router}"')
    config = "window.__AUTH_CONFIG__ = { " + ", ".join(parts) + " };\n"
    put(prefix + "config.js", config.encode(), "application/javascript", "no-cache")
    print(f"uploaded {uploaded} files + config.js to s3://{BUCKET}/{prefix}")
    return 0


if __name__ == "__main__":
    import urllib.parse  # noqa: E402  (kept close to use)
    raise SystemExit(main())