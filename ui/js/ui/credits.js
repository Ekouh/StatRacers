// Who made what. The licences of the symbols and flags ask for this.
import { question } from "./messages.js";

export const showCredits = () => question({
  title: "Credits",
  text: ["StatRacers is created and developed by Lily Yoshimi & Ekouh."],
  list: [
    "Trait and statistic symbols: game-icons.net and its artists, licensed CC BY 3.0. Recolored for the cards.",
    "Flags: flag-icons by Panayiotis Lipiridis, MIT License.",
    "Card lettering: Pro Racing typeface.",
    "Built with Rust, tao, wry, rfd and serde (MIT or Apache 2.0) and Microsoft Edge WebView2.",
  ],
  buttons: [{ label: "Close", value: true }],
});
