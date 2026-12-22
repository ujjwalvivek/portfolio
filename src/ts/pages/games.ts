// Games. Zola renders every card, link and count from data/games.toml; this module only:
//   filters the cards (--all, --browser, --desktop), keeping the choice in ?filter= as Projects does;
//   plays the clips: the lead's while it is on screen, a card's while it is hovered or focused, and with Autoplay on every
//   one on screen (on touch, where it starts on, the one nearest the middle). A clip is not requested before it is first
//   played, and none play under reduced motion unless Autoplay was turned on by hand;
//   deals Random like a shuffled deck: no game again until the others have been opened;
//   brings in the strip at the foot, the cast walking home, as it nears;
//   opens Play in the page's player, at /games/?play=<id>, and marks the card named in the hash.

import { closePlayer, openPlayer } from "../features/game-player.js";
import { lazySection } from "../lib/lazy.js";
import { load, save } from "../lib/store.js";

type Filter = "all" | "browser" | "desktop";
const FILTERS: readonly Filter[] = ["all", "browser", "desktop"];
const isFilter = (v: string | null | undefined): v is Filter => !!v && (FILTERS as readonly string[]).includes(v);

function setParam(name: string, value: string | null): void {
  const url = new URL(location.href);
  if (value) url.searchParams.set(name, value);
  else url.searchParams.delete(name);
  if (url.href !== location.href) history.replaceState(history.state, "", url.href);
}

export function mount(root: HTMLElement): () => void {
  const section = root.querySelector<HTMLElement>("[data-gm]");
  if (!section) return () => {};
  const stop = new AbortController();
  const { signal } = stop;
  const cards = [...section.querySelectorAll<HTMLElement>("[data-gm-id]")];
  const tiers = [...section.querySelectorAll<HTMLElement>("[data-gm-tier]")];
  const filters = [...section.querySelectorAll<HTMLButtonElement>("[data-gm-filter]")];
  const byId = (id: string | null) => (id ? cards.find((c) => c.dataset.gmId === id) : undefined);
  const playKey = (card?: HTMLElement) => card?.querySelector<HTMLAnchorElement>("a.is-play[data-gm-play]") ?? null;

  // Filter
  const apply = (filter: Filter) => {
    let shown = 0;
    for (const card of cards) {
      card.hidden = filter !== "all" && !(card.dataset.gmOn ?? "").split(" ").includes(filter);
      if (!card.hidden) shown++;
    }
    for (const tier of tiers) tier.hidden = !tier.querySelector("[data-gm-id]:not([hidden])");
    for (const b of filters) b.setAttribute("aria-pressed", String(b.dataset.gmFilter === filter));
    const text = (sel: string, value: string) => {
      const el = section.querySelector(sel);
      if (el) el.textContent = value;
    };
    text("[data-gm-active]", filter);
    text("[data-gm-count]", String(shown));
    text("[data-gm-end-count]", String(shown));
    setParam("filter", filter === "all" ? null : filter);
  };

  // Clips
  const still = matchMedia("(prefers-reduced-motion: reduce)");
  const touch = matchMedia("(hover: none) and (pointer: coarse)").matches;
  const autoKey = section.querySelector<HTMLButtonElement>("[data-gm-auto]");
  let chosen = load<boolean | null>("games-autoplay", null); // null until the key is pressed once
  const auto = () => chosen ?? (touch && !still.matches);
  let covered = false; // an overlay is open
  const onScreen = new Set<HTMLElement>(), pointed = new Set<HTMLElement>();
  const wanted = new Set<HTMLElement>();
  const video = (card: HTMLElement) => card.querySelector<HTMLVideoElement>(".gm-media video");
  const sync = (card: HTMLElement) => {
    if (!("gmClip" in card.dataset)) return;
    const on = wanted.has(card) && !covered && (!still.matches || chosen === true);
    let v = video(card);
    if (!on) {
      v?.pause();
      if (!wanted.has(card)) v?.classList.remove("is-on");
      return;
    }
    if (!v) {
      v = document.createElement("video");
      v.muted = v.loop = v.playsInline = true;
      v.src = `${section.dataset.gmMedia}/${card.dataset.gmId}.mp4`;
      card.querySelector(".gm-media")!.append(v);
    }
    const clip = v;
    clip.play().then(() => wanted.has(card) && clip.classList.add("is-on"), () => {}); // refused or cut short: the picture stays
  };
  const lead = section.querySelector<HTMLElement>(".is-lead [data-gm-id]");
  const decide = (card: HTMLElement) => {
    const on = pointed.has(card) || (onScreen.has(card) && (card === lead || auto()));
    if (on === wanted.has(card)) return;
    if (on) wanted.add(card);
    else wanted.delete(card);
    sync(card);
  };
  const mark = (set: Set<HTMLElement>, card: HTMLElement, on: boolean) => {
    if (on) set.add(card);
    else set.delete(card);
    decide(card);
  };
  const want = (card: HTMLElement, on: boolean) => mark(pointed, card, on);
  const showAuto = () => autoKey?.setAttribute("aria-checked", String(auto()));
  showAuto();
  // On touch the middle third of the screen decides.
  const seen = new IntersectionObserver(
    (entries) => entries.forEach((e) => mark(onScreen, e.target as HTMLElement, e.isIntersecting)),
    { rootMargin: touch ? "-34% 0px -34% 0px" : "0px" },
  );
  for (const card of cards) {
    seen.observe(card);
    if (touch || card === lead) continue;
    card.addEventListener("pointerenter", () => want(card, true), { signal });
    card.addEventListener("pointerleave", () => want(card, card.contains(document.activeElement)), { signal });
    card.addEventListener("focusin", () => want(card, true), { signal });
    card.addEventListener("focusout", (e) => want(card, card.contains(e.relatedTarget as Node | null) || card.matches(":hover")), { signal });
  }
  still.addEventListener("change", () => {
    showAuto();
    cards.forEach(decide);
    cards.forEach(sync);
  }, { signal });
  addEventListener("overlays", (e) => {
    covered = (e as CustomEvent<number>).detail > 0;
    cards.forEach(sync);
  }, { signal });

  // Player
  const dealt = () => load<string[]>("games-dealt", []); // opened since the deck was last shuffled, newest last
  const deal = (deck: HTMLElement[]) => {
    const old = dealt();
    let left = deck.filter((c) => !old.includes(c.dataset.gmId!));
    if (!left.length) {
      const ids = deck.map((c) => c.dataset.gmId!), last = old.filter((d) => ids.includes(d)).at(-1);
      save("games-dealt", old.filter((d) => !ids.includes(d)));
      left = deck.length > 1 ? deck.filter((c) => c.dataset.gmId !== last) : deck;
    }
    return left[Math.floor(Math.random() * left.length)];
  };
  const play = (card?: HTMLElement) => {
    const key = playKey(card);
    if (!card || !key) return;
    const id = card.dataset.gmId!;
    save("games-dealt", [...dealt().filter((d) => d !== id), id]);
    setParam("play", id);
    openPlayer({
      url: key.href, title: key.dataset.gmTitle ?? "", keys: key.dataset.gmKeys ?? "", gpu: "gmGpu" in key.dataset,
      closed: () => { if (!signal.aborted) setParam("play", null); },
    });
  };
  section.addEventListener("click", (e) => {
    const at = e.target as Element;
    const filter = at.closest<HTMLElement>("[data-gm-filter]")?.dataset.gmFilter;
    if (isFilter(filter)) return apply(filter);
    if (at.closest("[data-gm-random]")) {
      const open = cards.filter((c) => !c.hidden && playKey(c));
      return play(deal(open.length ? open : cards.filter(playKey)));
    }
    if (at.closest("[data-gm-auto]")) {
      chosen = !auto();
      save("games-autoplay", chosen);
      showAuto();
      cards.forEach(decide);
      cards.forEach(sync);
      return;
    }
    const link = at.closest<HTMLAnchorElement>("a[data-gm-play]");
    if (!link || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    e.preventDefault();
    play(link.closest<HTMLElement>("[data-gm-id]") ?? undefined);
  }, { signal });

  const target = () => {
    const card = byId(decodeURIComponent(location.hash.slice(1)));
    for (const c of cards) c.classList.toggle("is-target", c === card);
    if (!card) return;
    if (card.hidden) apply("all");
    card.scrollIntoView({ block: "center", behavior: "instant" });
  };
  addEventListener("hashchange", target, { signal });

  const foot = section.querySelector<HTMLElement>("[data-gm-curtain]");
  const dropFoot = foot ? lazySection(foot, "/js/features/games-curtain.js") : () => {};

  const query = new URLSearchParams(location.search);
  const filter = query.get("filter");
  if (isFilter(filter) && filter !== "all") apply(filter);
  if (location.hash) target();
  if (query.has("play")) {
    const card = byId(query.get("play"));
    if (playKey(card)) {
      card!.scrollIntoView({ block: "center", behavior: "instant" });
      play(card);
    } else setParam("play", null);
  }

  return () => {
    stop.abort();
    dropFoot();
    seen.disconnect();
    for (const card of cards) {
      const v = video(card);
      v?.pause();
      v?.removeAttribute("src");
      v?.load();
    }
    closePlayer();
  };
}
