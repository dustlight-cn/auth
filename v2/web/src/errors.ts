// Turns any thrown value into a human readable notification.
//
// The API always answers with {code,message,details}; here that envelope, the HTTP status and
// network failures are mapped to one of a few error kinds, each with its own localised title.
// Business codes add a hint (wrong code, user exists, too many requests, ...), and the request
// id is shown so a user can quote it when reporting a problem.

import { Notify } from "quasar";
import { ApiError, type ErrorKind } from "./api";
import { t } from "./i18n";

export interface UiError {
  kind: ErrorKind;
  title: string;
  hint?: string;
  requestId?: string;
  retryable: boolean;
}

const TITLES: Record<ErrorKind, string> = {
  network: "err.network",
  unauthorized: "err.unauthorized",
  forbidden: "err.forbidden",
  notFound: "err.notFound",
  conflict: "err.conflict",
  validation: "err.validation",
  rateLimited: "err.rateLimited",
  server: "err.server",
  unknown: "err.unknown",
};

const CODE_HINTS: Record<number, string> = {
  1000: "err.hint.input",
  1003: "err.hint.password",
  1005: "err.hint.code",
  1006: "err.hint.captcha",
  2002: "err.hint.userNotFound",
  3001: "err.hint.emailExists",
  3002: "err.hint.userExists",
  3003: "err.hint.clientExists",
  9000: "err.hint.rateLimited",
};

export function describeError(error: unknown): UiError {
  if (error instanceof ApiError) {
    const hintKey = CODE_HINTS[error.code];
    const showDetails = error.kind === "server" || error.kind === "unknown" || error.kind === "validation";
    return {
      kind: error.kind,
      title: t(TITLES[error.kind]),
      hint: hintKey ? t(hintKey) : showDetails ? (error.details ?? undefined) : undefined,
      requestId: error.requestId,
      retryable: error.kind === "network" || error.kind === "server",
    };
  }
  const message = error instanceof Error ? error.message : String(error ?? "");
  return { kind: "unknown", title: t("err.unknown"), hint: message || undefined, retryable: false };
}

/// Show a notification for any error; `retry` adds a "retry" action for network/server errors.
export function showError(error: unknown, retry?: () => void) {
  const info = describeError(error);
  const caption = [info.hint, info.requestId ? `${t("err.requestId")}: ${info.requestId}` : undefined]
    .filter(Boolean)
    .join(" · ");
  const warning = info.kind === "validation" || info.kind === "conflict";
  Notify.create({
    type: warning ? "warning" : "negative",
    message: info.title,
    caption: caption || undefined,
    timeout: warning ? 4000 : 6000,
    actions: info.retryable && retry ? [{ label: t("err.retry"), color: "white", handler: retry }] : undefined,
  });
  if (info.kind === "server") {
    console.error("[api] server error", { code: (error as ApiError).code, requestId: info.requestId });
  }
}

export function showSuccess(message: string, caption?: string) {
  Notify.create({ type: "positive", message, caption, timeout: 2500 });
}