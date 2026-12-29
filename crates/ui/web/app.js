"use strict";

const { invoke } = window.__TAURI__.core;

// To add a language: a file in locales/, and a line here.
const LANGUAGES = { en: "English", fr: "Français", es: "Español" };
const locales = {};
let language = "en";

function t(key, args = {}) {
  const text = locales[language]?.[key] ?? locales.en?.[key] ?? key;
  return text.replace(/\{(\w+)\}/g, (_, name) => args[name] ?? "");
}

function applyLanguage() {
  const wanted = view?.config.language ?? navigator.language.split("-")[0];
  const next = wanted in LANGUAGES ? wanted : "en";
  if (next === language && document.documentElement.lang === next) return;
  language = next;
  document.documentElement.lang = next;
  for (const node of document.querySelectorAll("[data-t]")) node.textContent = t(node.dataset.t);
}

/** A message from the Rust side: a code and its values. */
function say(message) {
  if (!message) return "";
  if (!message.code) return t("m_other", { detail: String(message) });
  if (message.code !== "switched") return t(`m_${message.code}`, message);
  const text = t(message.changed ? "m_switched" : "m_already", message);
  return message.source === "chosen" ? text : `${text} ${t(`m_${message.source}`)}`;
}

const PAGES = { home, wheelbase, games };
const PLANNED = ["wheel", "pedals", "led", "display", "handbrake", "shifter"];
let page = "home";
let selected = null;
let view = null;
let notice = null;
let busy = false;
let stopped = false;

// Names come from the device: always text, never HTML.
function el(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children.filter((c) => c != null));
  return node;
}

async function run(action) {
  if (busy) return;
  busy = true;
  notice = null;
  render(true);
  try {
    await action();
  } catch (error) {
    failed(error);
  }
  busy = false;
  render(true);
}

function failed(error) {
  stopped = error?.code === "no_daemon";
  notice = stopped ? null : say(error);
}

async function ask(request, args = {}) {
  view = await invoke("request", { request: { request, ...args } });
  stopped = false;
}

const call = (request, args) => run(() => ask(request, args));
const start = () => run(async () => { await invoke("start_daemon"); await ask("state"); });

async function poll() {
  if (!busy && !document.hidden) {
    try {
      await ask("state");
    } catch (error) {
      if (!busy) failed(error);
    }
    if (!busy) render();
  }
  setTimeout(poll, 2000);
}

function button(label, onclick, props = {}) {
  return el("button", { className: "action", textContent: label, onclick, disabled: busy, ...props });
}

function stat(label, value, className = "") {
  return el("div", {}, el("span", { textContent: label }), el("b", { textContent: value, className }));
}

function table(headers, rows) {
  const head = el("tr", {}, ...headers.map((h) => el("th", { textContent: h, scope: "col" })));
  return el("table", {}, el("thead", {}, head), el("tbody", {}, ...rows));
}

function profileSelect(value, first, onchange, label) {
  const names = [...new Set(view.profiles.map((p) => p.name))];
  const select = el("select", { disabled: busy, onchange: () => onchange(select.value || null) });
  select.setAttribute("aria-label", label);
  select.append(new Option(first, ""));
  if (value && !names.includes(value)) select.append(new Option(`${value} (${t("absent")})`, value));
  select.append(...names.map((name) => new Option(name, name)));
  select.value = value ?? "";
  return select;
}

function languageSelect(value, onchange) {
  const select = el("select", { disabled: busy, onchange: () => onchange(select.value || null) });
  select.append(new Option(t("system"), ""));
  select.append(...Object.entries(LANGUAGES).map(([code, name]) => new Option(name, code)));
  select.value = value ?? "";
  return select;
}

function serviceStopped() {
  return [
    el("h2", { textContent: t("noDaemon") }),
    el("p", { textContent: t("noDaemonText") }),
    button(t("start"), start),
  ];
}

function offline() {
  return [el("h2", { textContent: t("offline") }), el("p", { textContent: t("offlineText") }), el("p", { textContent: say(view.error) })];
}

function home() {
  const { base, config } = view;
  const running = view.games.find((g) => g.id === view.running)?.name ?? view.running ?? t("none");
  const set = (name, value) => call("set", { option: { name, value } });
  const option = (key) =>
    el("label", { className: "option" },
      el("input", { type: "checkbox", checked: key === "autostart" ? view.autostart : config[key], disabled: busy, onchange: (e) => set(key, e.target.checked) }),
      t(key));
  const state = base && [
    el("div", { className: "row" }, el("h2", { textContent: `Asetek ${base.model}` })),
    el("div", { className: "stats" },
      stat(t("activeProfile"), view.profiles.find((p) => p.index === base.active)?.name ?? base.active, "accent"),
      stat(t("game"), running),
      base.motor_faults
        ? stat(t("faults"), `0x${base.motor_faults.toString(16)}`, "bad")
        : stat(t("state"), t(base.operational ? "ready" : "notReady"), base.operational ? "ok" : "bad"),
      stat(t("forces"), t(base.forces_enabled ? "on" : "off")),
      stat(t("highTorque"), t(base.high_torque ? "on" : "off")),
      base.max_torque_nm && stat(t("torque"), `${base.max_torque_nm} Nm`)),
  ];
  return [
    ...(state ?? offline()),
    el("h3", { textContent: t("automation") }),
    option("automatic"),
    option("recommended"),
    el("label", { className: "option" }, t("afterGame"),
      profileSelect(config.default_profile, t("keep"), (name) => set("default_profile", name), t("afterGame"))),
    el("h3", { textContent: t("service") }),
    option("autostart"),
    el("h3", { textContent: t("interface") }),
    el("label", { className: "option" }, t("language"), languageSelect(config.language, (code) => set("language", code))),
  ];
}

function format(name, value) {
  const nm = view.base.max_torque_nm;
  if (name === "main_gain") return nm ? `${value} %  (${((value * nm) / 100).toLocaleString(language, { maximumFractionDigits: 1 })} Nm)` : `${value} %`;
  if (name === "max_angle") return `${value}°`;
  return name.endsWith("_gain") ? `${value} %` : String(value);
}

function wheelbase() {
  if (!view.base) return offline();
  const { active } = view.base;
  const current = view.profiles.find((p) => p.index === (selected ?? active)) ?? view.profiles[0];
  const list = view.profiles.map((p) => {
    const item = el("button", { onclick: () => { selected = p.index; render(true); } },
      p.name, p.index === active ? el("span", { className: "accent", textContent: t("active") }) : null);
    item.setAttribute("aria-pressed", p === current);
    return item;
  });
  const refresh = button(t("refresh"), () => call("refresh"), { className: "action quiet" });
  const header = el("div", { className: "row" }, el("h2", { textContent: t("wheelbase") }), refresh);
  if (!current) return [header];
  const order = ["main_gain", "max_angle", "ioni_damping", "ioni_friction", "ioni_inertia", "endstop_offset", "bumpstop_setting"];
  const rank = ([name]) => (order.indexOf(name) + 1 || order.length + 1);
  const rows = [...current.settings].sort((a, b) => rank(a) - rank(b)).map(([name, value]) =>
    el("tr", {}, el("td", { textContent: t(name) }), el("td", { className: "num", textContent: format(name, value) })));
  const settings = table([t("setting"), t("value")], rows);
  settings.querySelector("th:last-child").className = "num";
  return [
    header,
    el("div", { className: "split" },
      el("div", { className: "list" }, ...list),
      el("div", {},
        el("div", { className: "row" }, el("h2", { textContent: current.name }),
          button(t(current.index === active ? "active" : "activate"),
            () => call("activate", { slot: current.index, name: current.name }),
            { disabled: busy || current.index === active })),
        el("p", { textContent: t("readOnly") }),
        settings)),
  ];
}

function games() {
  if (!view.games.length) return offline();
  const rows = view.games.map((g) => {
    const choice = view.config.games[g.id];
    const automatic = view.config.recommended && g.presets.length === 1;
    const presets = g.presets.length === 0
      ? [el("span", { textContent: t("p_none") })]
      : g.presets.length > 1
        ? [el("span", { textContent: t("p_choose") }), el("small", { textContent: g.presets.map((p) => p.name).join(", ") })]
        : g.presets.map((p) => el("div", {},
            el("span", { className: p.state === "ready" ? "ok" : p.state === "missing" ? "accent" : "", textContent: t(`p_${p.state}`) }),
            el("small", { textContent: p.detail ?? p.slot ?? "" })));
    return el("tr", {},
      el("td", {}, g.name, g.id === view.running ? el("small", { className: "accent", textContent: t("playing") }) : null),
      el("td", {}, profileSelect(choice, t(automatic ? "auto" : "autoNone"),
        (profile) => call("assign", { game: g.id, profile }), `${t("profile")}: ${g.name}`)),
      el("td", {}, ...presets));
  });
  return [
    el("h2", { textContent: t("games") }),
    el("p", { textContent: `${t("gamesText")} ${t(`s_${view.presets}`)}` }),
    table([t("gameColumn"), t("profile"), t("recommendation")], rows),
  ];
}

const connected = (kind) => view?.devices.find((d) => d.kind === kind);

function planned() {
  const device = connected(page);
  return [
    el("h2", { textContent: device ? `${t(page)}: Asetek ${device.name}` : t(page) }),
    device && el("p", { className: "ok", textContent: t("detected") }),
    el("p", { textContent: t("soonText") }),
  ].filter(Boolean);
}

let last = "";
function render(force = false) {
  // The view arrives every two seconds: do not disturb the page for nothing.
  const now = JSON.stringify([view, stopped, notice]);
  if (!force && (now === last || document.activeElement?.tagName === "SELECT")) return;
  last = now;
  applyLanguage();

  const nav = document.getElementById("nav");
  const focused = nav.contains(document.activeElement);
  nav.replaceChildren(...[...Object.keys(PAGES), ...PLANNED].map((id) => {
    const item = el("button", { onclick: () => { page = id; notice = null; render(true); } }, t(id),
      PLANNED.includes(id) ? el("small", { textContent: connected(id)?.name ?? t("soon") }) : null);
    if (id === page) item.setAttribute("aria-current", "page");
    return item;
  }));
  if (focused) nav.querySelector("[aria-current]")?.focus();

  const base = view?.base;
  document.getElementById("connection").textContent =
    stopped ? t("noDaemon") : !view ? t("searching") : base ? `${base.model} ${t("connected")}` : t("offline");
  const message = document.getElementById("message");
  message.textContent = notice ?? say(view?.message);
  message.hidden = !message.textContent;
  document.getElementById("page").replaceChildren(
    ...(stopped ? serviceStopped() : view ? (PAGES[page] ?? planned)() : [el("h2", { textContent: t("searching") })]));
}

async function main() {
  await Promise.all(Object.keys(LANGUAGES).map(async (code) => {
    locales[code] = await (await fetch(`locales/${code}.json`)).json();
  }));
  render(true);
  await start();
  poll();
}
main();
