// "Games" in the Driver panel: the driver's games, and the way to everything about them.
import { hasValue, total } from "../../core/games.js";
import { button, Twice } from "../controls.js";
import { el, write } from "../dom.js";
import { question } from "../messages.js";
import { Section } from "../panels.js";
import { progress } from "./accounts.js";
import { bySeries, kinds } from "./groups.js";
import { redraw, removeGame, row, strip } from "./parts.js";
import { list as names, short } from "./whose.js";

const NONE = "None yet";
/** From this many games on, every series starts closed and the kinds of games can be chosen. */
const MANY = 13, SOME = 6;
/** What a person has opened and closed, as long as the program runs. */
const turned = new Map();

export function gamesSection(store, actions, refresh) {
  const { registry } = store, value = el("span"), list = el("div.games"), sums = el("div.games.all"), chosen = el("div.chips", { role: "group", "aria-label": "Kinds of games" }), legend = el("p.help.signs-mean", {}, "Amber: the game feeds this driver statistic. Gray: something is still missing. Dot: not possible.");
  let shown, summed, kind = null, before = null;
  /** All games in one line: the first totals there are, and what needs a look. */
  refresh.push(() => {
    const t = store.totals, some = t?.games ? t.sums.filter((s) => ["races", "wins", "distance", "playtime", "podiums"].includes(s.id)).slice(0, 3).map((s) => `${total(s)} ${{ distance: "driven", playtime: "played" }[s.id] ?? (s.total === 1 ? s.name.replace(/s$/, "") : s.name).toLowerCase()}`) : [], n = t?.questions.length ?? 0;
    // its place is there before the totals are, or the list below would move under the mouse
    const now = JSON.stringify([some, n, !t, store.racer.games.length > 0]);
    if (now === summed) return;
    summed = now;
    sums.hidden = !store.racer.games.length;
    sums.replaceChildren(row("All games together", !t ? "\u00a0" : some.join(" · ") || "Totals appear here with your first values", actions.portfolio, { "data-all": "" }), ...(n ? [el("p.help.ask", {}, `${n} ${n === 1 ? "value needs" : "values need"} a look. Open it to see ${n === 1 ? "which" : "them"}.`)] : []));
  });

  const twin = (g) => store.racer.games.some((x) => x !== g && registry.title(x) === registry.title(g));
  const line = (g) => { const n = g.entries.filter((e) => e.now && !e.hidden).length; return [g.platform, n ? `${n} ${n > 1 ? "entries" : "entry"}` : "Nothing entered yet", g.favourite && "Favorite"].filter(Boolean).join(" · "); };
  const one = ({ of: g }) => {
    const title = registry.title(g), e = row(title, line(g), () => actions.game(g.key), { "data-game": g.key });
    e.querySelector(".words").append(strip(store, store.totals?.shares[g.key]));
    return el("div.of-row", {}, e, new Twice(`Remove ${title}${twin(g) ? ` (${g.platform})` : ""}`, () => removeGame(store, actions, g.key)).root);
  };
  const draw = () => {
    const { games } = store.racer, rules = (g) => (g.game ? registry.rules(g) : null);
    const all = games.map((g) => ({ of: g, name: registry.title(g), series: rules(g)?.series ?? "", year: rules(g)?.year ?? 0, class: rules(g)?.class ?? "" }));
    const many = all.length >= SOME && new Set(all.map((g) => g.class)).size > 1;
    if (!many || !all.some((g) => g.class === kind)) kind = null;
    redraw(chosen, () => chosen.replaceChildren(...(many ? kinds(registry.classes.filter((c) => all.some((g) => g.class === c)), all, kind, (c) => { kind = c; draw(); }) : [])));
    chosen.hidden = !many;
    // favorites are always in reach; one game alone needs no series around it
    const seen = all.filter((g) => !kind || g.class === kind), first = seen.filter((g) => g.of.favourite), rest = seen.filter((g) => !g.of.favourite);
    const open = (name) => turned.get(name) ?? all.length < MANY;
    redraw(list, () => list.replaceChildren(...bySeries(first.map((g) => ({ ...g, series: "" })), { row: one }), ...(all.length > 1 ? bySeries(rest, { row: one, open, turn: (name, on) => turned.set(name, on), note: (_, of) => `${of.length} game${of.length > 1 ? "s" : ""}` }) : rest.map(one))));
    list.hidden = legend.hidden = everything.hidden = !games.length;
  };
  /** Everything the driver's games brought goes at once, after a question. Connected accounts are something else and stay. */
  const clear = async () => {
    if (!(await question({ title: "Remove all game connections?", text: ["This action will remove all connected game sources from your Driver Card. Restoring your previous data sources will require you to select and configure your games again. Are you sure you want to continue?", "Your linked accounts stay signed in."], buttons: [{ label: "Cancel", value: false }, { label: "Remove all", value: true }], escape: false }))) return;
    store.dropGames();
    actions.say({ text: "Removed all games and what came from them.", undo: true });
  };
  const everything = button("Remove all game connections", { kind: "wide remove-all", icon: "remove", onclick: clear });

  refresh.push(() => {
    const { games } = store.racer, shares = store.totals?.shares, now = JSON.stringify(games.map((g) => [g.key, registry.title(g), g.platform, g.favourite, g.entries.filter(hasValue).length, g.entries.filter((e) => e.now && !e.hidden).length, shares?.[g.key]]));
    if (now === shown) return;
    shown = now;
    write(value, games.length ? `${games.length} game${games.length > 1 ? "s" : ""}` : NONE);
    value.classList.toggle("nothing", !games.length);
    // a game that was just added is seen, even when its series was closed
    const fresh = before && games.filter((g) => !before.has(g.key));
    if (fresh?.length === 1) turned.set(registry.rules(fresh[0])?.series, true);
    before = new Set(games.map((g) => g.key));
    draw();
  });
  // the accounts: how far a run is and what came of it, and the way to everything they have
  const { linked: accounts } = actions, run = progress(store, actions), whole = button("Import all racing games", { kind: "wide whole-library", icon: "layers", hidden: true, onclick: () => actions.importAll() });
  accounts.watch(() => {
    run.draw();
    const { linked } = accounts;
    whole.hidden = !linked.length; whole.disabled = !!accounts.run;
    whole.title = `Looks for new games and new values at ${names((accounts.mine.length ? accounts.mine : linked).map(short))}`;
  });
  const small = (label, onclick) => button(label, { onclick });
  return new Section("Games", { value, body: el("div", {}, run.root, sums, chosen, list, legend, button("Add a game", { kind: "add wide", icon: "plus", onclick: actions.addGame }), whole,
    el("div.quad", {}, small("Show on the cards", actions.onCards), small("More about the driver", actions.person)), everything) });
}
