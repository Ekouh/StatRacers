// Adding a game: linking an account is offered once before the first one, what the accounts know is fetched before the game comes
// into the list, and a game that stays empty does not stay there.
import { ask } from "../../core/bridge.js";
import { gameOf } from "../../core/games.js";
import { button } from "../controls.js";
import { el, write } from "../dom.js";
import { question } from "../messages.js";
import { typed } from "../typing.js";
import { logo, ORDER } from "./logos.js";
import { LINKED } from "./refreshing.js";
import { list, short, usable } from "./whose.js";

/** What each account brings, for whoever has none yet. */
const BRINGS = { steam: "Your racing games on Steam, time played and achievements", garage61: "iRacing: iRating, Safety Rating, laps and time on track", xbox: "Your racing games on Xbox, time played and achievements" };

/**
 * Before the very first game of someone without any account: the offer to link one. It comes once and never again by itself.
 * Resolves to true when the person goes on with the list of games.
 */
export async function offer(store, actions, program) {
  const { linked: accounts } = actions;
  if (program.offered || store.racer.games.length) return true;
  if (!accounts.now) await accounts.load().catch(() => {});
  if (!accounts.now || accounts.now.services.some((s) => s.hasKey)) return true;
  program.offered = true;
  ask("accounts-offered").catch(() => {});
  const to = await question({ title: "Link an account first?", text: ["StatRacers can look up which racing games you have and bring them in with your statistics, as far as the service gives them out. Click an account to link it:"],
    choices: ORDER.map((id) => ({ pic: logo(id), label: short(accounts.service(id)), note: BRINGS[id], value: id })),
    buttons: [{ label: "Continue without an account", value: "" }], small: "This is optional, and typing always works. StatRacers never asks for a password: each service gives you a key of your own. You find the accounts under the StatRacers name later." });
  if (!to) return true;
  actions.accounts(null, to, { first: true });
  return false;
}

/** After the first account was linked this way: what now? */
export async function linkedFirst(store, actions, s) {
  const next = await question({ title: `${short(s)} is connected${s.account ? ` as ${s.account}` : ""}`, text: ["StatRacers can now look for all your racing games there at once. Or you choose them one by one."],
    buttons: [{ label: "Import all racing games", value: "all" }, { label: "Choose the games myself", value: "one" }, { label: "Link another account", value: null }] });
  if (next === "all") actions.importAll([s.id]);
  if (next === "one") actions.addGame();
}

/**
 * Asks the driver's accounts about a game that is about to be added. Resolves to { kind }: "values" with what came, "empty" when they
 * really have nothing, "manual" when there is no account to ask, "anyway" when the person wants it without data, "key" when they want to
 * enter a new one, or to null when they changed their mind. A service that could not be asked is never taken for one that has nothing.
 */
export async function bring(store, actions, { game, title, platform }) {
  const ways = await ask("methods", { game, platform }).catch(() => null), ids = (ways?.services ?? []).filter((s) => LINKED.includes(s.state)).map((s) => s.id);
  // an account that belongs to another driver is left alone without a question; this is about the game
  const services = ids.length ? await usable(store, actions, ids, true) : [], local = ways?.folders.some((f) => f.id !== "steam-local" && f.places.length > 0);
  if (!services.length) return { kind: "manual", services, local };
  return new Promise((answer) => {
    let turn = 0;
    const done = (v) => { turn = -1; box.close(); box.remove(); answer(v && { services, local, ...v }); };
    const box = el("dialog.question.asking", { "aria-labelledby": "asking-title" }), draw = (...inside) => { box.replaceChildren(el("h2", { id: "asking-title" }, `Add ${title}`), ...inside); if (box.open) box.querySelector(".buttons button").focus({ focusVisible: false }); };
    const go = async () => {
      const mine = ++turn, at = el("span", { role: "status" });
      draw(el("div.run", {}, el("i.wheel"), el("span.words", {}, el("b", {}, "Looking for your values"), at)), el("div.buttons", {}, button("Cancel", { onclick: () => done(null) }), button("Add it without waiting", { onclick: () => done({ kind: "anyway" }) })));
      const r = await actions.linked.look(services, game, { on: () => mine === turn, show: (t) => write(at, t) });
      if (!r) return;
      if (r.hauls.length) return done({ kind: "values", ...r });
      if (!r.troubles.length) return done({ kind: "empty" });
      const key = r.troubles.find((t) => t.kind === "key");
      draw(...r.troubles.map((t) => el("p", {}, el("b", {}, `${t.name}: `), t.text)), el("p", {}, "So it is not known yet whether there is anything about this game. Nothing was added."),
        el("div.buttons", {}, button("Try again", { kind: "primary", onclick: go }), key && button("Enter a new key", { onclick: () => done({ kind: "key", id: key.id }) }), button("Add it without data", { onclick: () => done({ kind: "anyway" }) }), button("Cancel", { onclick: () => done(null) })));
    };
    box.addEventListener("cancel", (e) => { e.preventDefault(); done(null); });
    document.body.append(box);
    go();
    box.showModal();
    box.querySelector(".buttons button").focus({ focusVisible: false });
  });
}

/** The names of the accounts that were asked. */
export const asked = (services) => list(services.map(short));

/** Watches the one game that was just added without any data. If its pages are left and it is still completely empty, it goes again. */
export class Fresh {
  #key = null;
  constructor(store, actions) {
    Object.assign(this, { store, actions });
    // another driver came on screen, or the person saved the card with it
    store.watch((_, why) => { if (why === "replaced" || (why === "saved" && !store.dirty)) this.#key = null; });
  }
  watch(key) { this.#key = key; }

  /** The person is on another page now, or on none. */
  async left(page) {
    const key = this.#key, { store, actions } = this;
    if (!key || page?.key === key) return;
    this.#key = null;
    // a value that is still being typed counts; meanwhile another driver can have come on screen
    let cards = 0;
    const stop = store.watch((_, why) => { if (why === "replaced") cards++; });
    await typed();
    stop();
    const g = gameOf(store.racer, key);
    // the first call is the one every new watcher gets
    if (cards > 1 || !g || g.entries.length || g.note || g.favourite || g.separate) return;
    const name = store.registry.title(g);
    if (store.undoes === "add a game") store.undo(); else store.changeGames("remove an empty game", (r) => { r.games = r.games.filter((x) => x.key !== key); });
    actions.say({ text: `Nothing was imported or typed for ${name}, so it was taken off the list again.`, action: { label: "Keep it", run: () => { if (!gameOf(store.racer, key) && !store.racer.games.some((x) => x.game === g.game)) store.changeGames("add a game", (r) => { r.games.push(g); }); } } });
  }
}
