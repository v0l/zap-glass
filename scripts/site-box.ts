export type Box = { rect: number[]; text?: string; font?: string; color?: string; bg?: string; radius?: string; border?: string };

export const BOX = `window.siteBox = el => {
  if (!el) return undefined;
  const r1 = v => Math.round(v * 10) / 10;
  const r = el.getBoundingClientRect();
  const s = getComputedStyle(el);
  if (s.display === "none" || r.width === 0 || r.height === 0) return undefined;
  const text = el.innerText?.trim();
  const widths = ["Top", "Right", "Bottom", "Left"].map(k => parseFloat(s["border" + k + "Width"]));
  return {
    rect: [r1(r.x), r1(r.y + scrollY), r1(r.width), r1(r.height)],
    text: text || undefined,
    font: text ? s.fontFamily.split(",")[0] + " " + s.fontSize + "/" + s.lineHeight + " " + s.fontWeight + " " + s.letterSpacing : undefined,
    color: s.color,
    bg: s.backgroundColor === "rgba(0, 0, 0, 0)" ? undefined : s.backgroundColor,
    radius: s.borderRadius === "0px" ? undefined : s.borderRadius,
    border: widths.every(w => w === 0) ? undefined : widths.join(",") + " " + s.borderBottomColor,
  };
};`;
