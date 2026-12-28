import type { Page } from "playwright-core";
import { matchFilters } from "nostr-tools/filter";
import { finalizeEvent, generateSecretKey } from "nostr-tools/pure";

export const TITLES = [
  "Lightning node setup",
  "Weekend ride through Wicklow with the whole camera rig",
  "Soldering a ch32v003 board",
  "Relay operators call",
  "How zaps reach a streamer, step by step from invoice to receipt",
  "Night sky timelapse",
  "Printing a replacement bracket",
  "Chess casual cup final",
];

export function videoEvents(kind: number, count: number) {
  const author = generateSecretKey();
  const start = Math.floor(Date.now() / 1000);
  const profile = finalizeEvent({ kind: 0, created_at: start - 3600, content: JSON.stringify({ name: "author" }), tags: [] }, author);
  const videos = Array.from({ length: count }, (_, i) => {
    const title = TITLES[i % TITLES.length];
    const duration = 60 * (i + 3);
    return finalizeEvent(
      {
        kind,
        created_at: start - 3600 * (i + 1),
        content: title,
        tags: [["d", `${kind}-${i}`], ["title", title], ["duration", String(duration)], ["t", "bitcoin"], ["imeta", "url https://zap.stream/missing.mp4", "m video/mp4", `duration ${duration}`]],
      },
      author,
    );
  });
  return [profile, ...videos];
}

export async function onlyThese(page: Page, events: ReturnType<typeof videoEvents>) {
  await page.route("https://zap.stream/**", async route => {
    if (route.request().resourceType() !== "document") return route.continue();
    const response = await route.fetch();
    const body = (await response.text()).replace(/<script[^>]*id="ssr-data"[^>]*>[\s\S]*?<\/script>/, "");
    await route.fulfill({ response, body });
  });
  await page.routeWebSocket(/^wss?:/, ws =>
    ws.onMessage(data => {
      const [verb, id, ...filters] = JSON.parse(data.toString());
      if (verb === "EVENT") ws.send(JSON.stringify(["OK", id.id, true, ""]));
      if (verb !== "REQ") return;
      for (const e of events) if (matchFilters(filters, e)) ws.send(JSON.stringify(["EVENT", id, e]));
      ws.send(JSON.stringify(["EOSE", id]));
    }),
  );
}
