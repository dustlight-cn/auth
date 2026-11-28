"""Download an encrypted dump from S3, decrypt it and restore it with pg_restore.

    python3 restore_from_s3.py <object-key> <target-database>

Environment: AUTH_BACKUP_KEY, AUTH_S3_* (endpoint/region/bucket/access/secret),
PGHOST, PGUSER, PGPASSWORD.
"""
import datetime
import hashlib
import hmac
import os
import subprocess
import sys
import tempfile
import urllib.parse
import urllib.request

from cryptography.hazmat.primitives.ciphers.aead import AESGCM


def sign(key: bytes, msg: str) -> bytes:
    return hmac.new(key, msg.encode(), hashlib.sha256).digest()


def download(obj: str) -> bytes:
    endpoint = os.environ["AUTH_S3_ENDPOINT"].rstrip("/")
    host = urllib.parse.urlparse(endpoint).netloc
    bucket = os.environ["AUTH_S3_BUCKET"]
    region = os.environ["AUTH_S3_REGION"]
    now = datetime.datetime.utcnow()
    amz = now.strftime("%Y%m%dT%H%M%SZ")
    date = now.strftime("%Y%m%d")
    uri = "/" + urllib.parse.quote(obj, safe="/-_.~")
    ph = hashlib.sha256(b"").hexdigest()
    headers = {"host": f"{bucket}.{host}", "x-amz-content-sha256": ph, "x-amz-date": amz}
    signed = ";".join(sorted(headers))
    ch = "".join(f"{k}:{headers[k]}\n" for k in sorted(headers))
    cr = f"GET\n{uri}\n\n{ch}\n{signed}\n{ph}"
    scope = f"{date}/{region}/s3/aws4_request"
    sts = "AWS4-HMAC-SHA256\n" + amz + "\n" + scope + "\n" + hashlib.sha256(cr.encode()).hexdigest()
    k = sign(("AWS4" + os.environ["AUTH_S3_SECRET_KEY"]).encode(), date)
    k = sign(k, region)
    k = sign(k, "s3")
    k = sign(k, "aws4_request")
    sig = hmac.new(k, sts.encode(), hashlib.sha256).hexdigest()
    auth = (f"AWS4-HMAC-SHA256 Credential={os.environ['AUTH_S3_ACCESS_KEY']}/{scope}, "
            f"SignedHeaders={signed}, Signature={sig}")
    request = urllib.request.Request(
        f"https://{bucket}.{host}{uri}",
        headers={"Host": headers["host"], "x-amz-content-sha256": ph,
                 "x-amz-date": amz, "Authorization": auth},
    )
    with urllib.request.urlopen(request, timeout=120) as response:
        return response.read()


def list_objects(prefix: str) -> list[tuple[str, str]]:
    """Return (key, last_modified) for every object under prefix."""
    import re
    endpoint = os.environ["AUTH_S3_ENDPOINT"].rstrip("/")
    host = urllib.parse.urlparse(endpoint).netloc
    bucket = os.environ["AUTH_S3_BUCKET"]
    region = os.environ["AUTH_S3_REGION"]
    now = datetime.datetime.utcnow()
    amz = now.strftime("%Y%m%dT%H%M%SZ")
    date = now.strftime("%Y%m%d")
    query = "&".join([
        "list-type=2",
        "prefix=" + urllib.parse.quote(prefix, safe=""),
        "max-keys=100",
    ])
    ph = hashlib.sha256(b"").hexdigest()
    headers = {"host": f"{bucket}.{host}", "x-amz-content-sha256": ph, "x-amz-date": amz}
    signed = ";".join(sorted(headers))
    ch = "".join(f"{k}:{headers[k]}\n" for k in sorted(headers))
    cr = f"GET\n/\n{query}\n{ch}\n{signed}\n{ph}"
    scope = f"{date}/{region}/s3/aws4_request"
    sts = "AWS4-HMAC-SHA256\n" + amz + "\n" + scope + "\n" + hashlib.sha256(cr.encode()).hexdigest()
    k = sign(("AWS4" + os.environ["AUTH_S3_SECRET_KEY"]).encode(), date)
    k = sign(k, region)
    k = sign(k, "s3")
    k = sign(k, "aws4_request")
    sig = hmac.new(k, sts.encode(), hashlib.sha256).hexdigest()
    auth = (f"AWS4-HMAC-SHA256 Credential={os.environ['AUTH_S3_ACCESS_KEY']}/{scope}, "
            f"SignedHeaders={signed}, Signature={sig}")
    request = urllib.request.Request(
        f"https://{bucket}.{host}/?{query}",
        headers={"Host": headers["host"], "x-amz-content-sha256": ph,
                 "x-amz-date": amz, "Authorization": auth},
    )
    with urllib.request.urlopen(request, timeout=60) as response:
        body = response.read().decode()
    found = re.findall(r"<Key>([^<]+)</Key>\s*<LastModified>([^<]+)</LastModified>", body)
    return [(k, m) for k, m in found]


def main() -> int:
    obj, database = sys.argv[1], sys.argv[2]
    if obj == "latest":
        objects = list_objects("auth-backups/")
        if not objects:
            print("no backups found under auth-backups/")
            return 3
        objects.sort(key=lambda pair: pair[1])
        obj = objects[-1][0]
        print(f"latest backup: {obj}")
    blob = download(obj)
    key = bytes.fromhex(os.environ["AUTH_BACKUP_KEY"])
    plain = AESGCM(key).decrypt(blob[:12], blob[12:], None)
    print(f"downloaded {obj}: {len(blob)} bytes, decrypted {len(plain)} bytes")
    with tempfile.NamedTemporaryFile(suffix=".dump", delete=False) as fh:
        fh.write(plain)
        path = fh.name
    subprocess.run(["pg_restore", "-d", database, "--no-owner", "--no-privileges", path], check=True)
    print(f"restored into {database}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
