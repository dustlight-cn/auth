<template>
  <q-page class="q-pa-md">
    <div class="row items-center q-mb-sm">
      <div>
        <div class="text-h5">{{ t("members.title") }}</div>
        <div class="text-caption text-grey-7">{{ session.currentGroup?.name }} · {{ t("members.subtitle") }}</div>
      </div>
      <q-space />
      <q-btn v-if="canManage" color="primary" unelevated no-caps icon="person_add" :label="t('members.add')" @click="dialog = true" />
    </div>

    <q-banner v-if="!canManage" class="bg-blue-1 text-blue-9 q-mb-md">{{ t("members.ownerOnly") }}</q-banner>

    <q-card flat bordered>
      <q-list separator>
        <q-item v-if="loading"><q-item-section><q-spinner /></q-item-section></q-item>
        <q-item v-for="member in members" :key="member.uid">
          <q-item-section avatar><q-avatar color="primary" text-color="white">{{ initial(member) }}</q-avatar></q-item-section>
          <q-item-section>
            <q-item-label>{{ member.display_name }}</q-item-label>
            <q-item-label caption>@{{ member.username }}</q-item-label>
          </q-item-section>
          <q-item-section side>
            <q-select v-if="canManage" :model-value="member.role" :options="roles" dense borderless emit-value map-options style="width: 120px" @update:model-value="(role: string) => changeRole(member, role)" />
            <q-badge v-else :color="member.role === 'owner' ? 'primary' : 'grey-6'" :label="t(member.role === 'owner' ? 'members.roleOwner' : 'members.roleMember')" />
          </q-item-section>
          <q-item-section side v-if="canManage">
            <q-btn flat dense round icon="person_remove" color="negative" @click="remove(member)" />
          </q-item-section>
        </q-item>
      </q-list>
    </q-card>

    <q-dialog v-model="dialog">
      <q-card style="min-width: 380px">
        <q-card-section class="text-h6">{{ t("members.add") }}</q-card-section>
        <q-card-section class="q-gutter-md">
          <q-input v-model="username" :label="t('members.username')" filled dense autofocus />
          <q-select v-model="role" :options="roles" :label="t('members.role')" filled dense emit-value map-options />
        </q-card-section>
        <q-card-actions align="right">
          <q-btn flat :label="t('common.cancel')" v-close-popup />
          <q-btn color="primary" unelevated :label="t('members.add')" :loading="busy" @click="add" />
        </q-card-actions>
      </q-card>
    </q-dialog>
  </q-page>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { Dialog, Notify } from "quasar";
import { del, get, put } from "../api";
import { session } from "../auth";
import { t } from "../i18n";

interface Member {
  uid: string;
  username: string;
  display_name: string;
  role: "owner" | "member";
}

const members = ref<Member[]>([]);
const loading = ref(false);
const busy = ref(false);
const dialog = ref(false);
const username = ref("");
const role = ref("member");
const roles = [
  { label: t("members.roleMember"), value: "member" },
  { label: t("members.roleOwner"), value: "owner" },
];
const canManage = computed(() => session.currentGroup?.role === "owner" || session.user?.is_platform_admin === true);
const initial = (member: Member) => (member.display_name || member.username).slice(0, 1).toUpperCase();

async function load() {
  if (!session.currentGroup) return;
  loading.value = true;
  try {
    members.value = await get<Member[]>(`/v2/groups/${session.currentGroup.gid}/members`);
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    loading.value = false;
  }
}

async function add() {
  if (!session.currentGroup || !username.value.trim()) return;
  busy.value = true;
  try {
    await put(`/v2/groups/${session.currentGroup.gid}/members/0`, { username: username.value.trim(), role: role.value });
    dialog.value = false;
    username.value = "";
    await load();
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    busy.value = false;
  }
}

async function changeRole(member: Member, value: string) {
  if (!session.currentGroup) return;
  try {
    await put(`/v2/groups/${session.currentGroup.gid}/members/${member.uid}`, { role: value });
    await load();
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  }
}

function remove(member: Member) {
  if (!session.currentGroup) return;
  Dialog.create({ title: t("members.removeConfirm"), message: `@${member.username}`, cancel: true, ok: t("common.delete") }).onOk(async () => {
    try {
      await del(`/v2/groups/${session.currentGroup!.gid}/members/${member.uid}`);
      await load();
    } catch (error) {
      Notify.create({ type: "negative", message: (error as Error).message });
    }
  });
}

onMounted(load);
</script>