// The player on /games/: a game in the shell's overlay. Each game stays deployed where it is and runs here in a frame, so
// adding one never means moving it. The games live on subdomains of this site, so they keep the same saves either way.
// Keys go to the game while it has focus, Esc included (most of them pause on it); the ESC key in the title bar closes.

import { closeOverlay, openOverlay } from "../shell/overlay.js";

export type Game = { url: string; title: string; keys: string; gpu: boolean; closed(): void };
const ID = "game-player";

export function closePlayer(): void {
  closeOverlay(ID);
}

export function openPlayer(game: Game): void {
  closePlayer();
  const frame = document.createElement("iframe");
  openOverlay({
    id: ID,
    title: game.title,
    icon: "/icons.svg#ri-gamepad-fill",
    build(body) {
      const card = body.parentElement!;
      card.classList.add("gm-player-card");
      body.classList.add("gm-player");

      const out = document.createElement("a");
      out.className = "chip";
      out.href = game.url;
      out.target = "_blank";
      out.rel = "noopener";
      out.textContent = "open in new tab";
      card.querySelector(".overlay-head button.chip")!.before(out);

      // an honest wait: it says so only until the game's page is in
      const note = document.createElement("p");
      note.className = "gm-player-note";
      note.setAttribute("role", "status");
      note.textContent = game.gpu && !("gpu" in navigator) ? "this one needs WebGPU, which this browser does not have" : `loading ${game.title}`;
      frame.title = game.title;
      frame.allow = "autoplay; fullscreen; gamepad; clipboard-write";
      frame.src = game.url;
      frame.addEventListener("load", () => {
        note.remove();
        frame.focus();
      });
      body.append(note, frame);
      return () => {
        frame.remove();
        game.closed();
      };
    },
    foot(foot) {
      foot.classList.add("gm-player-foot");
      const keys = document.createElement("span");
      keys.className = "gm-player-keys";
      keys.textContent = keys.title = game.keys;
      const full = document.createElement("button");
      full.type = "button";
      full.className = "chip";
      full.textContent = "fullscreen";
      full.addEventListener("click", () => {
        void frame.requestFullscreen?.().then(() => frame.focus(), () => {});
      });
      foot.append(keys);
      if (document.fullscreenEnabled) foot.append(full);
    },
  });
}
