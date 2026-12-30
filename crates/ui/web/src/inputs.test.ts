import assert from "node:assert/strict";
import { test } from "node:test";
import { hasMoved, keyed, steeringAngle, steeringAxis, track } from "./inputs.ts";
import type { Controller } from "./types.ts";

const controller = (x: number, buttons: boolean[], received = true): Controller => ({
  kind: "wheelbase",
  name: "Forte",
  received,
  axes: [
    ["Y", 0],
    ["X", x],
  ],
  buttons,
  hats: [],
});

test("released buttons and past positions are remembered", () => {
  const first = track(undefined, controller(0.5, [true, false]));
  const tried = track(track(first, controller(0.9, [false, false])), controller(0.5, [false, false]));
  assert.deepEqual(tried.buttons, [true, false]);
  assert.deepEqual([hasMoved(tried, 0), hasMoved(tried, 1)], [false, true]);
});

test("the values before the first report do not count as a move", () => {
  const silent = track(undefined, controller(0, [false], false));
  assert.equal(hasMoved(track(silent, controller(0.5, [false])), 1), false);
});

test("two controllers of a device have different keys", () => {
  const keys = keyed([controller(0, []), controller(0, [])]).map(([key]) => key);
  assert.deepEqual(keys, ["wheelbase Forte 1", "wheelbase Forte 2"]);
});

test("the rotation comes from the X axis and the range of the profile", () => {
  assert.equal(steeringAxis(controller(0, [])), 1);
  assert.deepEqual(
    [0, 0.5, 1].map((x) => steeringAngle(x, 900)),
    [-450, 0, 450],
  );
});
