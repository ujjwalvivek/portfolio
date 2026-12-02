// About: Strata, my git history as a self-building city (claude.proj/strata, a Journey scene). Mounted by lazySection
// as the box nears the viewport. Like the home header (shell/game.ts) the engine is a document-wide singleton: its
// canvas is moved into the box while About is shown and parked (hidden, paused, never removed: removing a wgpu canvas
// kills its surface) on any other page. It takes the page's drifting palette through site_palette, so it drifts too.

import { derive, hexToRgb } from "../lib/colour.js";
import { onColours } from "../shell/drift.js";

type StrataModule = {
  default(): Promise<unknown>;
  boot(json: string): void;
  mode(m: string): void;
  site_palette(c: Float32Array): void;
  pause(p: boolean): void;
  hud(): string;
};

const URL_JS = "/strata/city.js";
const URL_DATA = "/strata/city.json";
const READY_EVENT = "strata:first-frame";

let instance: Promise<{ module: StrataModule; canvas: HTMLCanvasElement }> | null = null;
let unsubscribe: () => void = () => {};

function parking(): HTMLElement {
  let park = document.getElementById("strata-park");
  if (!park) {
    park = document.createElement("div");
    park.id = "strata-park";
    park.hidden = true;
    document.body.append(park);
  }
  return park;
}

// The header's rule: with navigator.gpu but no adapter, wgpu panics instead of falling back to WebGL2.
async function preferWorkingBackend(): Promise<void> {
  const gpu = (navigator as unknown as { gpu?: { requestAdapter(): Promise<unknown> } }).gpu;
  if (!gpu) return;
  if (await gpu.requestAdapter().catch(() => null)) return;
  try {
    Object.defineProperty(Navigator.prototype, "gpu", { get: () => undefined, configurable: true });
  } catch {
    // the box says the scene is unavailable
  }
}

function start(): Promise<{ module: StrataModule; canvas: HTMLCanvasElement }> {
  // Every canvas already in <body> belongs to someone else; the new one is the city's.
  const before = new Set(document.querySelectorAll("body > canvas"));
  const focus = HTMLCanvasElement.prototype.focus;
  HTMLCanvasElement.prototype.focus = function () {};
  // Until it reaches the box, hold the fresh canvas fixed and off-screen at the scene's size so the page never moves.
  const holding = new MutationObserver((records) => {
    for (const r of records)
      for (const n of r.addedNodes)
        if (n instanceof HTMLCanvasElement && !before.has(n) && n.parentElement === document.body) {
          n.style.cssText += ";position:fixed;left:-10000px;top:0;width:640px;height:360px;visibility:hidden;";
          holding.disconnect();
        }
  });
  holding.observe(document.body, { childList: true });
  const ready = new Promise<HTMLCanvasElement>((resolve) => {
    addEventListener(
      READY_EVENT,
      () => {
        const found = [...document.querySelectorAll<HTMLCanvasElement>("body > canvas")].find((c) => !before.has(c));
        if (!found) return;
        for (const prop of ["position", "left", "top", "width", "height", "visibility", "cursor"]) found.style.removeProperty(prop);
        found.id = "strata-canvas";
        found.removeAttribute("tabindex");
        found.setAttribute("aria-hidden", "true");
        found.blur();
        parking().append(found);
        resolve(found);
      },
      { once: true },
    );
  });
  const done = (async () => {
    try {
      await preferWorkingBackend();
      const module = (await import(URL_JS)) as StrataModule;
      const json = await (await fetch(URL_DATA)).text();
      await module.default();
      module.boot(json);
      // No plate in the scene: the date sits in the caption bar, the timeline strip stays at the bottom.
      module.mode("kiosk");
      const buf = new Float32Array(18);
      unsubscribe = onColours((c) => {
        const { hslAverage } = derive([c.primary, c.secondary, c.accent]);
        const rgb = [hexToRgb(c.primary), hexToRgb(c.secondary), hexToRgb(c.accent), hexToRgb(c.background), hexToRgb(c.accent), hslAverage];
        rgb.forEach((x, i) => buf.set([x.r / 255, x.g / 255, x.b / 255], i * 3));
        module.site_palette(buf);
      });
      const canvas = await ready;
      return { module, canvas };
    } finally {
      HTMLCanvasElement.prototype.focus = focus;
      holding.disconnect();
    }
  })();
  done.catch(() => {
    instance = null;
  });
  return done;
}

export function mount(host: HTMLElement): () => void {
  const box = host.querySelector<HTMLElement>("[data-ab-strata-host]");
  if (!box) return () => {};
  let left = false;
  let seen = true;
  let live: { module: StrataModule; canvas: HTMLCanvasElement } | null = null;

  // Paused while the box is scrolled out of view, as well as when About is left.
  const io = new IntersectionObserver(([e]) => {
    seen = e?.isIntersecting ?? true;
    live?.module.pause(!seen);
  });
  io.observe(box);

  // The bar's date follows the scene.
  const dateEl = host.querySelector<HTMLElement>("[data-ab-strata-date]");
  let lastDate = "";
  const tick = setInterval(() => {
    if (!live || !seen || !dateEl) return;
    try {
      const h = JSON.parse(live.module.hud() || "null") as { date?: string; ended?: boolean } | null;
      const text = h?.date ? (h.ended ? `today · ${h.date}` : h.date) : "";
      if (text !== lastDate) dateEl.textContent = lastDate = text;
    } catch {
      // a frame without a HUD yet
    }
  }, 250);

  instance ??= start();
  instance
    .then((got) => {
      if (left) return;
      live = got;
      box.append(got.canvas);
      got.module.pause(!seen);
      host.classList.add("is-live");
    })
    .catch((err) => {
      console.warn("Strata scene unavailable:", err);
      if (!left) host.classList.add("is-off");
    });

  return () => {
    left = true;
    clearInterval(tick);
    io.disconnect();
    host.classList.remove("is-live", "is-off");
    if (live) {
      live.module.pause(true);
      parking().append(live.canvas);
    }
  };
}

// Kept for the life of the document: the palette subscription follows the singleton, not a mount.
export function dispose(): void {
  unsubscribe();
}
