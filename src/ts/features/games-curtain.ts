// The strip at the foot of /games/: the cast walking home (game/src/curtain.rs, a Journey scene). It is the home header's
// wasm with another scene picked, run as its own copy of the module, so the two never share state and the file comes from
// the cache for anyone who has seen home. Mounted by lazySection; the canvas is parked, never removed, on other pages.
// Decoration only: every game it links to has its card above, so it is hidden from assistive tech.

import { derive, hexToRgb } from "../lib/colour.js";
import { on } from "../lib/store.js";
import { onColours } from "../shell/drift.js";

type Curtain = {
  default(o: { module_or_path: WebAssembly.Module }): Promise<unknown>;
  set_palette(c: Float32Array): void;
  set_paused(p: boolean): void;
  set_reduced_motion(r: boolean): void;
  curtain_games(n: number): void;
  curtain_pointer(x: number, y: number): void;
  curtain_hit(x: number, y: number): string;
};
type Live = { module: Curtain; canvas: HTMLCanvasElement };

const W = 500, H = 100; // the scene's own size, as in curtain.rs
let instance: Promise<Live> | null = null;

function parking(): HTMLElement {
  let park = document.getElementById("curtain-park");
  if (!park) {
    park = document.createElement("div");
    park.id = "curtain-park";
    park.hidden = true;
    document.body.append(park);
  }
  return park;
}

// The header's rule: with navigator.gpu but no adapter, wgpu panics instead of falling back to WebGL2.
async function preferWorkingBackend(): Promise<void> {
  const gpu = (navigator as unknown as { gpu?: { requestAdapter(): Promise<unknown> } }).gpu;
  if (!gpu || (await gpu.requestAdapter().catch(() => null))) return;
  try {
    Object.defineProperty(Navigator.prototype, "gpu", { get: () => undefined, configurable: true });
  } catch {
    // the strip stays away
  }
}

async function start(): Promise<Live> {
  await preferWorkingBackend();
  const [module, compiled] = await Promise.all([
    import("/game/game.js?scene=curtain" as string) as Promise<Curtain>,
    WebAssembly.compileStreaming(fetch("/game/game_bg.wasm")),
  ]);
  const before = new Set(document.querySelectorAll("body > canvas"));
  // The engine appends its canvas to <body>, sized to the viewport, and focuses it: hold it off-screen, keep the page still.
  const focus = HTMLCanvasElement.prototype.focus;
  HTMLCanvasElement.prototype.focus = function () {};
  const holding = new MutationObserver((records) => {
    for (const n of records.flatMap((r) => [...r.addedNodes]))
      if (n instanceof HTMLCanvasElement && !before.has(n) && n.parentElement === document.body) {
        n.style.cssText += `;position:fixed;left:-10000px;top:0;width:${W * 2}px;height:${H * 2}px;visibility:hidden;`;
        holding.disconnect();
      }
  });
  holding.observe(document.body, { childList: true });
  let timer = 0;
  const ready = new Promise<HTMLCanvasElement>((resolve, reject) => {
    timer = window.setTimeout(() => reject(new Error("no first frame")), 20_000);
    addEventListener("curtain:first-frame", () => {
      const c = [...document.querySelectorAll<HTMLCanvasElement>("body > canvas")].find((x) => !before.has(x));
      if (!c) return;
      for (const p of ["position", "left", "top", "width", "height", "visibility", "cursor"]) c.style.removeProperty(p);
      c.id = "curtain-canvas";
      c.removeAttribute("tabindex");
      parking().append(c);
      resolve(c);
    }, { once: true });
  });
  ready.catch(() => {});
  const g = globalThis as { journeyScene?: string };
  try {
    g.journeyScene = "curtain"; // read once, by the module's start function
    try {
      await module.default({ module_or_path: compiled });
    } finally {
      delete g.journeyScene;
    }
    const buf = new Float32Array(18);
    onColours((c) => {
      const { hslAverage } = derive([c.primary, c.secondary, c.accent]);
      const rgb = [hexToRgb(c.primary), hexToRgb(c.secondary), hexToRgb(c.accent), hexToRgb(c.background), hexToRgb(c.accent), hslAverage];
      rgb.forEach((x, i) => buf.set([x.r / 255, x.g / 255, x.b / 255], i * 3));
      module.set_palette(buf);
    });
    return { module, canvas: await ready };
  } finally {
    clearTimeout(timer);
    HTMLCanvasElement.prototype.focus = focus;
    holding.disconnect();
  }
}

export function mount(host: HTMLElement): () => void {
  const stop = new AbortController();
  const { signal } = stop;
  const still = matchMedia("(prefers-reduced-motion: reduce)");
  let live: Live | null = null;
  let seen = false, covered = false;
  const pause = () => live?.module.set_paused(!seen || covered || document.body.classList.contains("bg-off"));
  const io = new IntersectionObserver(([e]) => {
    seen = e?.isIntersecting ?? true;
    pause();
  });
  io.observe(host);
  addEventListener("overlays", (e) => {
    covered = (e as CustomEvent<number>).detail > 0;
    pause();
  }, { signal });
  const offWallpaper = on("wallpaper", pause);
  const motion = () => live?.module.set_reduced_motion(still.matches);
  still.addEventListener("change", motion, { signal });

  const at = (e: PointerEvent | MouseEvent): [number, number] => {
    const r = live!.canvas.getBoundingClientRect();
    return [((e.clientX - r.left) / r.width) * W, ((e.clientY - r.top) / r.height) * H];
  };
  let named = ""; // on touch the first tap names a game, the second goes to it
  const leave = () => {
    live?.module.curtain_pointer(-1, -1);
    host.classList.remove("is-over");
  };
  const listen = () => {
    host.addEventListener("pointermove", (e) => {
      const p = at(e);
      live!.module.curtain_pointer(...p);
      host.classList.toggle("is-over", !!live!.module.curtain_hit(...p));
    }, { signal });
    host.addEventListener("pointerleave", (e) => { if (e.pointerType === "mouse") leave(); }, { signal });
    host.addEventListener("click", (e) => {
      const p = at(e);
      const id = live!.module.curtain_hit(...p);
      live!.module.curtain_pointer(...p);
      const touch = (e as PointerEvent).pointerType !== "mouse";
      if (!id) {
        named = "";
        if (touch) leave();
        return;
      }
      if (touch && named !== id) {
        named = id;
        return;
      }
      named = "";
      leave();
      if (location.hash === `#${id}`) dispatchEvent(new HashChangeEvent("hashchange"));
      else location.hash = id;
    }, { signal });
  };

  instance ??= start();
  const mine = instance;
  mine.then((got) => {
    if (signal.aborted) return;
    live = got;
    host.append(got.canvas);
    got.module.curtain_games(document.querySelectorAll("[data-gm-id]").length);
    motion();
    pause();
    listen();
    host.classList.add("is-live");
  }).catch((err) => {
    if (instance === mine) instance = null;
    console.warn("Games curtain unavailable:", err);
    host.classList.add("is-off");
  });

  return () => {
    stop.abort();
    io.disconnect();
    offWallpaper();
    host.classList.remove("is-live", "is-off", "is-over");
    if (!live) return;
    live.module.curtain_pointer(-1, -1);
    live.module.set_paused(true);
    parking().append(live.canvas);
  };
}
