<template>
  <q-page class="q-pa-md">
    <div class="text-h5">{{ t("home.title") }}</div>
    <div class="text-caption text-grey-7 q-mb-md">{{ t("home.subtitle") }}</div>

    <div v-if="groups.length === 0" class="q-pa-lg text-center text-grey-7">
      <q-icon name="workspaces" size="48px" class="q-mb-sm" />
      <div>{{ t("home.noGroups") }}</div>
    </div>

    <div class="row q-col-gutter-md">
      <div v-for="group in groups" :key="group.gid" class="col-12 col-sm-6 col-md-4">
        <q-card flat bordered class="fit">
          <q-card-section>
            <div class="row items-center no-wrap">
              <q-avatar color="primary" text-color="white" icon="workspaces" />
              <div class="q-ml-sm col">
                <div class="text-subtitle1 ellipsis">{{ group.name }}</div>
                <div class="text-caption text-grey-7">{{ group.slug }}</div>
              </div>
              <q-badge :color="group.role === 'owner' ? 'primary' : 'grey-6'" :label="t(group.role === 'owner' ? 'home.roleOwner' : 'home.roleMember')" />
            </div>
          </q-card-section>
          <q-card-actions align="right">
            <q-btn flat no-caps color="primary" :label="t('home.open')" @click="open(group)" />
          </q-card-actions>
        </q-card>
      </div>
    </div>

    <q-separator class="q-my-lg" />
    <q-btn outline no-caps color="primary" icon="apps" :label="t('home.personal')" to="/apps?owner=me" />
  </q-page>
</template>

<script setup lang="ts">
import { computed } from "vue";
import { useRouter } from "vue-router";
import { selectGroup, session, type GroupRef } from "../auth";
import { t } from "../i18n";

const router = useRouter();
const groups = computed<GroupRef[]>(() => session.user?.groups ?? []);

function open(group: GroupRef) {
  selectGroup(group);
  router.push("/apps");
}
</script>