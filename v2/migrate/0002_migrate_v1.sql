-- v1 -> v2 data migration.
--
-- Prerequisites (see run.sh):
--   1. the whole v1 schema was moved into the `v1` schema of the target database;
--   2. the v2 schema (server/migrations/0001_schema.sql) was applied to `public`;
--   3. the v2 `public` tables are empty (run once on a fresh v2 database).
--
-- Mapping (see README.md for the rationale):
--   v1.users                -> users (uid/username/password hash kept, nickname -> display_name)
--   v1.clients              -> one v2 group (same members) + one v2 app owned by that group
--   v1.clients.uid          -> group owner (role 0) and app.created_by
--   v1.client_members       -> group member (role 1)
--   v1.user_role + v1.roles -> group owner when the role is Root/Owner/Administrator, member otherwise
--   v1.clients.secret       -> apps.client_secret_hash (bcrypt hash is copied as is)
--   v1.client_scope         -> apps.scopes (+ `openid` when missing, so OIDC keeps working)
--   v1.client_grant_types   -> apps.grant_types (implicit/password are dropped: v2 only supports
--                              authorization_code, refresh_token and client_credentials)
--   v1.clients.redirect_uri -> apps.redirect_uris (comma/space separated string -> array)
--   role named `Root`       -> platform_admins

BEGIN;

-- ---------------------------------------------------------------- users
INSERT INTO public.users (id, username, email, phone, password_hash, display_name,
                          email_verified, phone_verified, status, created_at, updated_at)
SELECT u.uid,
       u.username,
       nullif(trim(u.email), ''),
       nullif(trim(u.phone), ''),
       u.password,
       coalesce(nullif(u.nickname, ''), u.username),
       false,
       false,
       CASE WHEN coalesce(u.enabled, true) THEN 0 ELSE 1 END,
       u.created_at,
       u.updated_at
FROM v1.users u
ON CONFLICT (id) DO NOTHING;

-- ---------------------------------------------------------------- groups (one per v1 client)
CREATE TEMP TABLE tmp_group ON COMMIT DROP AS
WITH base AS (
    SELECT c.cid,
           c.uid,
           c.name,
           c.description,
           1000 + row_number() OVER (ORDER BY c.cid) AS gid,
           trim(both '-' from lower(regexp_replace(c.cid, '[^a-zA-Z0-9]+', '-', 'g'))) AS raw_slug
    FROM v1.clients c
), fixed AS (
    SELECT *,
           CASE
               WHEN raw_slug ~ '^[a-z0-9][a-z0-9-]{1,47}$' THEN raw_slug
               ELSE 'g-' || substr(md5(cid), 1, 8)
           END AS slug0
    FROM base
), dedup AS (
    SELECT *, row_number() OVER (PARTITION BY slug0 ORDER BY cid) AS n
    FROM fixed
)
SELECT cid, uid, name, description, gid,
       CASE WHEN n = 1 THEN slug0 ELSE substr(slug0, 1, 40) || '-' || n END AS slug
FROM dedup;

INSERT INTO public.groups (id, slug, name, description, is_public, owner_id, created_at, updated_at)
SELECT gid, slug, name, coalesce(description, ''), false, uid, now(), now()
FROM tmp_group;

-- ---------------------------------------------------------------- members
INSERT INTO public.group_members (group_id, user_id, role, created_at)
SELECT gid, uid, 0, now() FROM tmp_group
ON CONFLICT (group_id, user_id) DO NOTHING;

INSERT INTO public.group_members (group_id, user_id, role, created_at)
SELECT t.gid, m.uid, 1, now()
FROM v1.client_members m
JOIN tmp_group t ON t.cid = m.cid
ON CONFLICT (group_id, user_id) DO UPDATE SET role = LEAST(public.group_members.role, EXCLUDED.role);

INSERT INTO public.group_members (group_id, user_id, role, created_at)
SELECT t.gid,
       ur.uid,
       CASE WHEN lower(r.role_name) IN ('root', 'owner', 'administrator', 'admin') THEN 0 ELSE 1 END,
       now()
FROM v1.user_role ur
JOIN v1.roles r ON r.rid = ur.rid
JOIN tmp_group t ON t.cid = r.cid
ON CONFLICT (group_id, user_id) DO UPDATE SET role = LEAST(public.group_members.role, EXCLUDED.role);

-- ---------------------------------------------------------------- apps
INSERT INTO public.apps (id, client_id, client_secret_hash, owner_type, owner_id, name, description,
                         redirect_uris, grant_types, scopes, is_public, access_token_ttl,
                         refresh_token_ttl, created_by, status, created_at, updated_at)
SELECT 2000 + row_number() OVER (ORDER BY c.cid),
       c.cid,
       nullif(c.secret, ''),
       1,
       t.gid,
       c.name,
       coalesce(c.description, ''),
       CASE
           WHEN c.redirect_uri IS NULL OR trim(c.redirect_uri) = '' THEN '{}'::text[]
           ELSE regexp_split_to_array(trim(c.redirect_uri), '\s*[,\s]\s*')
       END,
       coalesce(gts.names, '{authorization_code,refresh_token}'::text[]),
       coalesce(scs.names, '{openid,profile,email}'::text[]),
       c.secret IS NULL,
       coalesce(c.access_token_validity, 7200),
       coalesce(c.refresh_token_validity, 86400),
       c.uid,
       coalesce(c.status, 0),
       c.created_at,
       c.updated_at
FROM v1.clients c
JOIN tmp_group t ON t.cid = c.cid
LEFT JOIN LATERAL (
    SELECT array_agg(gt.name ORDER BY gt.tid) AS names
    FROM v1.client_grant_types cgt
    JOIN v1.grant_types gt ON gt.tid = cgt.tid
    WHERE cgt.cid = c.cid
      AND gt.name IN ('authorization_code', 'refresh_token', 'client_credentials')
) gts ON true
LEFT JOIN LATERAL (
    SELECT CASE
               WHEN 'openid' = ANY (array_agg(s.name)) THEN array_agg(s.name ORDER BY s.sid)
               ELSE array_append(array_agg(s.name ORDER BY s.sid), 'openid')
           END AS names
    FROM v1.client_scope cs
    JOIN v1.scopes s ON s.sid = cs.sid
    WHERE cs.cid = c.cid
) scs ON true;

-- ---------------------------------------------------------------- platform admins
INSERT INTO public.platform_admins (user_id, created_at)
SELECT DISTINCT ur.uid, now()
FROM v1.user_role ur
JOIN v1.roles r ON r.rid = ur.rid
WHERE lower(r.role_name) = 'root'
ON CONFLICT (user_id) DO NOTHING;

COMMIT;

-- ---------------------------------------------------------------- report
SELECT 'users' AS table_name, count(*) AS rows FROM public.users
UNION ALL SELECT 'groups', count(*) FROM public.groups
UNION ALL SELECT 'group_members', count(*) FROM public.group_members
UNION ALL SELECT 'apps', count(*) FROM public.apps
UNION ALL SELECT 'platform_admins', count(*) FROM public.platform_admins
ORDER BY table_name;