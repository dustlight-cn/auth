#!/usr/bin/env python3
"""Generate v2/server/openapi.json from a compact endpoint table.

    python3 openapi_gen.py > openapi.json
"""
import json

SERVER = "https://auth.example.com"


def ref(name):
    return {"$ref": f"#/components/schemas/{name}"}


def body(schema, required=True):
    return {"required": required, "content": {"application/json": {"schema": schema}}}


def json_response(schema, description="OK"):
    return {"description": description, "content": {"application/json": {"schema": schema}}}


def txt_response(description="OK"):
    return {"description": description}


ERROR = {"$ref": "#/components/responses/Error"}

# (method, path, tag, summary, request schema, response schema or None, auth, params)
ENDPOINTS = [
    ("post", "/v2/auth/register", "auth", "注册（用户名 + 密码，可选邮箱）", ref("RegisterRequest"), ref("UserEnvelope"), False, []),
    ("post", "/v2/auth/login", "auth", "登录，返回访问令牌与用户信息", ref("LoginRequest"), ref("LoginResponse"), False, []),
    ("post", "/v2/auth/logout", "auth", "注销当前令牌与会话", None, ref("Ok"), True, []),
    ("post", "/v2/auth/password/forgot", "auth", "发送密码重置验证码（不泄露账号是否存在）", ref("EmailRequest"), ref("SentResponse"), False, []),
    ("post", "/v2/auth/password/reset", "auth", "用验证码重置密码（会踢掉全部会话）", ref("ResetPasswordRequest"), ref("Ok"), False, []),
    ("post", "/v2/auth/email/code", "auth", "向待验证邮箱发送验证码", ref("EmailRequest"), ref("SentResponse"), True, []),
    ("post", "/v2/auth/email/verify", "auth", "校验验证码并更新邮箱", ref("CodeRequest"), ref("User"), True, []),

    ("get", "/v2/me", "me", "当前用户（含组织归属与平台管理员标记）", None, ref("User"), True, []),
    ("patch", "/v2/me", "me", "修改显示名称 / 邮箱（改邮箱后需重新验证）", ref("PatchMeRequest"), ref("User"), True, []),
    ("put", "/v2/me/password", "me", "修改密码", ref("ChangePasswordRequest"), ref("Ok"), True, []),
    ("get", "/v2/me/groups", "me", "我加入的组织", None, ref("GroupList"), True, []),
    ("get", "/v2/me/grants", "me", "我授权过的应用", None, ref("GrantList"), True, []),
    ("delete", "/v2/me/grants/{grant_id}", "me", "撤销某个应用的授权", None, ref("Ok"), True, [{"name": "grant_id", "in": "path", "required": True, "schema": {"type": "string"}}]),
    ("get", "/v2/me/sessions", "me", "我的登录会话", None, ref("SessionList"), True, []),
    ("delete", "/v2/me/sessions/{sid}", "me", "下线某个会话", None, ref("Ok"), True, [{"name": "sid", "in": "path", "required": True, "schema": {"type": "string", "format": "uuid"}}]),

    ("get", "/v2/groups", "groups", "我可见的组织（平台管理员可见全部）", None, ref("GroupList"), True, []),
    ("post", "/v2/groups", "groups", "创建组织（创建者成为 owner）", ref("CreateGroupRequest"), ref("Group"), True, []),
    ("get", "/v2/groups/{gid}", "groups", "组织详情", None, ref("Group"), True, [{"name": "gid", "in": "path", "required": True, "schema": {"type": "string"}}]),
    ("patch", "/v2/groups/{gid}", "groups", "修改组织（仅 owner）", ref("UpdateGroupRequest"), ref("Group"), True, [{"name": "gid", "in": "path", "required": True, "schema": {"type": "string"}}]),
    ("delete", "/v2/groups/{gid}", "groups", "删除组织（名下不能还有应用）", None, ref("Ok"), True, [{"name": "gid", "in": "path", "required": True, "schema": {"type": "string"}}]),
    ("get", "/v2/groups/{gid}/members", "groups", "组织成员", None, ref("MemberList"), True, [{"name": "gid", "in": "path", "required": True, "schema": {"type": "string"}}]),
    ("put", "/v2/groups/{gid}/members/{uid}", "groups", "添加成员或修改角色（可为 `0` 并在 body 里给 username）", ref("AddMemberRequest"), ref("Ok"), True,
     [{"name": "gid", "in": "path", "required": True, "schema": {"type": "string"}}, {"name": "uid", "in": "path", "required": True, "schema": {"type": "string"}}]),
    ("delete", "/v2/groups/{gid}/members/{uid}", "groups", "移除成员（至少保留一个 owner）", None, ref("Ok"), True,
     [{"name": "gid", "in": "path", "required": True, "schema": {"type": "string"}}, {"name": "uid", "in": "path", "required": True, "schema": {"type": "string"}}]),
    ("get", "/v2/groups/{gid}/apps", "apps", "组织名下的应用", None, ref("AppList"), True, [{"name": "gid", "in": "path", "required": True, "schema": {"type": "string"}}]),
    ("post", "/v2/groups/{gid}/apps", "apps", "在组织下创建应用（密钥只返回一次）", ref("CreateAppRequest"), ref("AppWithSecret"), True, [{"name": "gid", "in": "path", "required": True, "schema": {"type": "string"}}]),

    ("get", "/v2/apps", "apps", "我可见的应用（个人 + 组织的）", None, ref("AppList"), True, []),
    ("post", "/v2/apps", "apps", "创建个人应用", ref("CreateAppRequest"), ref("AppWithSecret"), True, []),
    ("get", "/v2/apps/{aid}", "apps", "应用详情", None, ref("App"), True, [{"name": "aid", "in": "path", "required": True, "schema": {"type": "string"}}]),
    ("patch", "/v2/apps/{aid}", "apps", "修改应用", ref("UpdateAppRequest"), ref("App"), True, [{"name": "aid", "in": "path", "required": True, "schema": {"type": "string"}}]),
    ("delete", "/v2/apps/{aid}", "apps", "删除应用", None, ref("Ok"), True, [{"name": "aid", "in": "path", "required": True, "schema": {"type": "string"}}]),
    ("put", "/v2/apps/{aid}/secret", "apps", "轮换客户端密钥（旧密钥立即失效）", None, ref("ClientSecret"), True, [{"name": "aid", "in": "path", "required": True, "schema": {"type": "string"}}]),
    ("get", "/v2/apps/{aid}/grants", "apps", "授权过该应用的用户", None, ref("AppGrantList"), True, [{"name": "aid", "in": "path", "required": True, "schema": {"type": "string"}}]),
    ("get", "/v2/apps/{aid}/logo", "files", "应用图标", None, None, False, [{"name": "aid", "in": "path", "required": True, "schema": {"type": "string"}}]),
    ("put", "/v2/apps/{aid}/logo", "files", "上传应用图标（PNG/JPEG/WebP，≤2MiB）", {"type": "string", "format": "binary"}, ref("Ok"), True, [{"name": "aid", "in": "path", "required": True, "schema": {"type": "string"}}]),

    ("get", "/v2/users/{uid}/avatar", "files", "用户头像", None, None, False, [{"name": "uid", "in": "path", "required": True, "schema": {"type": "string"}}]),
    ("put", "/v2/users/{uid}/avatar", "files", "上传头像（本人或平台管理员，PNG/JPEG/WebP，≤2MiB）", {"type": "string", "format": "binary"}, ref("Ok"), True, [{"name": "uid", "in": "path", "required": True, "schema": {"type": "string"}}]),
    ("delete", "/v2/users/{uid}/avatar", "files", "删除头像", None, ref("Ok"), True, [{"name": "uid", "in": "path", "required": True, "schema": {"type": "string"}}]),

    ("get", "/v2/admin/users", "admin", "平台管理员：用户列表（`?q=` 搜索）", None, ref("UserList"), True,
     [{"name": "q", "in": "query", "schema": {"type": "string"}}, {"name": "limit", "in": "query", "schema": {"type": "integer", "default": 50}}]),
    ("patch", "/v2/admin/users/{uid}", "admin", "平台管理员：禁用 / 启用账号（不能禁用自己）", ref("SetStatusRequest"), ref("Ok"), True,
     [{"name": "uid", "in": "path", "required": True, "schema": {"type": "string"}}]),
    ("get", "/v2/admin/groups", "admin", "平台管理员：全部组织", None, ref("GroupList"), True,
     [{"name": "q", "in": "query", "schema": {"type": "string"}}]),
    ("get", "/v2/admin/audit-logs", "admin", "平台管理员：审计日志", None, ref("AuditList"), True,
     [{"name": "action", "in": "query", "schema": {"type": "string"}}, {"name": "group_id", "in": "query", "schema": {"type": "string"}},
      {"name": "limit", "in": "query", "schema": {"type": "integer", "default": 100}}]),

    ("get", "/oauth/authorize", "oauth", "授权端点：返回应用信息与是否需要用户同意（需用户令牌）", None, ref("AuthorizeResponse"), True, []),
    ("post", "/oauth/authorize", "oauth", "提交同意结果 `{approved: true}`（需要同意时返回的 Cookie）", ref("ApproveRequest"), ref("ApproveResponse"), True, []),
    ("post", "/oauth/token", "oauth", "令牌端点：authorization_code / refresh_token / client_credentials", None, ref("TokenResponse"), False, []),
    ("post", "/oauth/revoke", "oauth", "撤销访问令牌或刷新令牌", None, None, False, []),
    ("post", "/oauth/introspect", "oauth", "令牌自省（RFC 7662）", None, ref("Introspection"), False, []),
    ("get", "/userinfo", "oidc", "OpenID Connect UserInfo", None, ref("UserInfo"), True, []),
    ("get", "/jwks", "oidc", "JWKS（RS256 公钥）", None, None, False, []),
    ("get", "/.well-known/openid-configuration", "oidc", "OpenID Connect Discovery", None, None, False, []),
]


def operation(method, path, tag, summary, request, response, auth, params):
    op = {
        "tags": [tag],
        "summary": summary,
        "operationId": f"{method}_{path.strip('/').replace('/', '_').replace('{', '').replace('}', '').replace('.', '')}",
        "parameters": params,
        "responses": {},
    }
    if request is not None:
        if isinstance(request, dict) and request.get("type") == "string":
            op["requestBody"] = {"required": True, "content": {"image/png": {"schema": request}, "image/jpeg": {"schema": request}, "image/webp": {"schema": request}}}
        else:
            op["requestBody"] = body(request)
    if response is not None:
        op["responses"]["200"] = json_response(response)
    else:
        op["responses"]["200"] = txt_response()
    op["responses"]["default"] = ERROR
    if auth:
        op["security"] = [{"bearer": []}]
    return op


paths = {}
for method, path, tag, summary, request, response, auth, params in ENDPOINTS:
    paths.setdefault(path, {})[method] = operation(method, path, tag, summary, request, response, auth, params)

schemas = {
    "Error": {
        "type": "object",
        "properties": {
            "code": {"type": "integer", "description": "业务错误码，HTTP 状态由它推导"},
            "message": {"type": "string"},
            "details": {"type": "string", "nullable": True},
        },
        "required": ["code", "message"],
    },
    "Ok": {"type": "object", "properties": {"ok": {"type": "boolean"}}},
    "SentResponse": {"type": "object", "properties": {"sent": {"type": "boolean"}, "code": {"type": "string", "description": "仅当开启 codes.dev_expose 时返回"}}},
    "RegisterRequest": {"type": "object", "required": ["username", "password"], "properties": {
        "username": {"type": "string"}, "password": {"type": "string"}, "email": {"type": "string"}, "display_name": {"type": "string"}}},
    "LoginRequest": {"type": "object", "required": ["login", "password"], "properties": {
        "login": {"type": "string", "description": "用户名或邮箱"}, "password": {"type": "string"}}},
    "LoginResponse": {"type": "object", "properties": {
        "access_token": {"type": "string"}, "token_type": {"type": "string"}, "expires_in": {"type": "integer"},
        "refresh_token": {"type": "string"}, "scope": {"type": "string"}, "session_id": {"type": "string"},
        "user": ref("User")}},
    "EmailRequest": {"type": "object", "required": ["email"], "properties": {"email": {"type": "string"}}},
    "CodeRequest": {"type": "object", "required": ["code"], "properties": {"code": {"type": "string"}}},
    "ResetPasswordRequest": {"type": "object", "required": ["email", "code", "password"], "properties": {
        "email": {"type": "string"}, "code": {"type": "string"}, "password": {"type": "string"}}},
    "PatchMeRequest": {"type": "object", "properties": {"display_name": {"type": "string"}, "email": {"type": "string"}}},
    "ChangePasswordRequest": {"type": "object", "required": ["old_password", "new_password"], "properties": {
        "old_password": {"type": "string"}, "new_password": {"type": "string"}}},
    "User": {"type": "object", "properties": {
        "uid": {"type": "string"}, "username": {"type": "string"}, "display_name": {"type": "string"},
        "email": {"type": "string", "nullable": True}, "phone": {"type": "string", "nullable": True},
        "avatar": {"type": "string", "nullable": True}, "email_verified": {"type": "boolean"},
        "phone_verified": {"type": "boolean"}, "status": {"type": "integer"},
        "created_at": {"type": "string", "format": "date-time"}, "updated_at": {"type": "string", "format": "date-time"},
        "groups": {"type": "array", "items": ref("GroupRef"), "nullable": True},
        "is_platform_admin": {"type": "boolean"}}},
    "UserRef": {"type": "object", "properties": {
        "uid": {"type": "string"}, "username": {"type": "string"}, "display_name": {"type": "string"},
        "avatar": {"type": "string", "nullable": True}}},
    "UserEnvelope": {"type": "object", "properties": {"user": ref("User")}},
    "UserList": {"type": "object", "properties": {"items": {"type": "array", "items": ref("User")}, "has_more": {"type": "boolean"}}},
    "GroupRef": {"type": "object", "properties": {
        "gid": {"type": "string"}, "slug": {"type": "string"}, "name": {"type": "string"},
        "role": {"type": "string", "enum": ["owner", "member"]}}},
    "Group": {"type": "object", "properties": {
        "gid": {"type": "string"}, "slug": {"type": "string"}, "name": {"type": "string"},
        "description": {"type": "string", "nullable": True}, "is_public": {"type": "boolean"},
        "owner_id": {"type": "string"}, "role": {"type": "string", "enum": ["owner", "member"], "nullable": True},
        "member_count": {"type": "integer"}, "app_count": {"type": "integer"},
        "created_at": {"type": "string", "format": "date-time"}, "updated_at": {"type": "string", "format": "date-time"}}},
    "GroupList": {"type": "object", "properties": {"items": {"type": "array", "items": ref("Group")}}},
    "CreateGroupRequest": {"type": "object", "required": ["slug", "name"], "properties": {
        "slug": {"type": "string"}, "name": {"type": "string"}, "description": {"type": "string"}, "is_public": {"type": "boolean"}}},
    "UpdateGroupRequest": {"type": "object", "properties": {
        "name": {"type": "string"}, "description": {"type": "string"}, "is_public": {"type": "boolean"}}},
    "MemberList": {"type": "array", "items": {"type": "object", "properties": {
        "uid": {"type": "string"}, "username": {"type": "string"}, "display_name": {"type": "string"},
        "avatar": {"type": "string", "nullable": True}, "role": {"type": "string", "enum": ["owner", "member"]},
        "created_at": {"type": "string", "format": "date-time"}}}},
    "AddMemberRequest": {"type": "object", "properties": {
        "username": {"type": "string", "description": "与 uid 二选一"}, "uid": {"type": "string"},
        "role": {"type": "string", "enum": ["owner", "member"]}}},
    "SetStatusRequest": {"type": "object", "required": ["status"], "properties": {
        "status": {"type": "string", "enum": ["active", "disabled"]}}},
    "AppOwner": {"type": "object", "properties": {
        "type": {"type": "string", "enum": ["user", "group"]}, "id": {"type": "string"},
        "name": {"type": "string"}, "slug": {"type": "string", "nullable": True}}},
    "App": {"type": "object", "properties": {
        "aid": {"type": "string"}, "client_id": {"type": "string"}, "name": {"type": "string"},
        "description": {"type": "string", "nullable": True}, "owner": ref("AppOwner"),
        "redirect_uris": {"type": "array", "items": {"type": "string"}},
        "grant_types": {"type": "array", "items": {"type": "string"}},
        "scopes": {"type": "array", "items": {"type": "string"}},
        "is_public": {"type": "boolean"}, "access_token_ttl": {"type": "integer"},
        "refresh_token_ttl": {"type": "integer"}, "status": {"type": "integer"},
        "logo": {"type": "string", "nullable": True}, "created_by": {"type": "string", "nullable": True},
        "has_secret": {"type": "boolean"},
        "created_at": {"type": "string", "format": "date-time"}, "updated_at": {"type": "string", "format": "date-time"}}},
    "AppWithSecret": {"allOf": [ref("App"), {"type": "object", "properties": {"client_secret": {"type": "string"}}}]},
    "AppList": {"type": "object", "properties": {"items": {"type": "array", "items": ref("App")}}},
    "ClientSecret": {"type": "object", "properties": {"client_id": {"type": "string"}, "client_secret": {"type": "string"}}},
    "CreateAppRequest": {"type": "object", "required": ["name"], "properties": {
        "name": {"type": "string"}, "description": {"type": "string"},
        "redirect_uris": {"type": "array", "items": {"type": "string"}},
        "grant_types": {"type": "array", "items": {"type": "string"}},
        "scopes": {"type": "array", "items": {"type": "string"}},
        "is_public": {"type": "boolean"}}},
    "UpdateAppRequest": {"type": "object", "properties": {
        "name": {"type": "string"}, "description": {"type": "string"},
        "redirect_uris": {"type": "array", "items": {"type": "string"}},
        "grant_types": {"type": "array", "items": {"type": "string"}},
        "scopes": {"type": "array", "items": {"type": "string"}},
        "status": {"type": "string", "enum": ["active", "disabled"]}}},
    "Grant": {"type": "object", "properties": {
        "id": {"type": "string"}, "aid": {"type": "string"}, "client_id": {"type": "string"},
        "app_name": {"type": "string"}, "owner": ref("AppOwner"),
        "scopes": {"type": "array", "items": {"type": "string"}},
        "created_at": {"type": "string", "format": "date-time"}, "last_used_at": {"type": "string", "nullable": True}}},
    "GrantList": {"type": "array", "items": ref("Grant")},
    "AppGrantList": {"type": "object", "properties": {"items": {"type": "array", "items": {"type": "object", "properties": {
        "user": ref("UserRef"), "scopes": {"type": "array", "items": {"type": "string"}},
        "created_at": {"type": "string"}, "last_used_at": {"type": "string", "nullable": True}}}}}},
    "SessionList": {"type": "array", "items": {"type": "object", "properties": {
        "sid": {"type": "string"}, "client_id": {"type": "string"}, "ip": {"type": "string", "nullable": True},
        "user_agent": {"type": "string", "nullable": True}, "created_at": {"type": "string"},
        "last_seen_at": {"type": "string"}, "current": {"type": "boolean"}}}},
    "AuditList": {"type": "object", "properties": {"items": {"type": "array", "items": {"type": "object", "properties": {
        "id": {"type": "string"}, "at": {"type": "string", "format": "date-time"}, "actor_id": {"type": "string", "nullable": True},
        "actor_name": {"type": "string", "nullable": True}, "action": {"type": "string"},
        "target_type": {"type": "string", "nullable": True}, "target_id": {"type": "string", "nullable": True},
        "group_id": {"type": "string", "nullable": True}, "data": {"type": "object", "nullable": True}}}}}},
    "AuthorizeResponse": {"type": "object", "properties": {
        "consent_required": {"type": "boolean"}, "redirect": {"type": "string", "nullable": True},
        "app": ref("App"), "scopes": {"type": "array", "items": {"type": "string"}},
        "redirect_uri": {"type": "string", "nullable": True}, "user": ref("User")}},
    "ApproveRequest": {"type": "object", "required": ["approved"], "properties": {"approved": {"type": "boolean"}}},
    "ApproveResponse": {"type": "object", "properties": {"approved": {"type": "boolean"}, "redirect": {"type": "string"}}},
    "TokenResponse": {"type": "object", "properties": {
        "access_token": {"type": "string"}, "token_type": {"type": "string"}, "expires_in": {"type": "integer"},
        "refresh_token": {"type": "string"}, "scope": {"type": "string"}, "id_token": {"type": "string"}}},
    "Introspection": {"type": "object", "properties": {
        "active": {"type": "boolean"}, "client_id": {"type": "string"}, "scope": {"type": "string"},
        "sub": {"type": "string"}, "username": {"type": "string"}, "token_type": {"type": "string"},
        "exp": {"type": "integer"}, "gid": {"type": "string"}}},
    "UserInfo": {"type": "object", "properties": {
        "sub": {"type": "string"}, "preferred_username": {"type": "string"}, "name": {"type": "string"},
        "picture": {"type": "string"}, "email": {"type": "string"}, "email_verified": {"type": "boolean"},
        "phone_number": {"type": "string"}, "phone_number_verified": {"type": "boolean"}}},
}

spec = {
    "openapi": "3.1.0",
    "info": {
        "title": "Dustlight Auth v2",
        "version": "2.0.0",
        "description": "组织（group）为核心的 OAuth 2.1 / OpenID Connect 服务。REST 数据使用 snake_case，"
                       "id 一律以字符串传输，错误体为 `{code, message, details}`。",
    },
    "servers": [{"url": SERVER}],
    "tags": [
        {"name": "auth", "description": "注册、登录、邮箱验证与密码重置"},
        {"name": "me", "description": "当前用户"},
        {"name": "groups", "description": "组织与成员"},
        {"name": "apps", "description": "OAuth 应用"},
        {"name": "files", "description": "头像与应用图标"},
        {"name": "admin", "description": "平台管理（需 platform_admins）"},
        {"name": "oauth", "description": "OAuth 2.1 端点"},
        {"name": "oidc", "description": "OpenID Connect 端点"},
    ],
    "paths": paths,
    "components": {
        "securitySchemes": {
            "bearer": {"type": "http", "scheme": "bearer", "description": "登录或 /oauth/token 得到的 access_token"},
        },
        "responses": {
            "Error": {"description": "错误", "content": {"application/json": {"schema": ref("Error")}}},
        },
        "schemas": schemas,
    },
}

print(json.dumps(spec, ensure_ascii=False, indent=2))