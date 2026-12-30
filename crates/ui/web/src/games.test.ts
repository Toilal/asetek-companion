import assert from "node:assert/strict";
import { test } from "node:test";
import { followable, gameAlert, type Known, resolve } from "./games.ts";
import type { Choice, Game, Preset } from "./types.ts";

const preset = (name: string, state: Preset["state"] = "ready"): Preset => ({
  name,
  state,
  slot: null,
  detail: null,
  file: null,
  settings: [],
});
const game = (id: string, presets = [preset(id)]): Game => ({ id, name: id, presets, custom: null });

function view(games: Game[], choices: Record<string, Choice> = {}): Known {
  return {
    base: null,
    config: { automatic: true, recommended: true, games: choices },
    games,
    profiles: [{ index: 0, name: "Mine", settings: [] }],
  };
}

test("a game follows another one through a third", () => {
  const games = [game("a"), game("b"), game("c")];
  const known = view(games, { a: { game: "b" }, b: { game: "c" } });
  assert.equal(resolve(known, games[0]!)?.id, "c");
  assert.deepEqual(followable(known, games[2]!), []);
});

test("circles end", () => {
  const games = [game("a"), game("b")];
  assert.equal(resolve(view(games, { a: { game: "b" }, b: { game: "a" } }), games[0]!), null);
});

test("only a profile that is not synced has an alert", () => {
  const games = [
    game("a"),
    game("b", [preset("b", "missing")]),
    game("c", [preset("1"), preset("2")]),
    game("d"),
    game("e"),
  ];
  const known = view(games, { d: "mine", e: "gone" });
  assert.deepEqual(
    games.map((g) => gameAlert(known, g)?.key),
    [undefined, "p_missing", "p_choose", undefined, "p_absent"],
  );
});

test("nothing is said missing before the profiles are known", () => {
  const games = [game("a", [preset("a", "missing")])];
  assert.equal(gameAlert({ ...view(games), profiles: [] }, games[0]!), null);
});
