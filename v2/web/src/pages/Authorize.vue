<template>
  <div class="g-auth">
    <div class="g-auth__card">
      <div v-if="loading" class="row justify-center q-pa-lg">
        <q-spinner color="primary" size="28px" />
      </div>

      <template v-else-if="consent">
        <div class="g-auth__brand">
          <img v-if="consent.app.logo" :src="consent.app.logo" class="app-logo" alt="" />
          <Logo v-else :size="40" />
          <h1 class="g-auth__title">{{ t("consent.title") }}</h1>
          <p class="g-auth__sub">{{ t("consent.subtitle") }}</p>
        </div>

        <div class="consent-app">
          <div class="consent-app__name">{{ consent.app.name }}</div>
          <div class="consent-app__meta">{{ consent.redirect_uri }}</div>
        </div>

        <div class="g-nav__label">{{ t("consent.scopes") }}</div>
        <div class="rows">
          <div v-for="scope in consent.scopes" :key="scope" class="row">
            <div class="row__main">
              <div class="row__title">{{ scopeLabel(scope) }}</div>
            </div>
          </div>
        </div>

        <div class="auth-actions">
          <button class="btn btn--ghost" :disabled="busy" @click="decide(false)">{{ t("consent.deny") }}</button>
          <button class="btn btn--primary" :disabled="busy" @click="decide(true)">{{ t("consent.allow") }}</button>
        </div>
      </template>

      <template v-else>
        <div class="g-auth__brand">
          <Logo :size="40" />
          <h1 class="g-auth__title">{{ t("consent.errorTitle") }}</h1>
          <p class="g-auth__sub">{{ error }}</p>
        </div>
        <div class="auth-links auth-links--start">
          <router-link to="/">{{ t("consent.backHome") }}</router-link>
        </div>
      </template>
    </div>
    <div class="g-auth__foot">{{ t("auth.foot") }}</div>
  </div>
</template>

<script setup lang="ts">
import { onMounted, ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import { get, post } from "../api";
import { isSignedIn } from "../auth";
import { t } from "../i18n";
import Logo from "../components/Logo.vue";
import { showError } from "../errors";

interface Consent {
  consent_required?: boolean;
  sid?: string;
  app: { name: string; logo?: string };
  scopes: string[];
  redirect_uri: string;
}

interface AuthorizeResult {
  redirect?: string;
}

const route = useRoute();
const router = useRouter();
const loading = ref(true);
const busy = ref(false);
const consent = ref<Consent | null>(null);
const error = ref("");

const scopeKeys: Record<string, string> = {
  openid: "consent.scope.openid",
  profile: "consent.scope.profile",
  email: "consent.scope.email",
  phone: "consent.scope.phone",
  offline_access: "consent.scope.offline",
};

function scopeLabel(scope: string): string {
  const key = scopeKeys[scope];
  return key ? t(key) : scope;
}

function authorizeQuery(): string {
  const query = window.location.search.replace(/^\?/, "");
  const json = "json=1";
  return query ? `${query}&${json}` : json;
}

onMounted(async () => {
  if (!isSignedIn()) {
    // keep the whole authorisation request (its own query string matters) for after the login
    sessionStorage.setItem("auth.v2.redirect", window.location.href);
    await router.replace({ name: "login" });
    return;
  }
  try {
    const payload = await get<Consent & AuthorizeResult>(`/oauth/authorize?${authorizeQuery()}`);
    if (payload.redirect) {
      window.location.replace(payload.redirect);
      return;
    }
    consent.value = payload;
  } catch (err) {
    showError(err);
    error.value = t("consent.errorHint");
  } finally {
    loading.value = false;
  }
});

async function decide(approved: boolean) {
  if (!consent.value?.sid) return;
  busy.value = true;
  try {
    const result = await post<AuthorizeResult>("/oauth/authorize", {
      sid: consent.value.sid,
      approved,
    });
    if (result.redirect) window.location.replace(result.redirect);
  } catch (err) {
    showError(err);
  } finally {
    busy.value = false;
  }
}
</script>