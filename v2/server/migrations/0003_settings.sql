-- Runtime settings editable by platform administrators. Missing keys fall back to config.yaml.
CREATE TABLE IF NOT EXISTS settings (
    key        varchar(64) PRIMARY KEY,
    value      jsonb       NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now(),
    updated_by bigint      REFERENCES users (id) ON DELETE SET NULL
);