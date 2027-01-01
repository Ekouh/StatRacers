// The ways to every page about games. Each opens its page and returns it.
import { gameOf } from "../../core/games.js";
import { AccountsPage, importAll } from "./accounts.js";
import { Fresh, offer } from "./adding.js";
import { gameGuide } from "./howto.js";
import { ImportPage } from "./importing.js";
import { AddGamePage, GamePage } from "./profile.js";
import { Accounts } from "./refreshing.js";
import { CardPage, PersonPage, PortfolioPage } from "./together.js";

/** `program`: what the program remembers about itself, see `system.rs`. */
export function gamePages(store, actions, program) {
  const open = (page) => { actions.openPage(page); return page; };
  return {
    /** The first game of someone without an account begins with the offer to link one. */
    addGame: async () => { if (await offer(store, actions, program)) open(new AddGamePage(store, actions)); },
    game: (key, at) => open(new GamePage(store, actions, key, at)),
    /** How to get the numbers out of a game that is in the list. */
    guide: (key) => { const g = gameOf(store.racer, key); if (g) gameGuide(store, { ...g, name: store.registry.title(g) }); },
    importing: (key) => open(new ImportPage(store, actions, key)),
    portfolio: () => open(new PortfolioPage(store, actions)),
    onCards: () => open(new CardPage(store, actions)),
    person: () => open(new PersonPage(store, actions)),
    /** How the linked accounts stand; their page can begin at one of them. */
    linked: new Accounts(store),
    accounts: (up, at, more) => open(new AccountsPage(store, actions, up, at, more)),
    /** Brings every racing game these accounts have; without `ids`, those of all accounts. */
    importAll: (ids) => importAll(store, actions, ids),
    /** A game that was added without data, until its pages are left. */
    fresh: new Fresh(store, actions),
  };
}
