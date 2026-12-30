<script setup lang="ts">
import { computed } from "vue";
import OfflineNotice from "../components/OfflineNotice.vue";
import { profilesKnown } from "../games.ts";
import { LANGUAGES, t } from "../i18n.ts";
import { useCompanion } from "../stores/companion.ts";
import type { View } from "../types.ts";

const props = defineProps<{ view: View }>();
const companion = useCompanion();

const onOff = (value: boolean) => t(value ? "on" : "off");
const stats = computed(() => {
  const { base, games, profiles, running } = props.view;
  const game = {
    label: t("game"),
    value: games.find((g) => g.id === running)?.name ?? running ?? t("none"),
    color: running ? "text-primary" : undefined,
  };
  if (!base) return [game];
  return [
    {
      label: t("activeProfile"),
      value: profiles.find((p) => p.index === base.active)?.name ?? base.active,
      color: "text-primary",
    },
    game,
    base.motor_faults
      ? { label: t("faults"), value: `0x${base.motor_faults.toString(16)}`, color: "text-error" }
      : {
          label: t("state"),
          value: t(base.operational ? "ready" : "notReady"),
          color: base.operational ? "text-success" : "text-error",
        },
    { label: t("forces"), value: onOff(base.forces_enabled) },
    { label: t("highTorque"), value: onOff(base.high_torque) },
    ...(base.max_torque_nm ? [{ label: t("torque"), value: `${base.max_torque_nm} Nm` }] : []),
  ];
});

const known = computed(() => profilesKnown(props.view));
const profiles = computed(() => {
  const chosen = props.view.config.default_profile;
  const names = [...new Set(props.view.profiles.map((p) => p.name))];
  return [
    { value: null, title: t("keep") },
    ...(chosen && !names.includes(chosen)
      ? [{ value: chosen, title: known.value ? `${chosen} (${t("absent")})` : chosen }]
      : []),
    ...names.map((name) => ({ value: name, title: name })),
  ];
});
const themes = computed(() => [
  { value: null, title: t("themeSystem") },
  { value: "light" as const, title: t("light") },
  { value: "dark" as const, title: t("dark") },
]);
const languages = computed(() => [
  { value: null, title: t("system") },
  ...Object.entries(LANGUAGES).map(([value, title]) => ({ value, title })),
]);
</script>

<template>
  <h2 v-if="view.base">Asetek {{ view.base.model }}</h2>
  <OfflineNotice v-else :error="view.error" />
  <div class="stats">
    <v-card v-for="stat in stats" :key="stat.label" flat class="pa-4">
      <div class="text-medium-emphasis">{{ stat.label }}</div>
      <b :class="stat.color">{{ stat.value }}</b>
    </v-card>
  </div>

  <h3>{{ t("automation") }}</h3>
  <v-checkbox
    v-for="name in ['automatic', 'recommended'] as const"
    :key="name"
    :label="t(name)"
    :model-value="view.config[name]"
    :disabled="companion.busy"
    @update:model-value="companion.set({ name, value: Boolean($event) })"
  />
  <div class="option">
    <span>{{ t("afterGame") }}</span>
    <v-select
      :model-value="view.config.default_profile ?? null"
      :items="profiles"
      :disabled="companion.busy || !known"
      :aria-label="t('afterGame')"
      @update:model-value="companion.set({ name: 'default_profile', value: $event })"
    />
  </div>

  <h3>{{ t("service") }} {{ view.version }}</h3>
  <v-checkbox
    :label="t('autostart')"
    :model-value="view.autostart"
    :disabled="companion.busy"
    @update:model-value="companion.set({ name: 'autostart', value: Boolean($event) })"
  />

  <h3>{{ t("interface") }}</h3>
  <div class="option">
    <span>{{ t("theme") }}</span>
    <v-select
      :model-value="view.config.theme ?? null"
      :items="themes"
      :disabled="companion.busy"
      :aria-label="t('theme')"
      @update:model-value="companion.set({ name: 'theme', value: $event })"
    />
  </div>
  <div class="option">
    <span>{{ t("language") }}</span>
    <v-select
      :model-value="view.config.language ?? null"
      :items="languages"
      :disabled="companion.busy"
      :aria-label="t('language')"
      @update:model-value="companion.set({ name: 'language', value: $event })"
    />
  </div>
</template>

<style scoped>
.stats {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(190px, 1fr));
  gap: 12px;
  margin-top: 14px;
}
.stats b {
  font-size: 18px;
  font-weight: 600;
  overflow-wrap: anywhere;
}
</style>
