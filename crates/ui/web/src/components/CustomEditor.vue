<script setup lang="ts">
import { computed, ref } from "vue";
import { part } from "../games.ts";
import { formatSetting, settingName, t } from "../i18n.ts";
import { useCompanion } from "../stores/companion.ts";
import type { Game, Preset, Template, View } from "../types.ts";

const props = defineProps<{ view: View; game: Game }>();
defineEmits<{ close: [] }>();
const companion = useCompanion();

interface Source {
  title: string;
  value: string;
  from: Template;
  preset: Preset;
}

const editable = (preset: Preset) => {
  const names = new Set(props.view.limits.map(([name]) => name));
  return Object.fromEntries(preset.settings.filter(([name]) => names.has(name)));
};

// Nothing is saved before "Save".
const from = ref<Template | null>(null);
const values = ref(props.game.custom ? editable(props.game.custom) : null);

const source = (title: string, template: Template, preset: Preset): Source => ({
  title,
  value: JSON.stringify(template),
  from: template,
  preset,
});
const asetek = (game: Game) =>
  game.presets
    .filter((p) => p.file)
    .map((p) => source(game.presets.length > 1 ? p.name : game.name, { asetek: p.name }, p));

const groups = computed(() => {
  const others = props.view.games.filter((g) => g.id !== props.game.id);
  return [
    { title: t("fromAsetek"), sources: asetek(props.game) },
    { title: t("fromOther"), sources: others.flatMap(asetek) },
    {
      title: t("fromCustom"),
      sources: others.flatMap((g) => (g.custom ? [source(g.name, { custom: g.id }, g.custom)] : [])),
    },
  ].filter((group) => group.sources.length);
});
const items = computed(() =>
  groups.value.flatMap((group) => [
    { type: "subheader", title: group.title, value: group.title },
    ...group.sources.map(({ title, value }) => ({ title, value })),
  ]),
);

const fields = computed(() => props.view.limits.filter(([name]) => values.value && name in values.value));
const toImport = computed(() => {
  const { custom, id } = props.game;
  return custom && custom.state !== "ready" && part(props.view.config.games[id], "custom") ? custom : null;
});

function copy(value: string) {
  const chosen = groups.value.flatMap((group) => group.sources).find((s) => s.value === value);
  if (!chosen) return;
  from.value = chosen.from;
  values.value = editable(chosen.preset);
}

async function save() {
  if (!values.value) return;
  const saved = await companion.send({
    request: "customize",
    game: props.game.id,
    from: from.value,
    settings: values.value,
  });
  if (saved) from.value = null;
}
</script>

<template>
  <div class="head">
    <h2>{{ game.name }}: {{ t("custom") }}</h2>
    <v-btn variant="tonal" color="default" @click="$emit('close')">{{ t("back") }}</v-btn>
  </div>
  <p>{{ t(values ? "customText" : "customEmpty") }}</p>
  <div class="option">
    <span>{{ t("copyFrom") }}</span>
    <v-select
      :model-value="from && JSON.stringify(from)"
      :items="items"
      :placeholder="t('choose')"
      persistent-placeholder
      :disabled="companion.busy"
      :aria-label="t('copyFrom')"
      @update:model-value="copy"
    />
  </div>
  <template v-if="values">
    <div class="fields">
      <div v-for="[name, min, max] in fields" :key="name" class="field">
        <span>{{ settingName(name) }}</span>
        <v-slider
          v-model="values[name]"
          :min="min"
          :max="max"
          :step="name === 'max_angle' ? 10 : 1"
          :disabled="companion.busy"
          :aria-label="settingName(name)"
        />
        <output>{{ formatSetting(name, values[name]!, companion.maxTorque) }}</output>
      </div>
    </div>
    <v-btn :loading="companion.busy" @click="save">{{ t("save") }}</v-btn>
  </template>
  <v-alert v-if="toImport" class="mt-6" border="start" border-color="primary">
    {{ t("importText", { name: toImport.name }) }}
    <div class="path">{{ toImport.file }}</div>
  </v-alert>
</template>

<style scoped>
.fields {
  max-width: 680px;
  margin: 14px 0 22px;
}
.field {
  display: grid;
  grid-template-columns: 190px 1fr 130px;
  gap: 16px;
  align-items: center;
  padding: 6px 0;
}
.field output {
  text-align: right;
  font-variant-numeric: tabular-nums;
}
.path {
  margin-top: 8px;
  user-select: text;
  overflow-wrap: anywhere;
}
</style>
