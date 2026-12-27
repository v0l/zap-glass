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
  return Array.from({ length: count }, (_, i) => {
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
}
