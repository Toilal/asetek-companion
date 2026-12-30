import type { Choice, Game, Preset, View } from "./types.ts";

export type Known = Pick<View, "base" | "config" | "games" | "profiles">;

export const isStored = (choice?: Choice) => typeof choice === "string";

export function part<K extends "asetek" | "game" | "custom">(choice: Choice | undefined, key: K) {
  return typeof choice === "object" && key in choice
    ? (choice as Record<K, K extends "custom" ? boolean : string>)[key]
    : undefined;
}

/** Whether the profiles are known: read now, or the last time the base was on. */
export const profilesKnown = (view: Known) => Boolean(view.base || view.profiles.length);

/** Without a choice, the game uses its only preset. */
export const isAutomatic = (view: Known, game: Game) => view.config.recommended && game.presets.length === 1;

/** The game whose profile this one uses, or null if they follow each other in circles. */
export function resolve(view: Known, game: Game): Game | null {
  const seen = new Set<string>();
  let current: Game | undefined = game;
  while (current && !seen.has(current.id)) {
    seen.add(current.id);
    const other: string | undefined = part(view.config.games[current.id], "game");
    if (!other) return current;
    current = view.games.find((g) => g.id === other);
  }
  return null;
}

/** What a game uses among Asetek's presets and custom profiles. */
export function usedPreset(view: Known, game: Game): Preset | null {
  const choice = view.config.games[game.id];
  if (part(choice, "custom")) return game.custom;
  const name = part(choice, "asetek");
  if (name) return game.presets.find((p) => p.name === name) ?? null;
  return !choice && isAutomatic(view, game) ? game.presets[0]! : null;
}

/** The games this one can follow. */
export function followable(view: Known, game: Game): Game[] {
  const current = part(view.config.games[game.id], "game");
  return view.games.filter((other) => {
    if (other.id === current) return true;
    const source = resolve(view, other);
    if (other.id === game.id || !source || source.id === game.id) return false;
    return Boolean(usedPreset(view, source)) || isStored(view.config.games[source.id]);
  });
}

export interface Alert {
  key: "p_unavailable" | "p_missing" | "p_outdated" | "p_modified" | "p_absent" | "p_choose";
  /** Differences with what is wanted. */
  detail?: string;
  /** What to import. */
  file?: string;
}

/** Why the wheelbase does not hold what this game uses, or null if it does. */
export function gameAlert(view: Known, game: Game): Alert | null {
  const source = resolve(view, game);
  if (!source) return null;
  const choice = view.config.games[source.id];
  const known = profilesKnown(view);
  if (typeof choice === "string") {
    const stored = view.profiles.some((p) => p.name.toLowerCase() === choice.toLowerCase());
    return known && !stored ? { key: "p_absent" } : null;
  }
  const custom = Boolean(part(choice, "custom"));
  const used = usedPreset(view, source);
  if (!used) {
    if (custom) return { key: "p_unavailable" };
    return source.presets.length > 1 ? { key: "p_choose" } : null;
  }
  if (used.state === "unavailable") return { key: "p_unavailable" };
  if (!known || used.state === "ready") return null;
  return {
    key: used.state === "missing" ? "p_missing" : custom ? "p_outdated" : "p_modified",
    detail: used.detail ?? undefined,
    file: used.file ?? undefined,
  };
}
