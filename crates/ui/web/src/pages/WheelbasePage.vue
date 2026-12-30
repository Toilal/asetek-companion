<script setup lang="ts">
import { computed, ref } from "vue";
import OfflineNotice from "../components/OfflineNotice.vue";
import { formatSetting, settingName, t } from "../i18n.ts";
import { useCompanion } from "../stores/companion.ts";
import type { View } from "../types.ts";

const ORDER = [
  "main_gain",
  "max_angle",
  "ioni_damping",
  "ioni_friction",
  "ioni_inertia",
  "endstop_offset",
  "bumpstop_setting",
];
const rank = (name: string) => ORDER.indexOf(name) + 1 || ORDER.length + 1;

const props = defineProps<{ view: View }>();
const companion = useCompanion();

const selected = ref<number | null>(null);
const active = computed(() => props.view.base?.active);
const current = computed(() => {
  const { profiles } = props.view;
  return profiles.find((p) => p.index === (selected.value ?? active.value)) ?? profiles[0];
});
const settings = computed(() => (current.value?.settings ?? []).toSorted(([a], [b]) => rank(a) - rank(b)));
</script>

<template>
  <OfflineNotice v-if="!view.base" :error="view.error" />
  <template v-else>
    <div class="head">
      <h2>{{ t("wheelbase") }}</h2>
      <v-btn
        variant="tonal"
        color="default"
        :disabled="companion.busy"
        @click="companion.send({ request: 'refresh' })"
      >
        {{ t("refresh") }}
      </v-btn>
    </div>
    <div v-if="current" class="split">
      <v-list color="primary" bg-color="transparent">
        <v-list-item
          v-for="profile in view.profiles"
          :key="profile.index"
          :title="profile.name"
          :active="profile.index === current.index"
          @click="selected = profile.index"
        >
          <template v-if="profile.index === active" #append>
            <small class="text-primary">{{ t("active") }}</small>
          </template>
        </v-list-item>
      </v-list>
      <div>
        <div class="head">
          <h2>{{ current.name }}</h2>
          <v-btn
            :disabled="companion.busy || current.index === active"
            @click="companion.send({ request: 'activate', slot: current.index, name: current.name })"
          >
            {{ t(current.index === active ? "active" : "activate") }}
          </v-btn>
        </div>
        <p>{{ t("readOnly") }}</p>
        <v-table density="comfortable" class="bg-transparent">
          <thead>
            <tr>
              <th scope="col">{{ t("setting") }}</th>
              <th scope="col" class="text-end">{{ t("value") }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="[name, value] in settings" :key="name">
              <td>{{ settingName(name) }}</td>
              <td class="text-end">{{ formatSetting(name, value, companion.maxTorque) }}</td>
            </tr>
          </tbody>
        </v-table>
      </div>
    </div>
  </template>
</template>

<style scoped>
.split {
  display: grid;
  grid-template-columns: 260px 1fr;
  gap: 40px;
  align-items: start;
}
</style>
