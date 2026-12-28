export type Spec = {
  path: string;
  signedIn?: boolean;
  clicks?: string[];
  parts?: Record<string, string>;
  groups?: Record<string, [string, Record<string, string>]>;
  neutral?: string[];
  videoKind?: number;
  watch?: boolean;
  replay?: boolean;
  keepLive?: boolean;
  keepAll?: boolean;
  plain?: boolean;
  keepZapped?: boolean;
};

const videoCard: [string, Record<string, string>] = [
  "main div.flex-col.gap-2:has(> a > div.aspect-video)",
  {
    thumb: ":scope > a > div",
    duration: ":scope > a span > div",
    avatar: ":scope > div img",
    title: "span.font-medium",
    host: "span.text-layer-4",
  },
];

const streamCard: [string, Record<string, string>] = [
  "main div.flex-col.gap-3:has(h3)",
  {
    thumb: "a > div",
    status: "span.absolute > span:first-child",
    title: "h3",
    host: "h3 + span",
  },
];

const watchInfo = "main div.row-start-2.col-start-1";

const videoList: Omit<Spec, "path"> = {
  clicks: ["main button:has-text('All')"],
  parts: { title: "main h2", filter: "main h2 ~ div.flex > button" },
  groups: { card: videoCard },
};

const modal = "div.fixed.inset-0 > div.relative";

const dialog: Record<string, string> = {
  dialog: modal,
  "dialog.close": `${modal} > div.absolute > button`,
  "dialog.title": `${modal} h2, ${modal} h3`,
  "dialog.text": `${modal} p, ${modal} small`,
  "dialog.label": `${modal} label`,
  "dialog.input": `${modal} input, ${modal} textarea`,
  "dialog.button": `${modal} button.w-full`,
};

const login = "div.sticky button:has-text('Login')";

const card = "main section.rounded-2xl";
const panels: [string, Record<string, string>] = [
  card,
  {
    head: ":scope > header",
    title: "h2",
    text: "p",
    label: "label > span.text-sm, legend",
    input: "input:not(.sr-only):not([type=checkbox]), textarea",
    button: "button:not(.copy)",
  },
];

const settings: Record<string, string> = {
  title: "main h1",
  tabs: "main nav",
  tab: "main nav a",
};

const step: Omit<Spec, "path"> = {
  parts: {
    steps: "main ol",
    "steps.item": "main ol a",
    "steps.bar": "main ol a span",
    title: "main h2",
    text: "main h2 ~ p",
    label: "main h2 ~ div p, main label",
    input: "main input:not([type=file]), main textarea, main select",
    button: "main button",
    note: "main small",
  },
};

const prose: Omit<Spec, "path"> = {
  parts: {
    body: "main > div",
    h1: "main h1",
    h2: "main h2",
    h3: "main h3",
    p: "main p",
    item: "main li",
    link: "main p a, main li a",
  },
};

const streamParts: Record<string, string> = {
  player: "main media-controller",
  "player.title": "main media-controller > div:first-of-type",
  "player.bar": "main media-control-bar",
  "player.control": "main media-control-bar > *",
  meta: "main div.flex-wrap.text-sm",
  "meta.item": "main div.flex-wrap.text-sm > span",
  title: "main h1",
  host: "main div.justify-between > div:has(> a > img)",
  "host.picture": "main div.justify-between > div > a img",
  "host.name": "main div.justify-between > div > a span",
  follow: "main div.justify-between > div:first-child > button",
  action: "main div.justify-between > div:last-child > button, main div.justify-between > button",
  about: "main div.rounded-2xl.bg-layer-1:has(div.whitespace-pre)",
  "about.text": "main div.whitespace-pre",
  "about.tag": "main div.whitespace-pre + div a > span",
  chat: "main div.min-h-0.flex-col:has(> h2), main div.min-h-0.flex-col:has(> button)",
  "chat.title": "main div.min-h-0.flex-col > h2",
  "chat.handle": "main div.min-h-0.flex-col > button",
  "chat.zappers": "main div.min-h-0.flex-col > div.overflow-x-auto > div",
  "chat.list": "main div.flex-col-reverse",
  "chat.marker": "main div.flex-col-reverse > div.text-xs",
  "chat.composer": "main div.min-h-0.flex-col > div.border-t",
  "chat.input": "main textarea, main div.min-h-0.flex-col p.text-layer-4",
  "chat.button": "main div.border-t button",
  "bar.picture": "main div.gap-3 > a > img",
  "bar.title": "main span.font-display.truncate",
  "bar.sub": "main span.font-display.truncate + span",
};

export const PAGES: Record<string, Spec> = {
  videos: { path: "/videos", videoKind: 21, ...videoList },
  shorts: { path: "/shorts", videoKind: 22, ...videoList },
  video: {
    path: "/",
    videoKind: 21,
    watch: true,
    parts: {
      player: "main media-controller",
      "player.bar": "main media-control-bar",
      "player.control": "main media-control-bar > *",
      title: `${watchInfo} > div.text-xl`,
      host: `${watchInfo} > div.justify-between > div:first-child > a`,
      "host.picture": `${watchInfo} > div.justify-between > div:first-child img`,
      "host.name": `${watchInfo} > div.justify-between > div:first-child span`,
      action: `${watchInfo} > div.justify-between > div:last-child button`,
      summary: `${watchInfo} > div.whitespace-pre`,
      "comments.title": `${watchInfo} > h3`,
      "comments.input": `${watchInfo} > h3 + div > div`,
      "comments.button": `${watchInfo} > h3 + div > div > button`,
      "more.title": "main div.p-2 > div.flex-col > h3",
    },
    groups: {
      comment: [
        `${watchInfo} > h3 ~ div.flex-col > div.grid`,
        {
          picture: "img",
          name: "div.font-medium.flex a",
          age: "div.text-neutral-500.text-sm",
          text: ":scope > div:last-child > div:nth-child(2)",
          action: ":scope > div:last-child > div:last-child > button",
        },
      ],
      more: [
        "main div.p-2 > div.flex-col > div.flex-row",
        { thumb: "div.aspect-video", title: "h3", host: "h3 + span" },
      ],
    },
  },
  categories: {
    path: "/category",
    keepLive: true,
    parts: { title: "main h1", grid: "main div.grid" },
    groups: {
      category: [
        "main div.grid > a",
        { cover: ":scope > div:first-child", badge: "span.absolute", name: ":scope > div:last-child > span:first-child", sub: ":scope > div:last-child > span:last-child" },
      ],
    },
  },
  category: {
    path: "/category/gaming",
    keepLive: true,
    keepZapped: true,
    parts: {
      tabs: "main nav",
      "head.cover": "main header > div:first-child",
      "head.title": "main header h1",
      "head.meta": "main header p > span",
      "popular.title": "main section > h2",
    },
    groups: {
      tabs: ["main nav a", {}],
      popular: ["main section h2 + div > a", { picture: "img", name: "span span:first-child", sats: "span span:last-child" }],
      card: streamCard,
    },
  },
  tag: { path: "/t/bitcoin", parts: { title: "main h1", "title.hash": "main h1 > span" }, groups: { card: streamCard } },
  search: {
    path: "/search/bitcoin",
    keepAll: true,
    plain: true,
    parts: { title: "main h1", "title.term": "main h1 > span", section: "main h2" },
    groups: { card: streamCard },
  },
  profile: {
    path: "@profile",
    parts: {
      banner: "main section > div:first-child",
      picture: "main section img.rounded-full",
      "picture.live": "main section div.w-fit > a",
      name: "main h1",
      handle: "main h1 + div > *",
      zap: "main section button",
      about: "main section + div, main section > div:last-child",
      stats: "main dl",
      "stats.label": "main dt",
      "stats.value": "main dd",
      live: "main a.group.rounded-2xl",
      "live.thumb": "main a.group.rounded-2xl > div:first-child",
      "live.flag": "main a.group.rounded-2xl span.inline-flex",
      "live.title": "main a.group.rounded-2xl h2",
      "live.sub": "main a.group.rounded-2xl span.text-layer-4",
      "live.watch": "main a.group.rounded-2xl > span, main a.group.rounded-2xl div > span.rounded-xl",
      tabs: "main div.border-b:has(> button)",
      "tabs.item": "main div.border-b > button",
      empty: "main p.border-dashed",
      "aside.panel": "main aside > section",
      "aside.title": "main aside h2",
    },
    groups: {
      supporter: ["main aside ol > li", { rank: ":scope > span:first-child", picture: "img", name: "a span", sats: ":scope > span:last-child" }],
      card: streamCard,
    },
  },
  stream: { path: "@stream", parts: streamParts },
  ended: { path: "@ended", parts: streamParts },
  "stream-in": { path: "@stream", signedIn: true, parts: streamParts },
  share: {
    path: "@stream",
    signedIn: true,
    clicks: ["main button:has-text('Share')"],
    parts: { menu: "[role=menu]", "menu.item": "[role=menuitem]" },
  },
  zap: {
    path: "@stream",
    signedIn: true,
    clicks: ["main button:has-text('Zap')"],
    parts: {
      ...dialog,
      "dialog.unit": `${modal} div.flex.gap-2 > span`,
      "dialog.amount": `${modal} div.grid > span`,
    },
  },
  login: {
    path: "/",
    clicks: [login],
    parts: {
      ...dialog,
      "dialog.logo": `${modal} span.w-14`,
      "dialog.method": `${modal} button.rounded-xl.border`,
      "dialog.method.name": `${modal} button.border span.font-semibold`,
      "dialog.method.note": `${modal} button.border span.text-sm`,
      "dialog.method.icon": `${modal} button.border > span.w-10`,
    },
  },
  "login-key": { path: "/", clicks: [login, "button:has-text('Private key')"], parts: dialog },
  "login-remote": {
    path: "/",
    clicks: [login, "button:has-text('Remote signer')"],
    parts: { ...dialog, "dialog.qr": `${modal} div.qr` },
  },
  signup: {
    path: "/",
    clicks: [login, "button:has-text('Create an account')"],
    parts: { ...dialog, "dialog.step": `${modal} div.h-1.flex-1`, "dialog.picture": `${modal} button.rounded-full.w-24` },
  },
  emoji: {
    path: "@stream",
    signedIn: true,
    clicks: ["main div.border-t button >> nth=0"],
    parts: { picker: "em-emoji-picker", "picker.box": "div:has(> em-emoji-picker)" },
  },
  language: {
    path: "/",
    clicks: ["div.sticky b"],
    parts: { menu: "[role=menu]", "menu.item": "[role=menuitem]", ...dialog, "dialog.row": `${modal} div.cursor-pointer` },
  },
  servers: {
    path: "/upload",
    signedIn: true,
    clicks: ["main button:has-text('Manage Servers')"],
    parts: { ...dialog, "dialog.action": `${modal} button`, "dialog.row": `${modal} div.justify-between` },
  },
  menu: {
    path: "/",
    signedIn: true,
    clicks: ["div.sticky img >> nth=-1"],
    parts: {
      "header.golive": "div.sticky button:has(> span > span.max-md\\:hidden)",
      "header.create": "div.sticky div.gap-2 > button:nth-of-type(2)",
      "header.avatar": "div.sticky img.rounded-full",
      menu: "[role=menu]",
      "menu.item": "[role=menuitem]",
    },
  },
  settings: { path: "/settings", signedIn: true, parts: settings, groups: { panel: panels } },
  "settings-profile": {
    path: "/settings/profile",
    signedIn: true,
    parts: { ...settings, picture: "main section .rounded-full", note: "main section small, main section .text-layer-4" },
    groups: { panel: panels },
  },
  widgets: {
    path: "/widgets",
    signedIn: true,
    parts: { title: "main h1", subtitle: "main header > p" },
    groups: { panel: panels },
  },
  upload: {
    path: "/upload",
    signedIn: true,
    parts: {
      servers: "main div.justify-between.items-center.bg-layer-1",
      "servers.button": "main div.justify-between.items-center.bg-layer-1 button",
      drop: "main div.relative.bg-layer-2",
      "drop.button": "main div.relative.bg-layer-2 button",
      name: "main input.reset",
      author: "main div.flex.items-center.font-medium",
      about: "main textarea",
      problem: "main b.text-warning",
      side: "main div.bg-layer-1.rounded-xl.flex-col",
      "side.title": "main div.bg-layer-1.flex-col > div.text-xl",
      "side.drop": "main div.border-dashed",
      button: "main div.bg-layer-1.flex-col button",
      submit: "main button.w-full",
    },
  },
  dashboard: {
    path: "/dashboard",
    signedIn: true,
    parts: {
      ...dialog,
      status: "main header div.flex-col > span",
      title: "main header h1",
      "header.button": "main header button",
      "tos.check": `${modal} input[type=checkbox]`,
    },
    groups: { panel: panels },
  },
  "step-1": { path: "/dashboard/step-1", signedIn: true, ...step },
  "step-2": { path: "/dashboard/step-2", signedIn: true, ...step },
  "step-3": { path: "/dashboard/step-3", signedIn: true, ...step },
  "step-4": { path: "/dashboard/step-4", signedIn: true, ...step },
  final: { path: "/dashboard/final", signedIn: true, ...step },
  providers: {
    path: "/providers",
    parts: { title: "main h1", subtitle: "main h1 + p", grid: "main div.grid" },
    groups: {
      provider: [
        "main div.grid > div",
        { picture: "img", owner: "a span", name: "h3", host: "h3 + div", button: "button", error: ".text-warning" },
      ],
    },
  },
  app: {
    path: "/app",
    parts: { title: "main h1", subtitle: "main h1 + p" },
    groups: { store: ["main div.grid > div", { plate: ":scope > div:first-child", qr: "canvas", badge: "a img" }] },
  },
  "not-found": {
    path: "/nope/nope",
    parts: { code: "main span.font-display", title: "main h1", text: "main p", button: "main a.rounded-full" },
  },
  summary: {
    path: "@summary",
    replay: true,
    parts: {
      title: "main h3",
      text: "main h3 + p",
      stats: "main dl",
      "stats.label": "main dt",
      "stats.value": "main dd",
      chart: "main .recharts-wrapper",
    },
    groups: {
      panel: ["main section", { title: "h4", row: "div > div", picture: "img", name: "a span", value: ":scope > div > div > span" }],
    },
  },
  popout: {
    path: "@popout",
    parts: {
      chat: "div.w-screen",
      "chat.zappers": "div.w-screen div.overflow-x-auto > div",
      "chat.list": "div.flex-col-reverse",
      "chat.message": "div.flex-col-reverse > div",
      "chat.composer": "div.w-screen div.border-t",
    },
    neutral: ["div.flex-col-reverse > div"],
  },
  tos: { path: "/tos", ...prose },
  privacy: { path: "/privacy", ...prose },
  "privacy-youtube": { path: "/privacy-youtube-widget", ...prose },
  "delete-account": { path: "/delete-account", ...prose },
  faq: { path: "/faq", ...prose },
};
