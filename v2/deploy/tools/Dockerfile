# Operations toolbox: S3 upload/download (SigV4), AES-GCM decryption and psql/pg_restore.
FROM python:3.11-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends postgresql-client ca-certificates \
 && rm -rf /var/lib/apt/lists/*
RUN pip install --no-cache-dir cryptography
COPY backup_upload.py restore_from_s3.py check_media.py /tools/
WORKDIR /tools
