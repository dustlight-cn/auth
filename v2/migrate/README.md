# v1 → v2 数据迁移

v1（Java）和 v2（Rust）的领域模型不同：v1 是「每个应用自带一套角色/权限」，v2 是
「组织（group）拥有应用，成员只有 owner/member」。迁移脚本把 v1 数据**升级**为 v2 语义，
而不是简单复制表。

## 迁移后的模型

```
v1 client  ──►  v2 group（同名成员团队）  ──►  v2 app（同一个 client_id）
v1 users   ──►  v2 users（uid、密码哈希原样保留）
```

- 一个 v1 应用 → 一个 v2 组织 + 一个归属于该组织的应用；
- v1 的应用成员（`client_members`）→ 组织成员；
- v1 的应用拥有者（`clients.uid`）→ 组织所有者；
- v1 里带 `Root/Owner/Administrator/Admin` 角色的用户 → 组织所有者，其余角色 → 普通成员；
- v1 带 `Root` 角色的用户 → 平台管理员。

## 字段映射

| v1 | v2 | 说明 |
| --- | --- | --- |
| `users.uid` | `users.id` | 原样保留，前端/外部系统的用户 id 不变 |
| `users.username` | `users.username` | 大小写不敏感唯一（v2 用 `lower(username)` 索引） |
| `users.password` | `users.password_hash` | bcrypt 哈希原样复制，**用户密码不变** |
| `users.nickname` | `users.display_name` | 空则回退到 username |
| `users.enabled` | `users.status` | `true→0`，`false→1` |
| `clients.cid` | `apps.client_id` + `groups.slug` | slug 小写化、非法字符转 `-`，重名追加序号 |
| `clients.uid` | `groups.owner_id` / `apps.created_by` | |
| `clients.secret` | `apps.client_secret_hash` | bcrypt 哈希原样复制，**客户端密钥不变** |
| `clients.redirect_uri` | `apps.redirect_uris` | 逗号/空格分隔的字符串 → 数组 |
| `clients.access_token_validity` | `apps.access_token_ttl` | 秒 |
| `clients.refresh_token_validity` | `apps.refresh_token_ttl` | 秒 |
| `clients.status` | `apps.status` | |
| `client_scope` + `scopes.name` | `apps.scopes` | 追加 `openid`（v1 隐式支持 OIDC，v2 需要显式 scope） |
| `client_grant_types` + `grant_types.name` | `apps.grant_types` | `implicit`/`password` 丢弃（v2 不支持） |
| `client_members` | `group_members`（role=1） | |
| `user_role` + `roles.role_name` | `group_members`（role 0/1） | 角色名含 root/owner/admin → 0 |
| `roles` / `authorities` / `role_authority` / `client_authority` | *丢弃* | v2 没有 per-app 角色，权限由「组织角色 + 应用归属」推导 |
| `resources` / `client_resource` | *丢弃* | v1 的死模型，从未写入 |
| `scopes` 表 | *丢弃* | scope 变成应用自己的字符串数组（`read:user` 等自定义 scope 保留） |
| `realm`（URL 装饰） | *丢弃* | v2 一部署一 issuer |
| Redis 中的令牌/授权码 | *不迁移* | v2 使用独立的 Redis DB（默认 `db 1`），用户重新登录一次 |

## 步骤

```bash
# 0. 备份
pg_dump -Fc auth > auth-v1-backup.dump

# 1. 建目标库并从 v1 恢复（不能直接 CREATE DATABASE ... TEMPLATE，v1 还在跑）
createdb auth_migrated
pg_dump auth | psql -d auth_migrated

# 2. 迁移（把 v1 表挪到 v1 schema，建 v2 表，跑转换，打印统计）
DATABASE_URL=postgres://auth:auth@postgres:5432/auth_migrated ./run.sh

# 3. 验收（见下）
DATABASE_URL=... psql -f verify.sql
```

`run.sh` 会：
1. 把 v1 的 15 张表整体 `ALTER TABLE ... SET SCHEMA v1`（保留原始数据，出问题可回查）；
2. 应用 `server/migrations/0001_schema.sql` + `0002_seed.sql`（console 客户端、root 管理员）；
3. 执行 `0002_migrate_v1.sql`（单个事务，失败整体回滚）。

## 验收

```sql
SELECT id, slug, name, owner_id FROM groups ORDER BY id;
SELECT g.slug, u.username, m.role FROM group_members m
  JOIN groups g ON g.id = m.group_id JOIN users u ON u.id = m.user_id ORDER BY g.id;
SELECT client_id, name, grant_types, scopes, redirect_uris, (client_secret_hash IS NOT NULL) AS has_secret
  FROM apps ORDER BY id;
```

已在集群内用「真实 v1 数据库 + 2 用户 / 2 应用 / 角色 / scope / 多回调地址」的 fixture 实测通过（19/19）：

- 迁移后的用户用 **v1 的密码** 登录成功；
- 迁移后的应用密钥（bcrypt 哈希）仍能通过 `/oauth/token` 的 `client_credentials` 认证；
- `redirect_uri` 字符串被正确拆成两个回调地址；
- `implicit` 被丢弃、`openid` 被补上、token 有效期保留；
- v1 client 变成组织，原拥有者成为组织所有者。

## 已知丢失 / 需要人工确认

1. **per-app 角色与权限**（`roles`/`authorities`/`user_role`/`role_authority`）：v2 不再支持，
   若某些接入方依赖「应用内自定义角色」，需要在 v2.1 评估加回 `app_roles`；
2. **隐式授权 / 密码模式**的客户端：迁移后只剩授权码、刷新令牌、客户端凭据；
3. **v1 的自定义 scope**（`read:user`、`read:client`）保留在应用上，但 v2 的 `/userinfo`
   只认 `openid/profile/email/phone`，资源服务器若依赖这些 scope 需要自己校验 `scope` 声明；
4. **旧令牌全部失效**（Redis 不迁移），切换时用户需要重新登录；
5. **`additional_information`**（v1 客户端附加信息，JSON 字符串）没有对应字段，保留在 `v1.clients` 里。