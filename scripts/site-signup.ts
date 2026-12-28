import { chromium } from "playwright-core";
import { BOX } from "./site-box";

const out = process.argv[2] ?? ".";
const executablePath = process.env.CHROMIUM;
const browser = await chromium.launch({ ...(executablePath ? { executablePath } : { channel: "chromium" }), args: ["--font-render-hinting=none"] });
const SIZES = [[1280, 800], [390, 844], [412, 900]] as const;

for (const [width, height] of SIZES) {
  const context = await browser.newContext({ viewport: { width, height }, locale: "en-US", serviceWorkers: "block" });
  const page = await context.newPage();
  await page.routeWebSocket(/.*/, ws => {
    ws.onMessage(message => {
      const [verb, id] = JSON.parse(String(message));
      if (verb === "EVENT") console.log("event", id.kind, id.content.slice(0, 200), JSON.stringify(id.tags).slice(0, 200));
      if (verb === "EVENT") ws.send(JSON.stringify(["OK", id.id, true, ""]));
      if (verb === "REQ") ws.send(JSON.stringify(["EOSE", id]));
    });
  });
  await page.addInitScript(BOX);
  await page.goto("https://zap.stream", { waitUntil: "load" });
  await page.getByRole("button", { name: "Login" }).first().click();
  await page.getByRole("button", { name: "Create an account" }).click();
  await page.locator("[role=dialog] input[type=text], [role=dialog] input:not([type])").first().fill("Satoshi");
  for (let step = 2; step <= 3; step++) {
    await page.getByRole("button", { name: step === 2 ? "Continue" : /Continue|Skip|Next/ }).first().click();
    await page.waitForTimeout(4000);
    const size = `${width}x${height}`;
    console.log("values", await page.locator("[role=dialog] input").evaluateAll(all => all.map(i => (i as HTMLInputElement).value)));
    await page.screenshot({ path: `${out}/step${step}-${size}.png` });
    const boxes = await page.evaluate(() => {
      const dialog = document.querySelector("[role=dialog]");
      if (!dialog) return [];
      return [dialog, ...dialog.querySelectorAll("*")].flatMap(el => {
        const b = (window as any).siteBox(el);
        if (!b) return [];
        const direct = [...el.childNodes].filter(n => n.nodeType === 3).map(n => n.textContent).join("").trim();
        const s = getComputedStyle(el);
        return [{ tag: el.tagName.toLowerCase(), cls: el.getAttribute("class")?.slice(0, 90), ...b, text: direct || undefined, pad: s.padding === "0px" ? undefined : s.padding, gap: s.gap === "normal" ? undefined : s.gap }];
      });
    });
    await Bun.write(`${out}/step${step}-${size}.json`, boxes.map(b => JSON.stringify(b)).join("\n") + "\n");
    console.log(size, step, boxes.length, (await page.locator("[role=dialog]").first().innerText().catch(() => "closed")).replace(/\n+/g, " | ").slice(0, 300));
  }
  await page.getByRole("checkbox").check();
  await page.screenshot({ path: `${out}/checked-${width}x${height}.png` });
  console.log("finish");
  await page.getByRole("button", { name: "Finish" }).click();
  await page.waitForTimeout(3000);
  console.log("dialogs", await page.locator("[role=dialog]").count(), page.url());
  await context.close();
}
await browser.close();
