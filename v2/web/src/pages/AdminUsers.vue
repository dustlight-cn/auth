<template>
  <q-page class="q-pa-md">
    <div class="row items-center q-mb-md">
      <div>
        <div class="text-h5">{{ t("admin.users.title") }}</div>
        <div class="text-caption text-grey-7">{{ t("admin.users.subtitle") }}</div>
      </div>
      <q-space />
      <q-input v-model="query" dense filled :placeholder="t('admin.users.search')" style="width: 280px" @keyup.enter="load">
        <template #prepend><q-icon name="search" /></template>
      </q-input>
    </div>

    <q-card flat bordered>
      <q-list separator>
        <q-item v-if="loading"><q-item-section><q-spinner /></q-item-section></q-item>
        <q-item v-for="user in users" :key="user.uid">
          <q-item-section avatar>
            <q-avatar color="primary" text-color="white"><img v-if="user.avatar" :src="user.avatar" /></q-avatar>
          </q-item-section>
          <q-item-section>
            <q-item-label>
              {{ user.display_name }} <span class="text-grey-7">@{{ user.username }}</span>
              <q-badge v-if="user.is_platform_admin" color="primary" class="q-ml-sm" :label="t('admin.users.admin')" />
            </q-item-label>
            <q-item-label caption>{{ user.email || "—" }} · uid {{ user.uid }}</q-item-label>
          </q-item-section>
          <q-item-section side>
            <q-badge :color="user.status === 0 ? 'green-6' : 'grey-6'" :label="t(user.status === 0 ? 'admin.users.active' : 'admin.users.disabled')" />
          </q-item-section>
          <q-item-section side>
            <q-btn flat dense no-caps :color="user.status === 0 ? 'negative' : 'primary'"
                   :label="t(user.status === 0 ? 'admin.users.ban' : 'admin.users.unban')"
                   @click="toggle(user)" />
          </q-item-section>
        </q-item>
      </q-list>
    </q-card>
  </q-page>
</template>

<script setup lang="ts">
import { onMounted, ref } from "vue";
import { Dialog, Notify } from "quasar";
import { get, patch } from "../api";
import { session } from "../auth";
import { t } from "../i18n";

interface AdminUser {
  uid: string;
  username: string;
  display_name: string;
  email?: string | null;
  avatar?: string | null;
  status: number;
  is_platform_admin: boolean;
}

const users = ref<AdminUser[]>([]);
const query = ref("");
const loading = ref(false);

async function load() {
  loading.value = true;
  try {
    const params = query.value.trim() ? `?q=${encodeURIComponent(query.value.trim())}` : "";
    const result = await get<{ items: AdminUser[] }>(`/v2/admin/users${params}`);
    users.value = result.items;
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    loading.value = false;
  }
}

function toggle(user: AdminUser) {
  if (user.status === 0 && user.uid === session.user?.uid) {
    Notify.create({ type: "warning", message: t("admin.users.banConfirm") });
    return;
  }
  const next = user.status === 0 ? "disabled" : "active";
  const run = async () => {
    try {
      await patch(`/v2/admin/users/${user.uid}`, { status: next });
      await load();
    } catch (error) {
      Notify.create({ type: "negative", message: (error as Error).message });
    }
  };
  if (next === "disabled") {
    Dialog.create({ title: t("admin.users.ban"), message: t("admin.users.banConfirm"), cancel: true, ok: t("admin.users.ban") }).onOk(run);
  } else {
    run();
  }
}

onMounted(load);
</script>