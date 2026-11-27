-- Auth service schema (PostgreSQL).
--
-- Translation of the legacy MySQL `scheme.sql`:
--   * snake_case column names (the Java code used camelCase columns)
--   * `datetime` -> `timestamptz`, `tinyint(1)` -> `boolean`
--   * `ON UPDATE CURRENT_TIMESTAMP` -> `set_updated_at()` trigger
--   * MySQL ngram FULLTEXT indexes -> pg_trgm GIN indexes (same substring semantics)
--
-- Identifier columns keep their original widths so existing data can be migrated as-is.

CREATE EXTENSION IF NOT EXISTS pg_trgm;

CREATE OR REPLACE FUNCTION set_updated_at() RETURNS trigger AS $$
BEGIN
    NEW.updated_at = now();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

-- ---------------------------------------------------------------- users
CREATE TABLE IF NOT EXISTS users (
    uid                    bigint       PRIMARY KEY,
    username               varchar(64)  NOT NULL,
    password               varchar(128) NOT NULL,
    phone                  varchar(20),
    email                  varchar(320),
    nickname               varchar(32)  NOT NULL DEFAULT '',
    gender                 integer      NOT NULL DEFAULT 0,
    account_expired_at     timestamptz,
    credentials_expired_at timestamptz,
    unlocked_at            timestamptz,
    enabled                boolean      NOT NULL DEFAULT true,
    created_at             timestamptz  NOT NULL DEFAULT now(),
    updated_at             timestamptz  NOT NULL DEFAULT now(),
    CONSTRAINT users_username_key UNIQUE (username),
    CONSTRAINT users_phone_key UNIQUE (phone),
    CONSTRAINT users_email_key UNIQUE (email)
);

CREATE INDEX IF NOT EXISTS users_username_trgm ON users USING gin (username gin_trgm_ops);
CREATE INDEX IF NOT EXISTS users_nickname_trgm ON users USING gin (nickname gin_trgm_ops);
CREATE INDEX IF NOT EXISTS users_email_trgm ON users USING gin (email gin_trgm_ops);
CREATE INDEX IF NOT EXISTS users_phone_trgm ON users USING gin (phone gin_trgm_ops);

DROP TRIGGER IF EXISTS users_updated_at ON users;
CREATE TRIGGER users_updated_at BEFORE UPDATE ON users
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ---------------------------------------------------------------- grant types
CREATE TABLE IF NOT EXISTS grant_types (
    tid         bigint      PRIMARY KEY,
    name        varchar(45) NOT NULL,
    description varchar(256),
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT grant_types_name_key UNIQUE (name)
);

DROP TRIGGER IF EXISTS grant_types_updated_at ON grant_types;
CREATE TRIGGER grant_types_updated_at BEFORE UPDATE ON grant_types
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ---------------------------------------------------------------- scopes
CREATE TABLE IF NOT EXISTS scopes (
    sid         bigint      PRIMARY KEY,
    name        varchar(45) NOT NULL,
    subtitle    varchar(64),
    description varchar(256),
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT scopes_name_key UNIQUE (name)
);

DROP TRIGGER IF EXISTS scopes_updated_at ON scopes;
CREATE TRIGGER scopes_updated_at BEFORE UPDATE ON scopes
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ---------------------------------------------------------------- clients (applications)
CREATE TABLE IF NOT EXISTS clients (
    cid                    varchar(64)  PRIMARY KEY,
    uid                    bigint       NOT NULL,
    secret                 varchar(128),
    name                   varchar(64)  NOT NULL,
    description            varchar(256),
    redirect_uri           varchar(1024),
    access_token_validity  integer      DEFAULT 7200,
    refresh_token_validity integer      DEFAULT 86400,
    additional_information varchar(2048),
    status                 integer      DEFAULT 0,
    created_at             timestamptz  NOT NULL DEFAULT now(),
    updated_at             timestamptz  NOT NULL DEFAULT now(),
    CONSTRAINT clients_name_key UNIQUE (name),
    CONSTRAINT clients_owner_fk FOREIGN KEY (uid) REFERENCES users (uid)
        ON DELETE CASCADE ON UPDATE CASCADE
);

CREATE INDEX IF NOT EXISTS clients_uid_idx ON clients (uid);
CREATE INDEX IF NOT EXISTS clients_name_trgm ON clients USING gin (name gin_trgm_ops);
CREATE INDEX IF NOT EXISTS clients_description_trgm ON clients USING gin (description gin_trgm_ops);
CREATE INDEX IF NOT EXISTS clients_redirect_trgm ON clients USING gin (redirect_uri gin_trgm_ops);

DROP TRIGGER IF EXISTS clients_updated_at ON clients;
CREATE TRIGGER clients_updated_at BEFORE UPDATE ON clients
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ---------------------------------------------------------------- roles
CREATE TABLE IF NOT EXISTS roles (
    rid              bigint       PRIMARY KEY,
    cid              varchar(64)  NOT NULL,
    role_name        varchar(64)  NOT NULL,
    role_description varchar(128),
    created_at       timestamptz  NOT NULL DEFAULT now(),
    updated_at       timestamptz  NOT NULL DEFAULT now(),
    CONSTRAINT roles_name_cid_key UNIQUE (role_name, cid),
    CONSTRAINT roles_cid_fk FOREIGN KEY (cid) REFERENCES clients (cid)
        ON DELETE CASCADE ON UPDATE CASCADE
);

CREATE INDEX IF NOT EXISTS roles_cid_idx ON roles (cid);
CREATE INDEX IF NOT EXISTS roles_name_idx ON roles (role_name);

DROP TRIGGER IF EXISTS roles_updated_at ON roles;
CREATE TRIGGER roles_updated_at BEFORE UPDATE ON roles
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ---------------------------------------------------------------- authorities
CREATE TABLE IF NOT EXISTS authorities (
    aid                   bigint      PRIMARY KEY,
    authority_name        varchar(64) NOT NULL,
    cid                   varchar(64) NOT NULL,
    authority_description varchar(128),
    created_at            timestamptz NOT NULL DEFAULT now(),
    updated_at            timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT authorities_name_cid_key UNIQUE (authority_name, cid),
    CONSTRAINT authorities_cid_fk FOREIGN KEY (cid) REFERENCES clients (cid)
        ON DELETE CASCADE ON UPDATE CASCADE
);

CREATE INDEX IF NOT EXISTS authorities_name_idx ON authorities (authority_name);
CREATE INDEX IF NOT EXISTS authorities_cid_idx ON authorities (cid);

DROP TRIGGER IF EXISTS authorities_updated_at ON authorities;
CREATE TRIGGER authorities_updated_at BEFORE UPDATE ON authorities
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ---------------------------------------------------------------- resources (resource servers)
CREATE TABLE IF NOT EXISTS resources (
    rid        varchar(64) PRIMARY KEY,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT resources_client_fk FOREIGN KEY (rid) REFERENCES clients (cid)
        ON DELETE CASCADE ON UPDATE CASCADE
);

DROP TRIGGER IF EXISTS resources_updated_at ON resources;
CREATE TRIGGER resources_updated_at BEFORE UPDATE ON resources
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ---------------------------------------------------------------- relations
CREATE TABLE IF NOT EXISTS client_authority (
    cid varchar(64) NOT NULL,
    aid bigint      NOT NULL,
    PRIMARY KEY (cid, aid),
    CONSTRAINT client_authority_cid_fk FOREIGN KEY (cid) REFERENCES clients (cid)
        ON DELETE CASCADE ON UPDATE CASCADE,
    CONSTRAINT client_authority_aid_fk FOREIGN KEY (aid) REFERENCES authorities (aid)
        ON DELETE CASCADE ON UPDATE CASCADE
);
CREATE INDEX IF NOT EXISTS client_authority_aid_idx ON client_authority (aid);

CREATE TABLE IF NOT EXISTS client_resource (
    cid varchar(64) NOT NULL,
    rid varchar(64) NOT NULL,
    PRIMARY KEY (cid, rid),
    CONSTRAINT client_resource_cid_fk FOREIGN KEY (cid) REFERENCES clients (cid)
        ON DELETE CASCADE ON UPDATE CASCADE,
    CONSTRAINT client_resource_rid_fk FOREIGN KEY (rid) REFERENCES resources (rid)
        ON DELETE CASCADE ON UPDATE CASCADE
);
CREATE INDEX IF NOT EXISTS client_resource_rid_idx ON client_resource (rid);

CREATE TABLE IF NOT EXISTS client_scope (
    cid          varchar(64) NOT NULL,
    sid          bigint      NOT NULL,
    auto_approve boolean,
    PRIMARY KEY (cid, sid),
    CONSTRAINT client_scope_cid_fk FOREIGN KEY (cid) REFERENCES clients (cid)
        ON DELETE CASCADE ON UPDATE CASCADE,
    CONSTRAINT client_scope_sid_fk FOREIGN KEY (sid) REFERENCES scopes (sid)
        ON DELETE CASCADE ON UPDATE CASCADE
);
CREATE INDEX IF NOT EXISTS client_scope_sid_idx ON client_scope (sid);

CREATE TABLE IF NOT EXISTS client_members (
    cid varchar(64) NOT NULL,
    uid bigint      NOT NULL,
    PRIMARY KEY (cid, uid),
    CONSTRAINT client_members_cid_fk FOREIGN KEY (cid) REFERENCES clients (cid)
        ON DELETE CASCADE ON UPDATE CASCADE,
    CONSTRAINT client_members_uid_fk FOREIGN KEY (uid) REFERENCES users (uid)
        ON DELETE CASCADE ON UPDATE CASCADE
);
CREATE INDEX IF NOT EXISTS client_members_uid_idx ON client_members (uid);

CREATE TABLE IF NOT EXISTS client_grant_types (
    cid varchar(64) NOT NULL,
    tid bigint      NOT NULL,
    PRIMARY KEY (cid, tid),
    CONSTRAINT client_grant_types_cid_fk FOREIGN KEY (cid) REFERENCES clients (cid)
        ON DELETE CASCADE ON UPDATE CASCADE,
    CONSTRAINT client_grant_types_tid_fk FOREIGN KEY (tid) REFERENCES grant_types (tid)
        ON DELETE CASCADE ON UPDATE CASCADE
);
CREATE INDEX IF NOT EXISTS client_grant_types_tid_idx ON client_grant_types (tid);

CREATE TABLE IF NOT EXISTS role_authority (
    rid bigint NOT NULL,
    aid bigint NOT NULL,
    PRIMARY KEY (rid, aid),
    CONSTRAINT role_authority_rid_fk FOREIGN KEY (rid) REFERENCES roles (rid)
        ON DELETE CASCADE ON UPDATE CASCADE,
    CONSTRAINT role_authority_aid_fk FOREIGN KEY (aid) REFERENCES authorities (aid)
        ON DELETE CASCADE ON UPDATE CASCADE
);
CREATE INDEX IF NOT EXISTS role_authority_aid_idx ON role_authority (aid);

CREATE TABLE IF NOT EXISTS user_role (
    uid        bigint      NOT NULL,
    rid        bigint      NOT NULL,
    expired_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (uid, rid),
    CONSTRAINT user_role_uid_fk FOREIGN KEY (uid) REFERENCES users (uid)
        ON DELETE CASCADE ON UPDATE CASCADE,
    CONSTRAINT user_role_rid_fk FOREIGN KEY (rid) REFERENCES roles (rid)
        ON DELETE CASCADE ON UPDATE CASCADE
);
CREATE INDEX IF NOT EXISTS user_role_rid_idx ON user_role (rid);

DROP TRIGGER IF EXISTS user_role_updated_at ON user_role;
CREATE TRIGGER user_role_updated_at BEFORE UPDATE ON user_role
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();