// Which driver a linked account belongs to. The program refuses every request for the wrong one; here the person is asked, once,
// and only when there is a choice.
import { question } from "../messages.js";
import { logo } from "./logos.js";
import { LINKED } from "./refreshing.js";

/** A name without what stands behind it in brackets: "Xbox", not "Xbox (through OpenXBL)". */
export const short = (s) => s.name.replace(/ \(.*/, "");
export const list = (names) => new Intl.ListFormat("en").format(names);
const fileName = (path) => path.split(/[\\/]/).pop();

export const thisDriver = (store) => store.profile.name.trim() || "this driver";
/** The driver an account is used for, in words. Nothing when nobody was chosen. */
export const owner = (store, s) => (s.use.state === "here" ? thisDriver(store) : s.use.state === "other" ? s.use.name || "another driver" : "");

const failed = (actions) => (e) => { actions.say({ text: e.message, bad: true }); return null; };
/** From now on these accounts are used for this driver. Nobody has to connect again for that. */
const use = (actions, services, mark) => actions.linked.send(services[0].id, "service-use", { ids: services.map((s) => s.id), profile: mark }).catch(failed(actions));

/** Has the person choose among all drivers. Resolves to the one, or to null. `otherwise`: what closing the question means. */
export async function choose(store, actions, services, { otherwise = null, title = `Which driver ${services.length > 1 ? "are" : "is"} ${list(services.map(short))} for?` } = {}) {
  const { profiles } = actions.linked.now, names = list(services.map(short));
  const to = await question({ title, text: [`Games and values from ${names} only go to this driver. You can change it later: click the logo under the StatRacers name.`],
    choices: profiles.map((p) => ({ label: p.here ? store.profile.name.trim() || "The new card" : p.name || fileName(p.file), note: [p.here && "On screen now", p.file ? fileName(p.file) : "Not saved yet"].filter(Boolean).join(" · "), value: p.mark, on: services.every((s) => (p.here ? s.use.state === "here" : s.use.state === "other" && s.use.mark === p.mark)) })),
    buttons: otherwise ? [] : [{ label: "Cancel", value: null }], escape: otherwise });
  return to && (await use(actions, services, to)) ? profiles.find((p) => p.mark === to) : null;
}

/** After an account was connected: with several drivers the person says whose it is. Whoever closes the question means the one on screen. */
export async function settle(store, actions, id) {
  const s = actions.linked.service(id);
  if (s?.use.state === "none" && LINKED.includes(s.state)) await choose(store, actions, [s], { otherwise: actions.linked.now.profiles.find((p) => p.here).mark });
  return actions.linked.service(id);
}

/**
 * Those of these accounts that may bring something to the driver on screen. If none may, the person is asked, and `[]` means that
 * nothing is to happen. `quiet`: an account of another driver is no reason to ask.
 */
export async function usable(store, actions, ids, quiet = false) {
  const { linked: accounts } = actions, got = await used(store, actions, ids, quiet), s = got.find((x) => x.doubt), rest = got.filter((x) => !x.doubt);
  if (!s || (quiet && accounts.doubted)) return rest;
  accounts.doubted = true;
  return (await certain(store, actions, s)) ? got.map((x) => accounts.service(x.id)) : rest;
}

/**
 * On Steam a typed name can be a stranger's. As long as it is not certain that the linked account is the person's own, they say so
 * once, before anything comes from it. Resolves to whether it is theirs now.
 */
export async function certain(store, actions, s) {
  const here = s.here.filter((h) => h.id !== s.number), name = (h) => h.name || h.id, brought = store.racer.games.some((g) => g.entries.some((e) => e.now?.source?.kind === "service" && e.now.source.name === s.name));
  const to = await question({ title: `Is “${s.account}” your Steam account?`, text: [here.length ? `This account is linked. But ${list(here.map(name))} ${here.length > 1 ? "are" : "is"} signed in to Steam on this PC.` : "This is the account Steam found under the name that was typed.", "A stranger can have almost the same name on Steam. Choose the account that is yours. Your key stays.", ...(brought ? [`What StatRacers already got from “${s.account}” stays in your games. If that is not you, delete those games or values.`] : [])],
    choices: [...here.map((h) => ({ pic: logo("steam"), label: name(h), note: "Signed in to Steam on this PC", value: h.id })), { pic: logo("steam"), label: s.account, note: `Linked now · Steam number ${s.number}`, value: s.number }],
    buttons: [{ label: "Another account", value: "other" }, { label: "Not now", value: null }] });
  if (to === "other") actions.accounts(null, "steam", { change: true });
  return !!to && to !== "other" && !!(await actions.linked.send("steam", "service-connect", { id: "steam", extra: to }).catch(failed(actions)));
}

async function used(store, actions, ids, quiet) {
  const { linked: accounts } = actions, now = () => ids.map((id) => accounts.service(id)).filter((s) => s && LINKED.includes(s.state)), here = () => now().filter((s) => s.use.state === "here");
  if (!accounts.now) await accounts.load().catch(failed(actions));
  const free = now().filter((s) => s.use.state === "none");
  // an account nobody has chosen a driver for is not passed over without a word
  if (!now().length || (here().length && (quiet || !free.length))) return here();
  const others = now().filter((s) => s.use.state === "other"), me = thisDriver(store);
  if (free.length) {
    if (quiet && accounts.asked) return [];
    accounts.asked = true;
    const to = accounts.now.profiles.length > 1 ? await choose(store, actions, free) : (await use(actions, free, accounts.now.profiles[0].mark)) && accounts.now.profiles[0];
    if (to && !to.here) told(actions, free, to);
    return here();
  }
  if (quiet) return [];
  const names = list(others.map(short)), whose = [...new Set(others.map((s) => owner(store, s)))], file = whose.length === 1 && others[0].use.file;
  const answer = await question({ title: `${names} ${others.length > 1 ? "are" : "is"} used for ${list(whose)}`, text: [`So nothing from ${others.length > 1 ? "them" : "it"} goes to ${me}. You can change that without connecting again. What ${list(whose)} already ${whose.length > 1 ? "have" : "has"} stays there.`],
    buttons: [{ label: `Use ${others.length > 1 ? "them" : "it"} for ${me}`, value: "use" }, ...(file ? [{ label: `Open ${whose[0]}`, value: "open" }] : []), { label: "Cancel", value: null }] });
  if (answer === "open") actions.openProfile(file);
  if (answer !== "use" || !(await use(actions, others, accounts.now.profiles.find((p) => p.here).mark))) return [];
  return here();
}

/** The account went to a driver that is not on screen, so nothing can be imported before that one is open. */
export function told(actions, services, to, before = "") {
  const who = to.name || "that driver";
  actions.say({ text: `${before}${list(services.map(short))} ${services.length > 1 ? "are" : "is"} used for ${who}.`, good: true, ...(to.file && { action: { label: "Open this driver", run: () => actions.openProfile(to.file) } }) });
}
