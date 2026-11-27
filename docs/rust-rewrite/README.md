# Rust + PostgreSQL 重构（第一版）

这是 `auth` 的 Java/Spring Boot 后端的 Rust 重写，目标：**第一版行为等价**，现有 `auth-ui`
前端与已接入的第三方不需要任何改动。

- 源码：`rust/`（框架 axum 0.8 + sqlx/PostgreSQL + redis）
- 数据库：PostgreSQL（`rust/migrations/`，启动时自动迁移并写入种子数据）
- 缓存：Redis（令牌、授权码、授权记录、待审批会话）
- 文档端点：`/v1/api-doc`、`/v1/api-doc.yaml`、`/v1/swagger-ui`

## 1. 目录结构

```
rust/
├── Cargo.toml
├── config.yaml               # 运行配置（等价于原 application.yaml）
├── openapi/auth-v1.json      # v1 契约快照（由 /v1/api-doc 导出）
├── migrations/
│   ├── 0001_schema.sql       # MySQL scheme.sql 的 PostgreSQL 翻译
│   └── 0002_seed.sql         # data.sql 的种子数据（ON CONFLICT DO NOTHING）
└── src/
    ├── main.rs               # 启动、优雅退出
    ├── config.rs             # 配置 + 环境变量覆盖
    ├── error.rs              # 与 ErrorEnum 一一对应的错误码/状态码
    ├── models/               # JSON 模型（与 Jackson 输出对齐）
    ├── repo/                 # PostgreSQL 访问（users/clients/rbac）
    ├── store/                # Redis：令牌、授权码、授权记录、待审批会话
    ├── oauth/                # token_service（四种 grant）、jwt、authorize 辅助
    ├── security/             # Bearer 鉴权 + SpEL 权限规则的等价实现
    ├── services/             # 验证码、邮件(SMTP)、短信(阿里云/腾讯云)、对象存储(local/s3)
    └── api/                  # axum 路由与 handler
```

## 2. 构建与运行

```bash
# 依赖：Rust stable、PostgreSQL 14+、Redis 6.2+（GETDEL）
cd rust
cargo build --release
DATABASE_URL=postgres://auth:auth@localhost:5432/auth \
REDIS_URL=redis://localhost:6379/0 \
CAPTCHA_ENABLED=true \
./target/release/auth-server        # 读取 ./config.yaml，监听 :8080
```

必需的环境变量只有数据库与 Redis；其余都可以写在 `config.yaml`。
`JWT_SIGNING_KEY`/`JWT_VERIFIER_KEY` 支持 `@/path/to/key.pem` 形式从文件读取。

### 测试

```bash
cd rust
cargo test                       # 单元测试（时间/ID 序列化等）
cargo check --all-targets

# 接口兼容性 / 验证码流程 / 冒烟（在能访问 auth-server 的环境里跑）
python3 tests/api_compat.py      # 109 项：覆盖前端会发的全部请求 + CORS + 文档端点
python3 tests/code_flows.py      # 注册 / 重置密码 / 换绑手机号的验证码闭环（短信）
python3 tests/email_flows.py     # 邮箱注册 / 换绑 / 重置（直接构造 Redis 验证码，无需 SMTP）
python3 tests/e2e_smoke.py       # 35 项：四种 grant、PKCE、JWT、userinfo、分页、错误体
```

集成/端到端测试脚本保存在仓库外的部署环境里（见 `docs/rust-rewrite/E2E.md` 说明的做法）：
在 Kubernetes 命名空间内以 client_credentials → 创建用户 → 登录 → 创建应用 → 授权码换令牌 →
refresh → PKCE → implicit → JWS/JWK → userinfo 的顺序做冒烟。

## 3. 配置映射（application.yaml → config.yaml）

| 原配置 | 新配置 | 说明 |
| --- | --- | --- |
| `mysql.host/port/db/username/password` | `database.url` | PostgreSQL DSN |
| `spring.datasource.hikari.*` | `database.max_connections/min_connections/acquire_timeout` | |
| `redis.host/port/password` | `redis.url` | |
| `dustlight.auth.jwt.signing-key/verifier-key` | `jwt.signing_key/verifier_key` | 留空则回落到内置演示密钥（启动时告警） |
| `dustlight.auth.oidc.issuer/authorize-endpoint` | `oidc.issuer/authorize_endpoint` | 留空按请求 Origin 推导 |
| `dustlight.auth.captcha.enabled` | `auth.captcha.enabled` | |
| `dustlight.captcha.recaptcha.default-secret` | `auth.captcha.recaptcha.secret` | |
| `dustlight.captcha.generator.random-string.*` | `auth.captcha.code.{length,chars,ttl}` | 新增 `ttl`（默认 300s） |
| `dustlight.auth.storage.storage-type/prefix` | `auth.storage.type/prefix` | `local` 或 `s3` |
| `dustlight.storage.alibaba/tencent.*` | `auth.storage.s3.*` | 统一为 S3 兼容（MinIO/OSS/COS 网关） |
| `dustlight.auth.service.pattern.*` | `auth.patterns.*` | |
| `dustlight.auth.service.snowflake.*` | `auth.snowflake.*` | |
| `spring.mail.*` | `auth.smtp.*` | |
| `dustlight.captcha.sender.{alibaba,tencent}.sms.*` | `auth.sms.*` | `provider = none/aliyun/tencent` |
| `dustlight.auth.service.authorization-code.*` | `auth.authorization_code.*` | |
| `springdoc.*` | 固定为 `/v1/api-doc(.yaml)`、`/v1/swagger-ui` | |

## 4. 行为兼容性清单

### 4.1 保持不变（已实现并验证）

- **端点集合**：69 条路径，含 `/v1/users/{uid}/clients/**` 镜像端点、`/v1/realms/{realm}/...`、`/.well-known/openid-configuration`
- **JSON 形状**：`uid/cid/sid/rid/aid/tid` 序列化为字符串；`members/authorities/resources/grantTypes/redirectUri` 为字符串数组；`secret` 不返回（与原 `@JsonIgnore` 一致）；logo/avatar 为按请求 Origin 计算的绝对 URL
- **令牌响应**：`access_token`(UUID)、`token_type: bearer`、`expires_in`（剩余秒）、`refresh_token`、`scope`（空格分隔）、`id_token` 平铺
- **OAuth 流程**：authorization_code、refresh_token、client_credentials、implicit、password；PKCE(S256/plain)；授权码一次性消费（Redis `GETDEL`）；refresh 时旧 access token 失效；`openid` scope 追加 `id_token`
- **OIDC**：discovery（含 realm 变体）、userinfo（GET/POST，按 scope 返回 claims）、`/v1/jwk`（RSA `n/e`）、`/v1/jws`（RS256 JWT，claims 内含 `jti/access_token/scope/exp/authorities/user_name/username/client_id`）
- **权限规则**：`#oauth2.clientHasRole / hasAuthority / #oauth2.client / #user.matchUid / hasAnyScope` 的等价实现，逐端点对齐 `@PreAuthorize`
- **错误契约**：`{code,message,details}`；`-1→200 / 1→401 / 2→403 / 2000-2999→404 / 3000-3999→409 / 其他→400`；未匹配路由 → 404 `code=2000`
- **其它**：`POST /v1/token` 走 default 应用 + reCAPTCHA；账号可用 username/email/phone 登录；密码 bcrypt；`limit` 默认 10、无上限；用户名/邮箱/密码/手机号正则校验

### 4.2 有意的实现差异（对客户端无影响）

| 项 | 原实现 | 新实现 | 说明 |
| --- | --- | --- | --- |
| 令牌/授权码存储 | Redis + JDK 序列化 | Redis + JSON | 升级后旧令牌/授权码失效，需重新登录 |
| 待审批授权请求 | Servlet `HttpSession` | Redis + `AUTH_SESSION` Cookie（HttpOnly/SameSite=Lax，15 分钟） | 支持多副本部署 |
| 授权审批存储 | `TokenApprovalStore` | `approval:<uid>:<cid>` JSON（30 天） | 行为对齐：仍按「任一 scope 自动同意即整单通过」「POST 时按整单 scope 记录」 |
| 时间输出 | Jackson 默认（epoch/ISO 随版本） | RFC 3339 UTC | UI 用 `new Date(x)`，两种都能解析；输入同时接受 epoch 毫秒 |
| 全文搜索 | MySQL `MATCH ... AGAINST`（ngram） | PostgreSQL `ILIKE '%x%'` + `pg_trgm` GIN 索引 | 子串语义等价，相关性排序无 |
| 客户端密钥校验 | `BCryptPasswordEncoder` | `bcrypt`（`$2b$`） | 存量 `$2a$` 哈希可直接校验 |
| 注册/改绑验证码 | captcha 库的 Redis key | `CAPTCHA_CODE:<name>` / `CAPTCHA_CODE:<uid>:<name>` + 绑定目标地址 | 目标地址（email/phone）随验证码存储，用于 `@CodeParam` 语义 |
| 云存储 | 阿里云 OSS / 腾讯云 COS | `local` + S3 兼容（预签名 302/307） | 默认 `local`，与原默认一致 |
| OpenAPI | SpringDoc 运行时生成 | 内置 v1 契约快照 | 内容与 Java 版输出一致；从 Rust 代码生成留到第二版 |

### 4.3 第一版暂未实现（明确延后）

- 多副本间的 `realm` 数据隔离（原实现 realm 也只影响 `iss` 与 token 路径，行为一致）
- `data.sql` 中的 `password` 授权模式（原实现同样注释禁用）
- Kubernetes ConfigMap 热刷新（`spring.cloud.kubernetes.reload`）
- 由 Rust 代码生成 OpenAPI（当前为契约快照）
- 产品层面的改进（MFA、会话管理、审计、标准 revoke/introspect 等）见 `docs/PRODUCT-DESIGN.md`

## 5. 数据库

- `migrations/0001_schema.sql`：`users/clients/roles/authorities/scopes/grant_types/resources` 与 6 张关系表；
  MySQL 的 `ON UPDATE CURRENT_TIMESTAMP` 改为 `set_updated_at()` 触发器；ngram 全文索引改为 `pg_trgm` GIN。
- `migrations/0002_seed.sql`：默认应用、19 项权限、4 个角色、2 个 scope、4 种授权模式、root 用户（密码 `123456` 的 bcrypt 哈希）。
- 列名统一为 snake_case；`datetime` → `timestamptz`；`tinyint(1)` → `boolean`。
- 从 MySQL 迁移数据时按 `docs/rust-rewrite/MIGRATION.md` 的映射做一次性导入（尚未包含在线双写）。

## 6. 部署

- `rust/Dockerfile`：多阶段构建（`rust:1-bookworm` → `debian:bookworm-slim`）。
- `rust/deploy/docker-compose.yaml`：PostgreSQL + Redis + auth-server。
- `rust/deploy/k8s/`：Namespace、ConfigMap、Secret、Deployment、Service、Ingress 示例（与原 `docs/deploy/k8s` 对齐，数据库改为 PostgreSQL）。

## 7. 已知限制

1. `GET /v1/users/{uid}/avatar`、`GET /v1/clients/{cid}/logo` 在本地存储模式下由服务端直读文件；S3 模式返回 302/307 预签名 URL（与原 `RestfulStorage` 行为一致）。
2. 短信通道需要在 `config.yaml` 配置模板 ID（`auth.sms.aliyun.templates.signup` 等），未配置时 `provider: none` 只在日志里输出验证码。
3. `PUT /v1/scopes`、`/v1/types`、`/v1/roles`、`/v1/authorities` 使用主键 `ON CONFLICT DO UPDATE`：与原 MySQL `ON DUPLICATE KEY UPDATE` 的唯一差别是，**带新主键但重名**的写入会返回冲突错误而不是静默合并。