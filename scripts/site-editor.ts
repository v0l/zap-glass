import { chromium, type Page } from "playwright-core";
import { finalizeEvent, generateSecretKey, getPublicKey } from "nostr-tools/pure";
import { BOX } from "./site-box";

const out = process.argv[2] ?? ".";
const executablePath = process.env.CHROMIUM;
const key = generateSecretKey();
const viewer = getPublicKey(key);
const session = JSON.stringify({ type: "private-key", pubkey: viewer, privateKey: Buffer.from(key).toString("hex") });
const goals = ["New studio microphone", "Server costs"].map((content, i) =>
  finalizeEvent({ kind: 9041, created_at: 1_798_000_000 - i, content, tags: [["amount", "21000000"]] }, key),
);
const account = {
  endpoints: [{ name: "RTMP-Good", url: "rtmp://in.zap.stream:1935/good", key: "0".repeat(36), capabilities: ["variant:source"], cost: { rate: 1, unit: "min" } }],
  balance: 21000,
  tos: { accepted: true, link: "https://zap.stream/tos" },
  forwards: [],
  details: {},
  has_nwc: false,
};

const browser = await chromium.launch({ ...(executablePath ? { executablePath } : { channel: "chromium" }), args: ["--font-render-hinting=none"] });

async function boxes(page: Page) {
  return page.evaluate(() => {
    const dialog = document.querySelector("div.fixed.inset-0 > div.relative");
    if (!dialog) return [];
    return [dialog, ...dialog.querySelectorAll("*")].flatMap(el => {
      const b = (window as any).siteBox(el);
      if (!b) return [];
      const direct = [...el.childNodes].filter(n => n.nodeType === 3).map(n => n.textContent).join("").trim();
      const s = getComputedStyle(el);
      return [{ tag: el.tagName.toLowerCase(), cls: el.getAttribute("class")?.slice(0, 80), ...b, text: direct || (el as HTMLInputElement).placeholder || undefined, pad: s.padding === "0px" ? undefined : s.padding, gap: s.gap === "normal" ? undefined : s.gap }];
    });
  });
}

async function keep(page: Page, name: string) {
  await page.waitForTimeout(1500);
  await page.screenshot({ path: `${out}/${name}.png` });
  await Bun.write(`${out}/${name}.json`, (await boxes(page)).map(b => JSON.stringify(b)).join("\n") + "\n");
  console.log("kept", name);
}

for (const [width, height] of [[1280, 800], [390, 844]] as const) {
  const context = await browser.newContext({ viewport: { width, height }, locale: "en-US", serviceWorkers: "block" });
  const page = await context.newPage();
  await page.routeWebSocket(/.*/, ws => {
    ws.onMessage(message => {
      const [verb, id, ...filters] = JSON.parse(String(message));
      if (verb === "EVENT") ws.send(JSON.stringify(["OK", id.id, false, "blocked: measurement"]));
      if (verb === "REQ") {
        if (filters.some((f: any) => f.kinds?.includes(9041))) for (const g of goals) ws.send(JSON.stringify(["EVENT", id, g]));
        ws.send(JSON.stringify(["EOSE", id]));
      }
    });
  });
  await page.route(/\/api\/v1\/(account|keys|history)/, route => {
    const url = route.request().url();
    const json = url.includes("/keys") ? [] : url.includes("/history") ? { items: [], page: 0, page_size: 4 } : account;
    return route.fulfill({ json, headers: { "access-control-allow-origin": "*", "access-control-allow-headers": "*", "access-control-allow-methods": "*" } });
  });
  await page.addInitScript(BOX);
  await page.addInitScript(s => localStorage.setItem("session", s), session);
  await page.goto("https://zap.stream/dashboard?setupComplete=true", { waitUntil: "load" });
  await page.getByText("I have my own stream host").click({ timeout: 20000 });
  const size = `${width}x${height}`;
  const modal = page.locator("div.fixed.inset-0 > div.relative").first();
  await keep(page, `new-${size}`);
  await modal.getByRole("button", { name: "Save" }).scrollIntoViewIfNeeded();
  await keep(page, `new-end-${size}`);
  await modal.getByText("planned", { exact: false }).first().click();
  await keep(page, `planned-${size}`);
  await modal.getByText("ended", { exact: false }).first().click();
  await keep(page, `ended-${size}`);
  await modal.getByPlaceholder("Gaming").fill("music");
  await keep(page, `category-${size}`);
  await page.locator(".ctx-menu li").first().click();
  const tags = modal.getByPlaceholder("Music,DJ,English");
  await tags.fill("live");
  await tags.press("Enter");
  await modal.getByPlaceholder("https://").first().fill("https://zap.stream/logo.png");
  await keep(page, `chosen-${size}`);
  await context.close();
}
await browser.close();
