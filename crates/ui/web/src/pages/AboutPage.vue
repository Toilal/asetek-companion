<script setup lang="ts">
import { mdiGithub, mdiOpenInNew, mdiScaleBalance } from "@mdi/js";
import icon from "../assets/icon.svg";
import { t } from "../i18n.ts";
import { useCompanion } from "../stores/companion.ts";

// The only address the window may open: see capabilities/main.json.
const REPOSITORY = "https://github.com/Toilal/asetek-companion";

const companion = useCompanion();
</script>

<template>
  <div class="d-flex align-center ga-5 mb-6">
    <img :src="icon" alt="" width="88" height="88" />
    <div>
      <h2>Asetek Companion</h2>
      <span v-if="companion.view" class="text-medium-emphasis"
        >{{ t("version") }} {{ companion.view.version }}</span
      >
    </div>
  </div>
  <p>{{ t("unofficial") }}</p>
  <v-list class="links" bg-color="transparent" prepend-gap="16">
    <v-list-item
      :prepend-icon="mdiGithub"
      :append-icon="mdiOpenInNew"
      :title="t('sourceCode')"
      :subtitle="REPOSITORY.replace('https://', '')"
      :href="REPOSITORY"
      target="_blank"
    />
    <v-list-item :prepend-icon="mdiScaleBalance" :title="t('license')" subtitle="MIT" />
  </v-list>
</template>

<style scoped>
.links {
  max-width: 480px;
}
</style>
