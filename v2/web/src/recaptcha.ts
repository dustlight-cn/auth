// Google reCAPTCHA v2 support, mirroring the v1 deployment which relied on it.
//
// The console renders the checkbox widget when `/v2/auth/config` reports `captcha_mode:
// "recaptcha"`; the response token is sent to the API in the `captcha_code` field.

declare global {
  interface Window {
    grecaptcha?: {
      render: (element: HTMLElement, options: { sitekey: string; hl?: string }) => number;
      getResponse: (widgetId?: number) => string;
      reset: (widgetId?: number) => void;
    };
    __onRecaptchaLoaded?: () => void;
  }
}

let loading: Promise<void> | null = null;

export function loadRecaptcha(): Promise<void> {
  if (window.grecaptcha?.render) return Promise.resolve();
  if (loading) return loading;
  loading = new Promise<void>((resolve, reject) => {
    window.__onRecaptchaLoaded = () => resolve();
    const script = document.createElement("script");
    script.src = "https://www.google.com/recaptcha/api.js?onload=__onRecaptchaLoaded&render=explicit";
    script.async = true;
    script.defer = true;
    script.onerror = () => reject(new Error("reCAPTCHA failed to load"));
    document.head.appendChild(script);
  });
  return loading;
}

export function renderRecaptcha(element: HTMLElement, siteKey: string): number | null {
  if (!window.grecaptcha?.render || !siteKey) return null;
  return window.grecaptcha.render(element, { sitekey: siteKey });
}

export function recaptchaToken(widgetId: number | null): string {
  if (widgetId === null || !window.grecaptcha) return "";
  return window.grecaptcha.getResponse(widgetId) ?? "";
}

export function resetRecaptcha(widgetId: number | null): void {
  if (widgetId === null || !window.grecaptcha) return;
  window.grecaptcha.reset(widgetId);
}
