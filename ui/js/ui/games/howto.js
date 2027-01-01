// The popup about one game: where it shows its numbers, how to take a picture of them, and what they are good for.
// It stands before a game is added, and can be read again on the page of the game and before an import.
import { ask } from "../../core/bridge.js";
import { button } from "../controls.js";
import { el, write } from "../dom.js";
import { chips, contributions, textBox } from "./parts.js";

/** Whoever opened it with a double click, or keeps Enter pressed, has not decided anything yet. */
const NERVOUS = 500;

/**
 * `game` is { game: its id, or nothing for one of the person's own, name, platform }. With `add` the person chooses the platform, and the
 * name of a game of their own, and it resolves to { name, platform }; in every other case to null.
 */
export function gameGuide(store, game, { add = false, say = () => {} } = {}) {
  const { registry } = store, rules = registry.rules(game) ?? registry.own, id = rules.id, platforms = rules.platforms, since = performance.now();
  let platform = add ? (platforms.length === 1 ? platforms[0] : "") : game.platform, { name } = game, asked = 0;
  return new Promise((answer) => {
    const done = (v) => { asked = -1; box.close(); box.remove(); answer(v); };
    const missing = () => (!name.trim() ? "Type a name first" : !platform ? "Choose a platform first" : "");
    const go = add && button("Add this game", { kind: "primary", onclick: () => { if (!missing() && performance.now() - since > NERVOUS) done({ name: name.trim(), platform }); } });
    const check = () => { if (go) { go.disabled = !!missing(); write(go.lastChild, missing() || "Add this game"); } };
    const where = el("div"), told = el("div.howto", { tabIndex: 0, role: "region", "aria-label": "How to get the numbers" });
    const pick = (p) => { platform = p; draw(); [...where.querySelectorAll(".chip")].find((c) => c.getAttribute("aria-pressed") === "true")?.focus(); };
    const named = add && !id && textBox("Name of the game", registry.limits.label, { value: name, say, set: (v) => { name = v; check(); }, finish: () => (go.disabled ? where.querySelector(".chip") : go)?.focus() });

    /** Everything that depends on the platform. What the program has to work out comes a moment later. */
    const draw = async () => {
      check();
      if (add) where.replaceChildren(chips("Where do you play it?", platforms, [platform], pick));
      const { places, known } = registry.guide(game), { platforms: all, readable } = registry.guides, how = all[platform] ?? (platform ? all.Other : null);
      const part = (title, ...inside) => el("section", {}, el("h3", {}, title), inside.flat()), lines = (list) => list.map((t) => el("p", {}, t)), points = (list) => el("ul", {}, list.map((t) => el("li", {}, t)));
      const has = rules.statistics.filter((s) => registry.has({ platform }, s)), sure = has.filter((s) => s.checked), names = (list) => list.map((s) => s.name).join(", ");
      const nine = el("section"), ways = el("section");
      told.replaceChildren(
        part("Where the numbers are", lines(places)),
        part("Take the picture", how ? [points(how.take), el("h4", {}, "Bring it to this PC"), points(how.bring)] : el("p", {}, "Choose where you play it, and the buttons for it stand here."), el("h4", {}, "Easy to read"), points(readable)),
        part("What can be read", sure.length ? el("p", {}, `This game shows: ${names(sure)}.`) : el("p", {}, id ? "Which statistics this game shows was not checked." : "Everything with a name and a value."), has.length > sure.length && el("p", {}, `${sure.length ? "Also read, if it shows them" : "Read, if it shows them"}: ${names(has.filter((s) => !s.checked))}.`)),
        nine, ways);
      const turn = ++asked, [n, w] = await Promise.all([ask("support", { game: id, platform }), ask("methods", { game: id, platform })].map((x) => x.catch(() => null)));
      if (turn !== asked) return;
      if (n) nine.replaceChildren(el("h3", {}, "For your driver statistics"), contributions(store, n.shares));
      const more = w ? [...w.folders.map((f) => [f.name, f.places.length ? `${f.about} Its folder was found on this PC.` : f.about]), ...w.exports.map((x) => [x.name, x.about]), ...w.services.map((s) => [s.name, "A linked account. Optional."])] : [];
      ways.hidden = !more.length && !rules.limits.length && w?.pictures !== false;
      ways.replaceChildren(el("h3", {}, "Good to know"), ...(w && !w.pictures ? [el("p", {}, "Windows has no text recognition installed for English on this PC, so pictures cannot be read here. Typing the values always works.")] : []),
        ...(more.length ? [el("p", {}, "Other ways to get values:"), el("ul", {}, more.map(([title, about]) => el("li", {}, el("b", {}, title), about && `: ${about}`)))] : []), ...lines(rules.limits));
    };

    const box = el("dialog.question.wide.about-game", { "aria-labelledby": "howto-title", onkeydown: (e) => { if (e.repeat && e.key === "Enter") e.preventDefault(); } },
      el("h2", { id: "howto-title" }, add ? `Add ${id ? name : "a game of your own"}` : `How to get the numbers: ${name}`),
      add && el("div.choose", {}, named && el("label.named", {}, el("small", {}, "Name of the game"), named.box), el("small", {}, "Where do you play it?"), where), told,
      el("div.buttons", {}, go || button("Close", { kind: "primary", onclick: () => done(null) }), add && button("Cancel", { onclick: () => done(null) })));
    box.addEventListener("cancel", (e) => { e.preventDefault(); done(null); });
    document.body.append(box);
    draw();
    box.showModal();
    ((add && platforms.length > 1 && where.querySelector(".chip")) || box.querySelector(".buttons button")).focus({ focusVisible: false });
  });
}
