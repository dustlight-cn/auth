# v1 → v2 切换手册（上线步骤 / 验证 / 回滚）

> 适用：把 `dustlight` 命名空间里的 Java v1 服务，切换为 `agent` 命名空间里的 Rust v2
> （`auth-server-v2` + `auth-web`）。文档里的命令都在集群内执行。

## 0. 切换前检查

| 检查项 | 命令 / 位置 | 期望 |
| --- | --- | --- |
| v1 备份 | `pg_dump -Fc auth > auth-v1-$(date +%F).dump` | 文件存在且能 `pg_restore -l` 列出表 |
| 迁移演练 | 在 `auth_migrated` 上跑 `v2/migrate/run.sh` | 19/19 校验脚本通过 |
| v2 镜像可用 | `auth/server:v2-dev`、`auth/web:v2-dev` 已导入节点 containerd | `k3s ctr images ls` 能看到 |
| 集群资源 | `kubectl -n agent top pod` | 剩余 CPU/内存足够跑 2 个 Pod |
| 外部客户端清单 | 各接入方 | 确认哪些还在用 `implicit` / `password` 模式、哪些拼了 `/realms/{realm}` 路径 |

## 1. 迁移数据（不停服，可重复演练）

```bash
# 目标库从 v1 恢复一份（v1 服务仍在跑，不能 TEMPLATE 复制）
createdb auth_v2
pg_dump auth | psql -d auth_v2

# 把 v1 表挪到 v1 schema，建 v2 表，转换数据
DATABASE_URL=postgres://auth:auth@postgres:5432/auth_v2 ./v2/migrate/run.sh
```

迁移脚本是**单事务**的：失败整体回滚，`v1.*` 原始数据始终保留可回溯。

## 2. 部署 v2（与 v1 并存）

```bash
kubectl apply -f v2/deploy/k8s/auth-v2.yaml
kubectl -n agent rollout status deploy/auth-server-v2
kubectl -n agent rollout status deploy/auth-web
```

此时 v2 只在 NodePort（30703）可达，v1 仍在 `api.dustlight.cn` 提供服务，两者共用 PostgreSQL、
但 **Redis 用不同 DB**（v1 用 db 0，v2 用 db 1），互不干扰。

## 3. 验收（必须全绿再切）

```bash
python3 v2/server/tests/smoke.py        http://<node-ip>:30703   # 40 项
python3 v2/server/tests/admin_files.py  http://<node-ip>:30703   # 16 项
python3 v2/server/tests/password_reset.py http://<node-ip>:30703 # 13 项
python3 v2/server/tests/captcha.py      http://<node-ip>:30703 http://<captcha-instance>:8092
```

再手工确认：

- 用真实账号登录、建组织、建应用、走一遍授权码 + PKCE；
- 用迁移出来的旧客户端（`client_id` + 旧 secret）跑一次 `client_credentials`；
- 浏览器控制台无 4xx/5xx（`/docs` 页面能打开 36 个接口）；
- 头像上传 → 删 Pod → 仍可访问（PVC 挂载生效）。

## 4. 切流量

1. 把 Ingress 的 `api.dustlight.cn` / `accounts.dustlight.cn` 后端从 v1 Service 改到
   `agent/auth-server-v2` 与 `agent/auth-web`（或先把 v2 NodePort 挂到临时域名灰度）；
2. 观察 30 分钟：`kubectl -n agent logs deploy/auth-server-v2 | grep ERROR`、5xx 比例、登录成功率；
3. v1 Deployment 缩容到 0（**不要删除**，回滚要用）。

```bash
kubectl -n dustlight scale deploy/<v1-deploy> --replicas=0
```

## 5. 回滚（5 分钟内）

| 场景 | 动作 |
| --- | --- |
| v2 有 bug | Ingress 切回 v1 Service，`kubectl -n dustlight scale deploy/<v1-deploy> --replicas=2` |
| 数据被改坏 | `DROP DATABASE auth_v2; createdb auth_v2; pg_restore -d auth_v2 <dump>`，v1 的 `auth` 库**从未被写过** |
| 只想回退某个组件 | `kubectl -n agent rollout undo deploy/auth-server-v2`（镜像化部署时指向旧 tag） |

> 因为 v1 全程只读、v2 用独立数据库和独立 Redis DB，回滚不需要"反向迁移"。

## 6. 客户端需要改造的点（提前通知接入方）

1. **`/realms/{realm}/**` 路径消失**：改用标准路径（`/oauth/token`、`/userinfo`、`/.well-known/openid-configuration`）；
2. **`sub` 从 username 变成用户 ID**：如果拿 `sub` 当用户名用，需要改读 `preferred_username`；
3. **`implicit` / `password` 模式不再支持**：改用授权码 + PKCE（公共客户端必须带 `code_challenge`）；
4. **授权确认页接口变了**：`GET /oauth/authorize` 拿应用信息与 `consent_required`，
   `POST /oauth/authorize` 提交 `{approved:true}`；
5. **错误体仍是 `{code, message, details}`**，但 HTTP 状态由 code 推导（v1 的 400/500 混合已经修正）。

## 7. 切换后待办

- 观察一周后删除 v1 Deployment 与其数据库（保留 dump）；
- 把 `AUTH_DEV_EXPOSE_CODES` 从 Deployment 移除（生产不能返回验证码）；
- 配好 SMTP（`mail.mode: smtp`）并把 `captcha.enabled` 按需打开；
- 接入 GitLab CI 后，把镜像来源从"本地导入"改为 registry 拉取。