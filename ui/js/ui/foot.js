// The line at the bottom of the window: Credits and the version on the left, who made it in the middle, help on the right.
import { button } from "./controls.js";
import { el, icon, write } from "./dom.js";

/** `on`: credits, report, guide, updates (each opens its window). `updates` tells whether a newer version was found, and how far its update is. */
export function footer(version, updates, on) {
  // the glow belongs to the mouse and the keyboard; a window that was opened with the mouse must not leave it behind
  const open = (go) => (e) => { const { currentTarget: from } = e, mouse = e.detail > 0; go(); if (mouse) [...document.querySelectorAll("dialog[open]")].at(-1)?.addEventListener("close", () => { if (document.activeElement === from) from.blur(); }, { once: true }); };
  const credits = button("Credits", { kind: "quiet credits-link", onclick: open(on.credits) });
  const current = el("button.running", { type: "button", title: "Report a bug", "aria-label": `v${version}, report a bug`, onclick: open(on.report) }, `v${version}`);
  const words = el("span"), ready = el("button.ready", { type: "button", hidden: true, onclick: () => updates.quick() }, el("i"), words);

  const item = (pic, label, go) => el("button.item", { type: "button", role: "menuitem", tabIndex: -1, onclick: () => { menu.hidePopover(); help.focus({ focusVisible: false }); go(); } }, icon(pic), el("span", {}, label));
  const look = item("reset", "Check for updates", on.updates), items = [item("info", "Show the tutorial", on.guide), look, item("warning", "Report a bug", on.report)];
  const menu = el("div.menu", { role: "menu", "aria-label": "Help", popover: "auto", onkeydown: (e) => {
    const at = items.indexOf(document.activeElement), to = { ArrowDown: at + 1, ArrowUp: at - 1 + items.length, Home: 0, End: items.length - 1 }[e.key];
    if (to !== undefined) { e.preventDefault(); e.stopPropagation(); items[to % items.length].focus(); }
    if (e.key === "Escape" || e.key === "Tab") { e.preventDefault(); e.stopPropagation(); menu.hidePopover(); help.focus(); }
  } }, items);
  const help = button("Help", { kind: "quiet help-link", "aria-haspopup": "menu", title: "Tutorial, updates, bug report" });
  help.popoverTargetElement = menu;
  menu.addEventListener("beforetoggle", (e) => {
    if (e.newState !== "open") return;
    const r = help.getBoundingClientRect();
    Object.assign(menu.style, { right: `${window.innerWidth - r.right}px`, bottom: `${window.innerHeight - r.top + 6}px` });
  });
  menu.addEventListener("toggle", (e) => { const is = e.newState === "open"; help.setAttribute("aria-expanded", is); if (is && !menu.contains(document.activeElement)) items[0].focus({ focusVisible: document.activeElement?.matches(":focus-visible") }); });
  // the menu says that it is open a moment later; an arrow key pressed before that must not be lost
  help.addEventListener("keydown", (e) => { const to = { ArrowDown: 0, ArrowUp: items.length - 1 }[e.key]; if (to !== undefined && menu.matches(":popover-open")) { e.preventDefault(); items[to].focus(); } });
  window.addEventListener("resize", () => menu.hidePopover());

  updates.watch(() => {
    const { found, sign, running, job: { stage } } = updates;
    ready.hidden = !sign; write(words, sign);
    ready.disabled = running; ready.classList.toggle("working", running);
    ready.title = running ? "" : stage === "installed" ? "Restart StatRacers now" : found ? `Update to StatRacers ${found.version} now. Your cards and settings stay as they are` : "";
    write(look.lastChild, found ? `Update to ${found.version}` : "Check for updates");
    look.classList.toggle("news", !!found);
  });
  return el("footer.foot", {}, el("div", {}, credits, current, ready), el("span", {}, "Created by Ekouh & Lily Yoshimi"), el("div", {}, help, menu));
}
