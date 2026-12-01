# V2 设计（已定稿方向）：GitHub 组织模型

> 第一版（Rust + PostgreSQL 行为等价重构）已完成并在集群验证。
> 本文是**第二版的产品/领域模型重构**设计，目标是解决 v1 的根本问题：
> 没有组织概念、权限长在应用上、多租户是假的。
>
> 决策状态：方向已确认（GitHub 组织模型）；细节见 §6「已定 / 待定」。

## 1. v1 为什么混乱（问题清单）

| 现象 | 根因（源码/表结构证据） |
| --- | --- |
| 每个应用一套角色和权限 | `roles.cid` / `authorities.cid` 挂在 `clients` 上，"角色"其实是"应用内角色"，用户没有统一身份 |
| 权限表达式千奇百怪 | 19 个权限混了能力/资源域/动作，判断靠 SpEL `(#oauth2.client or hasAuthority('X')) and #oauth2.clientHasRole('X')` |
| 多租户是假的 | `realm` 只改 `iss` 和 token 路径，数据表里没有租户列，任意 realm 拿到同一份数据 |
| 团队协作无法表达 | `client_members(cid,uid)` 只有成员关系，没有角色/邀请；加人得逐个应用操作 |
| 端点爆炸 | 每个资源都有管理员版 + 用户版两套镜像端点 |
| 死模型 | `resources` / `client_resource` 无任何写入路径 |
| 身份漂移风险 | `sub` 用的是 username，改名即换身份 |

## 2. 目标模型（GitHub Organization）

一句话：**用户 = 个人账号；组织（group）= 团队；应用（OAuth client）归属于用户或组织；权限只有"组织角色 + 平台管理员"两层。**

### 2.1 归属关系

```
users ─┬─< groups (owner_id)              建组织的人
       ├─< group_members (role: owner|member)
       └─< apps  (owner_type=user, owner_id=user_id)     个人应用
groups ─< apps (owner_type=group, owner_id=group_id)      组织应用
```

- 一个应用**有且只有一个 owner**：个人或组织（等价于 GitHub repo 的归属）。
- 应用可以转移归属（个人 → 组织），转移保留 `client_id` 和密钥（可轮换）。
- 组织成员两种角色：`owner`（管理组织、成员、所有应用、密钥）、`member`（查看组织与其应用，可创建自己的应用/被授权管理某个应用）。

### 2.2 权限模型（只有两层，删掉 19 个 authority）

```text
平台层：platform_admin（跨组织，运维用；由部署方指定，不在 UI 里自助授予）
组织层：owner  → 管理组织、成员、组织内所有应用与密钥
        member → 读取组织与组织内应用；可创建应用（默认归组织），可管理自己被授权的应用
应用层：app owner（创建者）/ app admin（组织 owner 可授予）→ 改配置、轮换密钥
```

- **不再有 per-app 的 roles/authorities 表**，也不再有 `#oauth2.clientHasRole` 这种判断；
- OAuth 的 `scope` 只用于 **OIDC 用户信息授权**（`openid` / `profile` / `email` / `phone` + 应用自定义 scope），与"谁能在后台改这个应用"完全解耦；
- 前端权限判断 = 一个函数：`can(user, action, target)`，输入是组织角色与归属关系。

### 2.3 OAuth2 / OIDC

- **一个部署一个 issuer**，删除 `realm`；大客户隔离用独立部署或 per-group issuer 路径（v2.1 再评估）。
- `sub` = **用户 ID（稳定）**；`preferred_username` = 用户名；`email`/`phone` 按 scope 返回。
- 公共客户端强制 **PKCE(S256)**，移除 `plain`；支持 `authorization_code` / `refresh_token` / `client_credentials`；隐式模式标记 deprecated（默认关闭，可配置开启以兼容旧接入）。
- 标准端点（无版本前缀）：`/oauth/authorize`、`/oauth/token`、`/oauth/revoke`、`/oauth/introspect`、`/userinfo`、`/.well-known/openid-configuration`、`/jwks`。
- 授权记录落库（`oauth_grants`），支持「我的授权」查看/撤销、应用侧查看授权用户。

### 2.4 REST API（v2，扁平）

```
GET    /v2/me                    PATCH /v2/me              GET /v2/me/grants
GET    /v2/me/groups             GET   /v2/me/sessions      DELETE /v2/me/sessions/{sid}

GET    /v2/groups                POST /v2/groups
GET    /v2/groups/{gid}          PATCH /v2/groups/{gid}    DELETE /v2/groups/{gid}
GET    /v2/groups/{gid}/members  PUT/DELETE /v2/groups/{gid}/members/{uid}
GET    /v2/groups/{gid}/apps     POST /v2/groups/{gid}/apps
GET    /v2/apps                  POST /v2/apps              -- 个人应用
GET    /v2/apps/{aid}            PATCH/DELETE /v2/apps/{aid}
PUT    /v2/apps/{aid}/secret     GET  /v2/apps/{aid}/grants
POST   /v2/apps/{aid}/logo       GET  /v2/apps/{aid}/logo
GET    /v2/apps/{aid}/scope-catalog
GET    /v2/audit-logs?group_id=&action=
```

- 分页 `?cursor=&limit=`，响应 `{items, next_cursor}`；
- 错误体沿用 `{code, message, details}`（前端 i18n 依赖），另加 OAuth 标准字段；
- **v1 不再保留**（确认无外部接入方；如需保留可加只读兼容层）。

## 3. 数据模型（v2 schema）

见 `v2/server/migrations/0001_schema.sql`。核心表：

| 表 | 说明 |
| --- | --- |
| `users` | 全局身份，`sub` 用它 |
| `groups` | 组织，`slug` 唯一，`owner_id` |
| `group_members` | `(group_id, user_id, role)`，role: `owner`/`member` |
| `apps` | OAuth 客户端，`owner_type`+`owner_id` 指向用户或组织 |
| `app_scopes` | 应用允许的 scope（含自定义）——只是 OAuth 授权范围 |
| `oauth_grants` | 用户对应用的授权记录 |
| `sessions` | 登录会话（令牌撤销、设备管理） |
| `audit_logs` | 审计 |
| `platform_admins` | 平台运维 |

删除：`authorities`、`role_authority`、`user_role`、`resources`、`client_resource`、`types`、`scopes`（scope 改为 app 内配置 + 固定 OIDC 目录）。

## 4. 前端重构（`v2/web`）

- **Vue 3 + Vite + Quasar 2**（Quasar 1 已 EOL，webpack 4 在 Node 18+ 上有坑）；
- 视觉不突变：沿用 Material 组件、现有配色/间距/双语文案（`i18n` 文案整体搬过去）；
- 信息架构改成组织驱动：
  - 顶栏：当前组织切换器（个人 / 各组织）+ 头像菜单
  - 侧栏：概览、应用、成员、设置（组织内）；平台管理员额外「用户」「组织」
  - 个人：账号、我的组织、我的授权、我的会话
- 逐页迁移、新旧截图对比，全部完成后切换；旧 UI 保留一个版本可回退。

## 5. CI/CD（GitLab）

- 代码迁到 GitLab 仓库；CI 用 GitLab Runner（Docker executor）。
- 后端：`cargo build --release`（缓存 target）→ 构建镜像 → 推 `$CI_REGISTRY_IMAGE/server:$CI_COMMIT_SHORT_SHA`。
- 前端：`pnpm build` → 打 nginx 静态镜像 → 推 `$CI_REGISTRY_IMAGE/web:$CI_COMMIT_SHORT_SHA`。
- 部署：k8s Deployment 引用 registry 镜像（digest 固定）+ `imagePullSecret`；PVC 只存上传文件，不参与运行。
- 仓库内已放 `.gitlab-ci.yml` 与两个 Dockerfile（见 `v2/`）。

## 6. 已定 / 待定

已定（本次决策）：
1. Group = GitHub 组织，**单层**，无嵌套子组；
2. 用户可加入多个组织，注册即有个人空间（个人应用归 `owner_type=user`）；
3. 应用归属唯一 owner（个人或组织），可转移；
4. 权限只有「组织角色（owner/member）+ 应用 owner/admin + 平台管理员」，删除 per-app roles/authorities；
5. issuer 单一，删除 realm；`sub` 用用户 ID；
6. API 直接 v2，不保留 v1；
7. 前端 Vue3 + Vite + Quasar2，视觉与双语保留。

待定（不影响开工，可后定）：
- 组织是否需要「邀请链接 + 待接受」流程（v2.0 先做「按用户名/邮箱直接加人 + 通知」）；
- 是否为组织支持自定义角色（v2.1 评估，表结构预留扩展位）；
- 大客户的独立 issuer 方案（独立部署 or per-group path）。
## 6.1 CI 可执行性（已在本机按 pipeline 原样验证）

GitLab 实例尚未提供，但 pipeline 里 `test` 阶段的每条命令都已经在集群里逐条跑通：

| 阶段 | 命令 | 结果 |
| --- | --- | --- |
| test:server | `cargo fmt --check` | 通过（全仓已格式化） |
| test:server | `cargo clippy --all-targets -- -D warnings` | 通过（11 条 lint 全部修掉，结构性 lint 改为 crate 级 allow 并注明原因） |
| test:server | `cargo test --locked` | 11 个单元测试通过（错误码→状态、PKCE RFC 7636 向量、scope 拆分、图片魔数、路径穿越、验证码 SVG、id 序列化） |
| test:web | `npm ci && npm run build` | 通过（从干净目录验证 lockfile，3 秒构建） |
| image:* | `docker build -f v2/{server,web}/Dockerfile` | 等价的 kaniko 构建已多次成功，产物 36MB / 21MB |

`.gitlab-ci.yml` 结构也用 YAML 解析器校验过（5 个 job、stage 合法、script 齐全）。
剩下唯一未验证的是 `docker push $CI_REGISTRY` 与 GitLab Runner 调度，这需要真实的 GitLab 地址。

## 7. 实施进度

已完成：

- 后端（Rust + PostgreSQL + Redis）：组织/成员/应用/密钥/授权记录、OAuth 2.1（授权码 + 强制 PKCE、
  同意页、刷新轮换、撤销、自省）、OIDC（discovery/jwks/id_token/userinfo，`sub` = 用户 ID）；
  集群内 smoke 测试 40/40。
- 前端（Vue 3 + Vite 6 + Quasar 2）：登录/注册、组织概览与切换、应用（创建/编辑/轮换/授权用户）、
  成员、组织设置、我的授权、我的账号；中英双语；CDP 实测各页 200、零控制台异常。
- 数据迁移：`v2/migrate`（run.sh + SQL + README），在真实 v1 库 + fixture 上验证 19/19：
  v1 密码与客户端密钥继续有效、redirect_uri 拆分、implicit 丢弃、openid 补齐、v1 client → 组织。
- 镜像化部署：`v2/deploy/k8s/build-images.sh` 用 kaniko 在集群内构建 `auth/server:v2-dev` 与
  `auth/web:v2-dev`（36MB / 21MB），通过特权 Pod 调 `k3s ctr images import` 导入节点 containerd，
  Deployment 改为 `imagePullPolicy: Never` 拉本地镜像；镜像化后 smoke 40/40、CDP 页面正常。
  GitLab CI 就绪后只需把 push 目标换成 `$CI_REGISTRY_IMAGE`（`.gitlab-ci.yml` 已写好）。

### 头像 / Logo / 平台管理（已完成）

- `PUT|GET|DELETE /v2/users/{uid}/avatar`、`PUT|GET /v2/apps/{aid}/logo`：
  只接受 PNG/JPEG/WebP（按 magic bytes 校验，≤2MB），文件落在 `storage.root`，库里只存 key；
- 平台管理：`GET /v2/admin/users`（搜索）、`PATCH /v2/admin/users/{uid}`（禁用/启用，禁止自我禁用）、
  `GET /v2/admin/groups`、`GET /v2/admin/audit-logs`；
- 前端：我的账号页可上传/移除头像；应用编辑弹窗可上传图标；平台管理员菜单新增「用户管理」「审计日志」；
- 实测：`tests/admin_files.py` 16/16、`tests/smoke.py` 40/40、CDP 6 个页面（含两个管理页）全部 200。
- 已知限制：上传文件目前落在容器内 `/app/data`（重建 Pod 会丢），接对象存储或在 Deployment 挂卷即可解决。

### 密码重置 / 邮箱验证（已完成）

- `POST /v2/auth/password/forgot` → 一次性验证码（Redis，15 分钟，每小时 5 次限流，
  不存在也返回 `{sent:true}` 防止账号探测）；
- `POST /v2/auth/password/reset` → 校验码（错 10 次锁定）+ 改密 + **踢掉全部会话**；
- `POST /v2/auth/email/code` + `POST /v2/auth/email/verify` → 改邮箱并置 `email_verified`；
- 邮件：`mail.mode = log | smtp`（log 模式写日志，集群内自洽；SMTP 用 lettre + rustls）；
  `codes.dev_expose` 可让接口直接返回验证码（**仅限开发/测试**）；
- 前端：登录页「忘记密码？」、找回密码页、重置密码页、我的账号里「验证邮箱」弹窗；
- 实测：`tests/password_reset.py` 13/13，CDP 三个页面渲染正常、忘记密码流程点击后 200；
- 上传文件持久化：新增 `auth-data` PVC + initContainer 修正 uid 10001 权限，
  **删 Pod 后头像仍可访问（实测 200）**。

### API 文档（已完成）

- `v2/server/openapi.json` 由 `openapi_gen.py` 生成（36 个路径、41 个 schema，覆盖 auth/me/groups/apps/files/admin/oauth/oidc）；
- 服务端 `GET /v2/openapi.json` 直接返回该文件（编译期 `include_str!`，无运行时依赖）；
- 前端 `/docs` 页面拉取 spec，按 tag 分组、支持搜索、展开可看参数/请求/响应示例与 curl；
- 另见 `docs/V2-PARITY-FULL.md`：v1 ↔ v2 逐项对照（✅ 对齐 / 🔁 有意调整 / ⏳ 待补 / ❌ 不做）。

### 内置验证码 / 手机号登录 / 删除用户（已完成）

- 验证码：`GET /v2/auth/captcha` 返回内联 SVG（无外部依赖），答案存 Redis，`captcha.enabled`
  开启后登录与注册必须带 `captcha_id` + `captcha_code`，**单次有效**；`GET /v2/auth/config`
  让前端知道是否需要验证码；
- 手机号登录：`login` 支持用户名 / 邮箱 / 手机号（实测 200）；
- 删除用户：`DELETE /v2/admin/users/{uid}`，级联成员/授权/会话；仍拥有组织时拒绝；不能删自己；
- 切换手册：`docs/CUTOVER-V2.md`（迁移演练、验收清单、切流量、5 分钟回滚、客户端改造点）。

### 平台设置（已完成）

- 新增 `settings` 表（key/jsonb + 更新人），`Settings::load` 在启动时合并 `config.yaml` 默认值；
- `GET/PATCH /v2/admin/settings`：站点名称、开放注册、验证码开关、密码最小长度；
  写入后立即热更新（内存 `RwLock`）并写审计 `settings.updated`；
- `GET /v2/auth/config` 现在返回 `site_name`，前端顶栏标题随之变化；
- 前端 `/admin/settings` 页面（平台管理员菜单），CDP 实测渲染正常、零错误；
- 测试 `tests/settings.py` 16/16：开关立即生效、非管理员 403、越界值 400、审计可见，
  并在 `finally` 里恢复原值。

下一步：

1. 短信验证码（需要服务商）、应用附加信息；
3. GitLab CI 接通（需要地址/项目/runner），之后改为从 registry 拉镜像；
4. 前端细节：错误码文案映射、移动端导航、表单校验提示；
5. v2.1 评估：应用级自定义角色（`app_roles`）、每组织独立 issuer。
