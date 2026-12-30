<script setup lang="ts">
import { computed, ref } from "vue";
import AlertMarker from "../components/AlertMarker.vue";
import ChoiceSelect from "../components/ChoiceSelect.vue";
import CustomEditor from "../components/CustomEditor.vue";
import { gameAlert, part, profilesKnown } from "../games.ts";
import { t } from "../i18n.ts";
import { useCompanion } from "../stores/companion.ts";
import type { Game, View } from "../types.ts";

const MODELS = [
  { value: "Invicta", title: "Invicta" },
  { value: "Forte", title: "Forte" },
  { value: "LaPrima", title: "La Prima" },
  { value: "TonyKanaan", title: "Tony Kanaan" },
];

const props = defineProps<{ view: View }>();
const companion = useCompanion();

const editing = ref<string | null>(null);
const edited = computed(() => props.view.games.find((g) => g.id === editing.value));
const known = computed(() => profilesKnown(props.view));
const row = (game: Game) => ({
  game,
  custom: part(props.view.config.games[game.id], "custom"),
  alert: gameAlert(props.view, game),
});
const sections = computed(() => {
  const { games, installed } = props.view;
  return [
    { title: "installed", rows: games.filter((g) => installed.includes(g.id)).map(row) },
    { title: "notInstalled", rows: games.filter((g) => !installed.includes(g.id)).map(row) },
  ] as const;
});

/** Chooses the custom profile, which starts as a copy of Asetek's, and opens it. */
async function customize(game: Game) {
  const chosen = part(props.view.config.games[game.id], "asetek");
  const model = game.presets.length === 1 ? game.presets[0] : game.presets.find((p) => p.name === chosen);
  if (game.custom || model?.file) {
    const done = await companion.send({ request: "assign", game: game.id, choice: { custom: true } });
    if (!done) return;
  }
  editing.value = game.id;
}

function close() {
  editing.value = null;
  companion.failure = null;
}
</script>

<template>
  <CustomEditor v-if="edited" :view="view" :game="edited" @close="close" />
  <template v-else>
    <h2>{{ t("games") }}</h2>
    <v-alert
      v-if="!view.base"
      class="my-4"
      border="start"
      border-color="primary"
      :text="`${t('offline')}. ${t(known ? 'gamesLast' : view.model ? 'gamesModel' : 'gamesNever')}`"
    />
    <div v-if="!known" class="option">
      <span>{{ t("model") }}</span>
      <v-select
        :model-value="view.config.model ?? null"
        :items="MODELS"
        :placeholder="t('choose')"
        persistent-placeholder
        :disabled="companion.busy"
        :aria-label="t('model')"
        @update:model-value="companion.set({ name: 'model', value: $event })"
      />
    </div>
    <p>{{ t("gamesText") }} {{ t(`s_${view.presets}`) }}</p>
    <section v-for="{ title, rows } in sections" :key="title">
      <h3>{{ t(title) }}</h3>
      <p v-if="title === 'installed' && !rows.length">{{ t("noneInstalled") }}</p>
      <v-table v-if="rows.length" class="bg-transparent">
        <thead>
          <tr>
            <th scope="col" class="game">{{ t("gameColumn") }}</th>
            <th scope="col">{{ t("profile") }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="{ game, custom, alert } in rows" :key="game.id">
            <td>
              {{ game.name }}
              <small v-if="game.id === view.running" class="d-block text-primary">{{ t("playing") }}</small>
            </td>
            <td>
              <div class="choice">
                <ChoiceSelect :view="view" :game="game" @custom="customize(game)" />
                <v-btn v-if="custom" variant="tonal" color="default" @click="editing = game.id">{{
                  t("edit")
                }}</v-btn>
                <AlertMarker v-if="alert" :alert="alert" />
              </div>
            </td>
          </tr>
        </tbody>
      </v-table>
    </section>
  </template>
</template>

<style scoped>
.game {
  width: 38%;
}
.choice {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 0;
}
</style>
