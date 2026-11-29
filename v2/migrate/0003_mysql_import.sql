-- v1 (MySQL) -> v2 (PostgreSQL) data import.
--
-- Prerequisites: the v1 tables are staged in schema `v1` as text columns, exported from MySQL
-- with `--default-character-set=utf8mb4` (otherwise Chinese names turn into `?`):
--
--   v1.users(uid, username, password, phone, email, nickname, ...)
--   v1.clients(cid, uid, secret, name, description, redirectUri, ...)
--   v1.client_members(cid, uid)
--   v1.user_role(uid, rid) and v1.roles(rid, roleName)
--   v1.scopes(sid, name) and v1.client_scope(cid, sid)
--
-- Important: `clients.cid` is an opaque string (e.g. 7ee932515030000), NOT a number. It is kept
-- as-is and becomes `apps.client_id`, so existing OAuth clients keep working. Group ids are
-- derived deterministically (200000 + row_number by cid) and apps 300000 + the same number.
-- Loading client_members must therefore join on `apps.client_id`, never on a numeric cast.

BEGIN;

DELETE FROM oauth_grants;
DELETE FROM sessions;
DELETE FROM group_members;
DELETE FROM apps WHERE id <> 1;
DELETE FROM groups;
DELETE FROM platform_admins;
DELETE FROM users WHERE id <> 0;

INSERT INTO users (id, username, email, phone, password_hash, display_name,
                   email_verified, phone_verified, status, created_at)
SELECT uid::bigint, trim(username),
       nullif(trim(coalesce(email, '')), ''),
       nullif(trim(coalesce(phone, '')), ''),
       password,
       coalesce(nullif(trim(coalesce(nickname, '')), ''), trim(username)),
       false, false,
       CASE WHEN enabled = '1' THEN 0 ELSE 1 END,
       coalesce(nullif(createdAt, '')::timestamptz, now())
FROM v1.users
WHERE uid ~ '^[0-9]+$' AND uid <> '0' AND username IS NOT NULL
ON CONFLICT (id) DO NOTHING;

-- the root account already exists (seeded), so copy its v1 password instead of inserting.
-- Without this the deployment keeps the seed password and root cannot sign in with the v1 one.
UPDATE users u
SET password_hash = v.password,
    updated_at = now()
FROM v1.users v
WHERE u.id = 0 AND v.uid = '0';

INSERT INTO platform_admins (user_id, created_at)
SELECT DISTINCT ur.uid::bigint, now()
FROM v1.user_role ur JOIN v1.roles r ON r.rid = ur.rid
WHERE lower(coalesce(r.roleName, '')) IN ('root', 'owner', 'administrator', 'admin')
  AND ur.uid ~ '^[0-9]+$' AND ur.uid::bigint IN (SELECT id FROM users)
ON CONFLICT DO NOTHING;

CREATE TEMP TABLE map AS
SELECT c.cid,
       CASE WHEN coalesce(c.uid, '') ~ '^[0-9]+$' AND c.uid::bigint IN (SELECT id FROM users)
            THEN c.uid::bigint ELSE 0 END AS owner,
       200000 + row_number() OVER (ORDER BY c.cid) AS gid,
       300000 + row_number() OVER (ORDER BY c.cid) AS aid
FROM v1.clients c
WHERE c.cid IS NOT NULL AND c.cid <> '';

INSERT INTO groups (id, slug, name, description, is_public, owner_id, created_at, updated_at)
SELECT m.gid,
       left(lower(regexp_replace(coalesce(nullif(trim(c.name), ''), 'app-' || m.gid),
                                 '[^a-zA-Z0-9]+', '-', 'g')), 40) || '-' || m.gid,
       coalesce(nullif(trim(c.name), ''), 'app-' || m.gid),
       nullif(trim(coalesce(c.description, '')), ''),
       false, m.owner, now(), now()
FROM map m JOIN v1.clients c ON c.cid = m.cid
ON CONFLICT (id) DO NOTHING;

-- every group needs at least its owner as a member, otherwise nobody can manage it
INSERT INTO group_members (group_id, user_id, role, created_at)
SELECT gid, owner, 0, now() FROM map WHERE owner <> 0
ON CONFLICT DO NOTHING;

INSERT INTO group_members (group_id, user_id, role, created_at)
SELECT m.gid, cm.uid::bigint, 1, now()
FROM v1.client_members cm
JOIN map m ON m.cid = cm.cid
WHERE cm.uid ~ '^[0-9]+$' AND cm.uid::bigint IN (SELECT id FROM users)
ON CONFLICT DO NOTHING;

INSERT INTO apps (id, client_id, client_secret_hash, owner_type, owner_id, name, description,
                  redirect_uris, grant_types, scopes, is_public, status, created_by,
                  created_at, updated_at)
SELECT m.aid, left(m.cid, 64), nullif(trim(coalesce(c.secret, '')), ''), 1, m.gid,
       coalesce(nullif(trim(c.name), ''), 'app-' || m.gid),
       nullif(trim(coalesce(c.description, '')), ''),
       (SELECT coalesce(array_agg(x), '{}')
        FROM (SELECT trim(v) AS x FROM regexp_split_to_table(coalesce(c.redirectUri, ''), ',') v
              WHERE trim(v) <> '' AND trim(v) <> 'NULL') s),
       ARRAY['authorization_code', 'refresh_token'],
       (SELECT coalesce(array_agg(DISTINCT s2.name), '{}') || ARRAY['openid']
        FROM v1.client_scope cs JOIN v1.scopes s2 ON s2.sid = cs.sid
        WHERE cs.cid = c.cid),
       nullif(trim(coalesce(c.secret, '')), '') IS NULL, 0,
       nullif(m.owner, 0), now(), now()
FROM map m JOIN v1.clients c ON c.cid = m.cid
ON CONFLICT (id) DO NOTHING;

COMMIT;

SELECT 'users' AS table_name, count(*) FROM users
UNION ALL SELECT 'groups', count(*) FROM groups
UNION ALL SELECT 'apps', count(*) FROM apps
UNION ALL SELECT 'group_members', count(*) FROM group_members
UNION ALL SELECT 'platform_admins', count(*) FROM platform_admins;