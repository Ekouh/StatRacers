// Games in a list, the same way wherever they are listed: chips for the kinds of games, and the games of a series together under its name.
import { plain } from "../../core/rules.js";
import { el, icon, marked } from "../dom.js";

const byName = (a, b) => a.localeCompare(b, "en", { numeric: true });

/** The chips above a list: all games and each kind, with how many there are. `games` have a `class`. */
export const kinds = (classes, games, on, choose) => [null, ...classes].map((c) => {
  const n = c ? games.filter((g) => g.class === c).length : games.length;
  return el(`button.chip${on === c ? ".on" : ""}`, { type: "button", "aria-pressed": on === c, disabled: !n, onclick: () => choose(c) }, c ?? "All", el("small", {}, String(n)));
});

/**
 * The rows of `games`, each { name, series, year }: everything by name, and a series as a row that opens, in the order its games came out.
 * `row(game)` draws one game; `open(name)` tells whether a series is open, `turn(name, on)` hears that a person opened or closed it, and
 * `note(name, games)` is the line beside its name. `years`: false sorts the games of a series by name too, `find` marks what was searched for.
 */
export function bySeries(games, { row, open, turn, note, years = true, find = "" }) {
  const places = new Map();
  for (const g of [...games].sort((a, b) => (years && a.series && a.series === b.series ? a.year - b.year : 0) || byName(a.name, b.name))) { const at = g.series || g.name; places.set(at, [...(places.get(at) ?? []), g]); }
  const series = (name, inside) => {
    const wide = open(name), box = el("div.members", { hidden: !wide }, wide ? inside.map(row) : []);
    const head = el("button.row.series", { type: "button", "data-series": name, "aria-expanded": wide, onclick: () => {
      const on = box.hidden;
      turn(name, on);
      head.setAttribute("aria-expanded", on); box.replaceChildren(...(on ? inside.map(row) : [])); box.hidden = !on;
      if (on) for (const e of [box.lastChild, head]) e.scrollIntoView({ block: "nearest" });
    } }, el("span.words", {}, el("b", {}, marked(name, find, plain)), el("span", {}, note(name, inside))), icon("down"));
    return [head, box];
  };
  return [...places].sort(([a], [b]) => byName(a, b)).flatMap(([name, inside]) => (inside[0].series ? series(name, inside) : inside.map(row)));
}
