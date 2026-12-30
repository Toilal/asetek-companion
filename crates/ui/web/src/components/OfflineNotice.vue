<script setup lang="ts">
import { say, t } from "../i18n.ts";
import type { Failure } from "../types.ts";

defineProps<{ error: Failure | null }>();
</script>

<template>
  <h2>{{ t("offline") }}</h2>
  <p>{{ t("offlineText") }}</p>
  <p v-if="error">{{ say(error) }}</p>
</template>
