<script setup lang="ts">
import { computed } from "vue";
import { type Key, t } from "../i18n.ts";
import { useCompanion } from "../stores/companion.ts";

const props = defineProps<{ id: Key }>();
const companion = useCompanion();
const device = computed(() => companion.device(props.id));
</script>

<template>
  <h2>{{ device ? `${t(id)}: Asetek ${device.name}` : t(id) }}</h2>
  <p v-if="device"><span class="text-success">{{ t("detected") }}</span></p>
  <p>{{ t("soonText") }}</p>
</template>
