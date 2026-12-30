<script setup lang="ts">
import { computed, ref } from "vue";
import { followable, isAutomatic, part } from "../games.ts";
import { t } from "../i18n.ts";
import { useCompanion } from "../stores/companion.ts";
import type { Choice, Game, View } from "../types.ts";

const props = defineProps<{ view: View; game: Game }>();
const emit = defineEmits<{ custom: [] }>();
const companion = useCompanion();

// "Other game" is chosen, but not which one yet.
const picking = ref(false);
const choice = computed(() => props.view.config.games[props.game.id]);
const automatic = computed(() => isAutomatic(props.view, props.game));
const followed = computed(() => part(choice.value, "game"));
const disabled = computed(() => companion.busy || !props.view.model);

const kinds = computed(() => {
  const { presets } = props.game;
  return [
    { value: "default", title: automatic.value ? "Asetek" : t("autoNone") },
    ...(automatic.value
      ? []
      : presets.map((p) => ({
          value: `asetek:${p.name}`,
          title: presets.length > 1 ? `Asetek: ${p.name}` : "Asetek",
        }))),
    { value: "game", title: t("otherGame") },
    { value: "custom", title: t("custom") },
    ...(typeof choice.value === "string" ? [{ value: "stored", title: choice.value }] : []),
  ];
});

const kind = computed(() => {
  const asetek = part(choice.value, "asetek");
  if (picking.value || followed.value) return "game";
  if (typeof choice.value === "string") return "stored";
  if (part(choice.value, "custom")) return "custom";
  return asetek && !automatic.value ? `asetek:${asetek}` : "default";
});

const others = computed(() =>
  followable(props.view, props.game).map((g) => ({ value: g.id, title: g.name })),
);

const assign = (next: Choice | null) =>
  companion.send({ request: "assign", game: props.game.id, choice: next });

function choose(value: string) {
  picking.value = value === "game";
  if (value === "custom") emit("custom");
  else if (value === "default") void assign(null);
  else if (value.startsWith("asetek:")) void assign({ asetek: value.slice("asetek:".length) });
}

async function follow(id: string) {
  if (await assign({ game: id })) picking.value = false;
}
</script>

<template>
  <v-select
    class="select"
    :model-value="kind"
    :items="kinds"
    :disabled="disabled"
    :aria-label="`${t('profile')}: ${game.name}`"
    @update:model-value="choose"
  />
  <v-select
    v-if="kind === 'game'"
    class="select"
    :model-value="followed ?? null"
    :items="others"
    :placeholder="t('choose')"
    persistent-placeholder
    :disabled="disabled"
    :aria-label="`${t('otherGame')}: ${game.name}`"
    @update:model-value="follow"
  />
</template>

<style scoped>
.select {
  flex: 0 1 250px;
}
</style>
