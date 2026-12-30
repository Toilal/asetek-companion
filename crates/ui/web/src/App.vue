<script setup lang="ts">
import {
  mdiCarShiftPattern,
  mdiCarBrakeParking,
  mdiGamepadVariant,
  mdiHome,
  mdiLedOn,
  mdiMonitor,
  mdiSteering,
  mdiTune,
  mdiFootPrint,
} from "@mdi/js";
import { type Component, computed, shallowRef, watch } from "vue";
import { useLocale } from "vuetify";
import icon from "./assets/icon.svg";
import { type Key, language, say, setLanguage, t } from "./i18n.ts";
import GamesPage from "./pages/GamesPage.vue";
import HomePage from "./pages/HomePage.vue";
import PlannedPage from "./pages/PlannedPage.vue";
import WheelbasePage from "./pages/WheelbasePage.vue";
import { useCompanion } from "./stores/companion.ts";

interface Page {
  id: Key;
  icon: string;
  component?: Component;
}

const PAGES: Page[] = [
  { id: "home", icon: mdiHome, component: HomePage },
  { id: "wheelbase", icon: mdiTune, component: WheelbasePage },
  { id: "games", icon: mdiGamepadVariant, component: GamesPage },
  { id: "wheel", icon: mdiSteering },
  { id: "pedals", icon: mdiFootPrint },
  { id: "led", icon: mdiLedOn },
  { id: "display", icon: mdiMonitor },
  { id: "handbrake", icon: mdiCarBrakeParking },
  { id: "shifter", icon: mdiCarShiftPattern },
];

const companion = useCompanion();
const page = shallowRef(PAGES[0]!);

const { current } = useLocale();
watch(() => companion.view?.config.language, setLanguage, { immediate: true });
watch(
  language,
  (code) => {
    current.value = code;
  },
  { immediate: true },
);

const message = computed(() => say(companion.failure ?? companion.view?.message ?? null));
const connection = computed(() => {
  if (companion.stopped) return t("noDaemon");
  if (!companion.view) return t("searching");
  const { base } = companion.view;
  return base ? `${base.model} ${t("connected")}` : t("offline");
});

function open(next: Page) {
  page.value = next;
  companion.failure = null;
}

void companion.open();
</script>

<template>
  <v-app>
    <v-navigation-drawer permanent width="230">
      <div class="d-flex align-center ga-3 pa-5">
        <img :src="icon" alt="" width="36" height="36" />
        <div>
          <h1>Companion</h1>
          <small class="text-medium-emphasis">{{ t("unofficial") }}</small>
        </div>
      </div>
      <v-list nav color="primary" prepend-gap="16">
        <v-list-item
          v-for="item in PAGES"
          :key="item.id"
          :active="item.id === page.id"
          :prepend-icon="item.icon"
          :title="t(item.id)"
          :subtitle="item.component ? undefined : (companion.device(item.id)?.name ?? t('soon'))"
          @click="open(item)"
        />
      </v-list>
      <template #append>
        <p class="pa-5 text-medium-emphasis" role="status">{{ connection }}</p>
      </template>
    </v-navigation-drawer>

    <v-main scrollable>
      <div class="page">
        <v-alert
          v-if="message"
          class="mb-6"
          border="start"
          border-color="primary"
          role="status"
          :text="message"
        />
        <template v-if="companion.stopped">
          <h2>{{ t("noDaemon") }}</h2>
          <p>{{ t("noDaemonText") }}</p>
          <v-btn :loading="companion.busy" @click="companion.start">{{ t("start") }}</v-btn>
        </template>
        <h2 v-else-if="!companion.view">{{ t("searching") }}</h2>
        <component :is="page.component" v-else-if="page.component" :view="companion.view" />
        <PlannedPage v-else :id="page.id" :key="page.id" />
      </div>
    </v-main>
  </v-app>
</template>

<style>
.v-navigation-drawer .v-list-item-title {
  font-size: 16px;
  line-height: 1.4;
}
.v-navigation-drawer .v-list-item-subtitle {
  font-size: 14px;
}
.page {
  padding: 36px 48px;
}
h1 {
  font-size: 20px;
  line-height: 1.2;
  margin: 0;
}
h2 {
  font-size: 22px;
  margin: 0 0 6px;
}
h3 {
  font-size: 15px;
  margin: 32px 0 10px;
}
.page p {
  max-width: 75ch;
  margin: 0 0 20px;
  color: rgba(var(--v-theme-on-surface), var(--v-medium-emphasis-opacity));
}
.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  margin-bottom: 14px;
}
.head h2 {
  margin: 0;
}
.option {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 6px 0;
}
.option .v-select {
  flex: 0 1 360px;
}
</style>
