-- Seed data for a fresh v2 deployment.

-- root / 123456, platform administrator
INSERT INTO users (id, username, email, password_hash, display_name, status)
VALUES (0, 'root', NULL, '$2a$10$GP57XrnKif0JriZlHCyu2OwfMvB3/VpOUEZPvvAnleVOPYpvMR79e', 'root', 0)
ON CONFLICT DO NOTHING;

INSERT INTO platform_admins (user_id) VALUES (0)
ON CONFLICT DO NOTHING;