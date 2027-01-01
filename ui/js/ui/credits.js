// Who made what. The licences of the symbols, the flags and the building blocks ask for this. Only what was checked stands here:
// which artist drew which symbol is in tools/licences/symbols.tsv, and tools/licences.py collects the licence texts.
import { ask } from "../core/bridge.js";
import { button } from "./controls.js";
import { el } from "./dom.js";

/** Opens in the person's own browser. The program only opens pages it knows (src/api/services.rs). */
const link = (page, text = page) => el("button.weblink", { type: "button", title: `Open ${page} in your browser`, onclick: () => ask("credit-page", { id: page }).catch(() => {}) }, text);

/** The two pages of StatRacers itself (src/api/system.rs). */
const visit = (id) => ask("program-page", { id }).catch(() => {});

const PARTS = [
  ["Pictures and symbols", [
    ["Trait symbols: icons made by Lorc, Delapouite, Caro Asercion, Skoll, Sbed and Andy Meneely, from ", link("game-icons.net"), ", licensed ", link("creativecommons.org/licenses/by/3.0", "CC BY 3.0"), ". Recolored for StatRacers, and set on badges with shading."],
    ["Statistic symbols, badges and button icons: drawn for StatRacers."],
    ["Flags: ", link("github.com/lipis/flag-icons", "flag-icons"), " by Panayiotis Lipiridis, MIT License."],
  ]],
  ["Lettering", [["Cards: Pro Racing Slant by Muhamad Yusron Billah, ", link("www.sronstudio.com", "Sronstudio"), ". All rights reserved by the designer. The upright letters are a changed copy of it."]]],
  ["Games and traits", [
    ["The game list was made for StatRacers. Years and platforms were compared with ", link("www.wikidata.org", "Wikidata"), ", Steam numbers with Steam."],
    ["The trait names follow Motorsport Manager. Their texts were written for StatRacers."],
  ]],
  ["Reading pictures", [
    ["Screenshots are read on this PC by the text recognition that is part of Windows."],
    ["Reading with AI is off until you connect it: Claude by Anthropic, or a service of your own choice."],
  ]],
  ["Online services", [["All of them are optional and off until you connect them: Garage 61, Steam, and Xbox through OpenXBL. OpenXBL is a private company, not Microsoft."], ["GitHub is asked for new versions at every start, and only while the switch above is on. A new version is downloaded from there when you say so. Nothing about you or your cards is sent."]]],
  ["Built with", [["Rust, Microsoft Edge WebView2, tao, wry, rfd, webview2-com, windows, windows-sys, serde, serde_json and roxmltree. ", el("b", {}, "Licenses"), " below shows the full list with every text."]]],
  ["Trademarks", [["Names of games and companies belong to their owners, who have nothing to do with StatRacers. Valve, Steam, the Valve logo and the Steam logo are registered trademarks of Valve Corporation. Xbox is a trademark of Microsoft, PlayStation one of Sony Interactive Entertainment. The logos of Steam, Xbox and Garage 61 only show which account is meant."]]],
];

/** `updates` knows the version that runs and whether there is a newer one. */
export function showCredits(updates) {
  const list = el("div.credits", { tabIndex: 0, role: "region", "aria-label": "Credits" },
    el("p.made", {}, "Created by ", el("b", {}, "Ekouh & Lily Yoshimi")), el("p.version", {}, "Source code and all versions: ", el("button.weblink", { type: "button", title: "Open the StatRacers page on GitHub in your browser", onclick: () => visit("source") }, "github.com/Ekouh/StatRacers")),
    el("div.itself", {}, updates.line(), updates.choice(),
      el("div", {}, el("p", {}, "If you enjoy StatRacers, you can buy its makers a coffee. Everything works the same without it."), button("Support on Ko-fi", { title: "Open ko-fi.com/ekouh in your browser", onclick: () => visit("support") }))),
    PARTS.map(([title, lines]) => el("section", {}, el("h3", {}, title), lines.map((l) => el("p", {}, ...l)))));
  const text = el("pre.licences", { hidden: true, tabIndex: 0, role: "region", "aria-label": "Licenses" });
  const title = el("h2", { id: "credits-title" }, "Credits");
  const swap = button("Licenses", { title: "Every part from others, with the text of its license", onclick: async () => {
    if (!text.textContent) text.textContent = await fetch("/assets/licences/licences.txt").then((r) => (r.ok ? r.text() : Promise.reject())).catch(() => "The licenses could not be read.");
    const on = text.hidden;
    text.hidden = !on; list.hidden = on;
    title.textContent = on ? "Licenses" : "Credits";
    swap.lastChild.textContent = on ? "Back to Credits" : "Licenses";
    (on ? text : list).focus({ focusVisible: false });
  } });
  const box = el("dialog.question.wide", { "aria-labelledby": "credits-title", onclose: () => box.remove() }, title, list, text, el("div.buttons", {}, button("Close", { kind: "primary", onclick: () => box.close() }), swap));
  document.body.append(box);
  box.showModal();
  box.querySelector(".buttons button").focus({ focusVisible: false });
}
