import { reactive } from "vue";
import { get, post, setRefreshToken, setToken, onUnauthorized } from "./api";

export interface GroupRef {
  gid: string;
  slug: string;
  name: string;
  role: "owner" | "member";
  logo?: string | null;
}

export interface CurrentUser {
  uid: string;
  username: string;
  display_name: string;
  avatar?: string | null;
  is_platform_admin: boolean;
  groups?: GroupRef[];
}

export interface LoginResponse {
  access_token: string;
  refresh_token?: string;
  expires_in: number;
  session_id: string;
  user: CurrentUser;
}

export const ui = reactive({ createGroupOpen: false });

export const publicConfig = reactive({
  loaded: false,
  site_name: "Dustlight Auth",
  site_icon: "" as string,
  captcha_enabled: false,
  captcha_mode: "off" as string,
  recaptcha_site_key: "" as string,
  allow_registration: true,
});

export async function loadPublicConfig(force = false) {
  if (publicConfig.loaded && !force) return;
  try {
    const config = await get<{
      site_name?: string;
      site_icon?: string | null;
      captcha_enabled: boolean;
      allow_registration: boolean;
    }>("/v2/auth/config");
    publicConfig.site_name = config.site_name || publicConfig.site_name;
    publicConfig.site_icon = config.site_icon ? `${config.site_icon}?v=${Date.now()}` : "";
    applyBranding();
    publicConfig.captcha_enabled = config.captcha_enabled;
    publicConfig.captcha_mode = config.captcha_mode ?? (config.captcha_enabled ? "builtin" : "off");
    publicConfig.recaptcha_site_key = config.recaptcha_site_key ?? "";
    publicConfig.allow_registration = config.allow_registration;
  } catch {
    // the server may be older than the console; keep the defaults
  } finally {
    publicConfig.loaded = true;
  }
}

export interface CaptchaAnswer {
  id: string;
  code: string;
}

const STORAGE_TOKEN = "auth.v2.token";
const STORAGE_REFRESH = "auth.v2.refresh";
const STORAGE_USER = "auth.v2.user";
const STORAGE_GROUP = "auth.v2.group";

export const session = reactive({
  token: null as string | null,
  user: null as CurrentUser | null,
  currentGroup: null as GroupRef | null,
});

/// Reflect the platform branding in the document (title + favicon).
export function applyBranding() {
  if (publicConfig.site_name) document.title = publicConfig.site_name;
  if (!publicConfig.site_icon) return;
  let link = document.querySelector<HTMLLinkElement>('link[rel="icon"]');
  if (!link) {
    link = document.createElement("link");
    link.rel = "icon";
    document.head.appendChild(link);
  }
  link.href = publicConfig.site_icon;
}

export function isSignedIn(): boolean {
  return !!session.token;
}

export function currentRole(): "owner" | "member" | null {
  return session.currentGroup?.role ?? null;
}

export function isOwner(): boolean {
  return currentRole() === "owner" || session.user?.is_platform_admin === true;
}

// A corrupted entry (older format, manual edit) must not blank the whole console.
function readStored<T>(key: string): T | null {
  const raw = localStorage.getItem(key);
  if (!raw) return null;
  try {
    return JSON.parse(raw) as T;
  } catch {
    localStorage.removeItem(key);
    return null;
  }
}

export function restoreSession() {
  const storedToken = localStorage.getItem(STORAGE_TOKEN);
  const storedUser = readStored<CurrentUser>(STORAGE_USER);
  if (storedToken && storedUser) {
    session.token = storedToken;
    session.user = storedUser;
    setToken(storedToken);
    setRefreshToken(localStorage.getItem(STORAGE_REFRESH));
    const storedGroup = readStored<GroupRef>(STORAGE_GROUP);
    if (storedGroup) {
      session.currentGroup = storedGroup;
    } else if (session.user?.groups?.length) {
      selectGroup(session.user.groups[0]);
    }
    onUnauthorized(() => signOut(false));
  }
}

export function selectGroup(group: GroupRef | null) {
  session.currentGroup = group;
  if (group) localStorage.setItem(STORAGE_GROUP, JSON.stringify(group));
  else localStorage.removeItem(STORAGE_GROUP);
}

export function setSession(login: LoginResponse) {
  session.token = login.access_token;
  session.user = login.user;
  setToken(login.access_token);
  setRefreshToken(login.refresh_token ?? null);
  localStorage.setItem(STORAGE_TOKEN, login.access_token);
  if (login.refresh_token) localStorage.setItem(STORAGE_REFRESH, login.refresh_token);
  else localStorage.removeItem(STORAGE_REFRESH);
  localStorage.setItem("auth.v2.token.at", String(Date.now()));
  localStorage.setItem(STORAGE_USER, JSON.stringify(login.user));
  if (login.user.groups?.length) {
    const existing = session.currentGroup;
    const match = existing ? login.user.groups.find((g) => g.gid === existing.gid) : undefined;
    selectGroup(match ?? login.user.groups[0]);
  }
}

/// `force` clears the shared storage too. The automatic "session expired" path calls it with
/// `false`, so a tab that still holds an old token cannot wipe the session another tab renewed.
export function signOut(force = true) {
  const stored = localStorage.getItem(STORAGE_TOKEN);
  const newerElsewhere = stored !== null && session.token !== null && stored !== session.token;
  session.token = null;
  session.user = null;
  session.currentGroup = null;
  setToken(null);
  setRefreshToken(null);
  if (force || !newerElsewhere) {
    localStorage.removeItem(STORAGE_TOKEN);
    localStorage.removeItem(STORAGE_REFRESH);
    localStorage.removeItem(STORAGE_USER);
    localStorage.removeItem(STORAGE_GROUP);
  }
}

export async function login(loginName: string, password: string, captcha?: CaptchaAnswer) {
  const response = await post<LoginResponse>("/v2/auth/login", {
    login: loginName,
    password,
    captcha_id: captcha?.id,
    captcha_code: captcha?.code,
  });
  setSession(response);
  return response;
}

export async function refreshMe() {
  const me = await get<CurrentUser>("/v2/me");
  session.user = me;
  localStorage.setItem(STORAGE_USER, JSON.stringify(me));
  if (me.groups?.length) {
    const current = session.currentGroup;
    const match = current ? me.groups.find((g) => g.gid === current.gid) : undefined;
    selectGroup(match ?? me.groups[0]);
  }
  return me;
}

export async function logout() {
  try {
    await post("/v2/auth/logout");
  } catch {
    // ignore network errors while logging out
  }
  signOut();
}
