// HTTP client: bearer token, one-shot refresh on 401, error classification.
//
// Every failure becomes an ApiError carrying:
//   kind      network | unauthorized | forbidden | notFound | conflict | validation |
//             rateLimited | server | unknown
//   status    HTTP status (0 for network failures)
//   code      business code from the {code,message,details} envelope
//   details   server detail text (English, for logs and advanced hints)
//   requestId value of x-request-id so a user can quote it in a bug report

import { locale } from "./i18n";

export type ErrorKind =
  | "network"
  | "unauthorized"
  | "forbidden"
  | "notFound"
  | "conflict"
  | "validation"
  | "rateLimited"
  | "server"
  | "unknown";

export interface ApiErrorBody {
  code: number;
  message: string;
  details?: string | null;
}

export class ApiError extends Error {
  kind: ErrorKind;
  code: number;
  status: number;
  details?: string | null;
  requestId?: string;

  constructor(kind: ErrorKind, status: number, body: ApiErrorBody, requestId?: string) {
    super(body.message);
    this.kind = kind;
    this.code = body.code;
    this.status = status;
    this.details = body.details;
    this.requestId = requestId;
  }
}

function classify(status: number, code: number): ErrorKind {
  if (status === 401) return "unauthorized";
  if (status === 403) return "forbidden";
  if (status === 404 || (code >= 2000 && code < 3000)) return "notFound";
  if (status === 409 || (code >= 3000 && code < 4000)) return "conflict";
  if (status === 429 || code === 9000) return "rateLimited";
  if (status >= 500) return "server";
  if (status === 400 || status === 422) return "validation";
  return "unknown";
}

/// Base URL of the API. A static deployment sets it in `config.js`:
///   window.__AUTH_CONFIG__ = { apiBase: "https://auth.dustlight.cn" };
/// When empty the console talks to the origin it was served from (the default, same-origin
/// deployment behind nginx).
let apiBase = "";

/// Set once at start-up from `config.js` (static deployments) or left empty (same origin).
export function setApiBase(value: string) {
  apiBase = typeof value === "string" ? value.trim().replace(/\/+$/, "") : "";
}

export function getApiBase(): string {
  return apiBase;
}

/// Turn a media path returned by the API (`/v2/users/0/avatar`) into a URL the browser can
/// load. Same-origin deployments return it unchanged; a static deployment prefixes its API base.
export function asset(path?: string | null): string {
  if (!path) return "";
  if (/^(https?:|data:|blob:)/i.test(path)) return path;
  return `${getApiBase()}${path.startsWith("/") ? path : `/${path}`}`;
}

const MEDIA_KEYS = new Set(["avatar", "logo", "site_icon"]);

function normalizeMedia(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(normalizeMedia);
  if (value && typeof value === "object") {
    const record = value as Record<string, unknown>;
    for (const key of Object.keys(record)) {
      const item = record[key];
      if (MEDIA_KEYS.has(key) && typeof item === "string") {
        record[key] = asset(item);
      } else if (item && typeof item === "object") {
        record[key] = normalizeMedia(item);
      }
    }
  }
  return value;
}

const STORAGE_TOKEN = "auth.v2.token";
const STORAGE_REFRESH = "auth.v2.refresh";
const STORAGE_TOKEN_AT = "auth.v2.token.at";
/// Several console tabs share one localStorage entry. Before using the in-memory values we pick
/// up whatever another tab wrote, otherwise a tab that has been idle would refresh with a token
/// that was already rotated and get logged out.
let tokenStamp = 0;

export function touchTokenStamp() {
  tokenStamp = Date.now();
  if (typeof localStorage !== "undefined") localStorage.setItem(STORAGE_TOKEN_AT, String(tokenStamp));
}

function syncTokensFromStorage() {
  if (typeof localStorage === "undefined") return;
  const stored = localStorage.getItem(STORAGE_TOKEN);
  const storedAt = Number(localStorage.getItem(STORAGE_TOKEN_AT) ?? 0);
  if (stored && stored !== token && (storedAt === 0 || storedAt >= tokenStamp)) {
    token = stored;
    if (storedAt > 0) tokenStamp = storedAt;
  }
  const storedRefresh = localStorage.getItem(STORAGE_REFRESH);
  if (storedRefresh && storedRefresh !== refreshToken) refreshToken = storedRefresh;
}

/// Keep every open tab in step when one of them refreshes the token.
export function watchTokenStorage() {
  if (typeof window === "undefined") return;
  window.addEventListener("storage", (event) => {
    if (event.key === STORAGE_TOKEN && event.newValue) {
      token = event.newValue;
      tokenStamp = Number(localStorage.getItem(STORAGE_TOKEN_AT) ?? Date.now());
    }
    if (event.key === STORAGE_REFRESH && event.newValue) refreshToken = event.newValue;
  });
}

let token: string | null = null;
let refreshToken: string | null = null;
let unauthorizedHandler: (() => void) | null = null;
let refreshing: Promise<boolean> | null = null;
let refreshNetworkError = false;

const REQUEST_TIMEOUT = 15000;
const AUTH_FREE_PATHS = [
  "/v2/auth/login",
  "/v2/auth/register",
  "/v2/auth/password/",
  "/v2/auth/email/",
  "/v2/auth/config",
  "/v2/auth/captcha",
  "/oauth/token",
  "/.well-known/",
  "/jwks",
];

export function setToken(value: string | null) {
  token = value;
  if (value) touchTokenStamp();
}

export function setRefreshToken(value: string | null) {
  refreshToken = value;
}

export function onUnauthorized(handler: () => void) {
  unauthorizedHandler = handler;
}

export function isAuthFree(path: string): boolean {
  return AUTH_FREE_PATHS.some((prefix) => path.startsWith(prefix));
}

function parseBody(text: string): unknown {
  if (!text) return null;
  try {
    return JSON.parse(text);
  } catch {
    return null;
  }
}

async function send(path: string, init: RequestInit): Promise<Response> {
  syncTokensFromStorage();
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), REQUEST_TIMEOUT);
  try {
    return await fetch(`${getApiBase()}${path}`, { ...init, signal: controller.signal });
  } finally {
    clearTimeout(timer);
  }
}

/// Exchange the refresh token for a new access token. Single flight: concurrent 401s wait
/// for the same attempt and are retried with the new token.
async function refreshAccessToken(): Promise<boolean> {
  syncTokensFromStorage();
  const previousAccess = token;
  refreshNetworkError = false;
  if (!refreshToken) return false;
  if (!refreshing) {
    refreshing = (async () => {
      try {
        const body = new URLSearchParams({
          grant_type: "refresh_token",
          refresh_token: refreshToken,
          client_id: "console",
        });
        let response: Response | null = null;
        for (let attempt = 0; attempt < 3; attempt += 1) {
          try {
            response = await send("/oauth/token", {
              method: "POST",
              headers: { "Content-Type": "application/x-www-form-urlencoded" },
              body,
            });
            break;
          } catch {
            // a rolling restart can reset this connection; give it another minute
            refreshNetworkError = true;
            await new Promise((resolve) => setTimeout(resolve, 800));
          }
        }
        if (!response) return false;
        if (!response.ok) {
          // another tab may have rotated the refresh token while this request was in flight
          for (let attempt = 0; attempt < 10; attempt += 1) {
            await new Promise((resolve) => setTimeout(resolve, 200));
            syncTokensFromStorage();
            if (token && token !== previousAccess) return true;
          }
          return false;
        }
        const payload = (await response.json()) as { access_token?: string; refresh_token?: string };
        if (!payload.access_token) return false;
        token = payload.access_token;
        if (payload.refresh_token) refreshToken = payload.refresh_token;
        if (typeof localStorage !== "undefined") {
          touchTokenStamp();
          localStorage.setItem(STORAGE_TOKEN, token);
          if (refreshToken) localStorage.setItem(STORAGE_REFRESH, refreshToken);
        }
        return true;
      } catch {
        return false;
      } finally {
        refreshing = null;
      }
    })();
  }
  return refreshing;
}

async function request(method: string, path: string, body?: unknown, retry = true): Promise<Response> {
  syncTokensFromStorage();
  const attemptToken = token;
  const headers: Record<string, string> = {};
  if (body !== undefined) headers["Content-Type"] = "application/json";
  if (token) headers["Authorization"] = `Bearer ${token}`;
  let response: Response;
  try {
    response = await send(path, {
      method,
      headers,
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch (error) {
    const aborted = error instanceof DOMException && error.name === "AbortError";
    throw new ApiError(
      "network",
      0,
      {
        code: -1,
        message: aborted ? "request timed out" : "network unreachable",
        details: aborted ? "timeout" : String((error as Error)?.message ?? error),
      },
    );
  }

  if (response.status === 401 && retry && !isAuthFree(path)) {
    const refreshed = await refreshAccessToken();
    if (refreshed) {
      const retried = await request(method, path, body, false);
      // the refreshed token can be refused too (session revoked) - still end up on the login page
      if (retried.status === 401) {
        syncTokensFromStorage();
        if (token && token !== attemptToken && token !== null) {
          return request(method, path, body, false);
        }
        unauthorizedHandler?.();
      }
      return retried;
    }
    // This tab may hold an old refresh token while another tab has already signed in again.
    syncTokensFromStorage();
    if (token && token !== attemptToken) {
      const retried = await request(method, path, body, false);
      if (retried.status !== 401) return retried;
    }
    unauthorizedHandler?.();
  }
  return response;
}

async function unwrap<T>(response: Response): Promise<T> {
  const text = await response.text();
  const requestId = response.headers.get("x-request-id") ?? undefined;
  if (!response.ok) {
    const payload = parseBody(text) as ApiErrorBody | null;
    const body: ApiErrorBody =
      payload && typeof payload.code === "number"
        ? payload
        : {
            code: -1,
            message: response.statusText || "request failed",
            details: text.slice(0, 200) || undefined,
          };
    throw new ApiError(classify(response.status, body.code), response.status, body, requestId);
  }
  return normalizeMedia(parseBody(text) ?? null) as T;
}

export async function api<T>(method: string, path: string, body?: unknown): Promise<T> {
  return unwrap<T>(await request(method, path, body));
}

/// Upload raw bytes (images) with the bearer token; the browser sets the content type.
export async function upload<T>(path: string, file: Blob): Promise<T> {
  let response: Response;
  try {
    response = await send(path, {
      method: "PUT",
      headers: token ? { Authorization: `Bearer ${token}` } : {},
      body: file,
    });
  } catch (error) {
    throw new ApiError("network", 0, {
      code: -1,
      message: "network unreachable",
      details: String((error as Error)?.message ?? error),
    });
  }
  if (response.status === 401) {
    const refreshed = await refreshAccessToken();
    if (refreshed) return upload(path, file);
    unauthorizedHandler?.();
  }
  return unwrap<T>(response);
}

export const get = <T>(path: string) => api<T>("GET", path);
export const post = <T>(path: string, body?: unknown) => api<T>("POST", path, body ?? {});
export const patch = <T>(path: string, body: unknown) => api<T>("PATCH", path, body);
export const put = <T>(path: string, body?: unknown) => api<T>("PUT", path, body ?? {});
export const del = <T>(path: string) => api<T>("DELETE", path);
// keep the locale import used so tree shaking does not drop the i18n module
export const currentLocale = () => locale();