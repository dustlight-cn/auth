<template>
  <div>
    <div class="page-head">
      <div class="page-head__main"><div class="page-head__sub">{{ t("admin.users.subtitle") }}</div></div>
      <div class="page-head__actions">
        <div class="search">
          <q-icon name="search" size="16px" />
          <input v-model="query" class="search__input" :placeholder="t('admin.users.search')" @keyup.enter="load" />
        </div>
      </div>
    </div>

    <div class="card">
      <div v-if="loading" class="q-pa-lg row justify-center"><q-spinner color="primary" size="26px" /></div>
      <div v-else class="rows">
        <div v-for="user in users" :key="user.uid" class="row">
          <div class="row__avatar">
            <img v-if="user.avatar" :src="user.avatar" />
            <span v-else>{{ (user.display_name || user.username).slice(0, 1).toUpperCase() }}</span>
          </div>
          <div class="row__main">
            <div class="row__title">
              {{ user.display_name }}
              <span class="row__meta" style="font-weight: 400">@{{ user.username }}</span>
              <span v-if="user.is_platform_admin" class="chip chip--brand" style="margin-left: 6px">{{ t("admin.users.admin") }}</span>
            </div>
            <div class="row__meta">{{ user.email || "—" }} · uid {{ user.uid }}</div>
          </div>
          <div class="row__side">
            <span class="chip" :class="user.status === 0 ? 'chip--success' : ''">
              <span class="chip__dot" />{{ t(user.status === 0 ? "admin.users.active" : "admin.users.disabled") }}
            </span>
            <button class="btn btn--ghost" @click="toggle(user)">{{ t(user.status === 0 ? "admin.users.ban" : "admin.users.unban") }}</button>
            <q-btn flat dense round icon="delete_outline" size="sm" @click="remove(user)" />
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { onMounted, ref } from "vue";
import { Dialog, Notify } from "quasar";
import { del, get, patch } from "../api";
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
    users.value = (await get<{ items: AdminUser[] }>(`/v2/admin/users${params}`)).items;
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    loading.value = false;
  }
}

function toggle(user: AdminUser) {
  if (user.status === 0 && user.uid === session.user?.uid) {
    Notify.create({ type: "warning", message: t("admin.users.selfBan") });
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

function remove(user: AdminUser) {
  Dialog.create({ title: t("common.delete"), message: t("admin.users.deleteConfirm"), cancel: true, ok: t("common.delete") }).onOk(async () => {
    try {
      await del(`/v2/admin/users/${user.uid}`);
      await load();
    } catch (error) {
      Notify.create({ type: "negative", message: (error as Error).message });
    }
  });
}

onMounted(load);
</script>