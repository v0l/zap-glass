import { chromium, type Locator, type Page } from "playwright-core";
import { finalizeEvent, generateSecretKey, getPublicKey } from "nostr-tools/pure";
import { matchFilters } from "nostr-tools/filter";
import { naddrEncode } from "nostr-tools/nip19";
import { bech32 } from "@scure/base";
import { BOX } from "./site-box";

const out = process.argv[2] ?? ".";
const sizes = (process.argv[3] ?? "1280x800,390x844").split(",").map(s => s.split("x").map(Number) as [number, number]);
const only = process.argv[4]?.split(",");
const executablePath = process.env.CHROMIUM;
const API = "https://api-core.zap.stream/api/v1";
const now = Math.floor(Date.now() / 1000);

const key = generateSecretKey();
const viewer = getPublicKey(key);
const provider = generateSecretKey();
const session = JSON.stringify({ type: "private-key", pubkey: viewer, privateKey: Buffer.from(key).toString("hex") });

const sign = (by: Uint8Array, kind: number, content: string, tags: string[][], age = 0) =>
  finalizeEvent({ kind, content, tags, created_at: now - age }, by);

const people = [generateSecretKey(), generateSecretKey(), generateSecretKey(), generateSecretKey()];
const names = ["Ada", "A very long display name that keeps going past the edge of any chat column", "Bo"];
const profiles = names.map((display_name, i) => sign(people[i], 0, JSON.stringify({ display_name }), [], 6000));

function stream(status: "live" | "ended", by: Uint8Array) {
  return sign(by, 30311, "", [
    ["d", "sample"],
    ["title", "Evening coding stream"],
    ["summary", "Building a Nostr client in Rust"],
    ["status", status],
    ["starts", String(now - 5025)],
    ...(status === "ended" ? [["ends", String(now - 60)]] : []),
    ["current_participants", "42"],
    ["streaming", "https://example.com/live.m3u8"],
    ["p", viewer, "", "host"],
    ["service", API],
  ], status === "ended" ? 60 : 30);
}

const invoice = bech32.encode("lnbc210u", [...Array(7 + 104).fill(0)], false);

function reactions(of: ReturnType<typeof stream>) {
  const d = of.tags.find(t => t[0] === "d")![1];
  const a = ["a", `30311:${of.pubkey}:${d}`, "", "root"];
  const chat = [
    [0, "hello chat"],
    [1, "This is a long message that has to wrap across several lines of the chat column without ever running under the composer or the row below it, and it keeps going to be sure https://zap.stream/some/very/long/link/path/that/does/not/break"],
    [2, "\u{1F389}\u{1F389}\u{1F389}"],
    [0, "nice one :soon:"],
  ].map(([who, text], i) => sign(people[who as number], 1311, text as string, [a], 400 - i * 10));
  const request = sign(people[1], 9734, "great stream, keep it up", [["p", viewer], ["amount", "21000000"], ["relays", "wss://relay.example.com"], a], 300);
  const receipt = sign(people[3], 9735, "", [["p", viewer], a, ["bolt11", invoice], ["description", JSON.stringify(request)]], 300);
  return [...chat, receipt];
}

const goals = ["New studio microphone", "Server costs"].map((content, i) => sign(key, 9041, content, [["amount", "21000000"]], 1000 + i));

const endpoint = (name: string, rate: number, k: string, capabilities: string[]) => ({
  name,
  url: "rtmp://localhost:1935/live",
  key: k,
  capabilities,
  cost: { rate, unit: "min" },
});

const account = (forwards: { id: number; name: string }[], has_nwc: boolean) => ({
  endpoints: [
    endpoint("Good", 0.5, "sample-stream-key-0000", ["variant:source", "variant:720:2500000"]),
    endpoint("Best", 1, "sample-stream-key-1111", ["variant:source"]),
  ],
  balance: 21000,
  tos: { accepted: true, link: "https://zap.stream/tos" },
  forwards,
  details: {
    title: "Evening coding stream",
    summary: "Building a zap.stream client in Rust",
    image: "https://zap.stream/logo.png",
    tags: ["rust", "internal:science-and-technology"],
  },
  has_nwc,
});

const past = stream("ended", provider);
const history = {
  page: 0,
  page_size: 50,
  items: [
    { created: now - 120, type: 0, amount: 21000, desc: null },
    { created: now - 7300, type: 1, amount: 150.5, desc: JSON.stringify(past) },
    { created: now - 90000, type: 0, amount: 2100, desc: JSON.stringify(sign(people[0], 9734, "Great stream", [["p", viewer]], 90000)) },
    { created: now - 700000, type: 1, amount: 1000, desc: "Withdrawal" },
  ],
};

const show = (id: number, title: string, status: string, starts: number) => ({
  id,
  key: "sample-show-key",
  stream_id: `stream-${id}`,
  stream: sign(provider, 30311, "", [["d", `stream-${id}`], ["title", title], ["status", status], ["starts", String(starts)], ["p", viewer, "", "host"]], 90000),
});
const keys = [show(1, "Friday Show", "planned", 1924992000), show(2, "Old Show", "ended", 1750000000)];

const browser = await chromium.launch({ ...(executablePath ? { executablePath } : { channel: "chromium" }), args: ["--font-render-hinting=none"] });

type World = { stream?: "live" | "manual" | "ended"; forwards?: boolean; nwc?: boolean };

async function open(width: number, height: number, world: World) {
  const context = await browser.newContext({ viewport: { width, height }, locale: "en-US", serviceWorkers: "block" });
  const page = await context.newPage();
  const live = world.stream ? stream(world.stream === "ended" ? "ended" : "live", world.stream === "manual" ? key : provider) : undefined;
  const events = [...profiles, ...goals, ...(live ? [live, ...reactions(live)] : [])];
  await page.routeWebSocket(/.*/, ws => {
    ws.onMessage(message => {
      let parsed: any;
      try {
        parsed = JSON.parse(String(message));
      } catch {
        return;
      }
      if (!Array.isArray(parsed)) return;
      const [verb, id, ...filters] = parsed;
      if (verb === "EVENT") ws.send(JSON.stringify(["OK", id.id, false, "blocked: measurement"]));
      if (verb === "REQ") {
        for (const e of events) if (matchFilters(filters, e)) ws.send(JSON.stringify(["EVENT", id, e]));
        ws.send(JSON.stringify(["EOSE", id]));
      }
    });
  });
  const headers = { "access-control-allow-origin": "*", "access-control-allow-headers": "*", "access-control-allow-methods": "*" };
  await page.route(/\/api\/v1\//, route => {
    const url = new URL(route.request().url());
    const path = url.pathname.replace(/.*\/api\/v1\//, "");
    const method = route.request().method();
    if (method === "OPTIONS" || method === "HEAD") return route.fulfill({ status: 200, headers });
    if (method !== "GET") return route.fulfill({ status: 403, headers, body: "measurement" });
    if (path.startsWith("games") || path.startsWith("category")) return route.fulfill({ json: [], headers });
    const json =
      path === "keys" ? keys
      : path === "history" ? history
      : path === "topup" ? { pr: "lnbc10u1p3unsignedmeasurementinvoicethatcannotbepaid" }
      : path === "account" ? account(world.forwards ? [{ id: 1, name: "My Twitch" }, { id: 2, name: "Kick channel" }] : [{ id: 1, name: "Backup platform" }], world.nwc ?? false)
      : path === "time" ? { time: now }
      : {};
    return route.fulfill({ json, headers });
  });
  await page.route("https://example.com/**", route => route.abort());
  await page.addInitScript(BOX);
  await page.addInitScript(s => localStorage.setItem("session", s), session);
  const path = live && world.stream !== "manual" ? `/${naddrEncode({ kind: live.kind, pubkey: live.pubkey, identifier: "sample" })}` : "";
  await page.goto(`https://zap.stream/dashboard${path}?setupComplete=true`, { waitUntil: "load" });
  await page.getByText(world.stream === "live" || world.stream === "manual" ? "Stream chat" : "Recent activity").first().waitFor({ timeout: 30000 }).catch(async e => {
    await page.screenshot({ path: `${out}/failed-open.png` });
    throw e;
  });
  await page.waitForTimeout(2500);
  return { context, page };
}

async function boxes(page: Page) {
  return page.evaluate(() => {
    const dialogs = document.querySelectorAll("div.fixed.inset-0 > div.relative");
    const root = dialogs.length ? dialogs[dialogs.length - 1] : document.body;
    return [root, ...root.querySelectorAll("*")].flatMap(el => {
      const b = (window as any).siteBox(el);
      if (!b) return [];
      const direct = [...el.childNodes].filter(n => n.nodeType === 3).map(n => n.textContent).join("").trim();
      const s = getComputedStyle(el);
      return [{ tag: el.tagName.toLowerCase(), cls: el.getAttribute("class")?.slice(0, 90), ...b, text: direct || (el as HTMLInputElement).placeholder || undefined, pad: s.padding === "0px" ? undefined : s.padding, gap: s.gap === "normal" ? undefined : s.gap }];
    });
  });
}

async function keep(page: Page, name: string) {
  await page.waitForTimeout(1200);
  await page.screenshot({ path: `${out}/${name}.png` });
  await Bun.write(`${out}/${name}.json`, (await boxes(page)).map(b => JSON.stringify(b)).join("\n") + "\n");
  console.log("kept", name);
}

const button = (page: Page | Locator, name: string) => page.getByRole("button", { name, exact: true }).first();
const dialog = (page: Page) => page.locator("div.fixed.inset-0 > div.relative").last();
const settings = async (page: Page, tab: string) => {
  await page.locator("span", { hasText: "Settings" }).last().click();
  await page.getByRole("tab", { name: tab }).click();
};

const states: [string, World, (page: Page, keep_: (name: string) => Promise<void>) => Promise<void>][] = [
  ["offline", {}, async (_, k) => k("offline")],
  ["summary", { stream: "ended" }, async (_, k) => k("summary")],
  ["live", { stream: "live" }, async (_, k) => k("live")],
  ["manual", { stream: "manual" }, async (_, k) => k("manual")],
  ["raid", { stream: "live" }, async (page, k) => {
    await button(page, "Raid").click();
    await k("raid");
  }],
  ["restream", { forwards: true }, async (page, k) => {
    await settings(page, "Restream");
    await k("settings-restream");
  }],
  ["keys", {}, async (page, k) => {
    await settings(page, "Stream keys");
    await k("settings-keys");
    await button(page, "Schedule a show").click();
    await k("settings-schedule");
  }],
  ["nwc", {}, async (page, k) => {
    await settings(page, "Auto topup");
    await k("settings-topup");
  }],
  ["provider", {}, async (page, k) => {
    await settings(page, "Provider");
    await k("settings-provider");
  }],
  ["transactions", {}, async (page, k) => {
    await button(page, "See all").click();
    await k("transactions");
  }],
  ["topup", {}, async (page, k) => {
    await button(page, "Topup").click();
    await k("topup");
    await dialog(page).getByRole("button", { name: /^(Zap|Send|Get|Top|Pay|Create)/ }).last().click();
    await k("topup-invoice");
  }],
  ["withdraw", {}, async (page, k) => {
    await button(page, "Withdraw").click();
    await k("withdraw");
  }],
  ["edit", {}, async (page, k) => {
    await button(page, "Edit stream info").click();
    await k("edit");
  }],
];

for (const [width, height] of sizes) {
  for (const [name, world, walk] of states) {
    if (only && !only.includes(name)) continue;
    const { context, page } = await open(width, height, world);
    try {
      await walk(page, n => keep(page, `${n}-${width}x${height}`));
    } catch (e) {
      console.log("failed", name, width, height, (e as Error).message.split("\n").slice(0, 6).join(" | "));
      await page.screenshot({ path: `${out}/failed-${name}-${width}x${height}.png` });
    }
    await context.close();
  }
}
await browser.close();
