import { chromium } from "playwright-core";
import { finalizeEvent, generateSecretKey, getPublicKey } from "nostr-tools/pure";
import { matchFilters } from "nostr-tools/filter";
import { naddrEncode, npubEncode } from "nostr-tools/nip19";
import { BOX } from "./site-box";
import { PAGES } from "./site-pages";

const FIXTURES = `${import.meta.dir}/../tests/fixtures/site`;
const SIZES = [
  [1280, 800],
  [1920, 1080],
  [412, 900],
  [390, 844],
] as const;
const DAYS = 22;
const PER_DAY = 6;
const PHONE_BAR_KEEPS_ITS_HEIGHT = "@media (max-width: 1279px) { main div:has(> media-controller) { flex-shrink: 0 !important } }";

const chatters = ["viewer one", "a viewer with a much longer name", "dee"].map(name => {
  const key = generateSecretKey();
  return { key, name, pubkey: getPublicKey(key) };
});

const LINES = [
  "message",
  "a longer message that wraps onto a second line in the chat panel",
  "two lines\nwritten as one paragraph, the way the web app shows them",
  "results are at https://example.org/tournaments/98/standings-and-brackets",
  `well played nostr:${npubEncode(chatters[0]!.pubkey)}, see you at the next well-known weekly-highscore round`,
  "gg",
  "averyveryveryveryveryveryveryveryveryveryveryveryverylongwordwithoutanybreak",
  "the ladder resets on Monday and the best run of the week is the one that counts, so play as often as you like until then",
];

function chat(address: string, now: number) {
  const events = [];
  for (let day = 0; day < DAYS; day++) {
    for (let i = 0; i < PER_DAY; i++) {
      const n = day * PER_DAY + i;
      const who = chatters[n % chatters.length]!;
      events.push(
        finalizeEvent(
          {
            kind: 1311,
            created_at: now - 86400 * day - 600 * i - 3600,
            content: `${n + 1} ${LINES[(n * 3 + day) % LINES.length]}`,
            tags: [["a", address]],
          },
          who.key,
        ),
      );
    }
  }
  const profiles = chatters.map(c => finalizeEvent({ kind: 0, created_at: now - 86400 * 40, content: JSON.stringify({ name: c.name }), tags: [] }, c.key));
  return [...profiles, ...events];
}

const executablePath = process.env.CHROMIUM;
const shots = process.argv[2];
const browser = await chromium.launch({ ...(executablePath ? { executablePath } : { channel: "chromium" }), args: ["--font-render-hinting=none"] });
const chatParts = (page: string) => Object.fromEntries(Object.entries(PAGES[page]!.parts!).filter(([k]) => k === "chat" || k.startsWith("chat.")));
const wanted = process.argv.slice(3);
const TITLE = "Blockfill: the weekly highscore chase in the browser";
let shared: any[] | undefined;

for (const name of ["stream", "stream-in", "ended", "popout"].filter(n => !wanted.length || wanted.includes(n))) {
  const popout = name === "popout";
  const source = popout ? "stream" : name;
  const fixture = await Bun.file(`${FIXTURES}/${name}.json`).json();
  const events: any[] = await Bun.file(`${FIXTURES}/${source}.events.json`).json();
  const synthetic = name === "stream" || name === "stream-in";
  const parts = chatParts(popout ? "popout" : "stream");
  const title = popout ? TITLE : fixture.sizes["1280x800"]["player.title"]?.text;
  const stream = events.find(e => e.kind === 30311 && (!title || e.tags.some((t: string[]) => t[0] === "title" && t[1] === title)));
  if (!stream) throw new Error(`no stream called ${title} in ${name}`);
  const identifier = stream.tags.find((t: string[]) => t[0] === "d")[1];
  const address = `30311:${stream.pubkey}:${identifier}`;
  if (popout) {
    fixture.url = `https://zap.stream/chat/${naddrEncode({ kind: 30311, pubkey: stream.pubkey, identifier })}`;
    fixture.now = (await Bun.file(`${FIXTURES}/${source}.json`).json()).now;
  }
  if (synthetic) shared ??= chat(address, fixture.now);
  const kept = events.filter(e => e.kind !== 1311);
  const senders = new Set(kept.filter(e => e.kind === 9735).map(e => JSON.parse(e.tags.find((t: string[]) => t[0] === "description")[1]).pubkey));
  const people = kept.filter(e => e.kind !== 0 || e.pubkey === stream.pubkey || senders.has(e.pubkey));
  const own = popout ? [...events.filter(e => e.kind !== 30311), stream] : events;
  const served = synthetic ? [...people.filter(e => e.kind !== 30311), stream, ...shared!] : own;

  const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, timezoneId: "UTC", locale: "en-US", serviceWorkers: "block" });
  const page = await context.newPage();
  await page.route(fixture.url, async route => {
    const response = await route.fetch();
    const html = await response.text();
    const bare = html.replace(/<div id="root">[\s\S]*(?=<script[^>]*id="ssr-data")/, '<div id="root"></div>');
    await route.fulfill({ response, body: bare.replace(/<script[^>]*id="ssr-data"[^>]*>[\s\S]*?<\/script>/, "") });
  });
  await page.routeWebSocket(/.*/, ws => {
    ws.onMessage(message => {
      const [verb, id, ...filters] = JSON.parse(String(message));
      if (verb === "EVENT") return ws.send(JSON.stringify(["OK", id.id, true, ""]));
      if (verb !== "REQ") return;
      for (const e of served) if (matchFilters(filters, e)) ws.send(JSON.stringify(["EVENT", id, e]));
      ws.send(JSON.stringify(["EOSE", id]));
    });
  });
  let viewer: string | undefined;
  if (fixture.viewer) {
    const key = generateSecretKey();
    viewer = getPublicKey(key);
    const session = JSON.stringify({ type: "nsec", publicKey: viewer, privateKey: Buffer.from(key).toString("hex") });
    await page.addInitScript(s => localStorage.setItem("session", s), session);
    fixture.viewer = viewer;
  }
  await page.addInitScript(BOX);
  for (const [w, h] of SIZES) {
    await page.setViewportSize({ width: w, height: h });
    await page.goto(fixture.url, { waitUntil: "load" });
    await page.addStyleTag({ content: PHONE_BAR_KEEPS_ITS_HEIGHT });
    await page.waitForTimeout(9000);
    const boxes = await page.evaluate(parts => {
      const box = (window as any).siteBox;
      const found: Record<string, any> = {};
      for (const [key, q] of Object.entries(parts)) {
        const all = [...document.querySelectorAll(q)].slice(0, 20);
        all.forEach((el, i) => {
          const b = box(el);
          if (b) found[all.length > 1 ? `${key}.${i}` : key] = b;
        });
      }
      return found;
    }, parts);
    const size = `${w}x${h}`;
    const others = Object.entries(fixture.sizes[size]).filter(([k]) => k !== "chat" && !k.startsWith("chat."));
    fixture.sizes[size] = { ...Object.fromEntries(others), ...boxes };
    if (shots) await page.screenshot({ path: `${shots}/${name}-${size}.png` });
    console.log(name, size, Object.keys(boxes).length);
  }
  await Bun.write(`${FIXTURES}/${name}.json`, JSON.stringify(fixture, null, 1) + "\n");
  if (synthetic) await Bun.write(`${FIXTURES}/${name}.events.json`, JSON.stringify([...people, ...shared!]) + "\n");
  if (popout) await Bun.write(`${FIXTURES}/${name}.events.json`, JSON.stringify(own) + "\n");
  await context.close();
}
await browser.close();
