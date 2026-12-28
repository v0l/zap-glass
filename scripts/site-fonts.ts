import subsetFont from "subset-font";

const src = process.argv[2];
const out = process.argv[3];
if (!src || !out) throw new Error("usage: bun site-fonts.ts <zap.stream/src/fonts> <out dir>");

const ranges = [
  [0x20, 0x24f],
  [0x2b0, 0x36f],
  [0x1e00, 0x1eff],
  [0x2000, 0x22ff],
  [0x2c60, 0x2c7f],
  [0xa720, 0xa7ff],
];
const text = ranges.flatMap(([a, b]) => Array.from({ length: b - a + 1 }, (_, i) => String.fromCodePoint(a + i))).join("");

const faces: [string, string, Record<string, number>][] = [
  ...[400, 500, 600, 700].map(
    w => [`InstrumentSans-${w}`, "instrument/instrument-sans-{}-wght-normal.woff2", { wght: w }] as [string, string, Record<string, number>],
  ),
  ...[
    [16, 500],
    [19, 700],
    [20, 800],
    [22, 700],
    [24, 800],
    [26, 700],
    [26, 800],
    [34, 800],
    [46, 800],
    [52, 800],
  ].map(
    ([o, w]) =>
      [`Bricolage-${o}-${w}`, "bricolage/bricolage-grotesque-{}-opsz-normal.woff2", { opsz: o, wght: w }] as [
        string,
        string,
        Record<string, number>,
      ],
  ),
];

for (const [name, file, axes] of faces) {
  const font = Buffer.from(await Bun.file(`${src}/${file.replace("{}", "latin")}`).arrayBuffer());
  const ttf = await subsetFont(font, text, { targetFormat: "truetype", variationAxes: axes });
  await Bun.write(`${out}/${name}.ttf`, ttf);
}
