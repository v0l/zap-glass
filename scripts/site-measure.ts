import { chromium, type Page } from "playwright-core";

const out = process.argv[2];
const url = process.argv[3] ?? "https://zap.stream/";
const sizes = [
  [1280, 800],
  [1920, 1080],
  [412, 900],
  [390, 844],
];

if (!out) throw new Error("usage: bun site-measure.ts <out dir> [url]");

type Box = { rect: number[]; text?: string; font?: string; color?: string; bg?: string; radius?: string; border?: string };

async function frame(page: Page): Promise<Record<string, Box>> {
  return page.evaluate(() => {
    const found: Record<string, Box> = {};
    const r1 = (v: number) => Math.round(v * 10) / 10;
    const add = (name: string, el: Element | null | undefined) => {
      if (!el) return;
      const r = el.getBoundingClientRect();
      const s = getComputedStyle(el);
      if (s.display === "none" || r.width === 0 || r.height === 0) return;
      const text = (el as HTMLElement).innerText?.trim();
      const widths = ["Top", "Right", "Bottom", "Left"].map(k => parseFloat((s as any)[`border${k}Width`]));
      found[name] = {
        rect: [r1(r.x), r1(r.y + scrollY), r1(r.width), r1(r.height)],
        text: text || undefined,
        font: text ? `${s.fontFamily.split(",")[0]} ${s.fontSize}/${s.lineHeight} ${s.fontWeight} ${s.letterSpacing}` : undefined,
        color: s.color,
        bg: s.backgroundColor === "rgba(0, 0, 0, 0)" ? undefined : s.backgroundColor,
        radius: s.borderRadius === "0px" ? undefined : s.borderRadius,
        border: widths.every(w => w === 0) ? undefined : `${widths.join(",")} ${s.borderBottomColor}`,
      };
    };
    const one = (q: string, root: ParentNode = document) => root.querySelector(q);
    const all = (q: string, root: ParentNode = document) => [...root.querySelectorAll(q)];

    const header = one("#root div.sticky")!;
    add("header", header);
    const [left, search, right] = [...header.children];
    add("header.menu", left.children.length > 1 ? left.children[0] : null);
    add("header.menu.icon", left.children.length > 1 ? one("svg", left.children[0]) : null);
    const home = left.children[left.children.length - 1];
    add("header.logo", home?.querySelector("svg"));
    add("header.wordmark", home?.querySelector("span"));
    add("header.search", search);
    add("header.search.input", one("input", search));
    add("header.search.icon", one("svg", search));
    add("header.flag", one(".fi", right));
    add("header.lang", one("b", right));
    add("header.login", one("button", right));

    const aside = one("aside.shrink-0");
    add("side", aside);
    all("nav a", aside ?? document.createElement("div")).forEach((a, i) => {
      add(`side.item.${i}`, a);
      add(`side.item.${i}.icon`, one("svg", a));
    });

    const main = one("main")!;
    const hero = one("section > a", main);
    add("hero", hero);
    if (hero) {
      add("hero.live", one("span.inline-flex", hero));
      add("hero.dot", one("span.inline-flex > span", hero));
      add("hero.title", one("h1", hero));
      all("p > span", hero).forEach((s, i) => add(`hero.meta.${i}`, s));
      add("hero.watch", one("span.shrink-0", hero));
      const zaps = hero.parentElement!.querySelector("aside");
      add("zaps", zaps);
      if (zaps) {
        add("zaps.label", one("h2", zaps));
        add("zaps.total", one("strong", zaps));
        add("zaps.sats", one("small", zaps));
        add("zaps.head", one("header", zaps));
        all("li", zaps).forEach((li, i) => {
          add(`zaps.row.${i}`, li);
          add(`zaps.row.${i}.who`, one("b", li));
          add(`zaps.row.${i}.sats`, one("span", li));
          add(`zaps.row.${i}.message`, one("q", li));
        });
      }
    }

    const tabs = one("nav.flex.gap-6", main);
    add("tabs", tabs);
    all("a", tabs ?? main).forEach((a, i) => add(`tabs.${i}`, a));

    all("h3", main)
      .map(h => h.closest("div.flex.gap-3.flex-col"))
      .forEach((card, i) => {
        if (!card) return;
        add(`card.${i}`, card);
        const thumb = one("a > div", card);
        add(`card.${i}.thumb`, thumb);
        const badges = thumb ? all("span.absolute > span", thumb) : [];
        badges.forEach(b => add(`card.${i}.${b.className.includes("text-primary") ? "zapped" : "status"}`, b));
        add(`card.${i}.placeholder`, thumb ? one(":scope > svg", thumb) : null);
        add(`card.${i}.title`, one("h3", card));
        add(`card.${i}.host`, one("h3 + span", card));
        const link = one("h3 + span > a", card);
        if (link && found[`card.${i}.host`]) found[`card.${i}.host`].color = getComputedStyle(link).color;
      });

    all("h2", main)
      .filter(h => !h.closest("aside"))
      .forEach((h, i) => add(`section.${i}`, h));
    all('a.group[href^="/category/"]', main).forEach((a, i) => {
      add(`category.${i}`, a);
      add(`category.${i}.cover`, a.children[0]);
      add(`category.${i}.badge`, one("div > span", a));
      add(`category.${i}.name`, a.children[1]?.children[0]);
      add(`category.${i}.sub`, a.children[1]?.children[1]);
    });
    add("page", one("#root > div > div"));
    return found;
  });
}

async function drawer(page: Page): Promise<Record<string, Box>> {
  return page.evaluate(() => {
    const found: Record<string, Box> = {};
    const add = (name: string, el: Element | null | undefined) => {
      if (!el) return;
      const r = el.getBoundingClientRect();
      const s = getComputedStyle(el);
      found[name] = {
        rect: [r.x, r.y, r.width, r.height].map(v => Math.round(v * 10) / 10),
        color: s.color,
        bg: s.backgroundColor,
        radius: s.borderRadius,
      };
    };
    const panel = [...document.body.children].map(c => c.querySelector("div.h-\\[100dvh\\]")).find(Boolean);
    add("drawer", panel);
    add("drawer.close", panel?.querySelector("button"));
    add("drawer.close.icon", panel?.querySelector("button svg"));
    [...(panel?.querySelectorAll("nav a") ?? [])].forEach((a, i) => {
      add(`drawer.item.${i}`, a);
      add(`drawer.item.${i}.icon`, a.querySelector("svg"));
    });
    return found;
  });
}

async function profiles(events: any[]): Promise<any[]> {
  const have = new Set(events.filter(e => e.kind === 0).map(e => e.pubkey));
  const need = new Set<string>();
  for (const e of events.filter(e => e.kind === 30311)) {
    const host = e.tags.find((t: string[]) => t[0] === "p" && t[3]?.toLowerCase() === "host")?.[1] ?? e.pubkey;
    if (!have.has(host)) need.add(host);
  }
  for (const e of events.filter(e => e.kind === 9735)) {
    try {
      const from = JSON.parse(e.tags.find((t: string[]) => t[0] === "description")[1]).pubkey;
      if (!have.has(from)) need.add(from);
    } catch {}
  }
  const found = new Map<string, any>();
  await Promise.all(
    ["wss://purplepag.es", "wss://relay.damus.io", "wss://nos.lol", "wss://relay.primal.net", "wss://relay.snort.social"].map(
      relay =>
        new Promise<void>(done => {
          const ws = new WebSocket(relay);
          const end = () => {
            ws.close();
            done();
          };
          setTimeout(end, 6000);
          ws.onerror = end;
          ws.onopen = () => ws.send(JSON.stringify(["REQ", "p", { kinds: [0], authors: [...need] }]));
          ws.onmessage = m => {
            const [kind, , e] = JSON.parse(String(m.data));
            if (kind === "EOSE") return end();
            if (kind === "EVENT" && (found.get(e.pubkey)?.created_at ?? 0) < e.created_at) found.set(e.pubkey, e);
          };
        }),
    ),
  );
  return [...events, ...found.values()];
}

function wanted(events: any[]): any[] {
  const tag = (e: any, k: string) => e.tags.find((t: string[]) => t[0] === k)?.[1];
  const newest = new Map<string, any>();
  for (const e of events.filter(e => e.kind === 30311 || e.kind === 1053).sort((a, b) => a.created_at - b.created_at))
    newest.set(`${e.kind}:${e.pubkey}:${tag(e, "d") ?? e.id}`, e);
  const live = [...newest.values()].filter(e => e.kind === 1053 || tag(e, "status") === "live");
  const zaps = events.filter(e => e.kind === 9735);
  const people = new Set<string>();
  for (const e of live) {
    people.add(e.pubkey);
    for (const t of e.tags) if (t[0] === "p") people.add(t[1]);
  }
  for (const z of zaps) {
    try {
      people.add(JSON.parse(tag(z, "description")).pubkey);
    } catch {}
  }
  const profiles = events.filter(e => e.kind === 0 && people.has(e.pubkey));
  return [...live, ...profiles, ...zaps];
}

const browser = await chromium.launch({ args: ["--font-render-hinting=none"] });
const page = await browser.newPage({ viewport: { width: sizes[0][0], height: sizes[0][1] } });
const events = new Map<string, any>();
const sockets = new Set<string>();
page.on("websocket", ws => sockets.add(ws.url()));
page.on("websocket", ws =>
  ws.on("framereceived", f => {
    try {
      const m = JSON.parse(f.payload.toString());
      if (m[0] === "EVENT") events.set(m[2].id, m[2]);
    } catch {}
  }),
);
await page.goto(url, { waitUntil: "load" });
const seeded = await page.locator("#ssr-data").textContent();
const collect = (v: any) => {
  if (Array.isArray(v)) return v.forEach(collect);
  if (!v || typeof v !== "object") return;
  if (typeof v.id === "string" && typeof v.kind === "number" && Array.isArray(v.tags)) {
    events.set(v.id, v);
    return;
  }
  Object.values(v).forEach(collect);
};
collect(JSON.parse(seeded ?? "{}"));
await page.waitForTimeout(15000);
const measured: Record<string, Record<string, Box>> = {};
const shown = [...events.values()];
const now = Math.floor(Date.now() / 1000);
for (const [w, h] of sizes) {
  await page.setViewportSize({ width: w, height: h });
  await page.waitForTimeout(1500);
  await page.evaluate(() => scrollTo(0, 0));
  const boxes = await frame(page);
  await page.screenshot({ path: `${out}/site-${w}x${h}.png` });
  await page.screenshot({ path: `${out}/site-${w}x${h}-full.png`, fullPage: true });
  if (w < 1280) {
    await page.locator("#root div.sticky a").first().click();
    await page.waitForTimeout(600);
    Object.assign(boxes, await drawer(page));
    await page.screenshot({ path: `${out}/site-${w}x${h}-drawer.png` });
    await page.locator("body > div div.h-\\[100dvh\\] button").first().click();
    await page.waitForTimeout(600);
  }
  measured[`${w}x${h}`] = boxes;
  console.log(w, h, Object.keys(boxes).length);
}
await Bun.write(`${out}/site_boxes.json`, JSON.stringify({ now, sizes: measured }, null, 1) + "\n");
await Bun.write(`${out}/site_events.json`, JSON.stringify(await profiles(wanted(shown))) + "\n");

const symbols = ["signal", "play-circle", "film", "grid", "search", "hamburger", "x", "zap-filled", "clapperboard"];
const spriteHref = await page.locator("#root div.sticky svg use").first().getAttribute("href");
const sprite = await (await fetch(new URL(spriteHref!.split("#")[0], url))).text();
for (const name of symbols) {
  const m = sprite.match(new RegExp(`<symbol id="${name}"([^>]*)>([\\s\\S]*?)</symbol>`));
  if (!m) throw new Error(`no icon ${name}`);
  await Bun.write(`${out}/icons/${name}.svg`, `<svg xmlns="http://www.w3.org/2000/svg"${m[1]}>${m[2].replaceAll("currentColor", "#fff")}</svg>\n`);
}
await page.setViewportSize({ width: 1280, height: 800 });
const logo = await page.locator('#root div.sticky svg[viewBox="0 0 33 23"]').evaluate(e => e.innerHTML);
await Bun.write(`${out}/icons/logo.svg`, `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 33 23">${logo.replaceAll("currentColor", "#fff")}</svg>\n`);
const flag = await page.locator("#root div.sticky .fi").evaluate(e => getComputedStyle(e).backgroundImage.slice(5, -2));
await Bun.write(`${out}/icons/flag-us.svg`, await (await fetch(flag)).text());
await Bun.write(`${out}/all_events.json`, JSON.stringify([...events.values()]));
await Bun.write(`${out}/sockets.json`, JSON.stringify([...sockets]));
await browser.close();
