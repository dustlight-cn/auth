# auth Helm chart

Dustlight Auth v2：Rust API + 可选的控制台容器，默认自带 PostgreSQL 17 与 Redis 7。

```bash
helm install auth ./v2/deploy/helm/auth -n auth --create-namespace \
  --set server.publicURL=https://auth.example.com \
  --set ingress.enabled=true --set ingress.host=auth.example.com \
  --set-file server.jwt.signingKey=jwt-signing.pem \
  --set-file server.jwt.verifierKey=jwt-verifier.pem \
  --set server.storage.s3.existingSecret=cos-credentials
```

## 部署了什么

| 工作负载 | 类型 | 说明 |
| --- | --- | --- |
| `<release>-server` | Deployment | API；startup / readiness / liveness 探针走 `/healthz` 与 `/readyz` |
| `<release>-web` | Deployment | 控制台容器，`web.enabled=false` 时不创建 |
| `<release>-postgres` | StatefulSet | PostgreSQL 17，PVC 默认 10Gi，`pg_isready` 探针 |
| `<release>-redis` | StatefulSet | Redis 7，PVC 默认 2Gi，`redis-cli ping` 探针 |

此外还有：Service、ServiceAccount、自动生成并跨升级保留的数据库/Redis 密码 Secret、
PodDisruptionBudget、可选的 HPA、可选的 Ingress、`helm test` 用的连通性 Pod。

## 两种部署形态

**A. 控制台容器**（默认）

```yaml
web:
  enabled: true
ingress:
  enabled: true
  serveWeb: true     # / 走控制台，/v2 /oauth /userinfo /jwks /.well-known 走 API
  host: auth.example.com
```

**B. 控制台放 CDN / 对象存储**（推荐，生产在用）

```yaml
web:
  enabled: false
ingress:
  enabled: true
  serveWeb: false    # 这个域名只留 API
  host: auth.example.com
server:
  consoleUrl: https://accounts.example.com   # 未登录访问 /oauth/authorize 时 302 到这里
```

静态文件构建与上传见根目录 README 和 [`docs/STATIC-CONSOLE.md`](../../../../docs/STATIC-CONSOLE.md)。

## 关键 values

| Key | 默认 | 说明 |
| --- | --- | --- |
| `server.replicaCount` | `2` | API 副本数 |
| `server.publicURL` | `https://auth.example.com` | 对外基址，用于发现文档与 issuer；生产必须设置 |
| `server.consoleUrl` | `""` | 控制台地址；控制台独立部署时设置 |
| `server.image.repository` / `tag` | `hansin197/auth-server:2.0.0` | API 镜像 |
| `server.jwt.existingSecret` | `""` | 包含 `signing-key` / `verifier-key` 的 Secret；也可用 `signingKey` / `verifierKey` 直接传 PEM |
| `server.storage.mode` | `s3` | `s3` 或 `local` |
| `server.storage.s3.existingSecret` | `""` | 包含 `access-key` / `secret-key` 的 Secret |
| `server.storage.publicUrl` | `""` | 图片的公开前缀（CDN/桶域名）；空则返回 S3 预签名 URL |
| `server.mail.*` | `log` | `log` 只写日志；`smtp` 需要 host/from/密码 |
| `server.sms.*` | 关闭 | 腾讯云短信（Secret 里放 `secret-id` / `secret-key`） |
| `web.enabled` | `true` | 是否部署控制台容器（镜像 `hansin197/auth-console:2.0.0`） |
| `ingress.acmeService` | `""` | 处理 `/.well-known/acme-challenge` 的 Service（如 lego），空则不加该 path |
| `autoscaling.enabled` | `false` | API HPA（CPU 70% / 内存 80%，2–6 副本） |
| `podDisruptionBudget.enabled` | `true` | `minAvailable: 1` |

密码与密钥都可以用 `existingSecret` 接管；chart 不会覆盖已存在的 Secret。

## 密钥

```bash
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out jwt-signing.pem
openssl rsa -in jwt-signing.pem -pubout -out jwt-verifier.pem

kubectl -n auth create secret generic auth-jwt \
  --from-file=signing-key=jwt-signing.pem \
  --from-file=verifier-key=jwt-verifier.pem
```

```yaml
server:
  jwt:
    existingSecret: auth-jwt
```

## 安装后

```bash
helm test auth -n auth
kubectl -n auth port-forward svc/auth 8080:8080
curl -s localhost:8080/readyz
curl -s localhost:8080/.well-known/openid-configuration | head
```

首次启动会自动执行 SQL migrations。升级用 `helm upgrade auth ./v2/deploy/helm/auth -n auth -f my-values.yaml`，
数据库和 Redis 的 PVC 不会重建。
