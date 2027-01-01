// The small signs under the StatRacers name: every account at a glance, and the way to its page. Lit with a checkmark: connected and
// used for the driver on screen. Lit with an empty ring: connected, but for another driver or for nobody yet. Gray: not linked.
import { el, icon } from "../dom.js";
import { LINKS } from "./importing.js";
import { logo, ORDER } from "./logos.js";
import { LINKED } from "./refreshing.js";
import { owner, short } from "./whose.js";

/** How an account stands, in one word for the sign and in a sentence for whoever cannot see it. */
export function sight(store, s) {
  const name = short(s), used = owner(store, s);
  if (s.state === "key-needed") return ["bad", `${name}: needs a new key`];
  if (!LINKED.includes(s.state)) return ["off", `${name}: ${s.hasKey ? "switched off" : "not linked"}`];
  if (s.doubt) return ["bad", `${name}: connected as ${s.account}. Check whether this is your account`];
  const who = `connected${s.account ? ` as ${s.account}` : ""}, ${used ? `used for ${used}` : "no driver chosen yet"}`;
  return [s.use.state !== "here" ? "away" : s.state === "trouble" ? "bad" : s.state === "offline" ? "late" : "here", `${name}: ${who}${s.state === "connected" ? "" : `. ${LINKS[s.state]}`}`];
}

export function accountMarks(store, actions) {
  const { linked: accounts } = actions, all = new Map(ORDER.map((id) => { const badge = el("i.badge"); return [id, { badge, b: el("button.sight.off", { type: "button", "data-service": id, onclick: () => actions.accounts(null, id) }, logo(id), badge) }]; }));
  const draw = () => {
    for (const s of accounts.now?.services ?? []) {
      const { b, badge } = all.get(s.id), [kind, text] = sight(store, s), asked = accounts.busy.has(s.id) || accounts.run?.from === short(s);
      b.setAttribute("aria-busy", asked);
      // the same words can stand for a driver who only now came on screen
      if (b.title === text && b.classList.contains(kind)) continue;
      b.className = `sight ${kind}`; b.title = text; b.setAttribute("aria-label", text);
      badge.replaceChildren(...(kind === "here" ? [icon("check")] : kind === "bad" ? ["!"] : []));
    }
  };
  accounts.watch(draw);
  store.watch(draw);
  return el("div.sights", { role: "group", "aria-label": "Linked accounts" }, [...all.values()].map((m) => m.b));
}
