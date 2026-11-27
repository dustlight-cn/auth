-- Auth v2 schema (PostgreSQL): GitHub-organization model.
--
--   users        global identities (OIDC `sub` is the user id)
--   groups       organizations; membership decides who can manage what
--   apps         OAuth clients owned by exactly one user or one group
--   oauth_grants consents granted by a user to an app ("my authorizations")
--   sessions     login sessions (token revocation, device list)
--   audit_logs   append-only audit trail
--
-- There is deliberately no per-app role/authority model: permissions are derived from
-- ownership + organization membership (see docs/V2-DESIGN.md section 2.2).

CREATE EXTENSION IF NOT EXISTS pg_trgm;

CREATE OR REPLACE FUNCTION set_updated_at() RETURNS trigger AS $$
BEGIN
    NEW.updated_at = now();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

-- ------------------------------------------------------------------ users
CREATE TABLE IF NOT EXISTS users (
    id             bigint       PRIMARY KEY,
    username       varchar(64)  NOT NULL,
    email          varchar(320),
    phone          varchar(20),
    password_hash  varchar(128) NOT NULL,
    display_name   varchar(64)  NOT NULL DEFAULT '',
    avatar_key     text,
    email_verified boolean      NOT NULL DEFAULT false,
    phone_verified boolean      NOT NULL DEFAULT false,
    status         smallint     NOT NULL DEFAULT 0,          -- 0 active, 1 disabled
    created_at     timestamptz  NOT NULL DEFAULT now(),
    updated_at     timestamptz  NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX IF NOT EXISTS users_username_key ON users (lower(username));
CREATE UNIQUE INDEX IF NOT EXISTS users_email_key ON users (lower(email)) WHERE email IS NOT NULL;
CREATE UNIQUE INDEX IF NOT EXISTS users_phone_key ON users (phone) WHERE phone IS NOT NULL;
CREATE INDEX IF NOT EXISTS users_username_trgm ON users USING gin (username gin_trgm_ops);

DROP TRIGGER IF EXISTS users_updated_at ON users;
CREATE TRIGGER users_updated_at BEFORE UPDATE ON users
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ------------------------------------------------------------------ groups (organizations)
CREATE TABLE IF NOT EXISTS groups (
    id          bigint      PRIMARY KEY,
    slug        varchar(48) NOT NULL,
    name        varchar(64) NOT NULL,
    description varchar(256),
    is_public   boolean     NOT NULL DEFAULT false,
    owner_id    bigint      NOT NULL REFERENCES users (id) ON DELETE RESTRICT,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX IF NOT EXISTS groups_slug_key ON groups (lower(slug));
CREATE INDEX IF NOT EXISTS groups_name_trgm ON groups USING gin (name gin_trgm_ops);

DROP TRIGGER IF EXISTS groups_updated_at ON groups;
CREATE TRIGGER groups_updated_at BEFORE UPDATE ON groups
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE IF NOT EXISTS group_members (
    group_id   bigint      NOT NULL REFERENCES groups (id) ON DELETE CASCADE,
    user_id    bigint      NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    role       smallint    NOT NULL DEFAULT 1,               -- 0 owner, 1 member
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (group_id, user_id)
);
CREATE INDEX IF NOT EXISTS group_members_user_idx ON group_members (user_id);

-- ------------------------------------------------------------------ apps (oauth clients)
CREATE TABLE IF NOT EXISTS apps (
    id                  bigint       PRIMARY KEY,
    client_id           varchar(64)  NOT NULL,
    client_secret_hash  varchar(128),                        -- NULL = public client (PKCE only)
    owner_type          smallint     NOT NULL,               -- 0 user, 1 group
    owner_id            bigint       NOT NULL,
    name                varchar(64)  NOT NULL,
    description         varchar(256),
    redirect_uris       text[]       NOT NULL DEFAULT '{}',
    grant_types         text[]       NOT NULL DEFAULT '{authorization_code,refresh_token}',
    scopes              text[]       NOT NULL DEFAULT '{openid,profile,email}',
    is_public           boolean      NOT NULL DEFAULT false,
    access_token_ttl    integer      NOT NULL DEFAULT 900,   -- seconds
    refresh_token_ttl   integer      NOT NULL DEFAULT 2592000,
    logo_key            text,
    status              smallint     NOT NULL DEFAULT 0,     -- 0 active, 1 disabled
    created_by          bigint       REFERENCES users (id) ON DELETE SET NULL,
    created_at          timestamptz  NOT NULL DEFAULT now(),
    updated_at          timestamptz  NOT NULL DEFAULT now(),
    CONSTRAINT apps_owner_type_check CHECK (owner_type IN (0, 1)),
    CONSTRAINT apps_is_public_check CHECK (is_public OR client_secret_hash IS NOT NULL)
);

CREATE UNIQUE INDEX IF NOT EXISTS apps_client_id_key ON apps (client_id);
CREATE UNIQUE INDEX IF NOT EXISTS apps_owner_name_key ON apps (owner_type, owner_id, lower(name));
CREATE INDEX IF NOT EXISTS apps_owner_idx ON apps (owner_type, owner_id);
CREATE INDEX IF NOT EXISTS apps_name_trgm ON apps USING gin (name gin_trgm_ops);

DROP TRIGGER IF EXISTS apps_updated_at ON apps;
CREATE TRIGGER apps_updated_at BEFORE UPDATE ON apps
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- users explicitly allowed to administer an app (besides its owner and the group owners)
CREATE TABLE IF NOT EXISTS app_admins (
    app_id     bigint      NOT NULL REFERENCES apps (id) ON DELETE CASCADE,
    user_id    bigint      NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    granted_by bigint      REFERENCES users (id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (app_id, user_id)
);

-- ------------------------------------------------------------------ consents
CREATE TABLE IF NOT EXISTS oauth_grants (
    id           bigint      PRIMARY KEY,
    user_id      bigint      NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    app_id       bigint      NOT NULL REFERENCES apps (id) ON DELETE CASCADE,
    scopes       text[]      NOT NULL DEFAULT '{}',
    created_at   timestamptz NOT NULL DEFAULT now(),
    last_used_at timestamptz,
    revoked_at   timestamptz,
    CONSTRAINT oauth_grants_user_app_key UNIQUE (user_id, app_id)
);
CREATE INDEX IF NOT EXISTS oauth_grants_app_idx ON oauth_grants (app_id);

-- ------------------------------------------------------------------ sessions
CREATE TABLE IF NOT EXISTS sessions (
    id           uuid        PRIMARY KEY,
    user_id      bigint      NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    client_id    varchar(64) NOT NULL,
    ip           inet,
    user_agent   text,
    amr          text[]      NOT NULL DEFAULT '{pwd}',
    created_at   timestamptz NOT NULL DEFAULT now(),
    last_seen_at timestamptz NOT NULL DEFAULT now(),
    revoked_at   timestamptz
);
CREATE INDEX IF NOT EXISTS sessions_user_idx ON sessions (user_id) WHERE revoked_at IS NULL;

-- ------------------------------------------------------------------ audit
CREATE TABLE IF NOT EXISTS audit_logs (
    id          bigint      PRIMARY KEY,
    at          timestamptz NOT NULL DEFAULT now(),
    actor_type  smallint    NOT NULL DEFAULT 0,              -- 0 user, 1 app, 2 system
    actor_id    bigint,
    action      varchar(64) NOT NULL,
    target_type varchar(32),
    target_id   bigint,
    group_id    bigint,
    ip          inet,
    user_agent  text,
    request_id  uuid,
    data        jsonb
);
CREATE INDEX IF NOT EXISTS audit_logs_at_idx ON audit_logs (at DESC);
CREATE INDEX IF NOT EXISTS audit_logs_group_idx ON audit_logs (group_id, at DESC);
CREATE INDEX IF NOT EXISTS audit_logs_action_idx ON audit_logs (action, at DESC);

-- ------------------------------------------------------------------ platform operators
CREATE TABLE IF NOT EXISTS platform_admins (
    user_id    bigint      PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    created_at timestamptz NOT NULL DEFAULT now()
);