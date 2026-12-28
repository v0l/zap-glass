import { chromium, type Browser, type Page } from "playwright-core";
import { finalizeEvent, generateSecretKey, getPublicKey } from "nostr-tools/pure";
import { decode } from "nostr-tools/nip19";
import { PAGES, type Spec } from "./site-pages";
import { BOX, type Box } from "./site-box";
import { TITLES, commentsOn, onlyThese, videoEvents, watchPath } from "./site-videos";

const SIZES = [
  [1280, 800],
  [1920, 1080],
  [412, 900],
  [390, 844],
] as const;

const KEPT_KINDS = [0, 21, 22, 1053, 1311, 9041, 9735, 10312, 30311, 30315, 34235, 34236];
const PER_KIND = 60;
const UNCAPPED = [9735];

function throwawaySession(): { viewer: string; session: string } {
  const key = generateSecretKey();
  const viewer = getPublicKey(key);
  return { viewer, session: JSON.stringify({ type: "private-key", pubkey: viewer, privateKey: Buffer.from(key).toString("hex") }) };
}

function collect(v: any, into: Map<string, any>) {
  if (!v || typeof v !== "object") return;
  if (typeof v.id === "string" && typeof v.kind === "number" && Array.isArray(v.tags)) {
    into.set(v.id, v);
    return;
  }
  Object.values(v).forEach(x => collect(x, into));
}

const isLive = (e: any) => e.kind === 30311 && e.tags.some((t: string[]) => t[0] === "status" && t[1] === "live");

function latest(events: any[]): any[] {
  const held = new Map<string, any>();
  for (const e of events) {
    const replaceable = e.kind === 0 || (e.kind >= 30000 && e.kind < 40000);
    const key = replaceable ? address(e) : e.id;
    const old = held.get(key);
    if (!old || old.created_at < e.created_at) held.set(key, e);
  }
  return [...held.values()];
}

const address = (e: any) => `${e.kind}:${e.pubkey}:${e.tags.find((t: string[]) => t[0] === "d")?.[1] ?? ""}`;

const PICTOGRAPHS = /\p{Extended_Pictographic}\uFE0F?\s*/gu;

const unpictured = (e: any) => ({
  ...e,
  tags: e.tags.map((t: string[]) => (t[0] === "title" ? [t[0], t[1].replace(PICTOGRAPHS, "")] : t)),
});

async function unpicture(page: Page) {
  await page.evaluate(source => {
    const pictographs = new RegExp(source, "gu");
    const walker = document.createTreeWalker(document.querySelector("main")!, NodeFilter.SHOW_TEXT);
    while (walker.nextNode()) {
      const text = walker.currentNode.textContent!;
      if (text.search(pictographs) >= 0) walker.currentNode.textContent = text.replace(pictographs, "");
    }
  }, PICTOGRAPHS.source);
}

function shownEvents(seen: any[], body: string, spec: Spec): any[] {
  const events = latest(seen).map(e => (spec.plain ? unpictured(e) : e));
  const zapped = new Set(events.filter(e => e.kind === 9735).map(e => e.tags.find((t: string[]) => t[0] === "a")?.[1]));
  const text = (e: any) => [e.tags.find((t: string[]) => t[0] === "title")?.[1], e.content].filter(Boolean);
  const counts = new Map<number, number>();
  const kept = events.filter(e => {
    if (e.kind === 0 || !KEPT_KINDS.includes(e.kind)) return false;
    if ((spec.keepLive && isLive(e)) || (spec.keepZapped && e.kind === 30311 && zapped.has(address(e)))) return true;
    const shown = [1311, 9041, 9735].includes(e.kind) || text(e).some(s => body.includes(s.slice(0, 24)));
    if (!shown || (!UNCAPPED.includes(e.kind) && (counts.get(e.kind) ?? 0) >= PER_KIND)) return false;
    counts.set(e.kind, (counts.get(e.kind) ?? 0) + 1);
    return true;
  });
  const people = new Set(kept.flatMap(e => [e.pubkey, ...e.tags.filter((t: string[]) => t[0] === "p").map((t: string[]) => t[1])]));
  return [...kept, ...events.filter(e => e.kind === 0 && people.has(e.pubkey))];
}

async function neutralise(page: Page, selectors: string[]): Promise<number> {
  return page.evaluate(
    selectors =>
      Math.max(
        ...selectors.map(q => {
          const found = [...document.querySelectorAll(q)];
          found.forEach((el, i) => {
            const text = `message ${i + 1}`;
            const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
            while (walker.nextNode()) {
              if (!walker.currentNode.textContent?.trim()) continue;
              walker.currentNode.textContent = text;
            }
          });
          return found.length;
        }),
      ),
    selectors,
  );
}

function chatEvents(url: string, count: number) {
  const address = decode(url.split("/").pop()!);
  if (address.type !== "naddr") throw new Error(`no stream address in ${url}`);
  const key = generateSecretKey();
  const now = Math.floor(Date.now() / 1000);
  const { kind, identifier } = address.data;
  const a = `${kind}:${getPublicKey(key)}:${identifier}`;
  const stream = finalizeEvent(
    { kind, created_at: now - 3600, content: "", tags: [["d", identifier], ["title", TITLES[0]], ["status", "live"]] },
    key,
  );
  const messages = Array.from({ length: count }, (_, i) =>
    finalizeEvent({ kind: 1311, created_at: now - 60 * (i + 1), content: `message ${i + 1}`, tags: [["a", a]] }, key),
  );
  return [stream, ...messages];
}

async function measurePage(browser: Browser, out: string, name: string, spec: Spec, url: string) {
  const context = await browser.newContext({ viewport: { width: SIZES[0][0], height: SIZES[0][1] } });
  const page = await context.newPage();
  const who = spec.signedIn ? throwawaySession() : undefined;
  if (who) await page.addInitScript(s => localStorage.setItem("session", s), who.session);
  await page.addInitScript(BOX);
  const replayed = spec.replay ? await Bun.file(`${out}/${name}.events.json`).json() : undefined;
  const videos = spec.videoKind ? videoEvents(spec.videoKind, TITLES.length) : undefined;
  if (videos && spec.watch) {
    url = `https://zap.stream${watchPath(videos[1])}`;
    videos.push(...commentsOn(videos[1]));
  }
  const mocked = videos ?? replayed;
  if (mocked) await onlyThese(page, mocked);
  const events = new Map<string, any>();
  page.on("websocket", ws =>
    ws.on("framereceived", f => {
      try {
        const m = JSON.parse(f.payload.toString());
        if (m[0] === "EVENT") events.set(m[2].id, m[2]);
      } catch {}
    }),
  );
  const sizes: Record<string, Record<string, Box>> = {};
  const texts: string[] = [];
  let neutralised = 0;
  for (const [w, h] of SIZES) {
    await page.setViewportSize({ width: w, height: h });
    await page.goto(url, { waitUntil: "load" });
    await page.waitForTimeout(9000);
    const seeded = page.locator("#ssr-data");
    if (await seeded.count()) collect(JSON.parse((await seeded.textContent()) || "{}"), events);
    for (const c of spec.clicks ?? []) {
      await page.locator(c).first().click({ timeout: 5000 }).catch(() => console.log(name, `${w}x${h}`, "no click", c));
      await page.waitForTimeout(1500);
    }
    if (spec.plain) await unpicture(page);
    if (spec.neutral) neutralised = Math.max(neutralised, await neutralise(page, spec.neutral));
    const boxes = await page.evaluate(
      ({ parts, groups }) => {
        const box = (window as any).siteBox;
        const found: Record<string, unknown> = {};
        const add = (key: string, el: Element) => {
          const b = box(el);
          if (b) found[key] = b;
          const link = key.endsWith(".host") ? el.querySelector("a") : null;
          if (b && link) b.color = getComputedStyle(link).color;
        };
        for (const [key, q] of Object.entries(parts)) {
          const all = [...document.querySelectorAll(q)].slice(0, 20);
          all.forEach((el, i) => add(all.length > 1 ? `${key}.${i}` : key, el));
        }
        for (const [key, [root, subs]] of Object.entries(groups)) {
          [...document.querySelectorAll(root)].slice(0, 8).forEach((el, i) => {
            add(`${key}.${i}`, el);
            for (const [sub, q] of Object.entries(subs)) {
              const all = [...el.querySelectorAll(q)].slice(0, 8);
              all.forEach((e, j) => add(all.length > 1 ? `${key}.${i}.${sub}.${j}` : `${key}.${i}.${sub}`, e));
            }
          });
        }
        return found as Record<string, any>;
      },
      { parts: spec.parts ?? {}, groups: spec.groups ?? {} },
    );
    sizes[`${w}x${h}`] = boxes;
    texts.push(...Object.values(boxes).map((b: any) => b.text ?? ""));
    if (spec.keepAll) texts.push(await page.locator("main").innerText());
    await page.screenshot({ path: `${out}/shots/${name}-${w}x${h}.png` });
    console.log(name, `${w}x${h}`, Object.keys(boxes).length);
  }
  const now = Math.floor(Date.now() / 1000);
  await Bun.write(`${out}/${name}.json`, JSON.stringify({ url, now, viewer: who?.viewer, sizes }, null, 1) + "\n");
  const shown = mocked ?? (spec.neutral ? chatEvents(url, neutralised) : shownEvents([...events.values()], texts.join("\n"), spec));
  if (shown.length) await Bun.write(`${out}/${name}.events.json`, JSON.stringify(shown) + "\n");
  await context.close();
}

export async function measurePages(out: string, wanted: string[], links: Record<string, string>) {
  const executablePath = process.env.CHROMIUM;
  const browser = await chromium.launch({ ...(executablePath ? { executablePath } : { channel: "chromium" }), args: ["--font-render-hinting=none"] });
  const failed: string[] = [];
  for (const name of wanted.length ? wanted : Object.keys(PAGES)) {
    const spec = PAGES[name];
    if (!spec) throw new Error(`no page ${name}`);
    const path = spec.path.startsWith("@") ? links[spec.path.slice(1)] : spec.path;
    if (!path) {
      console.log(name, "skipped: no link", spec.path);
      continue;
    }
    await measurePage(browser, out, name, spec, `https://zap.stream${path}`).catch(e => {
      failed.push(name);
      console.log(name, "failed", String(e).slice(0, 200));
    });
  }
  await browser.close();
  if (failed.length) throw new Error(`failed pages: ${failed.join(" ")}`);
}
