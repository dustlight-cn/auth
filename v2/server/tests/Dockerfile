# Image used by the nightly API sweep CronJob. Runs the same suites as `sweep.sh`.
FROM python:3.11-slim
RUN pip install --no-cache-dir cryptography
COPY . /tests
WORKDIR /tests
ENTRYPOINT ["bash", "/tests/sweep.sh"]
