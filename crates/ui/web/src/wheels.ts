import type { Controller } from "./types.ts";

export type ControlKind = "button" | "toggle" | "joystick" | "thumb" | "rotary" | "shifter";
export interface Control {
  id: string;
  kind: ControlKind;
  /** From the centre of the button box, in the units of its drawing. */
  x: number;
  y: number;
}

/** The inputs each control was seen to trigger, by id of the control. */
export type Links = Record<string, string[]>;

type Place = [id: string, kind: ControlKind, x: number, y: number];

const bothSides = (places: Place[]): Control[] =>
  places.flatMap(([id, kind, x, y]) => [
    { id: `${id}-left`, kind, x: -x, y },
    { id: `${id}-right`, kind, x, y },
  ]);

const FORTE_GT: Control[] = [
  ...bothSides([
    ["shifter", "shifter", 158, -72],
    ["toggle", "toggle", 81, -86],
    ["button-1", "button", 118, -72],
    ["button-2", "button", 116, -35],
    ["thumb-1", "thumb", 135, 2],
    ["joystick", "joystick", 79, -4],
    ["button-3", "button", 114, 42],
    ["button-4", "button", 84, 52],
    ["thumb-2", "thumb", 95, 88],
    ["rotary", "rotary", 33, 14],
  ]),
  { id: "rotary-bottom", kind: "rotary", x: 0, y: 72 },
];

/** The wheels that have a drawing, by the name `identify` gives them. */
export const WHEELS: Record<string, Control[]> = { "Forte GT": FORTE_GT };

/** The ids of the buttons that are on: "0.12" is the button 12 of its first controller. */
function ids(buttons: boolean[][]): string[] {
  return buttons.flatMap((list, i) => list.flatMap((on, b) => (on ? [`${i}.${b + 1}`] : [])));
}

export const triedInputs = (tried: (boolean[] | undefined)[]) => ids(tried.map((list) => list ?? []));

export const pressedInputs = (controllers: Controller[]) => [
  ...ids(controllers.map((c) => c.buttons)),
  ...controllers.flatMap((c, i) => c.hats.flatMap((hat, h) => (hat === null ? [] : [`${i}.H${h + 1}`]))),
];

/** What is printed on the drawing for an input. */
export const inputLabel = (id: string) => id.slice(id.indexOf(".") + 1);

/** An input belongs to one control only: the last one it was linked to. */
export function link(links: Links, control: string, inputs: string[]): Links {
  const others = Object.entries(links).map(
    ([id, list]) => [id, list.filter((input) => !inputs.includes(input))] as const,
  );
  const own = (links[control] ?? []).filter((input) => !inputs.includes(input));
  return { ...Object.fromEntries(others), [control]: [...own, ...inputs] };
}
