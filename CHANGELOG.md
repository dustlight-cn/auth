# Changelog

## Unreleased

### 新增

- 动态注册（DCR）的客户端可以归属到指定组织（`AUTH_DCR_OWNER_GROUP` / chart `server.dcrOwnerGroup`），
  并默认开启 `members_only`：只有该组织的成员能授权
- 授权页对非成员返回 `access_denied`（平台管理员不受限）


## 2.1.0 - 2026-12-02

### 新增

- **MCP 授权**：RFC 8414 元数据、RFC 7591 动态客户端注册、RFC 8707 `resource` 绑定、
  JWT 访问令牌（`aud`=resource）、RFC 9207 `iss` 响应参数
- introspection 返回 `aud` / `resource`

### 说明

- DCR 注册的客户端默认签发 JWT 访问令牌；控制台手工创建的应用仍使用不透明令牌
- 新增测试套件 `mcp`（23 项），总回归 274 项

## 仓库整理 - 2026-12-01

- 移除 v1（Java + Quasar）代码、旧客户端库、旧构建文件与旧文档
- 仓库只保留 v2：Rust API、Vue 控制台、Helm chart、k8s 运维清单
- `.gitignore` 精简为 v2 需要的规则
- 需要 v1 代码时见 git 历史（`v2.0.0` 之前的提交）

## 2.0.0 - 2026-11-30

v2 是用 Rust + PostgreSQL 重写的完整实现，v1 的 Java 服务与 MySQL 不再需要。

### 新增

- **OAuth 2.1 / OIDC Provider**：授权码 + PKCE（public client 强制 S256）、`client_credentials`、
  refresh token 轮换与 60 秒并发重放宽限、`form_post`、`at_hash` / `c_hash` / `sid`、
  RP-initiated logout、discovery、JWKS、userinfo、revoke、introspect
- **组织**：个人空间 + 组织（owner / member），组织 logo、成员管理；应用可以在个人与组织之间迁移
- **控制台**：Vue 3 + Vite + Quasar，中英双语、响应式，可容器部署或打包成静态站点走 CDN
- **运维**：Helm chart（PostgreSQL 17 + Redis 7、探针、PDB、HPA、`helm test`）、
  `/healthz` 与 `/readyz`、审计日志、S3 / COS 对象存储、SMTP 与腾讯云短信
- **测试**：13 个回归套件共 251 项，覆盖 OAuth/OIDC 一致性、会话、权限、上传、设置、错误处理

### 破坏性变更（相对 1.x）

- 数据库从 MySQL 换成 **PostgreSQL**，首次启动自动执行 migrations
- API 前缀从 `/v1` 改为 **`/v2`**；OIDC 端点为 `/oauth/*`、`/userinfo`、`/jwks`、
  `/.well-known/openid-configuration`
- 访问令牌为 Redis 中的不透明字符串；`id_token` 为 RS256 JWT
- `id_token` 与 `userinfo` 的 `sub` 都是**用户名**（v1 的 `id_token.sub` 是数字 uid）
- public client 必须使用 PKCE（S256）
- 配置改为 `config.yaml` + 环境变量（见 `v2/server/config.yaml`）
- 控制台是独立静态应用，通过 `server.consoleUrl` 与 API 关联

### 兼容

- 为 v1 客户端保留了 `POST /v1/oauth/token`、`GET|POST /v1/userinfo`、`GET /v1/jwk` 三个别名

## 1.1.1-alpha-1 及更早

见 git 历史与 GitHub Releases。
