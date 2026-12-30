import type { Controller, DeviceKind } from "./types.ts";

export const KINDS: DeviceKind[] = ["wheelbase", "wheel", "pedals", "handbrake", "shifter"];
/** Smaller changes are noise. */
const MOVED = 0.02;

/** What was used since the page is open. */
export interface Tried {
  buttons: boolean[];
  ranges: [low: number, high: number][];
}

/** Tells the controllers apart: a device can have several, and there can be two of a kind. */
export function keyed(controllers: Controller[]): [key: string, Controller][] {
  const count = new Map<string, number>();
  return controllers.map((controller) => {
    const id = `${controller.kind} ${controller.name}`;
    const index = (count.get(id) ?? 0) + 1;
    count.set(id, index);
    return [`${id} ${index}`, controller];
  });
}

export function track(before: Tried | undefined, { received, buttons, axes }: Controller): Tried {
  if (!received) return before ?? { buttons: [], ranges: [] };
  return {
    buttons: buttons.map((pressed, i) => pressed || (before?.buttons[i] ?? false)),
    ranges: axes.map(([, value], i) => {
      const [low, high] = before?.ranges[i] ?? [value, value];
      return [Math.min(low, value), Math.max(high, value)];
    }),
  };
}

export const hasMoved = (tried: Tried | undefined, axis: number) => {
  const [low, high] = tried?.ranges[axis] ?? [0, 0];
  return high - low > MOVED;
};

/** The axis of a wheelbase that is its rotation. */
export const steeringAxis = ({ axes }: Controller) =>
  axes.findIndex(([name]) => name === "X" || name === "Steering");

/** In degrees from the centre, clockwise. */
export const steeringAngle = (value: number, range: number) => (value - 0.5) * range;
