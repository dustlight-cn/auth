"""Encrypt and upload a database dump to S3 compatible storage.

    python3 backup_upload.py <file>

Environment:
    AUTH_BACKUP_KEY     64 hex characters (32-byte AES-256 key)
    AUTH_S3_ENDPOINT    https://cos.ap-guangzhou.myqcloud.com
    AUTH_S3_REGION      ap-guangzhou
    AUTH_S3_BUCKET      auth-1251585190
    AUTH_S3_PREFIX      auth-backups/
    AUTH_S3_ACCESS_KEY / AUTH_S3_SECRET_KEY

The uploaded object is the AES-256-GCM ciphertext (nonce prepended) with a `.enc` suffix.
"""
import datetime
import hashlib
import hmac
import os
import sys
import urllib.parse
import urllib.request

from cryptography.hazmat.primitives.ciphers.aead import AESGCM


def sign(key: bytes, msg: str) -> bytes:
    return hmac.new(key, msg.encode(), hashlib.sha256).digest()


def upload(endpoint: str, region: str, bucket: str, key: str, body: bytes) -> int:
    endpoint = endpoint.rstrip("/")
    host = urllib.parse.urlparse(endpoint).netloc
    now = datetime.datetime.utcnow()
    amz_date = now.strftime("%Y%m%dT%H%M%SZ")
    date = now.strftime("%Y%m%d")
    canonical_uri = "/" + urllib.parse.quote(key, safe="/-_.~")
    payload_hash = hashlib.sha256(body).hexdigest()
    headers = {
        "host": f"{bucket}.{host}",
        "x-amz-content-sha256": payload_hash,
        "x-amz-date": amz_date,
    }
    signed_headers = ";".join(sorted(headers))
    canonical_headers = "".join(f"{k}:{headers[k]}\n" for k in sorted(headers))
    canonical_request = f"PUT\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
    scope = f"{date}/{region}/s3/aws4_request"
    string_to_sign = (
        "AWS4-HMAC-SHA256\n" + amz_date + "\n" + scope + "\n"
        + hashlib.sha256(canonical_request.encode()).hexdigest()
    )
    secret = os.environ["AUTH_S3_SECRET_KEY"]
    k = sign(("AWS4" + secret).encode(), date)
    k = sign(k, region)
    k = sign(k, "s3")
    k = sign(k, "aws4_request")
    signature = hmac.new(k, string_to_sign.encode(), hashlib.sha256).hexdigest()
    authorization = (
        f"AWS4-HMAC-SHA256 Credential={os.environ['AUTH_S3_ACCESS_KEY']}/{scope}, "
        f"SignedHeaders={signed_headers}, Signature={signature}"
    )
    request = urllib.request.Request(
        f"{endpoint}{canonical_uri}", data=body, method="PUT",
        headers={
            "Host": headers["host"],
            "x-amz-content-sha256": payload_hash,
            "x-amz-date": amz_date,
            "Authorization": authorization,
            "Content-Type": "application/octet-stream",
        },
    )
    with urllib.request.urlopen(request, timeout=120) as response:
        return response.status


def main() -> int:
    path = sys.argv[1]
    with open(path, "rb") as fh:
        raw = fh.read()
    key = bytes.fromhex(os.environ["AUTH_BACKUP_KEY"])
    if len(key) != 32:
        print("AUTH_BACKUP_KEY must be 32 bytes (64 hex chars)")
        return 2
    nonce = os.urandom(12)
    ciphertext = AESGCM(key).encrypt(nonce, raw, None)
    name = os.path.basename(path) + ".enc"
    prefix = os.environ.get("AUTH_S3_PREFIX", "auth-backups/")
    object_key = prefix.rstrip("/") + "/" + name
    if len(sys.argv) > 2 and sys.argv[2] == "latest":
        latest_key = prefix.rstrip("/") + "/latest.dump.enc"
        upload(
            os.environ["AUTH_S3_ENDPOINT"],
            os.environ["AUTH_S3_REGION"],
            os.environ["AUTH_S3_BUCKET"],
            latest_key,
            nonce + ciphertext,
        )
        print(f"uploaded {latest_key}")
    status = upload(
        os.environ["AUTH_S3_ENDPOINT"],
        os.environ["AUTH_S3_REGION"],
        os.environ["AUTH_S3_BUCKET"],
        object_key,
        nonce + ciphertext,
    )
    print(f"uploaded {object_key} ({len(raw)} bytes -> {len(nonce) + len(ciphertext)} encrypted), status {status}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
