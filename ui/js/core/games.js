// What the interface knows about games and their statistics: names, states, and how values are written.

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const number = (n, digits = 3) => n.toLocaleString("en-US", { maximumFractionDigits: digits });
const two = (n) => String(n).padStart(2, "0");

/** The list of games the program came with, and quick ways into it. */
export class Registry {
  constructor(start) {
    Object.assign(this, start);
    start.own.own = true;
    this.byId = new Map(start.list.map((g) => [g.id, g]));
    this.commons = new Map(start.common.map((c) => [c.id, c]));
  }
  /** What a driver's game can have; for one the person added, the statistics many games have. Undefined for a game only a newer version knows. */
  rules(game) { return game.game ? this.byId.get(game.game) : this.own; }
  title(game) { return this.byId.get(game.game)?.name ?? game.name; }
  /** Where this game shows its numbers. For a game whose menus nobody has checked, general words: { places, known }. */
  guide(game) { const g = this.guides.games[game.game]; return { places: g?.where ?? this.guides.general, known: !!g }; }
  short(game) { const g = this.byId.get(game.game); return g?.short || g?.name || game.name; }
  /** Whether a statistic exists on the platform the driver plays on. */
  has(game, stat) { return !stat?.platforms?.length || !game.platform || stat.platforms.includes(game.platform); }
  stat(game, key) { return this.rules(game)?.statistics.find((s) => s.id === key) ?? this.extra(game).find((s) => s.id === key); }
  /** Statistics many games have and the list of this one does not name. A picture may show one all the same. `made` ones are only worked out from result files, so nobody is offered them as a name for something else. */
  extra(game) {
    const r = this.rules(game);
    if (!r || r.own) return [];
    return r.extra ??= [...this.commons.values()].filter((c) => !r.statistics.some((s) => s.common === c.id || s.id === c.id)).map((c) => ({ id: c.id, name: c.name, kind: c.kind, unit: c.unit ?? "", words: [], common: c.id, made: c.made }));
  }
  /** Name and kind of an entry, from the list or its own. */
  about(game, entry) { const s = this.stat(game, entry.key); return { name: s?.name ?? entry.label, kind: s?.kind ?? entry.kind ?? "text", unit: s?.unit ?? "", words: s?.words ?? [], stat: s }; }
}

/** A value the way people write it. */
export function words(value, kind, unit = "") {
  if (value === null || value === undefined) return "";
  if (typeof value !== "number") return value;
  switch (kind) {
    case "percent": return `${number(value, 2)}%`;
    case "distance": case "speed": return `${number(value, 1)} ${unit}`.trim();
    case "money": return /^[$€£¥]$/.test(unit) ? `${unit}${number(value, 2)}` : /^cr/i.test(unit) ? `Cr. ${number(value, 2)}` : `${number(value, 2)} ${unit}`.trim();
    case "place": { const t = value % 100, end = t > 10 && t < 14 ? "th" : ["th", "st", "nd", "rd"][value % 10] ?? "th"; return `${number(value, 0)}${end}`; }
    case "duration": {
      const h = Math.floor(value / 3600), m = Math.floor((value % 3600) / 60);
      return h ? `${number(h)} h${m ? ` ${m} min` : ""}` : m ? `${m} min${Math.floor(value % 60) ? ` ${Math.floor(value % 60)} s` : ""}` : value ? `${Math.round(value)} s` : "0 min";
    }
    case "lap": {
      const ms = Math.round(value * 1000), h = Math.floor(ms / 3600000), m = Math.floor((ms % 3600000) / 60000), s = Math.floor((ms % 60000) / 1000), rest = String(ms % 1000).padStart(3, "0");
      return h ? `${h}:${two(m)}:${two(s)}.${rest}` : m ? `${m}:${two(s)}.${rest}` : `${s}.${rest}`;
    }
    default: return number(value);
  }
}

/** 2026-12-29 as "29 Dec 2026". */
export function day(date) { const [y, m, d] = (date ?? "").split("-").map(Number); return y && m && d ? `${d} ${MONTHS[m - 1]} ${y}` : ""; }

/** 2026-12-30 00:12 as "30 Dec 2026, 00:12". */
export function moment(taken) { const [d, t] = (taken ?? "").split(" "); return [day(d), t].filter(Boolean).join(", "); }

export const fileName = (path) => path.split(/[\\/]/).pop();

/** Below this a value was not read clearly, and counts only after the person has looked at it. The program uses the same limit. */
export const SURE = 80;
export const isDoubtful = (r) => !!r && r.sure > 0 && r.sure < SURE && !r.checked && !r.was;

/** How the program came to a value. */
export const HOW = { typed: "typed", detected: "read automatically", confirmed: "confirmed by you", corrected: "corrected by you", direct: "straight from the source", inferred: "worked out", missing: "no value" };
export function came(r) {
  const { kind } = r.source;
  return kind === "typed" ? "typed" : r.value == null ? "missing" : r.was ? "corrected" : kind === "game" || kind === "service" ? "direct" : r.checked ? "confirmed" : "detected";
}

/** Where a value comes from. */
export function origin({ source }) {
  switch (source?.kind) {
    case "picture": return "Screenshot";
    case "ai": return `Screenshot, read by ${source.name}`;
    case "game": return source.name || "The game's files";
    case "file": case "service": return source.name;
    default: return "Typed";
  }
}

/**
 * Every state a statistic can be in. A missing value is never shown as zero.
 * unsupported: the game does not have it on this platform · empty: nothing entered or imported yet · missing: the source had no value
 * hidden · zero, verified, unverified: a value is there
 */
export function state(entry, supported = true) {
  if (!supported) return "unsupported";
  if (!entry?.now) return entry?.hidden ? "hidden" : "empty";
  if (entry.hidden) return "hidden";
  // an achievement or a car says enough with its name
  if (entry.now.value === null || entry.now.value === undefined) return !speaks(entry.group) ? "missing" : entry.now.checked ? "verified" : "unverified";
  return entry.now.checked ? (entry.now.value === 0 ? "zero" : "verified") : "unverified";
}
export const STATES = { unsupported: "This platform does not have it", empty: "Not entered yet", missing: "No value found", hidden: "Hidden", zero: "Zero, checked", verified: "Checked", unverified: "Not checked yet" };

/** A car or an achievement says enough with its name; a value beside it is only a detail. */
export const speaks = (group) => group === "vehicle" || group === "achievement";

export const hasValue = (e) => !!e?.now && !e.hidden && e.now.value !== null && e.now.value !== undefined;

/** A value as the cards show it: without a percent sign, like everything there. */
export const onCard = (value, kind, unit) => (kind === "percent" ? words(value, "number") : words(value, kind, unit));

/** A total as people read it: percentages with one digit after the point. */
export const total = (s) => words(s.kind === "percent" ? Math.round(s.total * 10) / 10 : s.total, s.kind, s.unit);

/** In place of a game's key: all games together. */
export const ALL = "all";

/** What stands on a card in place of the driver statistics: { title, lines }, or null for the driver statistics. */
export function cardGames(registry, racer, trading, totals) {
  const side = racer.card[trading ? "trading" : "info"];
  if (!side.on) return null;
  const lines = side.picks.map(({ game, entry }) => {
    if (game === ALL) { const s = totals?.sums.find((x) => x.id === entry); return s ? { name: s.name, game: "All games", value: onCard(s.kind === "percent" ? Math.round(s.total * 10) / 10 : s.total, s.kind, s.unit), key: ALL } : null; }
    const g = racer.games.find((x) => x.key === game), e = g?.entries.find((x) => x.key === entry);
    if (!hasValue(e)) return null;
    const { name, kind } = registry.about(g, e);
    return { name, game: registry.short(g), value: onCard(e.now.value, kind, e.now.unit), key: game };
  }).filter(Boolean);
  if (!lines.length) return null;
  const one = lines.every((l) => l.key === lines[0].key);
  return { title: one ? lines[0].game.toUpperCase() : "GAME STATISTICS", one, lines };
}

/** Today, as the files write it. */
export const today = () => { const d = new Date(); return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`; };

/** Gives an entry a typed value. What another source had said before is kept beside it, as the program does with imports. */
export function type(entry, value, unit) {
  const now = { value, unit, source: { kind: "typed" }, date: today(), checked: true }, old = entry.now;
  if (old && old.value !== null && old.value !== undefined && !(old.source.kind === "typed" && old.date === now.date) && (old.value !== value || (old.unit ?? "") !== (unit ?? ""))) keep(entry, old);
  entry.now = now;
}
const keep = (entry, reading) => { entry.others = [reading, ...(entry.others ?? []).filter((o) => !(o.value === reading.value && o.unit === reading.unit && JSON.stringify(o.source) === JSON.stringify(reading.source)))]; };

/** The entry with this key, made when it is not there yet. */
export function entryOf(game, key) {
  game.entries ??= [];
  let e = game.entries.find((x) => x.key === key);
  if (!e) game.entries.push(e = { key, group: "statistic" });
  return e;
}
export function freeKey(game) { for (let n = 1; ; n++) if (!game.entries?.some((e) => e.key === `own-${n}`)) return `own-${n}`; }
/** Takes values off both cards. */
export function unpick(racer, test) { for (const s of [racer.card.info, racer.card.trading]) s.picks = s.picks.filter((p) => !test(p)); }
export const gameOf = (racer, key) => racer.games.find((g) => g.key === key);
