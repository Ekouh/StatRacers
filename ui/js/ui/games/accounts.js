// "Linked Accounts": the page of an account, opened by its sign under the StatRacers name. It says whose account it is and which
// driver it is used for, and has the key, the steps and everything that can be done with it. Every service can be switched on and
// off, and needs a key the person enters themselves.
import { ask } from "../../core/bridge.js";
import { gameOf } from "../../core/games.js";
import { button, Segmented, Switch, Twice } from "../controls.js";
import { el, icon, write } from "../dom.js";
import { linkedFirst } from "./adding.js";
import { LINKS, ReviewPage } from "./importing.js";
import { logo, ORDER } from "./logos.js";
import { heading, redraw, row, Sheet, textBox } from "./parts.js";
import { LINKED } from "./refreshing.js";
import { certain, choose, list, owner, settle, short, told, usable } from "./whose.js";

const COMPATIBLE = "compatible";
const linked = (s) => LINKED.includes(s.state);
/** Whether there is an account to speak of; one with a refused key is still the person's account. */
const known = (s) => linked(s) || s.state === "key-needed";

/** The state in words, with the account it is about. */
const standing = (s) => (s.state === "connected" ? `Connected${s.account && ` as ${s.account}`}` : [LINKS[s.state === "disabled" && !s.hasKey ? "not-connected" : s.state], known(s) && s.account].filter(Boolean).join(" · "));

// ---- what can be done with an account

/** Something went wrong before there was an answer, for example because the disk is full. */
const failed = (actions) => (e) => { actions.say({ text: e.message, bad: true }); return null; };

async function check(actions, id, name) {
  const { linked: accounts } = actions, r = await accounts.send(id, "service-refresh", { id }).catch(failed(actions));
  if (!r) return;
  const { trouble } = r, now = id === "ai" ? r.ai : accounts.service(id);
  if (!trouble) actions.say({ text: `${name}: the key works${now.account ? `, connected as ${now.account}` : ""}.`, good: true });
  else actions.say({ text: `${name}: ${trouble.text}`, bad: true, ...(trouble.kind === "key" && { action: { label: "Enter a new key", run: () => actions.accounts(null, id) } }) });
}

async function signOut(actions, id, name) {
  if (await actions.linked.send(id, "service-disconnect", { id }).catch(failed(actions))) actions.say({ text: `Signed out of ${name}. The key was deleted from this PC. Values you imported stay.`, good: true });
}

async function refresh(store, actions, ids) {
  const services = await usable(store, actions, ids);
  if (!services.length) return;
  const r = await actions.linked.refresh(services.map((s) => s.id)).catch(failed(actions));
  if (!r) return;
  if (r.empty) return actions.say({ text: `None of your games can be looked up at ${list(services.map(short))}. Import all racing games looks for new ones.` });
  actions.say({ text: `${r.text}${r.began ? " Your games now set the driver statistics on the card." : ""}`, good: r.changed, undo: r.changed });
}

/** Looks for every racing game these accounts have, and brings new games and new values to the driver on screen. Can be done as often as one likes. */
export async function importAll(store, actions, ids) {
  const { linked: accounts } = actions;
  if (accounts.run) return actions.say({ text: "One moment. The accounts are being asked already.", brief: true });
  const services = await usable(store, actions, ids ?? accounts.linked.map((s) => s.id));
  if (!services.length) return;
  const r = await accounts.importAll(services.map((s) => s.id)).catch(failed(actions));
  if (r) actions.say({ text: `${r.text}${r.began ? " Your games now set the driver statistics on the card." : ""}`, good: r.changed, undo: r.changed });
}

/** The values a run did not decide by itself, in the same review as every import. `up`: where the review was opened from. */
async function compare(store, actions, look, up) {
  const { linked: accounts } = actions, r = await ask("review", { racer: store.racer, game: look.key, haul: look.haul }).catch(failed(actions));
  if (!r || !gameOf(store.racer, look.key)) return;
  if (!r.rows.some((x) => !["same", "older"].includes(x.state))) { accounts.settled(look); return actions.say({ text: "There is nothing left to decide here.", brief: true }); }
  actions.openPage(new ReviewPage(store, actions, look.key, { ...look.haul, notes: [...look.haul.notes, ...r.notes] }, r.rows, { up, taken: () => accounts.settled(look) }));
}

/** The run that is going on, or what came of the last one. `up`: the page it stands on, or null for the Driver panel. */
export function progress(store, actions, up = null) {
  const { linked: accounts } = actions, title = el("b"), at = el("span"), fill = el("i"), bar = el("div.bar-of", { role: "progressbar", "aria-label": "How far it is", "aria-valuemin": 0 }, fill), cancel = button("Cancel", { kind: "small-text", onclick: () => { if (accounts.stop()) actions.say({ text: "Stopped. Nothing was changed.", brief: true }); } });
  const going = el("div.run", {}, el("i.wheel"), el("span.words", {}, title, at), cancel, bar), root = el("div.outcome");
  let shown;
  const draw = () => {
    const { run, last } = accounts;
    root.hidden = !run && !last;
    if (run) {
      const what = run.all ? `Importing${run.from && ` from ${run.from}`}` : "Refreshing data";
      write(title, run.of ? `${what}, ${Math.min(run.at + 1, run.of)} of ${run.of}` : what); write(at, run.text);
      cancel.disabled = run.sure;
      bar.setAttribute("aria-valuemax", run.of); bar.setAttribute("aria-valuenow", run.at);
      fill.style.setProperty("--done", run.of ? run.at / run.of : 0);
      if (shown !== going) root.replaceChildren(shown = going);
    } else if (last) {
      const now = JSON.stringify([last.text, last.looks.map((l) => l.key), last.added, last.skipped, last.failed, last.missing]);
      if (now === shown) return;
      shown = now;
      const name = (l) => store.registry.title(gameOf(store.racer, l.key)), line = (what, text) => el("p.help", {}, el("b", {}, `${what}: `), text);
      redraw(root, () => root.replaceChildren(el(`div.came${last.failed.length ? ".short" : ""}`, {}, icon(last.failed.length ? "warning" : "check"), el("span", {}, last.text), button("", { kind: "icon small", icon: "close", name: "Put this summary away", onclick: () => accounts.close() })),
        last.added.length ? line("Added", last.added.join(", ")) : "",
        ...last.looks.map((l) => row(name(l), l.full ? `No room for ${l.count} more` : `${l.count} ${l.count === 1 ? "value" : "values"} from ${l.haul.source.name} to compare`, () => compare(store, actions, l, up), { "data-look": l.key })),
        ...last.failed.map((f) => el("p.help", {}, el("b", {}, `${f.name}: `), f.text, el("small", {}, f.titles.join(", ")), f.kind === "key" && button("Enter a new key", { kind: "small-text", "aria-label": `Enter a new key: ${f.name}`, onclick: () => actions.accounts(up, f.id) }))),
        last.missing.length ? line(last.all ? "No data, so not added" : "Not found", last.missing.join(", ")) : "", ...last.skipped.map((s) => line(s.why, s.text))));
    } else shown = null;
  };
  return { root, draw };
}

// ---- the page

export class AccountsPage extends Sheet {
  /**
   * `at` is the account the page is about, or "ai". One that was never linked is switched on then, and its key can be pasted at once.
   * `change`: another Steam account is to be named. `key`: the game the person comes from. `first`: they were about to add their first game.
   */
  constructor(store, actions, up = null, at = null, { key = null, first = false, change = false } = {}) {
    super("Linked Accounts", actions, up);
    Object.assign(this, { store, at, key, first, accounts: actions.linked, changing: change ? at : null, steam: change ? "" : null });
    this.chosen = ORDER.includes(at) ? at : this.accounts.linked[0]?.id ?? ORDER[0];
    this.run = progress(store, actions, () => actions.accounts(up, at));
    this.sheet.append(el("p.help", {}, "One moment…"));
    let seen = this.accounts.run;
    const stop = this.accounts.watch(() => {
      if (this.closed) return stop?.();
      this.run.draw(); this.#draw();
      // a run stands at the top, so that is what is looked at when one begins
      if (this.accounts.run && this.accounts.run !== seen) this.sheet.scrollTop = 0;
      seen = this.accounts.run;
    });
    this.accounts.load().then(() => this.#begin()).catch(failed(actions));
  }

  async #begin() {
    const { at } = this, s = at === "ai" ? this.accounts.now.ai : at && this.accounts.service(at);
    if (!s || this.closed) return;
    if (s.state === "disabled" && !s.hasKey && at !== "ai") await this.accounts.send(at, "service-switch", { id: at, on: true });
    this.at = null;
    const card = this.sheet.querySelector(`[data-id="${at}"]`);
    if (this.closed || !card) return;
    card.scrollIntoView({ block: "start" });
    // where nothing is to be typed, Enter must not switch the account off by accident
    (card.querySelector(s.state === "key-needed" ? "input[type=password]" : "input") ?? (at === "ai" ? card.querySelector("button") : null))?.focus({ preventScroll: true });
  }

  /** One request about one service. The boxes that were used are emptied, whatever came of it: a key is nowhere kept but at Windows. */
  async #send(id, call, body, done, used = false) {
    if (this.accounts.busy.has(id)) return;
    if (used) for (const b of this.sheet.querySelectorAll(`[data-id="${id}"] input[type=password]`)) b.value = "";
    const r = await this.accounts.send(id, call, body).catch(failed(this.actions));
    if (!r) return;
    if (used) { this.changing = null; this.choice = null; this.steam = null; this.#draw(id); }
    const text = done?.(r);
    if (text) this.actions.say({ text, good: true });
  }

  #draw(used = null) {
    const { now, busy } = this.accounts;
    if (!now) return;
    const as = JSON.stringify([now.services, now.profiles, now.ai, now.drivers, [...busy], this.changing, this.steam, this.chosen, this.store.profile.name, !!this.accounts.run]);
    if (as === this.shown && !used) return;
    this.shown = as;
    const { services, closed, drivers, ai } = now, top = this.sheet.scrollTop, boxes = () => [...this.sheet.querySelectorAll("[data-link] input")], card = (b) => b.closest("[data-link]").dataset.id, id = (b) => `${card(b)}/${b.getAttribute("aria-label")}`;
    // what is half typed for one service stays while another one answers
    const half = new Map(boxes().filter((b) => b.value && card(b) !== used).map((b) => [id(b), b.value]));
    redraw(this.sheet, () => this.sheet.replaceChildren(...[
      this.run.root, this.#service(services.find((s) => s.id === this.chosen)),
      heading("Other accounts"), el("div.ways", {}, ORDER.filter((x) => x !== this.chosen).map((x) => this.#other(services.find((s) => s.id === x)))),
      this.accounts.mine.length > 1 && button("Refresh data from all accounts", { kind: "wide", icon: "reset", disabled: !!this.accounts.run, onclick: () => refresh(this.store, this.actions, this.accounts.mine.map((s) => s.id)) }),
      el("p.help", {}, "All of this is optional. Everything works without it, and nothing is sent anywhere while it is switched off. StatRacers never asks for a password. Windows keeps your keys, locked with your Windows sign-in; they are never in your profiles. Use only a key of your own: a friend enters theirs in StatRacers on their own PC."),
      ...(drivers.length ? [heading("Names you drive under", "Kept on this PC, never in a profile"), el("div.places", {}, drivers.map((d) => this.#driver(d)))] : []),
      heading("Cannot be connected"), el("div.known", {}, closed.map((c) => el("p.help", {}, el("b", {}, c.name), ` ${c.why}`))),
      heading("AI", "Not a game account"), this.#ai(ai)].filter(Boolean)));
    for (const b of boxes()) b.value = half.get(id(b)) ?? b.value;
    this.sheet.scrollTop = top;
  }

  #card(id, name, state, said, turn, body) {
    const on = state !== "disabled", s = new Switch(name, turn, this.accounts.busy.has(id) ? "Asking…" : said);
    s.set(on);
    return el(`div.link.${state}`, { "data-link": name, "data-id": id, "aria-busy": this.accounts.busy.has(id) }, s.root, on && el("div.link-body", {}, body));
  }

  #key(label, max = 400) {
    const t = textBox(label, max, { hint: label, say: this.actions.say });
    if (max > 200) t.box.type = "password";
    return t.box;
  }

  #driver(d) {
    return el("div.place.name", { "data-reader": d.id }, el("span.words", {}, el("b", {}, d.names.join(", ")), el("small", {}, d.of)),
      new Twice(`Forget ${d.names.join(", ")}`, () => this.#send(d.id, "forget-driver", { id: d.id }, () => "Forgotten. The next import of such files asks who you are."), { again: "Click again to forget" }).root);
  }

  /** The others, each a row that leads to it. */
  #other(s) {
    const e = row(short(s), [standing(s), known(s) && (owner(this.store, s) ? `used for ${owner(this.store, s)}` : "no driver chosen yet")].filter(Boolean).join(", "), () => this.actions.accounts(this.up, s.id, { key: this.key, first: this.first }), { "data-other": s.id });
    e.prepend(logo(s.id));
    e.classList.toggle("off", !known(s));
    return e;
  }

  /** Whose the account is in StatRacers. With one driver there is nothing to choose. */
  #used(s) {
    const who = owner(this.store, s), more = this.accounts.now.profiles.length > 1 || !who;
    return el(`div.used${s.use.state === "here" ? "" : ".away"}`, {}, el("span.words", {}, el("small", {}, "Used for"), el("b", {}, who || "Nobody yet")),
      more && button(who ? "Change" : "Choose the driver", { kind: "small-text", name: `${who ? "Change" : "Choose"} the driver for ${short(s)}`, onclick: async () => { const to = await choose(this.store, this.actions, [s]); if (to) told(this.actions, [s], { ...to, name: to.here ? owner(this.store, this.accounts.service(s.id)) : to.name, file: !to.here && to.file }); } }));
  }

  /** The account is linked now. Whose it is comes first, then what to do with it. */
  async #linked(s) {
    if (s.doubt && !(await certain(this.store, this.actions, s))) return;
    s = await settle(this.store, this.actions, s.id);
    if (!s || this.closed) return;
    if (this.first && s.use.state === "here") return linkedFirst(this.store, this.actions, s);
    const text = `${short(s)} is connected${s.account && ` as ${s.account}`}.`;
    if (s.use.state === "other") return told(this.actions, [s], s.use, `${text} `);
    this.actions.say({ text, good: true, action: { label: "Import games", run: () => importAll(this.store, this.actions, [s.id]) } });
  }

  /** Which Steam account is meant. Those signed in on this PC are there to choose; whoever types a name can hit a stranger. */
  #whose(s) {
    const here = s.here ?? [], mine = known(s) && s.number && !here.some((h) => h.id === s.number), box = this.#key(s.extra, 100);
    if (!here.length && !mine) return { parts: [box], value: () => box.value };
    const now = this.steam ?? (s.number && !s.doubt ? s.number : here[0]?.id ?? s.number);
    const one = (id, name, note) => { const e = row(name, note, () => { this.steam = id; this.#draw(); }, { end: id === now && "check", role: "radio", "aria-checked": id === now }); e.classList.toggle("on", id === now); return e; };
    return { parts: [el("p.help", {}, "Which Steam account is yours?"), el("div.ways", { role: "radiogroup", "aria-label": "Steam account" }, here.map((h) => one(h.id, h.name || h.id, "Signed in to Steam on this PC")), mine && one(s.number, s.account, "Linked now"), one("", "Another account", "By the address or number of its profile")), now === "" && box],
      value: () => now || box.value.trim() || null };
  }

  #service(s) {
    const { store, actions, accounts } = this, idle = (go) => () => { if (!accounts.busy.has(s.id)) go(); }, small = (label, title, go, more) => button(label, { kind: "small-text", name: `${label}: ${s.name}`, title, onclick: idle(go), ...more });
    const there = linked(s), stays = s.extra && there, key = this.#key(stays ? "New key (the one that is there stays)" : "Paste your key here"), whose = s.extra && this.#whose(s);
    const connect = () => whose?.value() === null ? actions.say({ text: "Enter the address or number of the Steam profile.", bad: true, brief: true }) : this.#send(s.id, "service-connect", { id: s.id, key: key.value, extra: whose ? whose.value() : "" }, (r) => { const now = r.services.find((x) => x.id === s.id); if (linked(now)) this.#linked(now); }, true);
    key.addEventListener("keydown", (e) => { if (e.key === "Enter") connect(); });
    const enter = [el("p.help", {}, s.why), el("ol", {}, s.steps.map((t) => el("li", {}, t))),
      button("Open the page in my browser", { icon: "link", title: s.page, onclick: () => ask("service-page", { id: s.id }) }), ...(whose ? whose.parts : []), key, button(stays ? "Use this account" : "Connect", { kind: "primary", onclick: connect })].filter(Boolean);
    const other = this.changing === s.id, out = new Twice(`Sign out of ${s.name}`, idle(() => signOut(actions, s.id, s.name)), { kind: "small-text", pic: "close", label: "Sign out", again: "Click again" }).root;
    const card = this.#card(s.id, s.name, s.state, standing(s), (yes) => this.#send(s.id, "service-switch", { id: s.id, on: yes }), [el("p.help", {}, s.about),
      s.trouble && el("p.trouble", {}, icon("warning"), s.trouble),
      there && s.doubt && el("div.used.away.doubt", {}, el("span.words", {}, el("small", {}, "Not certain yet"), el("b", {}, `Is “${s.account}” your account?`)), button("Check", { kind: "small-text", name: "Check whose Steam account this is", onclick: idle(() => this.#linked(s)) })),
      known(s) && this.#used(s),
      there && !other && button("Import all racing games", { kind: "primary import-all", icon: "layers", disabled: !!accounts.run, onclick: idle(() => importAll(store, actions, [s.id])) }),
      there && !other && el("p.help", {}, s.games === 1 ? `Looks up what ${short(s)} knows about iRacing. Do it again at any time to get what is new.` : `Looks for all your racing games there, out of ${s.games} that StatRacers knows ${short(s)} for, and brings those with values. Do it again at any time: nothing comes in twice.`),
      known(s) && el("div.buttons", {}, there && small("Refresh data", "Asks only about the games you have already", () => refresh(store, actions, [s.id]), { disabled: !!accounts.run }), small("Refresh connection", "Checks the key and the account again", () => check(actions, s.id, s.name)),
        there && small(other ? "Keep it as it is" : s.extra ? "Change account or key" : "Use another key", null, () => { this.changing = other ? null : s.id; this.steam = null; this.#draw(); }), out),
      known(s) && el("p.help", {}, "Signing out deletes the key from this PC. Your games and their values stay."),
      ...(there && !other ? [] : enter)]);
    card.querySelector(".switch").prepend(logo(s.id));
    card.classList.toggle("off", !known(s));
    return card;
  }

  /** Reading pictures with AI: Claude, or any program that understands the same requests as many others do. */
  #ai(ai) {
    const there = linked(ai);
    let { provider, model } = this.choice ?? ai;
    const key = this.#key(ai.hasKey ? "New key (the one that is there stays)" : "Paste your key here"), address = this.#key("Address, for example http://localhost:11434/v1", 200), named = this.#key("Name of the model", 100), box = el("div.link-body");
    if (ai.provider === COMPATIBLE) { address.value = ai.address; named.value = ai.model; }
    const connect = () => this.#send("ai", "ai-connect", { provider, model: provider === COMPATIBLE ? named.value : model, address: provider === COMPATIBLE ? address.value : "", key: key.value }, () => "Reading with AI is connected.", true);
    key.addEventListener("keydown", (e) => { if (e.key === "Enter") connect(); });
    const kinds = new Segmented("AI service", [{ value: "claude", label: "Claude" }, { value: COMPATIBLE, label: "Another service" }], (v) => { provider = v; this.choice = { provider, model }; show(); });
    const page = (label, id, title) => button(label, { icon: "link", title, onclick: () => ask("service-page", { id }) });
    const claude = () => [
      ...(there && ai.provider === "claude" ? [] : [
        el("p.help", {}, "A Claude subscription cannot sign in to other programs, and StatRacers is one. What it needs is a key from the Claude Console, Anthropic's site for programs that use Claude."),
        el("ol", {}, ["Open the key page and sign in to the Claude Console, or make an account there.", "Press Create key and name it, for example StatRacers. If you are first asked where you want to connect, choose Somewhere else.", "Linked account: your own name. Scope: one workspace, not Organization, because StatRacers does not say which workspace it means.", "Copy the key and paste it here. The Console shows it only this once."].map((t) => el("li", {}, t))),
        page("Open the key page", "ai", ai.page)]),
      el("p.help", {}, el("b", {}, "Reading a picture uses credit "), "in the Console organization the key belongs to. Max, Ultra and Team plans include some every month: claim it on claude.ai under Settings > Billing by linking that organization. On a Team plan an owner does this under Organization settings > Billing. Free, Pro and Enterprise plans include none; there you buy credit on the credit page."),
      page("Open the credit page", "ai-credit", ai.creditPage),
      el("p.help", {}, "“Connected” only says that the key works, not that there is credit.")];
    const show = () => {
      kinds.set(provider);
      if (provider === "claude" && !ai.models.some((m) => m.id === model)) model = ai.models[0].id;
      const models = ai.models.map((m) => { const e = row(m.name, `${m.cost[0].toUpperCase()}${m.cost.slice(1)}`, () => { model = m.id; this.choice = { provider, model }; show(); }, { end: m.id === model && "check", role: "radio", "aria-checked": m.id === model }); e.classList.toggle("on", m.id === model); return e; });
      box.replaceChildren(...(provider === "claude" ? [...claude(), el("div.ways", { role: "radiogroup", "aria-label": "Model" }, models)]
        : [el("p.help", {}, "Only for people who already use such a program, for example Ollama or LM Studio on this PC, or another service that works with programs made for OpenAI. The model must be able to read pictures."), address, named]), key, button(there ? "Use these settings" : "Connect", { kind: there ? "" : "primary", onclick: connect }));
    };
    show();
    return this.#card("ai", "Reading screenshots with AI", ai.state, LINKS[ai.state], (yes) => this.#send("ai", "service-switch", { id: "ai", on: yes }), [
      el("p.help", {}, "Without it, screenshots are read on this PC. An AI service copes better with unusual lettering, costs a little for each picture, and gets the pictures you choose. You are asked every time."),
      ai.trouble && el("p.trouble", {}, icon("warning"), ai.trouble), there && el("p.help", {}, `In use: ${ai.receiver}, ${ai.models.find((m) => m.id === ai.model)?.name ?? ai.model}.`),
      known(ai) && el("div.buttons", {}, button("Refresh connection", { kind: "small-text", name: "Refresh connection: AI", title: "Checks the key again. This costs nothing", onclick: () => { if (!this.accounts.busy.has("ai")) check(this.actions, "ai", "Reading with AI"); } }),
        ai.hasKey && new Twice("Delete the key for reading with AI", () => this.#send("ai", "service-disconnect", { id: "ai" }, () => "The key was deleted from this PC. Reading with AI is not connected any more."), { kind: "small-text", pic: "close", label: "Delete the key", again: "Click again" }).root),
      kinds.root, box]);
  }
}
