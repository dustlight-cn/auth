// Thin fetch wrapper: bearer token, JSON in/out, project error envelope.

import { locale } from "./i18n";

export interface ApiErrorBody {
  code: number;
  message: string;
  details?: string | null;
}

export class ApiError extends Error {
  code: number;
  details?: string | null;

  constructor(body: ApiErrorBody) {
    super(localizeError(body));
    this.code = body.code;
    this.details = body.details;
  }
}

/// Human friendly text for the common statuses; the backend messages stay English so that
/// clients and logs are readable, the console translates what it can.
function localizeError(body: ApiErrorBody): string {
  if (locale() !== "zh") return body.message;
  const byStatus: Record<number, string> = {
    400: "请求参数有误",
    401: "未登录或登录已过期",
    403: "没有权限执行该操作",
    404: "资源不存在",
    409: "资源已存在",
    422: "请求参数有误",
    500: "服务器内部错误",
  };
  return byStatus[body.code] ?? body.message;
}

let token: string | null = null;
let unauthorizedHandler: (() => void) | null = null;

export function setToken(value: string | null) {
  token = value;
}

export function onUnauthorized(handler: () => void) {
  unauthorizedHandler = handler;
}

export async function api<T>(method: string, path: string, body?: unknown): Promise<T> {
  const headers: Record<string, string> = {};
  if (body !== undefined) headers["Content-Type"] = "application/json";
  if (token) headers["Authorization"] = `Bearer ${token}`;
  const response = await fetch(path, {
    method,
    headers,
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await response.text();
  const payload = text ? JSON.parse(text) : null;
  if (!response.ok) {
    if (response.status === 401 && unauthorizedHandler) unauthorizedHandler();
    const error: ApiErrorBody =
      payload && typeof payload.code === "number"
        ? payload
        : { code: response.status, message: response.statusText || "Request failed" };
    throw new ApiError(error);
  }
  return payload as T;
}

/// Upload raw bytes (images) with the bearer token; the browser sets the Content-Type.
export async function upload<T>(path: string, file: Blob): Promise<T> {
  const headers: Record<string, string> = {};
  if (token) headers["Authorization"] = `Bearer ${token}`;
  const response = await fetch(path, { method: "PUT", headers, body: file });
  const text = await response.text();
  const payload = text ? JSON.parse(text) : null;
  if (!response.ok) {
    if (response.status === 401 && unauthorizedHandler) unauthorizedHandler();
    const error: ApiErrorBody =
      payload && typeof payload.code === "number"
        ? payload
        : { code: response.status, message: response.statusText || "Upload failed" };
    throw new ApiError(error);
  }
  return payload as T;
}

export const get = <T>(path: string) => api<T>("GET", path);
export const post = <T>(path: string, body?: unknown) => api<T>("POST", path, body ?? {});
export const patch = <T>(path: string, body: unknown) => api<T>("PATCH", path, body);
export const put = <T>(path: string, body?: unknown) => api<T>("PUT", path, body ?? {});
export const del = <T>(path: string) => api<T>("DELETE", path);