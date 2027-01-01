<script setup lang="ts">
import { Channel, invoke } from "@tauri-apps/api/core";
import { computed, onBeforeUnmount, onMounted, shallowRef } from "vue";
import ControllerInputs from "../components/ControllerInputs.vue";
import PedalsPreview from "../components/PedalsPreview.vue";
import SteeringPreview from "../components/SteeringPreview.vue";
import WheelPreview from "../components/WheelPreview.vue";
import { t } from "../i18n.ts";
import { KINDS, keyed, steeringAxis, track, type Tried } from "../inputs.ts";
import type { Controller, Inputs, View } from "../types.ts";
import { WHEELS } from "../wheels.ts";

const props = defineProps<{ view: View }>();

const inputs = shallowRef<Inputs | null>(null);
const tried = shallowRef<Record<string, Tried>>({});
const failure = shallowRef<string | null>(null);

function show(next: Inputs) {
  inputs.value = next;
  const known = tried.value;
  const updated = keyed(next.controllers).map(([key, c]) => [key, track(known[key], c)] as const);
  tried.value = { ...known, ...Object.fromEntries(updated) };
}

let channel: Channel<Inputs> | null = null;

function watchInputs() {
  const current = new Channel<Inputs>((next) => {
    if (channel === current) show(next);
  });
  channel = current;
  invoke("watch_inputs", { channel: current }).catch((error: unknown) => {
    failure.value = String(error);
  });
}

function unwatchInputs() {
  channel = null;
  void invoke("unwatch_inputs");
}

const followVisibility = () => (document.hidden ? unwatchInputs() : watchInputs());

onMounted(() => {
  watchInputs();
  document.addEventListener("visibilitychange", followVisibility);
});
onBeforeUnmount(() => {
  document.removeEventListener("visibilitychange", followVisibility);
  unwatchInputs();
});

const devices = computed(() => {
  const controllers = keyed(inputs.value?.controllers ?? []);
  return KINDS.flatMap((kind) => {
    const names = new Set(controllers.filter(([, c]) => c.kind === kind).map(([, c]) => c.name));
    return Array.from(names, (name) => ({
      kind,
      name,
      controllers: controllers.filter(([, c]) => c.kind === kind && c.name === name),
    }));
  });
});
const problems = computed(() => {
  const error = failure.value ?? inputs.value?.error;
  const failed = inputs.value?.failed ?? [];
  return [
    ...(error ? [t("m_other", { detail: error })] : []),
    ...failed.map((f) => t("cannotRead", { name: `${t(f.kind)} ${f.name}`, detail: f.detail })),
  ];
});
const missing = computed(() => {
  const present = [...(inputs.value?.controllers ?? []), ...(inputs.value?.failed ?? [])];
  return KINDS.filter((kind) => present.every((device) => device.kind !== kind));
});

const range = computed(() => {
  const { base, profiles } = props.view;
  const settings = base ? profiles.find((p) => p.index === base.active)?.settings : undefined;
  return settings?.find(([name]) => name === "max_angle")?.[1];
});
const steering = (controller: Controller) => controller.axes[steeringAxis(controller)]?.[1];
</script>

<template>
  <div class="head">
    <h2>{{ t("test") }}</h2>
    <v-btn v-if="devices.length" variant="tonal" color="default" @click="tried = {}">
      {{ t("startAgain") }}
    </v-btn>
  </div>
  <p>{{ t("testText") }}</p>
  <v-alert
    v-for="problem in problems"
    :key="problem"
    class="mb-4"
    type="warning"
    color="warning"
    variant="tonal"
    :text="problem"
  />

  <div class="devices">
    <v-card
      v-for="device in devices"
      :key="`${device.kind} ${device.name}`"
      flat
      class="pa-5"
      :class="{ wide: device.kind === 'wheelbase' || device.kind === 'wheel' }"
    >
      <h3>{{ t(device.kind) }} {{ device.name }}</h3>
      <WheelPreview
        v-if="device.kind === 'wheel' && device.name in WHEELS"
        :name="device.name"
        :controllers="device.controllers.map(([, controller]) => controller)"
        :tried="device.controllers.map(([key]) => tried[key])"
      />
      <div v-for="[key, controller] in device.controllers" :key="key">
        <SteeringPreview
          v-if="device.kind === 'wheelbase' && controller.received && steering(controller) !== undefined"
          :value="steering(controller)!"
          :range="range"
        />
        <PedalsPreview
          v-if="device.kind === 'pedals' && controller.received"
          :controller="controller"
          :tried="tried[key]"
        />
        <ControllerInputs :controller="controller" :tried="tried[key]" />
      </div>
    </v-card>
  </div>
  <p v-if="inputs && missing.length" class="missing">
    {{ t("notDetected", { names: missing.map((kind) => t(kind)).join(", ") }) }}
  </p>
</template>

<style scoped>
.devices {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(340px, 1fr));
  gap: 16px;
}
.wide {
  grid-column: 1 / -1;
}
.page .missing {
  margin-top: 20px;
}
.v-card h3 {
  margin-top: 0;
}
</style>
