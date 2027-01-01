import assert from "node:assert/strict";
import { test } from "node:test";
import type { Controller } from "./types.ts";
import { inputLabel, link, pressedInputs, WHEELS } from "./wheels.ts";

const controller = (buttons: boolean[], hats: (number | null)[] = []): Controller => ({
  kind: "wheel",
  name: "Forte GT",
  received: true,
  axes: [],
  buttons,
  hats,
});

test("the inputs of the controllers of a wheel do not mix", () => {
  const pressed = pressedInputs([controller([false, true]), controller([false, true], [null, 90])]);
  assert.deepEqual(pressed, ["0.2", "1.2", "1.H2"]);
  assert.deepEqual(pressed.map(inputLabel), ["2", "2", "H2"]);
});

test("a control keeps all its inputs, and takes them from the others", () => {
  const links = link(link(link({}, "toggle-left", ["0.1"]), "toggle-left", ["0.2"]), "shifter-left", ["0.1"]);
  assert.deepEqual(links, { "toggle-left": ["0.2"], "shifter-left": ["0.1"] });
  assert.deepEqual(link(links, "toggle-left", ["0.2"]), links);
});

test("the Forte GT has the controls of its data sheet", () => {
  const controls = WHEELS["Forte GT"]!;
  const count = (kind: string) => controls.filter((control) => control.kind === kind).length;
  assert.deepEqual(
    ["button", "toggle", "joystick", "rotary", "thumb", "shifter"].map(count),
    [8, 2, 2, 3, 4, 2],
  );
  assert.equal(new Set(controls.map((control) => control.id)).size, controls.length);
});
