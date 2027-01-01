// The small sign beside each of the nine statistics. It shows where the rating comes from, and one click changes who sets it.
import { byGames, ratingOf, sourceOf, sourceWords, takenOver } from "../core/nine.js";
import { button, Twice } from "./controls.js";
import { icon } from "./dom.js";

const SIGNS = { game: "pad", picture: "picture", typed: "pencil", mixed: "layers" };
const MINE = "Set it myself";

/** The person takes a statistic over, from the number the games had given it. */
function takeOver(store, actions, i) { store.takeOver(i); actions.say({ text: `You set ${store.catalog.stats[i].name} yourself now.`, undo: true }); }

/** Someone tries to move a statistic that the games set. Nothing moves; the message offers the way to do it. */
export function locked(store, actions, i) {
  actions.say({ text: `${store.catalog.stats[i].name} comes ${sourceWords(store, i).toLowerCase()}.`, action: { label: MINE, run: () => { if (byGames(store, i)) takeOver(store, actions, i); } } });
}

/** What the tooltip of a statistic says: its meaning, and where its rating comes from. */
export const about = (store, i) => { const { means } = store.catalog.stats[i], from = store.profile.level[i] == null ? "" : `${sourceWords(store, i)}.`; return from ? `${means}\n${from}` : means; };

/** `turn` hands a statistic over, to the person or back to the games; `clear` takes a number away that the person set. Which statistic `turn` is about may change (`i`). */
export class Sign {
  constructor(store, actions, i, { clears = false, ...more } = {}) {
    Object.assign(this, { store, i });
    this.turn = button("", { kind: "icon small sign", icon: "pad", hidden: true, ...more, onclick: () => {
      if (byGames(store, this.i)) return takeOver(store, actions, this.i);
      store.giveBack(this.i); actions.say({ text: `Your games set ${this.name} again.`, undo: true });
    } });
    const { name } = this;
    this.clear = clears && new Twice(`Clear ${name}`, () => { store.change(`clear ${name}`, (p) => { p.level[i] = null; }); actions.say({ text: `Cleared ${name}.`, undo: true }); }, { pic: "close", kind: "icon small wipe", again: "Click again to clear" }).root;
  }
  get name() { return this.store.catalog.stats[this.i].name; }
  update() {
    const { store, i, name, turn } = this, on = byGames(store, i), back = takenOver(store, i);
    turn.hidden = !on && !back;
    if (this.clear) this.clear.hidden = on || back || store.profile.level[i] == null;
    if (turn.hidden) return;
    const pic = on ? SIGNS[sourceOf(store, i)] ?? "pad" : "reset", title = on ? `${sourceWords(store, i)}. ${MINE}` : `Set by you. Let my games set it: ${ratingOf(store, i).value}`;
    if (this.pic !== pic) { this.pic = pic; turn.replaceChildren(icon(pic)); }
    turn.title = title;
    turn.setAttribute("aria-label", on ? `${name}: ${title}` : `Let my games set ${name}`);
  }
}
