# MySQL → PostgreSQL 数据迁移

第一版重构把数据库从 MySQL 换成了 PostgreSQL。表结构由 `rust/migrations/0001_schema.sql`
创建，本文说明**存量数据**如何一次性搬过去。

## 0. 结论先行

- **表结构不要用工具自动建**：项目启动时会自动跑 `migrations/`（`database.migrate: true`）。
- **数据用 staging 中转**：pgloader 把 MySQL 原样导入 `staging` schema（保留 camelCase 列名），
  再用 SQL 按下面的映射写入正式 schema。这样列名/类型/时区都能显式控制。
- **Redis 不迁移**：Java 版的令牌与授权码是 JDK 序列化格式，Rust 版是 JSON。
  切换时清空 Redis（或换 DB index），**所有用户需要重新登录**。
- **密码哈希原样保留**：`$2a$` bcrypt 在 Rust 侧可直接校验（`bcrypt::verify`）。

## 1. 表/列映射

| MySQL | PostgreSQL | 转换 |
| --- | --- | --- |
| `users` | `users` | `uid, username, password, phone, email, nickname` 原样 |
| `users.gender` `int(2) unsigned zerofill` | `gender integer NOT NULL DEFAULT 0` | `coalesce(gender,0)::int` |
| `users.accountExpiredAt/credentialsExpiredAt/unlockedAt/createdAt/updatedAt` `datetime` | `*_at timestamptz` | `col AT TIME ZONE '<原服务器时区>'`（见 §4） |
| `users.enabled` `tinyint(1)` | `enabled boolean` | `enabled <> 0` |
| `clients` | `clients` | `cid, uid, secret, name, description, redirectUri→redirect_uri` |
| `clients.accessTokenValidity/refreshTokenValidity` | 同名 snake_case `integer` | 原样 |
| `clients.additionalInformation` | `additional_information` | 原样（JSON 文本，非法 JSON 只会导致 `extra=null`） |
| `clients.status` `tinyint` | `status integer` | 原样 |
| `types` | `grant_types` | `tid, name, description` |
| `scopes` | `scopes` | `sid, name, subtitle, description` |
| `roles` | `roles` | `rid, cid, roleName→role_name, roleDescription→role_description` |
| `authorities` | `authorities` | `aid, cid, authorityName→authority_name, authorityDescription→authority_description` |
| `resources` | `resources` | 该表在旧版没有写入路径，通常为空；有数据则 `rid` 必须是已存在的 `clients.cid` |
| `client_authority` / `client_resource` / `client_scope` / `client_members` / `client_type` | 同名，`client_type`→`client_grant_types` | `client_scope.autoApprove`→`auto_approve boolean` |
| `role_authority` / `user_role` | 同名 | `user_role.expiredAt`→`expired_at timestamptz` |

主键与外键**完全沿用旧值**（`uid` 是雪花 ID，`cid` 是十六进制字符串），不要重新生成。

## 2. 导出

```bash
# 1) 用 pgloader 导入到 staging schema（保留原列名，先不做类型强转）
pgloader \
  --with "schema only" \
  mysql://root:pass@mysql:3306/auth \
  postgresql://auth:auth@postgres:5432/auth

# 2) 数据（全表，单事务）
pgloader \
  --with "data only, disable triggers, prefetch rows = 10000, workers = 4" \
  mysql://root:pass@mysql:3306/auth \
  postgresql://auth:auth@postgres:5432/auth
```

如果 pgloader 不可用，退化方案：

```bash
mysqldump --compatible=postgresql --no-create-info --tab=/tmp/auth auth
psql "$PG" -c "\copy staging.users FROM '/tmp/auth/users.txt' WITH (FORMAT csv, DELIMITER '\t', NULL '\N')"
```

## 3. 搬到正式 schema

在**先启动过一次**（迁移已建表、种子已写入）的库上执行；用事务包住，失败可回滚。

```sql
BEGIN;
SET session_replication_role = replica;   -- 关闭外键检查，按任意顺序插入

INSERT INTO users (uid, username, password, phone, email, nickname, gender,
                   account_expired_at, credentials_expired_at, unlocked_at,
                   enabled, created_at, updated_at)
SELECT uid, username, password, NULLIF(phone,''), NULLIF(email,''),
       COALESCE(nickname,''), COALESCE(gender,0)::int,
       accountExpiredAt AT TIME ZONE 'Asia/Shanghai',
       credentialsExpiredAt AT TIME ZONE 'Asia/Shanghai',
       unlockedAt AT TIME ZONE 'Asia/Shanghai',
       enabled <> 0,
       COALESCE(createdAt, now()) AT TIME ZONE 'Asia/Shanghai',
       COALESCE(updatedAt, now()) AT TIME ZONE 'Asia/Shanghai'
FROM staging.users
ON CONFLICT (uid) DO NOTHING;

INSERT INTO clients (cid, uid, secret, name, description, redirect_uri,
                     access_token_validity, refresh_token_validity,
                     additional_information, status, created_at, updated_at)
SELECT cid, uid, NULLIF(secret,''), name, description, redirectUri,
       accessTokenValidity, refreshTokenValidity, additionalInformation,
       COALESCE(status,0),
       COALESCE(createdAt, now()) AT TIME ZONE 'Asia/Shanghai',
       COALESCE(updatedAt, now()) AT TIME ZONE 'Asia/Shanghai'
FROM staging.clients
ON CONFLICT (cid) DO NOTHING;

INSERT INTO grant_types (tid, name, description, created_at, updated_at)
SELECT tid, name, description,
       COALESCE(createdAt, now()) AT TIME ZONE 'Asia/Shanghai',
       COALESCE(updatedAt, now()) AT TIME ZONE 'Asia/Shanghai'
FROM staging.types ON CONFLICT (tid) DO NOTHING;

INSERT INTO roles (rid, cid, role_name, role_description, created_at, updated_at)
SELECT rid, cid, roleName, roleDescription,
       COALESCE(createdAt, now()) AT TIME ZONE 'Asia/Shanghai',
       COALESCE(updatedAt, now()) AT TIME ZONE 'Asia/Shanghai'
FROM staging.roles ON CONFLICT (rid) DO NOTHING;

INSERT INTO authorities (aid, cid, authority_name, authority_description, created_at, updated_at)
SELECT aid, cid, authorityName, authorityDescription,
       COALESCE(createdAt, now()) AT TIME ZONE 'Asia/Shanghai',
       COALESCE(updatedAt, now()) AT TIME ZONE 'Asia/Shanghai'
FROM staging.authorities ON CONFLICT (aid) DO NOTHING;

-- 其余关系表与字典表同理（列名仅做 camelCase -> snake_case 映射）
INSERT INTO scopes (sid, name, subtitle, description, created_at, updated_at)
SELECT sid, name, subtitle, description, now(), now() FROM staging.scopes
ON CONFLICT (sid) DO NOTHING;

INSERT INTO client_authority (cid, aid) SELECT cid, aid FROM staging.client_authority ON CONFLICT DO NOTHING;
INSERT INTO client_scope (cid, sid, auto_approve) SELECT cid, sid, autoApprove <> 0 FROM staging.client_scope ON CONFLICT DO NOTHING;
INSERT INTO client_members (cid, uid) SELECT cid, uid FROM staging.client_members ON CONFLICT DO NOTHING;
INSERT INTO client_grant_types (cid, tid) SELECT cid, tid FROM staging.client_type ON CONFLICT DO NOTHING;
INSERT INTO role_authority (rid, aid) SELECT rid, aid FROM staging.role_authority ON CONFLICT DO NOTHING;
INSERT INTO user_role (uid, rid, expired_at)
SELECT uid, rid, expiredAt AT TIME ZONE 'Asia/Shanghai' FROM staging.user_role ON CONFLICT DO NOTHING;

SET session_replication_role = DEFAULT;
COMMIT;
```

## 4. 时区

MySQL 的 `datetime` 不带时区，含义是**写入时数据库会话的时区**（通常是 `Asia/Shanghai`）。
上面的 `AT TIME ZONE 'Asia/Shanghai'` 需要按原库的实际时区调整（`SELECT @@system_time_zone`）。

Rust 侧统一按 UTC 存储，接口输出 RFC 3339。

## 5. 校验

```sql
SELECT 'users' t, count(*) FROM users
UNION ALL SELECT 'clients', count(*) FROM clients
UNION ALL SELECT 'roles', count(*) FROM roles
UNION ALL SELECT 'authorities', count(*) FROM authorities
UNION ALL SELECT 'user_role', count(*) FROM user_role
UNION ALL SELECT 'role_authority', count(*) FROM role_authority;
```

再抽 3 个真实账号走一遍登录 + `GET /v1/user` + 头像，确认 `bcrypt` 校验与角色/权限正常。

## 6. 切换步骤

1. 维护窗口内停止 Java 服务写流量（或只读）；
2. 建库并启动一次 Rust 服务（建议 `database.migrate=true`），确认表结构与种子数据；
3. 按 §3 导入数据；
4. 清空 Redis：`redis-cli -n 0 FLUSHDB`（或改 `redis.url` 指向新 DB index），令牌/授权码全部失效；
5. 前端把 API 地址切到 Rust 服务（同源反代见 `docs/rust-rewrite/UI.md`）；
6. 冒烟：`tests/api_compat.py`、`tests/code_flows.py`、`tests/e2e_smoke.py`；
7. 回滚：保留 MySQL 只读快照与旧镜像，DNS/反代切回即可（Rust 侧不写 MySQL，互不影响）。

## 7. 已知差异

| 项 | 影响 | 处理 |
| --- | --- | --- |
| 搜索由 `MATCH ... AGAINST` 改为 `ILIKE`/`pg_trgm` | 结果集是子串超集，可能多一些 | 用真实数据抽样对比（`tests` 之外建议做一次人工核对） |
| `ON CONFLICT` upsert 只有主键目标 | 用新主键写入重名角色/权限会报冲突（旧版静默合并） | 管理端先查再改，或按 name 定位已有行 |
| 云存储由 OSS/COS 改为 S3 兼容 | 需要在 `auth.storage.s3` 配置 MinIO/OSS-S3 网关 | 第一版默认 `local`，与原默认一致 |
| Redis 序列化格式 | 切换后所有令牌失效 | 公告用户重新登录 |