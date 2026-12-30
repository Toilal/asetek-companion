<script setup lang="ts">
import { mdiLinkVariant, mdiLinkVariantOff, mdiMagnify, mdiPowerPlugOff } from "@mdi/js";
import { computed } from "vue";
import { t } from "../i18n.ts";
import { useCompanion } from "../stores/companion.ts";

const companion = useCompanion();

const status = computed(() => {
  const { view, stopped } = companion;
  if (stopped) return { color: "error", icon: mdiPowerPlugOff, title: t("noDaemon") };
  if (!view) return { color: undefined, icon: mdiMagnify, title: t("searching") };
  if (!view.base) return { color: "warning", icon: mdiLinkVariantOff, title: t("offline") };
  const { model, active } = view.base;
  return {
    color: "success",
    icon: mdiLinkVariant,
    title: `${model} ${t("connected")}`,
    subtitle: view.profiles.find((p) => p.index === active)?.name,
  };
});
</script>

<template>
  <v-card class="status mx-2 mb-2" variant="tonal" :color="status.color">
    <div class="d-flex align-center ga-4 px-3 py-3" role="status">
      <v-icon :icon="status.icon" />
      <div>
        <div class="title">{{ status.title }}</div>
        <small v-if="status.subtitle">{{ status.subtitle }}</small>
      </div>
    </div>
  </v-card>
</template>

<style scoped>
.title {
  font-weight: 600;
  line-height: 1.3;
}
</style>
