-- Seed data for a fresh v2 deployment.

-- root / 123456, platform administrator
INSERT INTO users (id, username, email, password_hash, display_name, status)
VALUES (0, 'root', NULL, '$2a$10$GP57XrnKif0JriZlHCyu2OwfMvB3/VpOUEZPvvAnleVOPYpvMR79e', 'root', 0)
ON CONFLICT DO NOTHING;

INSERT INTO platform_admins (user_id) VALUES (0)
ON CONFLICT DO NOTHING;

-- First-party public client used by the web console (login issues tokens for it).
-- It has no redirect URIs because the console talks to /v2/* with a bearer token;
-- third-party apps must register their own client.
INSERT INTO apps (id, client_id, client_secret_hash, owner_type, owner_id, name, description,
                  redirect_uris, grant_types, scopes, is_public, created_by)
VALUES (1, 'console', NULL, 0, 0, 'console', 'First-party web console client',
        '{}', '{authorization_code,refresh_token}', '{openid,profile,email,phone}', true, 0)
ON CONFLICT DO NOTHING;