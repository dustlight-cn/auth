# v1 ↔ v2 功能对照（"功能不丢"核对表）

图例：✅ 已对齐 ｜ 🔁 有意调整（模型变了，能力仍在） ｜ ⏳ 待补 ｜ ❌ 不做

## 认证与账号

| v1 能力 | v1 端点 | v2 | 说明 |
| --- | --- | --- | --- |
| 注册 | `POST /v1/users`、`/code/registration*` | ✅ | `POST /v2/auth/register`；v1 的邮箱/手机验证码注册改为"注册后验证邮箱"（`/v2/auth/email/*`） |
| 登录（用户名/邮箱） | `POST /oauth/token`(password)、`/user` | ✅ | `POST /v2/auth/login` |
| 登录（手机号） | 同上 | ✅ | `login` 支持用户名 / 邮箱 / 手机号（实测 200） |
| 退出登录 | `DELETE /token` | ✅ | `POST /v2/auth/logout`（同时吊销会话） |
| 刷新令牌 | `POST /oauth/token`(refresh_token) | ✅ | 带轮换（旧 refresh 立即失效） |
| 修改密码 | `PATCH /user/password` | ✅ | `PUT /v2/me/password` |
| 找回密码 | `/code/password/email` + `PATCH /password` | ✅ | `POST /v2/auth/password/forgot|reset`（限流、单次有效、踢会话） |
| 找回密码（短信） | `/code/password/phone` | ⏳ | 未接短信服务商 |
| 头像 | `PUT/DELETE /users/{uid}/avatar` | ✅ | 同为 `PUT|DELETE /v2/users/{uid}/avatar`，另加 magic bytes 校验 |
| 资料：昵称 | `PATCH /users/{uid}/nickname` | 🔁 | 统一 `PATCH /v2/me`（`display_name`） |
| 资料：邮箱 | `PATCH /users/{uid}/email` | 🔁 | `PATCH /v2/me` + 验证码确认 |
| 资料：手机/性别 | `/phone`、`/gender` | ⏳ | v2 表有 `phone`，未提供编辑端点；性别字段不再使用 |
| 我的会话/设备 | `token/validity`、`users/{uid}/clients` | 🔁 | `GET /v2/me/sessions`、`DELETE /v2/me/sessions/{sid}` |

## 应用（OAuth client）

| v1 能力 | v1 端点 | v2 | 说明 |
| --- | --- | --- | --- |
| 创建 | `POST /clients` | ✅ | `POST /v2/apps`、`POST /v2/groups/{gid}/apps`；密钥只返回一次 |
| 列表/详情 | `GET /clients`、`/clients/{cid}` | ✅ | `GET /v2/apps`、`GET /v2/apps/{aid}`；归属改为"用户或组织" |
| 修改 | `PATCH /clients/{cid}/name|description|redirect|...` | 🔁 | 统一 `PATCH /v2/apps/{aid}`（字段合并，语义等价） |
| 删除 | `DELETE /clients/{cid}` | ✅ | `DELETE /v2/apps/{aid}` |
| 密钥重置 | `PATCH /clients/{cid}/secret` | ✅ | `PUT /v2/apps/{aid}/secret`（轮换后立即生效） |
| 图标 | `PUT/DELETE /clients/{cid}/logo` | ✅ | `GET|PUT /v2/apps/{aid}/logo` |
| 回调地址/有效期/状态/授权类型 | 多个逐字段端点 | ✅ | 合并在应用 PATCH 的 `redirect_uris`/`grant_types`/`status`（TTL 使用默认值，可按应用配置） |
| 应用成员 | `/clients/{cid}/members` | 🔁 | 改为**组织成员**（`/v2/groups/{gid}/members`），应用归属组织 |
| 应用内角色/权限 | `/clients/{cid}/roles`、`/authorities` | 🔁 | 有意删除：权限 = 组织角色（owner/member）+ 应用归属 + 平台管理员；接口不再出现 per-app 角色 |
| 附加信息 | `additional_information` | ⏳ | v2 未提供该字段 |

## 组织（v2 新增，替代 v1 的"共享客户端"概念）

| 能力 | v2 |
| --- | --- |
| 创建/改名/描述/公开 | `POST /v2/groups`、`PATCH /v2/groups/{gid}` |
| 成员增删改角色 | `GET|PUT|DELETE /v2/groups/{gid}/members[/{uid}]` |
| 组织下应用 | `GET|POST /v2/groups/{gid}/apps` |
| 删除组织（有应用时拒绝） | `DELETE /v2/groups/{gid}` |
| 组织授权用户 | `GET /v2/apps/{aid}/grants` |

## 平台管理

| v1 能力 | v1 端点 | v2 | 说明 |
| --- | --- | --- | --- |
| 用户列表/搜索 | `GET /users`、`/username/{u}`、`/email/{e}` | ✅ | `GET /v2/admin/users?q=` |
| 封禁 | `PATCH /users/{uid}/ban` | ✅ | `PATCH /v2/admin/users/{uid}` `{"status":"disabled"}`（禁止自我禁用） |
| 删除用户 | `DELETE /users/{uid}` | ✅ | `DELETE /v2/admin/users/{uid}`：级联成员/授权/会话；仍拥有组织时拒绝；不能删自己 |
| 全局 scope 管理 | `GET/POST/PATCH/DELETE /scopes` | 🔁 | 删除：scope 变成应用自己的字符串数组（OIDC 四个标准 scope + 自定义） |
| 全局授权类型 | `/types` | 🔁 | 删除：固定 `authorization_code`/`refresh_token`/`client_credentials` |
| 权限清单 | `/authorities` | 🔁 | 删除：见设计文档 §2.2 |
| 审计 | 无 | ✅ 新增 | `GET /v2/admin/audit-logs` |

## OAuth2 / OIDC

| v1 | v2 | 说明 |
| --- | --- | --- |
| authorization_code + PKCE(S256/plain) | ✅ `authorization_code` + PKCE **仅 S256** | plain 取消 |
| refresh_token | ✅（轮换） | |
| client_credentials | ✅ | |
| implicit | 🔁 删除 | OAuth 2.1 已弃用 |
| password grant | 🔁 删除 | 由 `/v2/auth/login` 取代 |
| 授权确认页接口 `POST /oauth/authorization` | 🔁 `GET|POST /oauth/authorize` | GET 返回是否需要同意，POST 提交同意结果 |
| 令牌自省 | ✅ `POST /oauth/introspect` | |
| 撤销令牌 | ✅ `POST /oauth/revoke` | |
| userinfo / jwks / discovery | ✅ 同路径 | |
| 多 realm（`/realms/{realm}/**`） | 🔁 删除 | 假的租户隔离；改为组织模型，一部署一 issuer |
| `sub` = username | 🔁 改为用户 ID | 用户名可改，ID 不变 |

## 前端页面

| v1 页面 | v2 | 说明 |
| --- | --- | --- |
| 登录/注册 | ✅ | 另加"忘记密码/重置密码"两页 |
| 应用列表/编辑 | ✅ | 含密钥一次性展示、图标、授权用户 |
| 用户管理 | ✅ | 搜索、封禁/启用 |
| 角色/权限管理 | 🔁 删除 | 模型变更，页面随之下线 |
| 系统设置 | ✅ | `/admin/settings`：站点名称、开放注册、验证码开关、密码最小长度，改完立即生效并写审计 |
| 个人中心 | ✅ | 资料、头像、改密、邮箱验证、会话 |
| 我的授权 | ✅ 新增 | 查看并撤销应用授权 |
| API 文档 | ✅ | 由 `openapi.json` 渲染的 `/docs` |
| 中英双语 / Material 风格 | ✅ | 保留 |

## 结论

- 核心链路（登录、OAuth 授权码 + PKCE、刷新、自省、撤销、OIDC、应用管理、组织协作、平台管理、头像/图标、密码重置、邮箱验证、文档）**全部可用且已自动化验证**；
- 剩余 ⏳ 项：短信验证码、应用附加信息（`additional_information`）；
- 🔁 项都是有意的模型简化，已在 `V2-DESIGN.md` 记录理由。