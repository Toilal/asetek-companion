import { ref } from "vue";
import en from "../locales/en.json";
import es from "../locales/es.json";
import fr from "../locales/fr.json";
import type { Failure, Switched } from "./types.ts";

export type Key = keyof typeof en;

// To add a language: a file in locales/, a line in each of these, and one in vuetify.ts.
const locales = { en, fr, es };
export const LANGUAGES: Record<Language, string> = { en: "English", fr: "Français", es: "Español" };
export type Language = keyof typeof locales;

export const language = ref<Language>("en");

/** Without a choice, the language of the system. */
export function setLanguage(chosen: string | undefined) {
  const wanted = chosen ?? navigator.language.split("-")[0]!;
  language.value = wanted in locales ? (wanted as Language) : "en";
  document.documentElement.lang = language.value;
}

export function t(key: Key, args: object = {}): string {
  const values = args as Record<string, unknown>;
  return locales[language.value][key].replace(/\{(\w+)\}/g, (_, name) => String(values[name] ?? ""));
}

/** The name of a setting of a profile. */
export const settingName = (name: string) => (name in en ? t(name as Key) : name);

export function say(message: Switched | Failure | null): string {
  if (!message) return "";
  if (message.code !== "switched") return t(`m_${message.code}`, message);
  const text = t(message.changed ? "m_switched" : "m_already", message);
  return message.source === "chosen" ? text : `${text} ${t(`m_${message.source}`)}`;
}

export function formatSetting(name: string, value: number, maxTorque?: number | null): string {
  if (name === "main_gain" && maxTorque) {
    const torque = (value * maxTorque) / 100;
    return `${value} %  (${torque.toLocaleString(language.value, { maximumFractionDigits: 1 })} Nm)`;
  }
  if (name === "max_angle") return `${value}°`;
  return name.endsWith("_gain") ? `${value} %` : String(value);
}

/** From "main_gain 50/100, ...": what the wheelbase holds, and what is wanted. */
export function differences(detail: string, maxTorque?: number | null): string {
  const lines = detail.matchAll(/(\w+) (-?\d*)\/(-?\d+)/g);
  return Array.from(lines, ([, name, current, wanted]) =>
    t("difference", {
      name: settingName(name!),
      current: current ? formatSetting(name!, Number(current), maxTorque) : "–",
      wanted: formatSetting(name!, Number(wanted), maxTorque),
    }),
  ).join("\n");
}
