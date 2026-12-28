import type { Page } from "playwright-core";
import { matchFilters } from "nostr-tools/filter";
import { neventEncode } from "nostr-tools/nip19";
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
  const profile = finalizeEvent({ kind: 0, created_at: start - 3600, content: JSON.stringify({ name: "author", lud16: "author@example.com" }), tags: [] }, author);
  const videos = Array.from({ length: count }, (_, i) => {
    const title = TITLES[i % TITLES.length];
    const duration = 60 * (i + 3);
    return finalizeEvent(
      {
        kind,
        created_at: start - 3600 * (i + 1),
        content: title,
        tags: [["d", `${kind}-${i}`], ["title", title], ["duration", String(duration)], ["t", "bitcoin"], ["imeta", "url https://zap.stream/missing.mp4", "m video/mp4", kind === 21 ? "dim 1920x1080" : "dim 1080x1920", `duration ${duration}`]],
      },
      author,
    );
  });
  return [profile, ...videos];
}

export const watchPath = ({ id, pubkey, kind }: ReturnType<typeof videoEvents>[number]) => `/${neventEncode({ id, author: pubkey, kind })}`;

export function commentsOn(video: ReturnType<typeof videoEvents>[number]) {
  const start = Math.floor(Date.now() / 1000);
  return ["Great build, thanks for sharing", "Which relay is this on?"].flatMap((content, i) => {
    const key = generateSecretKey();
    return [
      finalizeEvent({ kind: 0, created_at: start - 3600, content: JSON.stringify({ name: `viewer ${i + 1}` }), tags: [] }, key),
      finalizeEvent({ kind: 1, created_at: start - 7300 * (i + 1), content, tags: [["e", video.id, "", "root"], ["p", video.pubkey]] }, key),
    ];
  });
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
