// "Report a Bug". The person writes, sees everything, and decides: copy the text, or open GitHub with it filled in. Nothing is sent from here.
import { plan } from "../card/export.js";
import { ask } from "../core/bridge.js";
import { faults, hide, personal } from "../core/log.js";
import { button, Switch } from "./controls.js";
import { el, shake, write } from "./dom.js";

const LONGEST = 4000, TITLE = 80;
/** What was typed stays until it was copied or taken to GitHub, also when the window is closed by mistake. */
let draft = {};
/** Names of the connected accounts, which must not stand in a report either. */
let accounts = [];

export const guard = (store) => hide(() => personal(store, accounts));

/** What helps to find a fault, line by line. Never a name, a text, a path or a key of the person. */
async function facts({ store, stage, version }) {
  const [pc, links] = await Promise.all([ask("report-facts").catch(() => ({})), ask("services").catch(() => null)]);
  const there = (state) => ["connected", "trouble", "key-needed"].includes(state);
  const on = links && [...links.services.filter((s) => there(s.state)).map((s) => s.name), ...(there(links.ai?.state) ? ["Reading with AI"] : [])];
  accounts = links?.services.map((s) => s.account).filter(Boolean) ?? accounts;
  const { games } = store.racer, entries = games.reduce((n, g) => n + g.entries.length, 0), last = faults(), many = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;
  return [
    `StatRacers: ${version}`, pc.windows || "Windows: unknown", `WebView2: ${pc.webview || "unknown"}`,
    `Window: ${window.innerWidth} x ${window.innerHeight}, scaling ${Math.round(devicePixelRatio * 100)}%`,
    `On screen: ${plan(stage.pose).name}`, `Games: ${games.length}, with ${many(entries, "entry").replace("entrys", "entries")}`,
    `Linked accounts: ${on ? on.join(", ") || "none" : "unknown"}`,
    ...(last.length ? ["Last faults:", ...last.map((f) => `  ${f}`)] : ["Last faults: none"]),
  ].join("\n");
}

async function copy(text) {
  try { await navigator.clipboard.writeText(text); return true; } catch { /* the older way */ }
  const box = el("textarea", { style: { position: "fixed", opacity: 0 } });
  box.value = text;
  (document.querySelector("dialog.report") ?? document.body).append(box);
  box.select();
  try { return document.execCommand("copy"); } finally { box.remove(); }
}

const field = (label, rows, value, hint) => {
  const box = el("textarea", { rows, maxLength: LONGEST, value, placeholder: hint ?? "", spellcheck: true });
  return { box, root: el("label.field.tall", {}, el("small.label", {}, label), box) };
};

export function reportBug(app) {
  if (document.querySelector("dialog.report")) return;
  const what = field("What happened?", 4, draft.what ?? "", "For example: the portrait moved when I opened another card"), steps = field("How can it be repeated? (optional)", 3, draft.steps ?? "", "1. Open a card. 2. …");
  const more = field("Diagnostic information", 9, draft.facts ?? "");
  more.box.spellcheck = false;
  more.box.addEventListener("input", () => { draft.facts = more.box.value; });
  const extra = el("div.report-more", { hidden: true }, el("p.help", {}, "Exactly this text is added to the report. Change or delete whatever you like."), more.root);
  const diagnostics = new Switch("Add diagnostic information", async (on) => {
    draft.on = on;
    diagnostics.set(on);
    extra.hidden = !on;
    // what the person has changed stays as they left it
    if (on && draft.facts === undefined) { more.box.value = "One moment…"; more.box.disabled = true; more.box.value = await facts(app); more.box.disabled = false; }
    if (on) extra.scrollIntoView({ block: "nearest" });
  }, "Windows, window size, what is on screen, the last faults. Never names, texts, folders or keys.");
  const said = el("p.report-said", { role: "status" });
  const tell = (text, bad = false) => { write(said, text); said.classList.toggle("bad", bad); };

  /** The report as GitHub shows it best; it reads well as plain text too. */
  const text = () => {
    const part = (title, t) => (t.trim() ? `### ${title}\n${t.trim()}\n` : "");
    const list = diagnostics.value && more.box.value.trim() ? `### Diagnostic information\n\`\`\`\n${more.box.value.trim().replaceAll("```", "'''")}\n\`\`\`\n` : "";
    return [`StatRacers ${app.version}\n`, part("What happened", what.box.value), part("Steps to repeat it", steps.box.value), list].filter(Boolean).join("\n");
  };
  const ready = () => {
    if (more.box.disabled) return false;
    if (what.box.value.trim()) return true;
    shake(what.root); tell("Please write what happened first.", true); what.box.focus();
    return false;
  };
  const title = () => { const line = what.box.value.trim().split("\n")[0]; return line.length > TITLE ? `${line.slice(0, TITLE).replace(/\s+\S*$/, "")}…` : line; };
  let done = false;

  const share = async () => {
    if (!ready()) return;
    try {
      let { opened } = await ask("report-page", { title: title(), body: text() });
      const long = !opened;
      if (long) {
        if (!(await copy(text()))) return tell("The report is too long for GitHub's address, and Windows did not let StatRacers copy it. Please shorten it.", true);
        ({ opened } = await ask("report-page", { title: title().slice(0, 40), body: "The report was copied. Please paste it here with Ctrl+V." }));
      }
      if (!opened) return tell("GitHub could not be opened. Use Copy report instead.", true);
      done = true;
      tell(long ? "The report is too long for an address, so it was copied. On GitHub, replace the text in the box with it (Ctrl+A, then Ctrl+V)." : "Your browser opens GitHub with the report filled in. It is sent when you press the button there.");
    } catch (e) { tell(e.message, true); }
  };
  const copied = async () => { if (!ready()) return; const fine = await copy(text()); done ||= fine; tell(fine ? "Copied. You can paste it anywhere with Ctrl+V." : "Windows did not let StatRacers copy the text.", !fine); };

  const box = el("dialog.question.wide.report", { "aria-labelledby": "report-title", onclose: () => { draft = done ? {} : { ...draft, what: what.box.value, steps: steps.box.value }; box.remove(); } },
    el("h2", { id: "report-title" }, "Report a Bug"),
    el("div.report-body", {}, what.root, steps.root, el("p.help", {}, `The version, StatRacers ${app.version}, is always in the report.`), diagnostics.root, extra),
    el("p.help", {}, "GitHub needs an account there, and everyone can read the reports. Your browser opens with the text filled in. Nothing is sent before you press the button on GitHub."), said,
    el("div.buttons", {}, button("Open on GitHub", { kind: "primary", icon: "link", onclick: share }), button("Copy report", { onclick: copied }), button("Close", { onclick: () => box.close() })));
  diagnostics.set(false);
  document.body.append(box);
  box.showModal();
  if (draft.on) diagnostics.root.click();
  what.box.focus();
}
