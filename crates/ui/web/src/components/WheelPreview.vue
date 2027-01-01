<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { t } from "../i18n.ts";
import type { Tried } from "../inputs.ts";
import type { Controller } from "../types.ts";
import {
  inputLabel,
  link,
  pressedInputs,
  triedInputs,
  WHEELS,
  type Control,
  type ControlKind,
  type Links,
} from "../wheels.ts";

const props = defineProps<{ name: string; controllers: Controller[]; tried: (Tried | undefined)[] }>();

const KEY = `wheel ${props.name}`;
const links = ref<Links>(JSON.parse(localStorage.getItem(KEY) ?? "{}"));
watch(links, (value) => localStorage.setItem(KEY, JSON.stringify(value)));

const selected = ref<Control | null>(null);
const select = (control: Control) => {
  selected.value = selected.value?.id === control.id ? null : control;
};
const forget = (control: Control) => {
  links.value = { ...links.value, [control.id]: [] };
};

const pressed = computed(() => pressedInputs(props.controllers));
// A rotary switch can hold an input all the time: only new ones come from the user.
watch(pressed, (now, before) => {
  const added = now.filter((input) => !before.includes(input));
  if (selected.value && added.length) links.value = link(links.value, selected.value.id, added);
});

const inputs = (control: Control) => links.value[control.id] ?? [];
const labels = (control: Control) => inputs(control).map(inputLabel).join(", ");
const KINDS: Record<ControlKind, Parameters<typeof t>[0]> = {
  button: "c_button",
  toggle: "c_toggle",
  joystick: "c_joystick",
  thumb: "c_thumb",
  rotary: "c_rotary",
  shifter: "c_shifter",
};
const controls = computed(() => {
  const tried = triedInputs(props.tried.map((one) => one?.buttons));
  return WHEELS[props.name]!.map((control) => {
    const own = inputs(control);
    const title = own.length ? `${t(KINDS[control.kind])} (${labels(control)})` : t(KINDS[control.kind]);
    const state = {
      linked: own.length > 0,
      tried: own.some((input) => tried.includes(input)),
      pressed: own.some((input) => pressed.value.includes(input)),
      selected: selected.value?.id === control.id,
    };
    return { control, title, state };
  });
});
</script>

<template>
  <svg viewBox="-270 -160 540 320" role="group" :aria-label="name">
    <path class="rim" d="M-201-140A245 245 0 0 0-201 140M201-140A245 245 0 0 1 201 140" />
    <path class="spokes" d="M-232-14H-140V24H-232ZM232-14H140V24H232Z" />
    <path
      class="box"
      d="M-112-124H-88L-34-90H34L88-124H112L142-84 134-46 160-20V24L142 42 114 122H80L62 112H-62L-80 122H-114L-142 42-160 24V-20L-134-46-142-84Z"
    />
    <g
      v-for="{ control, title, state } in controls"
      :key="control.id"
      class="control"
      :class="state"
      :transform="`translate(${control.x} ${control.y})`"
      role="button"
      tabindex="0"
      :aria-label="title"
      :aria-pressed="state.selected"
      @click="select(control)"
      @keydown.enter.prevent="select(control)"
      @keydown.space.prevent="select(control)"
    >
      <title>{{ title }}</title>
      <template v-if="control.kind === 'button'">
        <circle r="12" />
        <text v-if="state.linked">{{ labels(control) }}</text>
      </template>
      <template v-else-if="control.kind === 'toggle'">
        <circle r="10" />
        <rect class="detail" x="-3" y="-16" width="6" height="20" rx="3" />
      </template>
      <template v-else-if="control.kind === 'joystick'">
        <circle r="15" />
        <path class="detail" d="M0-12l3 4h-6zM0 12l3-4h-6zM-12 0l4-3v6zM12 0l-4-3v6z" />
        <circle class="detail" r="4" />
      </template>
      <template v-else-if="control.kind === 'thumb'">
        <rect x="-11" y="-14" width="22" height="28" rx="4" />
        <path class="line" d="M-6-7H6M-6 0H6M-6 7H6" />
      </template>
      <template v-else-if="control.kind === 'rotary'">
        <circle r="24" />
        <circle class="line" r="15" />
        <path class="line" d="M0-15v8" />
      </template>
      <path
        v-else
        :transform="control.x < 0 ? 'scale(-1 1)' : undefined"
        d="M-6-26H22Q30-26 30-18V10Q30 18 22 18H-14L-8-10Z"
      />
    </g>
  </svg>
  <div class="link">
    <p v-if="!selected">{{ t("linkText") }}</p>
    <template v-else>
      <p>
        <strong>{{ t(KINDS[selected.kind]) }}</strong><br />
        {{ t("linkNow") }}
        <template v-if="inputs(selected).length">{{ t("linked", { inputs: labels(selected) }) }}</template>
      </p>
      <v-btn v-if="inputs(selected).length" variant="text" color="default" @click="forget(selected)">
        {{ t("forget") }}
      </v-btn>
      <v-btn variant="tonal" @click="selected = null">{{ t("done") }}</v-btn>
    </template>
  </div>
</template>

<style scoped>
svg {
  display: block;
  width: 100%;
  max-width: 640px;
  margin: 8px auto;
}
.rim {
  fill: none;
  stroke: rgba(var(--v-theme-on-surface), 0.55);
  stroke-width: 24;
  stroke-linecap: round;
}
.spokes {
  fill: rgba(var(--v-theme-on-surface), 0.35);
}
.box {
  fill: color-mix(in srgb, rgb(var(--v-theme-on-surface)) 10%, rgb(var(--v-theme-surface)));
  stroke: rgba(var(--v-theme-on-surface), 0.4);
  stroke-width: 2;
  stroke-linejoin: round;
}
.control {
  --ink: rgba(var(--v-theme-on-surface), 0.75);
  cursor: pointer;
  outline: none;
  fill: rgb(var(--v-theme-surface));
  stroke: rgba(var(--v-theme-on-surface), 0.6);
  stroke-width: 2;
  stroke-dasharray: 3 3;
}
.control:hover,
.control:focus-visible {
  stroke: rgb(var(--v-theme-on-surface));
}
.linked {
  stroke-dasharray: none;
}
.tried {
  stroke: rgb(var(--v-theme-success));
}
.pressed {
  --ink: rgb(var(--v-theme-on-primary));
  fill: rgb(var(--v-theme-primary));
  stroke: rgb(var(--v-theme-primary));
}
.selected {
  stroke: rgb(var(--v-theme-warning));
  stroke-width: 4;
  stroke-dasharray: none;
}
.detail,
.control text {
  fill: var(--ink);
  stroke: none;
}
.line {
  fill: none;
  stroke: var(--ink);
  stroke-width: 2;
  stroke-dasharray: none;
}
.control text {
  font-size: 11px;
  font-weight: 600;
  text-anchor: middle;
  dominant-baseline: central;
}
.link {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 56px;
}
.link p {
  flex: 1;
  margin: 0;
}
</style>
