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

/** Whether the profiles are known: read now, or the last time the base was on. */
const profilesKnown = () => Boolean(view.base || view.profiles.length);

function profileSelect(value, first, onchange, label) {
  const names = [...new Set(view.profiles.map((p) => p.name))];
  const known = profilesKnown();
  const select = el("select", { disabled: busy || !known, onchange: () => onchange(select.value || null) });
  select.setAttribute("aria-label", label);
  select.append(new Option(first, ""));
  if (value && !names.includes(value)) select.append(new Option(known ? `${value} (${t("absent")})` : value, value));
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
    el("h3", { textContent: `${t("service")} ${view.version}` }),
    option("autostart"),
    el("h3", { textContent: t("interface") }),
    el("label", { className: "option" }, t("language"), languageSelect(config.language, (code) => set("language", code))),
  ];
}

function format(name, value) {
  const nm = view.base?.max_torque_nm;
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

const MODELS = { Invicta: "Invicta", Forte: "Forte", LaPrima: "La Prima", TonyKanaan: "Tony Kanaan" };

function modelSelect() {
  const select = el("select", { disabled: busy, onchange: () => call("set", { option: { name: "model", value: select.value || null } }) });
  select.append(new Option(t("choose"), ""), ...Object.entries(MODELS).map(([key, name]) => new Option(name, key)));
  select.value = view.config.model ?? "";
  return el("label", { className: "option" }, t("model"), select);
}

// Values of the menu: "" for the default, "game", "custom", "asetek:<preset>", "stored".
function choiceSelect(g, choice) {
  const automatic = view.config.recommended && g.presets.length === 1;
  const select = el("select", { disabled: busy || !view.model });
  select.setAttribute("aria-label", `${t("profile")}: ${g.name}`);
  select.append(new Option(automatic ? "Asetek" : t("autoNone"), ""));
  if (!automatic) {
    select.append(...g.presets.map((p) => new Option(g.presets.length > 1 ? `Asetek: ${p.name}` : "Asetek", `asetek:${p.name}`)));
  }
  select.append(new Option(t("otherGame"), "game"), new Option(t("custom"), "custom"));
  if (typeof choice === "string") select.append(new Option(choice, "stored"));
  select.value = picking === g.id || choice?.game ? "game" : typeof choice === "string" ? "stored" : choice?.custom ? "custom" : choice?.asetek && !automatic ? `asetek:${choice.asetek}` : "";
  select.onchange = () => {
    const { value } = select;
    picking = value === "game" ? g.id : null;
    if (picking) return render(true);
    if (value === "custom") return customize(g);
    if (value !== "stored") call("assign", { game: g.id, choice: value ? { asetek: value.slice("asetek:".length) } : null });
  };
  return select;
}

// The game for which another one is being chosen.
let picking = null;

/** The game whose profile this one uses, or null if they follow each other in circles. */
function resolve(g) {
  for (const seen = new Set(); g && !seen.has(g.id);) {
    seen.add(g.id);
    const other = view.config.games[g.id]?.game;
    if (!other) return g;
    g = view.games.find((o) => o.id === other);
  }
  return null;
}

/** What a game uses among Asetek's presets and custom profiles, or null. */
function usedPreset(g) {
  const choice = view.config.games[g.id];
  if (choice?.custom) return g.custom;
  if (choice?.asetek) return g.presets.find((p) => p.name === choice.asetek);
  return !choice && view.config.recommended && g.presets.length === 1 ? g.presets[0] : null;
}

function otherGameSelect(g, choice) {
  const select = el("select", { disabled: busy || !view.model });
  select.setAttribute("aria-label", `${t("otherGame")}: ${g.name}`);
  const others = view.games.filter((other) => {
    if (other.id === choice?.game) return true;
    const source = resolve(other);
    return other.id !== g.id && source && source.id !== g.id && (usedPreset(source) || typeof view.config.games[source.id] === "string");
  });
  if (!choice?.game) select.append(new Option(t("choose"), ""));
  select.append(...others.map((other) => new Option(other.name, other.id)));
  select.value = choice?.game ?? "";
  select.onchange = () => {
    if (!select.value) return;
    picking = null;
    call("assign", { game: g.id, choice: { game: select.value } });
  };
  return select;
}

/** An asterisk that explains itself when pointed at. */
function marker(text, detail = "") {
  const node = el("span", { className: "marker", textContent: "*", tabIndex: 0 });
  node.dataset.tip = detail ? `${text}\n${detail}` : text;
  node.setAttribute("role", "img");
  node.setAttribute("aria-label", node.dataset.tip);
  return node;
}

/** From "main_gain 50/100, ...": what the wheelbase holds, and what is wanted. */
function differences(detail) {
  return detail.replace(/(\w+) (-?\d*)\/(-?\d+)(, )?/g, (_, name, current, wanted) =>
    `${t("difference", { name: t(name), current: format(name, current), wanted: format(name, wanted) })}\n`).trim();
}

/** An alert if the wheelbase does not hold this profile as it is here. */
function syncAlert(p, custom) {
  if (p.state === "unavailable") return marker(t("p_unavailable"));
  if (!profilesKnown() || p.state === "ready") return null;
  const text = p.state === "missing" ? "p_missing" : custom ? "p_outdated" : "p_modified";
  return marker(t(text), p.detail ? differences(p.detail) : p.file ?? "");
}

function gameAlert(g) {
  const source = resolve(g);
  if (!source) return null;
  const choice = view.config.games[source.id];
  if (typeof choice === "string") {
    const stored = view.profiles.some((p) => p.name.toLowerCase() === choice.toLowerCase());
    return profilesKnown() && !stored ? marker(t("p_absent")) : null;
  }
  const used = usedPreset(source);
  if (used) return syncAlert(used, Boolean(choice?.custom));
  if (choice?.custom) return marker(t("p_unavailable"));
  return source.presets.length > 1 ? marker(t("p_choose")) : null;
}

function games() {
  const game = editing && view.games.find((g) => g.id === editing.game);
  if (game) return editor(game);
  const known = profilesKnown();
  const rows = view.games.map((g) => {
    const choice = view.config.games[g.id];
    return el("tr", {},
      el("td", {}, g.name, g.id === view.running ? el("small", { className: "accent", textContent: t("playing") }) : null),
      el("td", {}, el("div", { className: "choice" }, choiceSelect(g, choice),
        choice?.game || picking === g.id ? otherGameSelect(g, choice) : null,
        choice?.custom ? button(t("edit"), () => edit(g), { className: "action quiet" }) : null,
        gameAlert(g))));
  });
  return [
    el("h2", { textContent: t("games") }),
    view.base ? null : el("p", { className: "note", textContent: `${t("offline")}. ${t(known ? "gamesLast" : view.model ? "gamesModel" : "gamesNever")}` }),
    known ? null : modelSelect(),
    el("p", { textContent: `${t("gamesText")} ${t(`s_${view.presets}`)}` }),
    table([t("gameColumn"), t("profile")], rows),
  ].filter(Boolean);
}

// The custom profile being edited: { game, from, values }. Nothing is saved before "Save".
let editing = null;

function edit(g) {
  editing = { game: g.id, from: null, values: g.custom ? editable(g.custom) : null };
  render(true);
}

/** Chooses the custom profile, which starts as a copy of Asetek's, and opens it. */
async function customize(g) {
  const chosen = view.config.games[g.id]?.asetek;
  const model = g.presets.length === 1 ? g.presets[0] : g.presets.find((p) => p.name === chosen);
  if (g.custom || model?.file) {
    await call("assign", { game: g.id, choice: { custom: true } });
    if (notice || stopped) return;
  }
  edit(view.games.find((other) => other.id === g.id));
}

function editable(preset) {
  const values = Object.fromEntries(preset.settings);
  return Object.fromEntries(view.limits.filter(([name]) => name in values).map(([name]) => [name, values[name]]));
}

function templateSelect(g) {
  const templates = [];
  const group = (label, items) => {
    if (!items.length) return null;
    const node = el("optgroup", { label });
    node.append(...items.map(([name, from, preset]) => new Option(name, templates.push([from, preset]) - 1)));
    return node;
  };
  const asetek = (game) => game.presets.filter((p) => p.file).map((p) => [game.presets.length > 1 ? p.name : game.name, { asetek: p.name }, p]);
  const others = view.games.filter((other) => other.id !== g.id);
  const select = el("select", { disabled: busy });
  select.append(...[
    new Option(t("choose"), ""),
    group(t("fromAsetek"), asetek(g)),
    group(t("fromOther"), others.flatMap(asetek)),
    group(t("fromCustom"), others.filter((other) => other.custom).map((other) => [other.name, { custom: other.id }, other.custom])),
  ].filter(Boolean));
  const current = JSON.stringify(editing.from);
  select.value = String(templates.findIndex(([from]) => JSON.stringify(from) === current));
  if (select.selectedIndex < 0) select.value = "";
  select.onchange = () => {
    if (!select.value) return;
    const [from, preset] = templates[select.value];
    editing = { ...editing, from, values: editable(preset) };
    render(true);
  };
  return el("label", { className: "option" }, t("copyFrom"), select);
}

function field([name, min, max]) {
  const value = editing.values[name];
  const shown = el("output", { textContent: format(name, value) });
  const input = el("input", { type: "range", min, max, value, disabled: busy, step: name === "max_angle" ? 10 : 1 });
  input.oninput = () => {
    editing.values[name] = Number(input.value);
    shown.textContent = format(name, editing.values[name]);
  };
  return el("label", { className: "field" }, el("span", { textContent: t(name) }), input, shown);
}

function editor(g) {
  const close = () => { editing = null; notice = null; render(true); };
  const save = async () => {
    const { from, values } = editing;
    await call("customize", { game: g.id, from, settings: values });
    if (notice || stopped) return;
    editing.from = null;
    render(true);
  };
  const saved = g.custom && view.config.games[g.id]?.custom;
  return [
    el("div", { className: "row" }, el("h2", { textContent: `${g.name}: ${t("custom")}` }), button(t("back"), close, { className: "action quiet" })),
    el("p", { textContent: t(editing.values ? "customText" : "customEmpty") }),
    templateSelect(g),
    ...(editing.values ? [
      el("div", { className: "fields" }, ...view.limits.filter(([name]) => name in editing.values).map(field)),
      button(t("save"), save),
    ] : []),
    ...(saved && g.custom.state !== "ready" ? [
      el("p", { className: "import", textContent: t("importText", { name: g.custom.name }) }),
      el("p", { className: "path", textContent: g.custom.file }),
    ] : []),
  ].filter(Boolean);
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
  if (!force && (now === last || ["SELECT", "INPUT"].includes(document.activeElement?.tagName))) return;
  last = now;
  applyLanguage();

  const nav = document.getElementById("nav");
  const focused = nav.contains(document.activeElement);
  nav.replaceChildren(...[...Object.keys(PAGES), ...PLANNED].map((id) => {
    const item = el("button", { onclick: () => { page = id; editing = picking = null; notice = null; render(true); } }, t(id),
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
