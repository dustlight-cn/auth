"""Verify that every media key referenced by the database still exists in object storage.

    python3 check_media.py

Reads `users.avatar_key`, `apps.logo_key` and the `site_icon` setting, then HEADs each object.
Exits non-zero when something is missing, so a CronJob can surface it as a failure.
"""
import datetime
import hashlib
import hmac
import json
import os
import subprocess
import urllib.error
import urllib.parse
import urllib.request

REGION = os.environ.get("AUTH_S3_REGION", "ap-guangzhou")
BUCKET = os.environ.get("AUTH_S3_BUCKET", "auth-1251585190")
HOST = "cos.ap-guangzhou.myqcloud.com"
ACCESS = os.environ["AUTH_S3_ACCESS_KEY"]
SECRET = os.environ["AUTH_S3_SECRET_KEY"]


def sign(key: bytes, msg: str) -> bytes:
    return hmac.new(key, msg.encode(), hashlib.sha256).digest()


def head(key: str) -> int:
    now = datetime.datetime.utcnow()
    amz = now.strftime("%Y%m%dT%H%M%SZ")
    date = now.strftime("%Y%m%d")
    uri = "/" + urllib.parse.quote(key, safe="/-_.~")
    payload_hash = hashlib.sha256(b"").hexdigest()
    headers = {"host": f"{BUCKET}.{HOST}", "x-amz-content-sha256": payload_hash, "x-amz-date": amz}
    signed = ";".join(sorted(headers))
    canonical_headers = "".join(f"{k}:{headers[k]}\n" for k in sorted(headers))
    canonical_request = f"HEAD\n{uri}\n\n{canonical_headers}\n{signed}\n{payload_hash}"
    scope = f"{date}/{REGION}/s3/aws4_request"
    string_to_sign = "AWS4-HMAC-SHA256\n" + amz + "\n" + scope + "\n" + hashlib.sha256(canonical_request.encode()).hexdigest()
    k = sign(("AWS4" + SECRET).encode(), date)
    k = sign(k, REGION)
    k = sign(k, "s3")
    k = sign(k, "aws4_request")
    signature = hmac.new(k, string_to_sign.encode(), hashlib.sha256).hexdigest()
    authorization = (
        f"AWS4-HMAC-SHA256 Credential={ACCESS}/{scope}, SignedHeaders={signed}, Signature={signature}"
    )
    request = urllib.request.Request(
        f"https://{BUCKET}.{HOST}{uri}",
        method="HEAD",
        headers={
            "Host": headers["host"],
            "x-amz-content-sha256": payload_hash,
            "x-amz-date": amz,
            "Authorization": authorization,
        },
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return response.status
    except urllib.error.HTTPError as error:
        return error.code


def psql(sql: str) -> list[str]:
    output = subprocess.run(
        ["psql", "-t", "-A", "-c", sql], check=True, capture_output=True, text=True
    ).stdout
    return [line for line in output.splitlines() if line.strip()]


def main() -> int:
    targets = []
    for row in psql("SELECT 'avatar:' || id || ':' || avatar_key FROM users WHERE avatar_key IS NOT NULL"):
        targets.append(row)
    for row in psql("SELECT 'logo:' || id || ':' || logo_key FROM apps WHERE logo_key IS NOT NULL"):
        targets.append(row)
    for row in psql("SELECT 'site:' || value::text FROM settings WHERE key = 'site_icon'"):
        raw = row.split(":", 1)[1]
        try:
            key = json.loads(raw)
        except json.JSONDecodeError:
            key = raw.strip('"')
        targets.append(f"site:0:{key}")

    missing = []
    for entry in targets:
        kind, ident, key = entry.split(":", 2)
        status = head(key)
        if status != 200:
            missing.append((kind, ident, key, status))

    print(f"checked {len(targets)} media objects, {len(missing)} missing")
    for kind, ident, key, status in missing:
        print(f"  MISSING {kind} {ident} -> {key} (HTTP {status})")
    return 1 if missing else 0


if __name__ == "__main__":
    raise SystemExit(main())
