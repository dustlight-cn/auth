# auth chart

Rust API + Vue console **with PostgreSQL and Redis bundled**, health checks, autoscaling.

```bash
helm install auth ./v2/deploy/helm/auth -n auth --create-namespace \
  --set server.publicURL=https://accounts.example.com \
  --set-file server.jwt.signingKey=signing.pem \
  --set-file server.jwt.verifierKey=verifier.pem \
  --set server.storage.s3.existingSecret=cos-credentials \
  --set ingress.enabled=true --set ingress.host=accounts.example.com \
  --set autoscaling.enabled=true
```

## What you get

| Workload | Kind | Health checks |
| --- | --- | --- |
| `*-server` | Deployment | startup + readiness + liveness on `/jwks` |
| `*-web` | Deployment | readiness + liveness on `/` |
| `*-postgres` | StatefulSet (PVC 10Gi) | startup + readiness + liveness `pg_isready` |
| `*-redis` | StatefulSet (PVC 2Gi) | startup + readiness + liveness `redis-cli ping` |

Also: Services, ServiceAccount, generated Secrets (DB/Redis passwords survive upgrades via
`lookup`), PodDisruptionBudgets, optional HPA for server and web (CPU + memory), optional
Ingress that routes `/v2 /oauth /jwks /userinfo /.well-known` to the API and everything else
to the console, and a `helm test` pod that checks both services.

## Values worth knowing

- `server.image.pullPolicy` - use `Never` when the image was imported into k3s locally;
- `server.storage.mode` - `s3` (COS/OSS/S3/MinIO) or `local`;
- `server.jwt.*` - PEM keys; provide `existingSecret` in production instead of values;
- `postgres.auth.existingSecret` / `redis.auth.existingSecret` - bring your own credentials;
- `autoscaling.enabled` - removes fixed `replicas` and adds the HPAs.

## Validation performed

```
helm lint .                                   -> 0 failed
helm template (defaults)                      -> 15 documents
helm template (ingress + hpa)                 -> 18 documents, HPA 2-6 replicas,
                                                 server/web switch to HPA-managed replicas
```
