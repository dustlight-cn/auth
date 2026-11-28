<template>
  <AppPage>
    <OrgHeader v-if="gid" :gid="gid" tab="apps">
      <template #actions>
        <button class="btn btn--primary" @click="openCreate">
          <q-icon name="add" size="18px" />{{ t("apps.new") }}
        </button>
      </template>
    </OrgHeader>
    <template v-else>
      <div class="page-head">
        <div class="page-head__text">
          <button class="btn btn--ghost btn--sm" @click="router.push('/organizations')">
            <q-icon name="arrow_back" size="16px" />{{ t("org.backToList") }}
          </button>
          <h1 class="page-title">{{ t("apps.personalTab") }}</h1>
          <p class="page-subtitle">{{ t("apps.personalHint") }}</p>
        </div>
        <div class="page-head__actions">
          <button class="btn btn--primary" @click="openCreate">
            <q-icon name="add" size="18px" />{{ t("apps.new") }}
          </button>
        </div>
      </div>
    </template>

    <SectionCard>
      <div v-if="loading" class="row justify-center q-pa-lg"><q-spinner color="primary" size="26px" /></div>
      <EmptyState v-else-if="!apps.length" icon="apps" :title="t('apps.emptyTitle')" :text="t('apps.emptyText')">
        <template #action>
          <button class="btn btn--primary" @click="openCreate">{{ t("apps.new") }}</button>
        </template>
      </EmptyState>
      <div v-else class="rows">
        <div v-for="app in apps" :key="app.aid" class="row">
          <div class="row__avatar">
            <img v-if="app.logo" :src="app.logo" alt="" />
            <span v-else>{{ app.name.slice(0, 1).toUpperCase() }}</span>
          </div>
          <div class="row__main">
            <div class="row__title">{{ app.name }}</div>
            <div class="row__meta">
              {{ app.client_id }} · {{ app.redirect_uris.length }} {{ t("apps.redirects") }} · {{ app.scopes.join(" ") }}
            </div>
          </div>
          <div class="row__side">
            <span class="chip" :class="app.status === 0 ? 'chip--success' : ''">
              <span class="chip__dot" />{{ t(app.status === 0 ? "apps.active" : "apps.disabled") }}
            </span>
            <q-btn flat dense round icon="more_horiz" size="sm">
              <q-menu anchor="bottom right" self="top right">
                <q-list class="menu">
                  <q-item clickable @click="openEdit(app)"><q-item-section>{{ t("common.edit") }}</q-item-section></q-item>
                  <q-item clickable @click="openGrants(app)"><q-item-section>{{ t("apps.grants") }}</q-item-section></q-item>
                  <q-item v-if="!app.is_public" clickable @click="rotate(app)"><q-item-section>{{ t("apps.rotateSecret") }}</q-item-section></q-item>
                  <q-separator class="q-my-xs" />
                  <q-item clickable @click="remove(app)"><q-item-section class="text-danger">{{ t("common.delete") }}</q-item-section></q-item>
                </q-list>
              </q-menu>
            </q-btn>
          </div>
        </div>
      </div>
    </SectionCard>

    <q-dialog v-model="createDialog">
      <q-card class="dialog--wide">
        <div class="card__head">
          <div class="grow">
            <div class="card__title">{{ t("apps.new") }}</div>
            <div class="card__desc">{{ t("apps.newHint") }}</div>
          </div>
        </div>
        <div class="card__body form">
          <div class="field">
            <label class="field__label">{{ t("common.name") }}</label>
            <input v-model="form.name" class="input" placeholder="My application" />
          </div>
          <div class="field">
            <label class="field__label">{{ t("common.description") }}</label>
            <input v-model="form.description" class="input" />
          </div>
          <div class="field">
            <label class="field__label">{{ t("apps.redirectUris") }}</label>
            <textarea v-model="form.redirects" class="input" />
            <span class="field__hint">{{ t("apps.redirectHint") }}</span>
          </div>
          <div class="field">
            <label class="field__label">{{ t("apps.scopes") }}</label>
            <input v-model="form.scopes" class="input" />
          </div>
          <q-toggle v-model="form.isPublic" :label="t('apps.publicClient')" dense />
        </div>
        <div class="card__foot">
          <button class="btn btn--ghost" @click="createDialog = false">{{ t("common.cancel") }}</button>
          <button class="btn btn--primary" :disabled="busy" @click="create">{{ t("common.create") }}</button>
        </div>
      </q-card>
    </q-dialog>

    <q-dialog v-model="editDialog">
      <q-card v-if="editing" class="dialog--wide">
        <div class="card__head">
          <div class="grow">
            <div class="card__title">{{ editing.name }}</div>
            <div class="card__desc">{{ t("apps.editHint") }}</div>
          </div>
        </div>
        <div class="card__body form">
          <div class="field">
            <label class="field__label">{{ t("common.name") }}</label>
            <input v-model="editForm.name" class="input" />
          </div>
          <div class="field">
            <label class="field__label">{{ t("common.description") }}</label>
            <input v-model="editForm.description" class="input" />
          </div>
          <div class="field">
            <label class="field__label">{{ t("apps.redirectUris") }}</label>
            <textarea v-model="editForm.redirects" class="input" />
          </div>
          <div class="field">
            <label class="field__label">{{ t("apps.scopes") }}</label>
            <input v-model="editForm.scopes" class="input" />
          </div>
          <div class="cluster">
            <div class="row__avatar">
              <img v-if="editing.logo" :src="logoUrl" alt="" />
              <q-icon v-else name="image" size="18px" />
            </div>
            <button class="btn btn--secondary" @click="logoInput?.click()">{{ t("apps.uploadLogo") }}</button>
            <input ref="logoInput" type="file" accept="image/png,image/jpeg,image/webp" hidden @change="onLogo" />
            <div class="grow" />
            <q-toggle v-model="editForm.enabled" :label="t('apps.active')" dense />
          </div>
        </div>
        <div class="card__foot">
          <button class="btn btn--ghost" @click="editDialog = false">{{ t("common.cancel") }}</button>
          <button class="btn btn--primary" :disabled="busy" @click="save">{{ t("common.save") }}</button>
        </div>
      </q-card>
    </q-dialog>

    <q-dialog v-model="secretDialog">
      <q-card class="dialog--wide">
        <div class="card__head">
          <div class="grow">
            <div class="card__title">{{ t("apps.secretOnce") }}</div>
            <div class="card__desc">{{ t("apps.secretWarning") }}</div>
          </div>
        </div>
        <div class="card__body form">
          <div class="field">
            <label class="field__label">{{ t("apps.clientId") }}</label>
            <div class="cluster">
              <input class="input grow" :value="secret.client_id" readonly />
              <button class="btn btn--secondary" @click="copy(secret.client_id)"><q-icon name="content_copy" size="16px" /></button>
            </div>
          </div>
          <div class="field">
            <label class="field__label">Client Secret</label>
            <div class="cluster">
              <input class="input grow" :value="secret.client_secret" readonly />
              <button class="btn btn--secondary" @click="copy(secret.client_secret)"><q-icon name="content_copy" size="16px" /></button>
            </div>
          </div>
        </div>
        <div class="card__foot">
          <button class="btn btn--primary" @click="secretDialog = false">{{ t("common.confirm") }}</button>
        </div>
      </q-card>
    </q-dialog>

    <q-dialog v-model="grantsDialog">
      <q-card class="dialog">
        <div class="card__head">
          <div class="grow"><div class="card__title">{{ t("apps.grants") }}</div></div>
        </div>
        <div class="card__body">
          <EmptyState v-if="!grants.length" :title="t('apps.noGrants')" />
          <div v-else class="rows">
            <div v-for="grant in grants" :key="grant.user.uid" class="row">
              <div class="row__avatar">{{ (grant.user.display_name || grant.user.username).slice(0, 1).toUpperCase() }}</div>
              <div class="row__main">
                <div class="row__title">{{ grant.user.display_name }}</div>
                <div class="row__meta">@{{ grant.user.username }} · {{ grant.scopes.join(" ") }}</div>
              </div>
            </div>
          </div>
        </div>
      </q-card>
    </q-dialog>
  </AppPage>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import { Dialog, Notify, copyToClipboard } from "quasar";
import { del, get, patch, post, put, upload } from "../api";
import { selectGroup, session } from "../auth";
import { t } from "../i18n";
import AppPage from "../components/AppPage.vue";
import SectionCard from "../components/SectionCard.vue";
import EmptyState from "../components/EmptyState.vue";
import OrgHeader from "../components/OrgHeader.vue";

interface AppItem {
  aid: string;
  client_id: string;
  name: string;
  description?: string | null;
  redirect_uris: string[];
  scopes: string[];
  status: number;
  is_public: boolean;
  has_secret: boolean;
  logo?: string | null;
}

const route = useRoute();
const router = useRouter();
const gid = computed(() => (route.params.gid as string) || "");
const apps = ref<AppItem[]>([]);
const loading = ref(false);
const busy = ref(false);
const createDialog = ref(false);
const editDialog = ref(false);
const secretDialog = ref(false);
const grantsDialog = ref(false);
const editing = ref<AppItem | null>(null);
const grants = ref<Array<{ user: { uid: string; username: string; display_name: string }; scopes: string[] }>>([]);
const secret = reactive({ client_id: "", client_secret: "" });
const form = reactive({ name: "", description: "", redirects: "", scopes: "openid profile email", isPublic: false });
const editForm = reactive({ name: "", description: "", redirects: "", scopes: "", enabled: true });
const logoInput = ref<HTMLInputElement | null>(null);
const logoVersion = ref(Date.now());
const logoUrl = computed(() => (editing.value?.logo ? `${editing.value.logo}?v=${logoVersion.value}` : ""));

async function load() {
  loading.value = true;
  try {
    if (gid.value) {
      apps.value = (await get<{ items: AppItem[] }>(`/v2/groups/${gid.value}/apps`)).items;
    } else {
      apps.value = (await get<{ items: AppItem[] }>("/v2/apps")).items;
    }
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    loading.value = false;
  }
}

function lines(value: string): string[] {
  return value.split("\n").map((item) => item.trim()).filter(Boolean);
}

function openCreate() {
  form.name = "";
  form.description = "";
  form.redirects = "http://localhost:3000/callback";
  form.scopes = "openid profile email";
  form.isPublic = false;
  createDialog.value = true;
}

async function create() {
  busy.value = true;
  try {
    const payload = {
      name: form.name.trim(),
      description: form.description.trim() || null,
      redirect_uris: lines(form.redirects),
      scopes: form.scopes.split(/\s+/).filter(Boolean),
      grant_types: ["authorization_code", "refresh_token"],
      is_public: form.isPublic,
    };
    const created = gid.value
      ? await post<AppItem & { client_secret?: string }>(`/v2/groups/${gid.value}/apps`, payload)
      : await post<AppItem & { client_secret?: string }>("/v2/apps", payload);
    createDialog.value = false;
    secret.client_id = created.client_id;
    secret.client_secret = created.client_secret ?? "";
    secretDialog.value = true;
    await load();
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    busy.value = false;
  }
}

function openEdit(app: AppItem) {
  editing.value = app;
  editForm.name = app.name;
  editForm.description = app.description ?? "";
  editForm.redirects = app.redirect_uris.join("\n");
  editForm.scopes = app.scopes.join(" ");
  editForm.enabled = app.status === 0;
  editDialog.value = true;
}

async function save() {
  if (!editing.value) return;
  busy.value = true;
  try {
    await patch(`/v2/apps/${editing.value.aid}`, {
      name: editForm.name.trim(),
      description: editForm.description.trim(),
      redirect_uris: lines(editForm.redirects),
      scopes: editForm.scopes.split(/\s+/).filter(Boolean),
      status: editForm.enabled ? "active" : "disabled",
    });
    editDialog.value = false;
    Notify.create({ type: "positive", message: t("msg.saved") });
    await load();
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    busy.value = false;
  }
}

async function onLogo(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file || !editing.value) return;
  try {
    await upload(`/v2/apps/${editing.value.aid}/logo`, file);
    await load();
    const refreshed = apps.value.find((app) => app.aid === editing.value?.aid);
    if (refreshed) editing.value = refreshed;
    logoVersion.value = Date.now();
    Notify.create({ type: "positive", message: t("msg.saved") });
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  }
}

function rotate(app: AppItem) {
  Dialog.create({ title: t("apps.rotateSecret"), message: t("apps.rotateConfirm"), cancel: true, ok: t("common.confirm") }).onOk(async () => {
    try {
      const result = await put<{ client_id: string; client_secret: string }>(`/v2/apps/${app.aid}/secret`);
      secret.client_id = result.client_id;
      secret.client_secret = result.client_secret;
      secretDialog.value = true;
    } catch (error) {
      Notify.create({ type: "negative", message: (error as Error).message });
    }
  });
}

function remove(app: AppItem) {
  Dialog.create({ title: t("common.delete"), message: t("apps.deleteConfirm"), cancel: true, ok: t("common.delete") }).onOk(async () => {
    try {
      await del(`/v2/apps/${app.aid}`);
      Notify.create({ type: "positive", message: t("msg.deleted") });
      await load();
    } catch (error) {
      Notify.create({ type: "negative", message: (error as Error).message });
    }
  });
}

async function openGrants(app: AppItem) {
  try {
    grants.value = (await get<{ items: typeof grants.value }>(`/v2/apps/${app.aid}/grants`)).items;
    grantsDialog.value = true;
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  }
}

function copy(value: string) {
  copyToClipboard(value).then(() => Notify.create({ type: "positive", message: t("common.copied") }));
}

onMounted(() => {
  if (gid.value) {
    const group = session.user?.groups?.find((item) => item.gid === gid.value);
    if (group && session.currentGroup?.gid !== gid.value) selectGroup(group);
  }
  load();
});
</script>