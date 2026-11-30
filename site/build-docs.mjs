// Builds the user docs at /Svetra/docs/ from ../docs/*.md and docs-src/start.md.
// Plain static HTML: no client JavaScript except the theme toggle. Runs after `vite build`.
import { mkdir, readFile, writeFile, copyFile } from "node:fs/promises";
import path from "node:path";
import { marked } from "marked";

const root = import.meta.dirname;
const out = path.join(root, "dist", "docs");
const BASE = "/Svetra/docs/";
const GITHUB = "https://github.com/555aaditya/Svetra";

// slug -> [source file, nav label]. Order is the sidebar order.
const groups = [
  ["Start", [["start", path.join(root, "docs-src/start.md"), "Get started"]]],
  ["Use it", [
    ["understand", "understand.md", "explain, graph, context"],
    ["view", "view.md", "view"],
    ["new", "new.md", "new"],
    ["check", "check.md", "check"],
    ["infer", "infer.md", "infer"],
    ["change", "change.md", "diff and plan"],
    ["patch", "patch.md", "patch"],
    ["doctor", "doctor.md", "doctor"],
  ]],
  ["Agents and CI", [
    ["agents", "agents.md", "Agents and MCP"],
    ["action", "action.md", "GitHub Action"],
  ]],
  ["Reference", [
    ["format", "format.md", "svetra.yaml format"],
    ["compiler", "compiler.md", "compile output"],
    ["update-check", "update-check.md", "Update rules"],
    ["column-rules", "column-rules.md", "Column rules"],
  ]],
  ["Proposals", [
    ["automations", "automations.md", "Automations"],
    ["hole-middleware", "hole-middleware.md", "Hole middleware"],
  ]],
];
const pages = groups.flatMap(([, items]) => items).map(([slug, file, label]) => ({
  slug, label, file: path.isAbsolute(file) ? file : path.join(root, "../docs", file),
}));
const known = new Set(pages.map((p) => p.slug));

const url = (slug) => (slug === "start" ? BASE : `${BASE}${slug}/`);
const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const slugify = (s) => s.toLowerCase().replace(/<[^>]+>/g, "").replace(/&\w+;/g, "").replace(/[^a-z0-9 -]/g, "").trim().replace(/\s+/g, "-");

// Rewrite a link target: sibling docs become pages, other repo files go to GitHub.
function fixHref(href) {
  if (/^(https?:|mailto:|#)/.test(href)) return href;
  const [file, hash] = href.split("#");
  const name = file.replace(/^\.\//, "");
  const m = name.match(/^([\w-]+)\.md$/);
  if (m && known.has(m[1])) return `${BASE}${m[1]}/${hash ? "#" + hash : ""}`;
  const repoPath = path.posix.normalize(path.posix.join("docs", name));
  return `${GITHUB}/blob/main/${repoPath}${hash ? "#" + hash : ""}`;
}

function render(md) {
  const toc = [];
  const r = new marked.Renderer();
  r.heading = function ({ tokens, depth }) {
    const html = this.parser.parseInline(tokens);
    const id = slugify(html);
    if (depth === 2) toc.push({ id, text: html.replace(/<[^>]+>/g, "") });
    return `<h${depth} id="${id}">${html}${depth > 1 ? `<a class="anchor" href="#${id}" aria-label="Link to this section">#</a>` : ""}</h${depth}>\n`;
  };
  r.link = function ({ href, title, tokens }) {
    return `<a href="${esc(fixHref(href))}"${title ? ` title="${esc(title)}"` : ""}>${this.parser.parseInline(tokens)}</a>`;
  };
  r.code = ({ text, lang }) => `<pre><code${lang ? ` class="lang-${esc(lang)}"` : ""}>${esc(text)}</code></pre>\n`;
  r.table = function (token) {
    const head = token.header.map((c) => `<th>${this.parser.parseInline(c.tokens)}</th>`).join("");
    const rows = token.rows.map((row) => `<tr>${row.map((c) => `<td>${this.parser.parseInline(c.tokens)}</td>`).join("")}</tr>`).join("");
    return `<div class="table"><table><thead><tr>${head}</tr></thead><tbody>${rows}</tbody></table></div>\n`;
  };
  const html = marked.parse(md, { renderer: r, gfm: true });
  return { html, toc };
}

const css = `
:root{--bg:#fff;--panel:#f6f6f4;--text:#161614;--muted:#5d5d58;--line:#e3e3df;--accent:#1f6f5c;--accent-soft:#effcf8;--code:#f2f2ef}
:root.dark{--bg:#151513;--panel:#1b1b19;--text:#f1f1ee;--muted:#a3a39d;--line:#2c2c29;--accent:#5fc4a8;--accent-soft:#0f2a24;--code:#1d1d1a}
@font-face{font-family:Inter;src:url(${BASE}fonts/inter.woff2) format("woff2");font-weight:100 900;font-display:swap}
@font-face{font-family:"JetBrains Mono";src:url(${BASE}fonts/jetbrains-mono.woff2) format("woff2");font-weight:100 800;font-display:swap}
*{box-sizing:border-box}html{scroll-behavior:smooth;scroll-padding-top:5rem}
body{margin:0;background:var(--bg);color:var(--text);font:16px/1.7 Inter,system-ui,sans-serif;-webkit-font-smoothing:antialiased}
a{color:var(--accent);text-underline-offset:3px}a:hover{text-decoration-thickness:2px}
header{position:sticky;top:0;z-index:5;background:color-mix(in srgb,var(--bg) 85%,transparent);backdrop-filter:blur(8px);border-bottom:1px solid var(--line)}
.bar{max-width:76rem;margin:auto;height:4rem;padding:0 1.25rem;display:flex;align-items:center;gap:1.25rem}
.brand{font-weight:600;font-size:1.1rem;color:var(--text);text-decoration:none;letter-spacing:-.01em}
.brand span{color:var(--muted);font-weight:400;margin-left:.5rem}
.bar nav{margin-left:auto;display:flex;gap:1.1rem;align-items:center;font-size:.9rem}
.bar nav a{color:var(--muted);text-decoration:none}.bar nav a:hover{color:var(--text)}
button.theme{background:none;border:0;color:var(--muted);cursor:pointer;font:inherit;padding:.25rem .5rem;border-radius:.5rem}
button.theme:hover{color:var(--text)}
.layout{max-width:76rem;margin:auto;padding:0 1.25rem;display:grid;grid-template-columns:15rem minmax(0,1fr) 13rem;gap:2.5rem}
aside{position:sticky;top:4rem;align-self:start;max-height:calc(100vh - 4rem);overflow:auto;padding:2rem 0;font-size:.9rem}
aside h2{font-size:.72rem;letter-spacing:.08em;text-transform:uppercase;color:var(--muted);margin:1.4rem 0 .4rem;font-weight:600}
aside h2:first-child{margin-top:0}
aside ul{list-style:none;margin:0;padding:0}
aside a{display:block;padding:.28rem .7rem;border-radius:.5rem;color:var(--muted);text-decoration:none}
aside a:hover{color:var(--text);background:var(--panel)}
aside a[aria-current]{color:var(--accent);background:var(--accent-soft);font-weight:500}
main{padding:2.5rem 0 6rem;min-width:0}
main h1{font-size:2.2rem;line-height:1.15;letter-spacing:-.02em;margin:0 0 1.2rem}
main h2{font-size:1.5rem;letter-spacing:-.01em;margin:3rem 0 .8rem;padding-top:1.5rem;border-top:1px solid var(--line)}
main h3{font-size:1.15rem;margin:2rem 0 .5rem}main h4{margin:1.5rem 0 .4rem}
main p,main li{max-width:46rem}
.anchor{margin-left:.5rem;color:var(--muted);text-decoration:none;opacity:0;font-weight:400}
h2:hover .anchor,h3:hover .anchor,h4:hover .anchor{opacity:1}
code{font:.86em "JetBrains Mono",ui-monospace,Menlo,monospace;background:var(--code);border:1px solid var(--line);padding:.1em .35em;border-radius:.35rem}
pre{background:var(--code);border:1px solid var(--line);border-radius:.75rem;padding:1rem 1.1rem;overflow:auto;line-height:1.6}
pre code{background:none;border:0;padding:0;font-size:.82rem}
blockquote{margin:1.2rem 0;padding:.1rem 1rem;border-left:3px solid var(--accent);background:var(--accent-soft);border-radius:0 .5rem .5rem 0}
.table{overflow:auto;margin:1.2rem 0;border:1px solid var(--line);border-radius:.75rem}
table{border-collapse:collapse;width:100%;font-size:.92rem}
th,td{text-align:left;padding:.6rem .85rem;border-bottom:1px solid var(--line);vertical-align:top}
th{background:var(--panel);font-weight:600}tr:last-child td{border-bottom:0}
hr{border:0;border-top:1px solid var(--line);margin:2rem 0}
.toc{position:sticky;top:4rem;align-self:start;padding:2.5rem 0;font-size:.84rem;max-height:calc(100vh - 4rem);overflow:auto}
.toc h2{font-size:.72rem;letter-spacing:.08em;text-transform:uppercase;color:var(--muted);margin:0 0 .6rem;font-weight:600}
.toc a{display:block;color:var(--muted);text-decoration:none;padding:.2rem 0}.toc a:hover{color:var(--text)}
.pn{display:flex;justify-content:space-between;gap:1rem;margin-top:4rem;padding-top:1.5rem;border-top:1px solid var(--line)}
.pn a{border:1px solid var(--line);border-radius:.75rem;padding:.7rem 1rem;text-decoration:none;color:var(--text);min-width:10rem}
.pn small{display:block;color:var(--muted)}.pn a:hover{border-color:var(--accent)}.pn .next{margin-left:auto;text-align:right}
.edit{margin-top:2rem;font-size:.85rem;color:var(--muted)}
@media(max-width:1000px){.layout{grid-template-columns:minmax(0,1fr)}aside{position:static;max-height:none;padding:1rem 0;border-bottom:1px solid var(--line)}.toc{display:none}}
@media(prefers-reduced-motion:reduce){html{scroll-behavior:auto}}
`;

const themeInit = `try{if(localStorage.getItem("boardui:theme")!=="light")document.documentElement.classList.add("dark")}catch(e){document.documentElement.classList.add("dark")}`;
const themeBtn = `document.getElementById("t").onclick=function(){var d=document.documentElement.classList.toggle("dark");try{localStorage.setItem("boardui:theme",d?"dark":"light")}catch(e){}}`;

function shell({ title, slug, body, toc, prev, next, source }) {
  const nav = groups.map(([g, items]) =>
    `<h2>${esc(g)}</h2><ul>${items.map(([s, , label]) => `<li><a href="${url(s)}"${s === slug ? ' aria-current="page"' : ""}>${esc(label)}</a></li>`).join("")}</ul>`).join("");
  const tocHtml = toc.length ? `<div class="toc"><h2>On this page</h2>${toc.map((t) => `<a href="#${t.id}">${esc(t.text)}</a>`).join("")}</div>` : `<div class="toc"></div>`;
  const pn = `<div class="pn">${prev ? `<a href="${url(prev.slug)}"><small>Previous</small>${esc(prev.label)}</a>` : "<span></span>"}${next ? `<a class="next" href="${url(next.slug)}"><small>Next</small>${esc(next.label)}</a>` : ""}</div>`;
  const desc = "Svetra documentation: design your app's data in svetra.yaml, get a locked-down Supabase backend and tests that prove it.";
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>${esc(title)} · Svetra docs</title><meta name="description" content="${esc(desc)}">
<link rel="canonical" href="https://555aaditya.github.io${url(slug).slice(0)}">
<script>${themeInit}</script><style>${css}</style></head><body>
<header><div class="bar"><a class="brand" href="/Svetra/">Svetra<span>docs</span></a><nav aria-label="Main"><a href="/Svetra/">Home</a><a href="${GITHUB}">GitHub</a><button class="theme" id="t" type="button" aria-label="Toggle light and dark mode">Theme</button></nav></div></header>
<div class="layout"><aside aria-label="Docs">${nav}</aside><main>${body}${pn}<p class="edit"><a href="${GITHUB}/blob/main/${source}">Edit this page on GitHub</a></p></main>${tocHtml}</div>
<script>${themeBtn}</script></body></html>`;
}

await mkdir(path.join(out, "fonts"), { recursive: true });
await copyFile(path.join(root, "node_modules/@fontsource-variable/inter/files/inter-latin-wght-normal.woff2"), path.join(out, "fonts/inter.woff2"));
await copyFile(path.join(root, "node_modules/@fontsource-variable/jetbrains-mono/files/jetbrains-mono-latin-wght-normal.woff2"), path.join(out, "fonts/jetbrains-mono.woff2"));

for (const [i, p] of pages.entries()) {
  const md = await readFile(p.file, "utf8");
  const h1 = md.match(/^# (.+)$/m)?.[1] ?? p.label;
  const { html, toc } = render(md);
  const source = p.slug === "start" ? "site/docs-src/start.md" : `docs/${path.basename(p.file)}`;
  const page = shell({ title: p.slug === "start" ? "Get started" : h1.replace(/`/g, ""), slug: p.slug, body: html, toc, prev: pages[i - 1], next: pages[i + 1], source });
  const dir = p.slug === "start" ? out : path.join(out, p.slug);
  await mkdir(dir, { recursive: true });
  await writeFile(path.join(dir, "index.html"), page);
}
console.log(`docs: wrote ${pages.length} pages to dist/docs`);
