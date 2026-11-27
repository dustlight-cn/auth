-- Default data, translation of the legacy `data.sql` (INSERT IGNORE -> ON CONFLICT DO NOTHING).

-- root user, password hash identical to the legacy seed (password: 123456)
INSERT INTO users (uid, username, password, enabled)
VALUES (0, 'root', '$2a$10$GP57XrnKif0JriZlHCyu2OwfMvB3/VpOUEZPvvAnleVOPYpvMR79e', true)
ON CONFLICT DO NOTHING;

-- default application, used by the authorization center itself
INSERT INTO clients (cid, uid, secret, name, description, redirect_uri, access_token_validity, refresh_token_validity, additional_information, status)
VALUES ('default', 0, NULL, 'default', '系统默认应用', NULL, 7200, 86400, NULL, 0)
ON CONFLICT DO NOTHING;

-- authorities
INSERT INTO authorities (aid, authority_name, authority_description, cid) VALUES
    (0,   'WRITE_AUTHORITY',        '创建、修改以及删除任意权限。', 'default'),
    (1,   'WRITE_TYPE',             '创建、修改以及删除任意授权模式。', 'default'),
    (2,   'WRITE_SCOPE',            '创建、修改以及删除任意授权作用域。', 'default'),
    (3,   'WRITE_ROLE',             '创建、修改以及删除任意角色。', 'default'),
    (4,   'WRITE_USER',             '修改任意用户的昵称、头像以及性别。', 'default'),
    (5,   'WRITE_USER_PASSWORD',    '修改任意用户的密码。', 'default'),
    (6,   'WRITE_USER_EMAIL',       '修改任意用户的邮箱地址。', 'default'),
    (7,   'WRITE_USER_PHONE',       '修改任意用户的手机号码。', 'default'),
    (8,   'WRITE_CLIENT',           '创建、修改以及删除任意应用，包括应用详情、应用权限、应用授权模式以及应用授权作用域。', 'default'),
    (100, 'READ_USER',              '读取任意用户的全部信息，包括个人详情和角色信息。', 'default'),
    (101, 'READ_CLIENT',            '读取任意应用的全部信息，包括应用详情、应用权限、应用授权模式以及应用授权作用域。', 'default'),
    (200, 'CREATE_USER',            '创建用户。', 'default'),
    (201, 'CREATE_CLIENT',          '创建用户应用。', 'default'),
    (300, 'DELETE_USER',            '删除用户。', 'default'),
    (301, 'LOCK_USER',              '封禁或锁定用户。', 'default'),
    (400, 'GRANT_ROLE',             '为角色添加或删除权限。', 'default'),
    (401, 'GRANT_CLIENT',           '为应用添加或删除权限。', 'default'),
    (402, 'GRANT_USER',             '为用户添加或删除角色。', 'default'),
    (500, 'AUTHORIZE',              '应用授权。', 'default')
ON CONFLICT DO NOTHING;

-- roles
INSERT INTO roles (rid, role_name, role_description, cid) VALUES
    (0, 'User',          '用户', 'default'),
    (1, 'Developer',     '开发者', 'default'),
    (2, 'Administrator', '管理员', 'default'),
    (3, 'Root',          '超级管理员', 'default')
ON CONFLICT DO NOTHING;

-- scopes
INSERT INTO scopes (sid, name, subtitle, description) VALUES
    (0, 'read:user',   '读取用户信息', '读取您的所有个人资料，包括头像、用户名、昵称和邮箱等。'),
    (1, 'read:client', '读取用户应用', '读取您创建或管理的应用，包括应用的名称、描述等。')
ON CONFLICT DO NOTHING;

-- grant types
INSERT INTO grant_types (tid, name, description) VALUES
    (0, 'authorization_code',  '授权码模式'),
    (1, 'refresh_token',       '令牌刷新'),
    (2, 'implicit',            '隐式授权模式'),
    (3, 'client_credentials',  '客户端凭据模式')
ON CONFLICT DO NOTHING;

-- the default application owns every authority and scope
INSERT INTO client_authority (cid, aid)
SELECT 'default', aid FROM authorities WHERE aid BETWEEN 0 AND 999
ON CONFLICT DO NOTHING;

INSERT INTO client_scope (cid, sid, auto_approve)
SELECT 'default', sid, true FROM scopes WHERE sid BETWEEN 0 AND 999
ON CONFLICT DO NOTHING;

-- role authorities
INSERT INTO role_authority (rid, aid) VALUES (1, 201)
ON CONFLICT DO NOTHING;                                   -- Developer: create client
INSERT INTO role_authority (rid, aid) VALUES (2, 4), (2, 100), (2, 101), (2, 200), (2, 201)
ON CONFLICT DO NOTHING;                                   -- Administrator
INSERT INTO role_authority (rid, aid)
SELECT 3, aid FROM authorities WHERE aid BETWEEN 0 AND 999
ON CONFLICT DO NOTHING;                                   -- Root: everything

-- root user is a super administrator
INSERT INTO user_role (uid, rid, expired_at) VALUES (0, 3, NULL)
ON CONFLICT DO NOTHING;