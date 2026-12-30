<script setup lang="ts">
import { computed } from "vue";
import type { Alert } from "../games.ts";
import { differences, t } from "../i18n.ts";
import { useCompanion } from "../stores/companion.ts";

const props = defineProps<{ alert: Alert }>();
const companion = useCompanion();

const text = computed(() => {
  const { key, detail, file } = props.alert;
  const more = detail ? differences(detail, companion.maxTorque) : file;
  return more ? `${t(key)}\n${more}` : t(key);
});
</script>

<template>
  <v-tooltip location="bottom" max-width="320" open-on-focus>
    <template #activator="{ props: activator }">
      <span v-bind="activator" class="marker" tabindex="0" role="img" :aria-label="text">*</span>
    </template>
    <span class="text">{{ text }}</span>
  </v-tooltip>
</template>

<style scoped>
.marker {
  padding: 0 6px;
  font-size: 22px;
  line-height: 1;
  font-weight: 700;
  color: rgb(var(--v-theme-primary));
  cursor: help;
}
.text {
  white-space: pre-line;
  overflow-wrap: anywhere;
}
</style>
