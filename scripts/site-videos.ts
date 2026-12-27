import type { Page } from "playwright-core";
import { finalizeEvent, generateSecretKey } from "nostr-tools/pure";

const VIDEO_KINDS = [21, 22, 34235, 34236];
const TITLES = [
  "Lightning node setup",
  "Weekend ride through Wicklow with the whole camera rig",
  "Soldering a ch32v003 board",
  "Relay operators call",
  "How zaps reach a streamer, step by step from invoice to receipt",
  "Night sky timelapse",
  "Printing a replacement bracket",
  "Chess casual cup final",
];

export async function neutralVideos(page: Page) {
  const author = generateSecretKey();
  const start = Math.floor(Date.now() / 1000);
  const videos = VIDEO_KINDS.flatMap(kind =>
    TITLES.map((title, i) =>
      finalizeEvent(
        {
          kind,
          created_at: start - 3600 * (i + 1),
          content: title,
          tags: [["d", `${kind}-${i}`], ["title", title], ["duration", String(60 * (i + 3))], ["t", "bitcoin"], ["imeta", "url https://zap.stream/missing.mp4", "m video/mp4", `duration ${60 * (i + 3)}`]],
        },
        author,
      ),
    ),
  );
  await page.routeWebSocket(/.*/, socket => {
    const server = socket.connectToServer();
    socket.onMessage(message => {
      server.send(message);
      try {
        const [verb, id, ...filters] = JSON.parse(String(message));
        if (verb !== "REQ") return;
        const kinds = new Set<number>(filters.flatMap((f: any) => (f.authors || f.ids ? [] : (f.kinds ?? []))));
        for (const v of videos.filter(v => kinds.has(v.kind))) socket.send(JSON.stringify(["EVENT", id, v]));
      } catch {}
    });
    server.onMessage(message => {
      try {
        const [verb, , event] = JSON.parse(String(message));
        if (verb === "EVENT" && VIDEO_KINDS.includes(event.kind)) return;
      } catch {}
      socket.send(message);
    });
  });
}
