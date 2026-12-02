<p align="center">
  <img width="480" alt="Dustlight Auth" src="https://raw.githubusercontent.com/dustlight-cn/auth/master/docs/img/auth.png"/>
</p>

<h1 align="center">Dustlight Auth</h1>

<p align="center">
  Rust + PostgreSQL 的身份与授权服务：OAuth 2.1 / OpenID Connect Provider、用户与组织、应用管理，
  外加一个可静态部署的控制台。
</p>

<p align="center">
  <a href="LICENSE"><img alt="License" src="https://img.shields.io/github/license/dustlight-cn/auth"/></a>
  <a href="https://github.com/dustlight-cn/auth/releases"><img alt="Release" src="https://img.shields.io/github/v/release/dustlight-cn/auth?include_prereleases"/></a>
</p>

> **v2（Rust + PostgreSQL）**：`v2/server` 是 API，`v2/web` 是控制台。
> v1（Java + MySQL）已经移除，需要的话见 git 历史里的 `v2.0.0` 之前的提交。

## 功能

- **OAuth 2.1 / OIDC Provider**：授权码 + PKCE（public client 强制 S256）、`client_credentials`、
  refresh token 轮换（带 60 秒重放宽限）、`form_post` 响应模式、`at_hash` / `c_hash` / `sid`、
  discovery、JWKS、userinfo、revoke、introspect、RP-initiated logout
- **用户与组织**：个人账号 + 组织（owner / member）、头像与组织 logo（S3 / COS / MinIO）、平台管理员
- **应用管理**：OAuth client 的密钥轮换、公开/机密客户端、回调地址与 scope、应用 logo、
  在「个人」和「自己拥有的组织」之间迁移、授权记录查看与撤销
- **账号安全**：密码 + 内置图形验证码（可切 Google reCAPTCHA）、邮箱/手机验证、
  通过 SMTP 或腾讯云短信找回密码、会话列表与远程登出
- **控制台**：Vue 3 + Vite + Quasar，中英双语，响应式；既能以容器部署，也能打包成静态站点放到 CDN
- **运维**：PostgreSQL + Redis、Helm chart（探针 / PDB / HPA）、`/healthz` 与 `/readyz`、
  审计日志、可选的 S3 对象存储

## 架构

```text
                       ┌──────────────────────────────┐
   浏览器 ────────────▶│ 控制台（静态：CDN / S3 / COS）│
                       └──────────────┬───────────────┘
                                      │  /v2  /oauth  /userinfo …
                       ┌──────────────▼───────────────┐
   OIDC / OAuth 客户端 ─▶│ API（axum，Rust）            │
                       └───┬──────────┬───────────┬───┘
                           │          │           │
                     PostgreSQL     Redis       S3 / COS
                     （主数据）   （令牌/会话）  （头像/logo）
```

控制台只是静态文件，真正的 API 只有一个域名；这样控制台可以走 CDN，API 单独扩容。

## 快速开始（Kubernetes + Helm）

前置：Kubernetes ≥ 1.25、Helm ≥ 3.12、一个 Ingress Controller。

```bash
# JWT 签名密钥（RS256）
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out jwt-signing.pem
openssl rsa -in jwt-signing.pem -pubout -out jwt-verifier.pem

helm install auth ./v2/deploy/helm/auth -n auth --create-namespace \
  --set server.publicURL=https://auth.example.com \
  --set ingress.enabled=true --set ingress.host=auth.example.com \
  --set ingress.tls.enabled=true --set ingress.tls.secretName=auth-tls \
  --set-file server.jwt.signingKey=jwt-signing.pem \
  --set-file server.jwt.verifierKey=jwt-verifier.pem \
  --set server.storage.s3.existingSecret=cos-credentials

helm test auth -n auth
```

镜像已发布到 Docker Hub（amd64）：

```bash
docker pull hansin197/auth-server:2.1.0   # API
docker pull hansin197/auth-console:2.1.0  # 控制台容器（可选）
```

- chart 默认自带 PostgreSQL 17 与 Redis 7（PVC 持久化，密码自动生成并在升级时保留），生产也可以
  用 `postgres.enabled=false` / `redis.enabled=false` 接外部实例
- 控制台默认随 chart 以容器部署；如果要用 CDN，见下一节
- 升级：`helm upgrade auth ./v2/deploy/helm/auth -n auth -f my-values.yaml`
- 完整参数见 [`v2/deploy/helm/auth/README.md`](v2/deploy/helm/auth/README.md)

### 控制台放到 CDN / 对象存储

```bash
# 1. chart 里关掉控制台容器，并告诉 API 控制台地址
#    web.enabled=false
#    ingress.serveWeb=false
#    server.consoleUrl=https://accounts.example.com

# 2. 构建并上传静态文件（SigV4，支持 COS / OSS / S3 / MinIO）
cd v2/web && npm ci && npm run build
cd .. && AUTH_S3_ACCESS_KEY=... AUTH_S3_SECRET_KEY=... \
  python3 tools/upload_console.py web/dist '' https://auth.example.com
```

细节（缓存头、`config.js`、history/hash 路由、CDN 刷新）见
[`docs/STATIC-CONSOLE.md`](docs/STATIC-CONSOLE.md)。

## 本地开发

```bash
# 依赖
docker run -d --name auth-pg -p 5432:5432 \
  -e POSTGRES_USER=auth -e POSTGRES_PASSWORD=auth -e POSTGRES_DB=auth_v2 postgres:17-alpine
docker run -d --name auth-redis -p 6379:6379 redis:7-alpine

# API（Rust 1.85+，启动时自动跑 migrations）
cd v2/server
DATABASE_URL=postgres://auth:auth@127.0.0.1:5432/auth_v2 \
REDIS_URL=redis://127.0.0.1:6379/1 \
cargo run

# 控制台（Vite 代理 /v2 /oauth /userinfo /jwks /.well-known 到后端）
cd v2/web
npm ci
BACKEND_URL=http://127.0.0.1:8080 npm run dev
```

默认监听 `0.0.0.0:8080`，配置项与全部环境变量见 [`v2/server/config.yaml`](v2/server/config.yaml)。
生产前请替换 `jwt.signing_key`（空值会使用内置开发密钥并在启动时告警）。

## 测试

```bash
# API 回归（13 个套件，251 项）：默认指向集群内测试实例，也可以传 base URL
bash v2/server/tests/sweep.sh
bash v2/server/tests/smoke.py http://127.0.0.1:8080

# Rust 单元测试 / lint / 格式
cd v2/server && cargo test && cargo clippy -- -D warnings && cargo fmt --check

# 控制台门禁（禁止 inline style）
cd v2/web && npm run lint:styles
```

## OIDC 接入

发现文档：`https://auth.example.com/.well-known/openid-configuration`

| 端点 | 路径 |
| --- | --- |
| 授权 | `GET/POST /oauth/authorize` |
| 令牌 | `POST /oauth/token` |
| 用户信息 | `GET/POST /userinfo` |
| JWKS | `GET /jwks` |
| 撤销 / 内省 | `POST /oauth/revoke`、`POST /oauth/introspect` |
| 登出 | `GET /oauth/logout` |

- public client 必须使用 PKCE（S256）；confidential client 支持 `client_secret_basic` 与 `client_secret_post`
- `id_token` 与 `userinfo` 的 `sub` 都是用户名，`email` / `email_verified` 需要 `email` scope
- 接入示例与常见坑：[`docs/CLIENT-INTEGRATION-V2.md`](docs/CLIENT-INTEGRATION-V2.md)
- 一致性测试覆盖（PKCE、nonce、`at_hash`、`form_post`、重放等）：[`docs/OIDC-CONFORMANCE.md`](docs/OIDC-CONFORMANCE.md)
- **MCP 授权**（动态注册、resource indicators、JWT 访问令牌）：[`docs/MCP-AUTHORIZATION.md`](docs/MCP-AUTHORIZATION.md)

## 目录

```text
v2/
  server/            Rust API（axum + sqlx）
    migrations/      SQL migrations
    tests/           回归套件（Python，直连 HTTP）
    config.yaml      默认配置
  web/               Vue 3 控制台
  deploy/
    helm/auth        Helm chart（PostgreSQL + Redis + 探针 + HPA）
    k8s/             备份、证书、巡检等 CronJob 清单
    tools/           运维工具箱镜像
  tools/             控制台上传、健康检查、文档检查脚本
docs/                设计、部署、验证、迁移文档
```

## 文档

- [产品与设计](docs/PRODUCT-DESIGN.md)
- [功能与迁移记录](docs/V2-PARITY-FULL.md) ｜ [验证记录](docs/VERIFICATION.md)
- [静态控制台与 CDN](docs/STATIC-CONSOLE.md) ｜ [Helm chart](v2/deploy/helm/auth/README.md)
- [客户端接入](docs/CLIENT-INTEGRATION-V2.md) ｜ [OIDC 一致性](docs/OIDC-CONFORMANCE.md)
- [切流与回滚](docs/CUTOVER-V2.md)
- [运行手册](docs/RUNBOOK.md) ｜ [安全评审](docs/SECURITY-REVIEW.md)
- [文档索引](docs/README.md)

## License

[Apache-2.0](LICENSE)
