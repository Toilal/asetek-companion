import { invoke } from "@tauri-apps/api/core";
import { defineStore } from "pinia";
import { computed, ref, shallowRef } from "vue";
import { part } from "../games.ts";
import type { Failure, Option, Request, View } from "../types.ts";

const POLL_MS = 2000;
const SLOW_MS = 300;

const asFailure = (error: unknown): Failure =>
  typeof error === "object" && error !== null && "code" in error
    ? (error as Failure)
    : { code: "other", detail: String(error) };

const ask = (request: Request) => invoke<View>("request", { request });

/** What the service should answer, to show it at once. Null if it cannot be told. */
function expected(view: View, request: Request): View | null {
  if (request.request === "set") {
    const { name, value } = request.option;
    if (name === "autostart") return { ...view, autostart: value };
    return { ...view, config: { ...view.config, [name]: value ?? undefined } };
  }
  if (request.request === "assign" && !part(request.choice ?? undefined, "custom")) {
    const { [request.game]: _, ...games } = view.config.games;
    if (request.choice) games[request.game] = request.choice;
    return { ...view, config: { ...view.config, games } };
  }
  return null;
}

/** The state of the service, and the requests to it. */
export const useCompanion = defineStore("companion", () => {
  const view = shallowRef<View | null>(null);
  const failure = ref<Failure | null>(null);
  const stopped = ref(false);
  /** An action lasts long enough to be worth showing. */
  const busy = ref(false);

  // What the service said last: the view can be ahead of it.
  let confirmed: View | null = null;
  let pending = 0;
  let actions = 0;
  let queue: Promise<unknown> = Promise.resolve();

  const maxTorque = computed(() => view.value?.base?.max_torque_nm);
  const device = (kind: string) => view.value?.devices.find((d) => d.kind === kind);

  function display(next: View | null) {
    if (JSON.stringify(next) !== JSON.stringify(view.value)) view.value = next;
  }

  function failed(error: unknown) {
    const reason = asFailure(error);
    stopped.value = reason.code === "no_daemon";
    failure.value = stopped.value ? null : reason;
  }

  async function perform(action: () => Promise<View>): Promise<boolean> {
    const slow = setTimeout(() => {
      busy.value = true;
    }, SLOW_MS);
    try {
      confirmed = await action();
      stopped.value = false;
      return true;
    } catch (error) {
      failed(error);
      return false;
    } finally {
      clearTimeout(slow);
      pending -= 1;
      if (!pending) {
        busy.value = false;
        display(confirmed);
      }
    }
  }

  /** Whether it succeeded. Actions run one after the other. */
  function run(action: () => Promise<View>): Promise<boolean> {
    pending += 1;
    actions += 1;
    failure.value = null;
    const done = queue.then(() => perform(action));
    queue = done;
    return done;
  }

  function send(request: Request): Promise<boolean> {
    const next = view.value && expected(view.value, request);
    if (next) view.value = next;
    return run(() => ask(request));
  }

  const set = (option: Option) => send({ request: "set", option });
  const start = () =>
    run(async () => {
      await invoke("start_daemon");
      return ask({ request: "state" });
    });

  async function poll() {
    if (!pending && !document.hidden) {
      // An answer from before an action would undo what it shows.
      const before = actions;
      try {
        const next = await ask({ request: "state" });
        if (actions === before) {
          confirmed = next;
          stopped.value = false;
          display(next);
        }
      } catch (error) {
        if (actions === before) failed(error);
      }
    }
    setTimeout(poll, POLL_MS);
  }

  async function open() {
    await start();
    void poll();
  }

  return { view, failure, stopped, busy, maxTorque, device, send, set, start, open };
});
