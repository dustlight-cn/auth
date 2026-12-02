-- Resources (RFC 8707 audience) that are restricted to the members of one organisation.
CREATE TABLE IF NOT EXISTS protected_resources (
    resource_uri TEXT PRIMARY KEY,
    group_id     BIGINT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
