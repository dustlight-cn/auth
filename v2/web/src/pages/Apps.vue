<template>
  <q-page class="q-pa-md">
    <div class="row items-center q-mb-sm">
      <div>
        <div class="text-h5">{{ t("apps.title") }}</div>
        <div class="text-caption text-grey-7">{{ personal ? t("apps.personal") : session.currentGroup?.name }} · {{ t("apps.subtitle") }}</div>
      </div>
      <q-space />
      <q-btn color="primary" unelevated no-caps icon="add" :label="t('apps.new')" @click="openCreate" />
    </div>

    <q-banner v-if="!personal && !session.currentGroup" class="bg-orange-1 text-orange-9 q-mb-md">
      {{ t("home.noGroups") }}
    </q-banner>

    <q-card v-else flat bordered>
      <q-list separator>
        <q-item v-if="loading"><q-item-section><q-spinner /></q-item-section></q-item>
        <q-item v-else-if="apps.length === 0"><q-item-section class="text-grey-7 text-center">{{ t("common.empty") }}</q-item-section></q-item>
        <q-item v-for="app in apps" :key="app.aid">
          <q-item-section avatar>
            <q-avatar rounded color="grey-2" text-color="primary">
              <img v-if="app.logo" :src="app.logo" />
              <q-icon v-else name="apps" />
            </q-avatar>
          </q-item-section>
          <q-item-section>
            <q-item-label>{{ app.name }}</q-item-label>
            <q-item-label caption>{{ t("apps.clientId") }}: {{ app.client_id }} · {{ app.redirect_uris.length }} redirect URI(s)</q-item-label>
          </q-item-section>
          <q-item-section side>
            <q-badge :color="app.status === 0 ? 'green-6' : 'grey-6'" :label="t(app.status === 0 ? 'apps.active' : 'apps.disabled')" />
          </q-item-section>
          <q-item-section side>
            <q-btn flat dense round icon="more_vert">
              <q-menu>
                <q-list style="min-width: 200px">
                  <q-item clickable v-close-popup @click="openEdit(app)"><q-item-section>{{ t("common.edit") }}</q-item-section></q-item>
                  <q-item clickable v-close-popup @click="openGrants(app)"><q-item-section>{{ t("apps.grants") }}</q-item-section></q-item>
                  <q-item v-if="!app.is_public" clickable v-close-popup @click="rotate(app)"><q-item-section>{{ t("apps.rotateSecret") }}</q-item-section></q-item>
                  <q-item clickable v-close-popup @click="remove(app)"><q-item-section class="text-negative">{{ t("common.delete") }}</q-item-section></q-item>
                </q-list>
              </q-menu>
            </q-btn>
          </q-item-section>
        </q-item>
      </q-list>
    </q-card>

    <q-dialog v-model="createDialog">
      <q-card style="min-width: 460px">
        <q-card-section class="text-h6">{{ t("apps.new") }}</q-card-section>
        <q-card-section class="q-gutter-md">
          <q-input v-model="form.name" :label="t('common.name')" filled dense :rules="[required]" />
          <q-input v-model="form.description" :label="t('common.description')" filled dense />
          <q-input v-model="form.redirects" :label="t('apps.redirectUris')" filled dense type="textarea" autogrow />
          <q-input v-model="form.scopes" :label="t('apps.scopes')" filled dense hint="openid profile email" />
          <q-toggle v-model="form.isPublic" label="public client (PKCE, no secret)" />
        </q-card-section>
        <q-card-actions align="right">
          <q-btn flat :label="t('common.cancel')" v-close-popup />
          <q-btn color="primary" unelevated :label="t('common.create')" :loading="busy" @click="create" />
        </q-card-actions>
      </q-card>
    </q-dialog>

    <q-dialog v-model="editDialog">
      <q-card style="min-width: 460px" v-if="editing">
        <q-card-section class="text-h6">{{ t("common.edit") }} · {{ editing.name }}</q-card-section>
        <q-card-section class="q-gutter-md">
          <q-input v-model="editForm.name" :label="t('common.name')" filled dense />
          <q-input v-model="editForm.description" :label="t('common.description')" filled dense />
          <q-input v-model="editForm.redirects" :label="t('apps.redirectUris')" filled dense type="textarea" autogrow />
          <q-input v-model="editForm.scopes" :label="t('apps.scopes')" filled dense />
          <q-toggle v-model="editForm.enabled" :label="t('apps.active')" />
          <div class="row items-center q-gutter-sm">
            <q-avatar rounded size="48px" color="grey-2" text-color="primary">
              <img v-if="editing?.logo" :src="logoUrl" />
              <q-icon v-else name="apps" />
            </q-avatar>
            <q-btn flat no-caps color="primary" :label="t('apps.uploadLogo')" @click="logoInput?.click()" />
            <input ref="logoInput" type="file" accept="image/png,image/jpeg,image/webp" style="display: none" @change="onLogo" />
          </div>
        </q-card-section>
        <q-card-actions align="right">
          <q-btn flat :label="t('common.cancel')" v-close-popup />
          <q-btn color="primary" unelevated :label="t('common.save')" :loading="busy" @click="save" />
        </q-card-actions>
      </q-card>
    </q-dialog>

    <q-dialog v-model="secretDialog">
      <q-card style="min-width: 520px">
        <q-card-section class="text-h6">{{ t("apps.secretOnce") }}</q-card-section>
        <q-card-section class="q-gutter-sm">
          <div class="text-caption text-orange-9">{{ t("apps.secretWarning") }}</div>
          <q-input :model-value="secret.client_id" :label="t('apps.clientId')" filled dense readonly>
            <template #append><q-btn flat dense icon="content_copy" @click="copy(secret.client_id)" /></template>
          </q-input>
          <q-input :model-value="secret.client_secret" label="Client Secret" filled dense readonly>
            <template #append><q-btn flat dense icon="content_copy" @click="copy(secret.client_secret)" /></template>
          </q-input>
        </q-card-section>
        <q-card-actions align="right">
          <q-btn color="primary" unelevated :label="t('common.confirm')" v-close-popup />
        </q-card-actions>
      </q-card>
    </q-dialog>

    <q-dialog v-model="grantsDialog">
      <q-card style="min-width: 420px">
        <q-card-section class="text-h6">{{ t("apps.grants") }}</q-card-section>
        <q-card-section>
          <div v-if="grants.length === 0" class="text-grey-7">{{ t("apps.noGrants") }}</div>
          <q-list v-else dense separator>
            <q-item v-for="grant in grants" :key="grant.user.uid">
              <q-item-section>
                <q-item-label>{{ grant.user.display_name }} (@{{ grant.user.username }})</q-item-label>
                <q-item-label caption>{{ grant.scopes.join(" ") }}</q-item-label>
              </q-item-section>
            </q-item>
          </q-list>
        </q-card-section>
      </q-card>
    </q-dialog>
  </q-page>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import { useRoute } from "vue-router";
import { Dialog, Notify, copyToClipboard } from "quasar";
import { del, get, patch, post, put, upload } from "../api";
import { session } from "../auth";
import { t } from "../i18n";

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
}

const route = useRoute();
const personal = computed(() => route.query.owner === "me" || !session.currentGroup);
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
const logoInput = ref<HTMLInputElement | null>(null);
const logoVersion = ref(Date.now());
const logoUrl = computed(() => (editing.value?.logo ? `${editing.value.logo}?v=${logoVersion.value}` : ""));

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
const form = reactive({ name: "", description: "", redirects: "", scopes: "openid profile email", isPublic: false });
const editForm = reactive({ name: "", description: "", redirects: "", scopes: "", enabled: true });
const required = (value: string) => !!value || "required";

async function load() {
  loading.value = true;
  try {
    if (personal.value) {
      const result = await get<{ items: AppItem[] }>("/v2/apps");
      apps.value = result.items;
    } else if (session.currentGroup) {
      const result = await get<{ items: AppItem[] }>(`/v2/groups/${session.currentGroup.gid}/apps`);
      apps.value = result.items;
    } else {
      apps.value = [];
    }
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    loading.value = false;
  }
}

function lines(value: string): string[] {
  return value.split("\n").map((v) => v.trim()).filter(Boolean);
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
    const created = personal.value
      ? await post<AppItem & { client_secret?: string }>("/v2/apps", payload)
      : await post<AppItem & { client_secret?: string }>(`/v2/groups/${session.currentGroup!.gid}/apps`, payload);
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
    const result = await get<{ items: typeof grants.value }>(`/v2/apps/${app.aid}/grants`);
    grants.value = result.items;
    grantsDialog.value = true;
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  }
}

function copy(value: string) {
  copyToClipboard(value).then(() => Notify.create({ type: "positive", message: t("common.copied") }));
}

onMounted(load);
</script>