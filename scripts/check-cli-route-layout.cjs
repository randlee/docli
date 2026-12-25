// Consumer: doc-quality, gating the default CLI route against page overflow.
// Observed defect: docli-generate had scrollWidth 783px at a 761px viewport.
// Retire when equivalent CLI-route browser coverage runs in CI.
// Invoked by check-argument-layout.cjs --cli.
"use strict";
const { chromium } = require("playwright-core");
const { pathToFileURL } = require("url");
const path = require("path");

const root = process.argv[3];
if (!root) throw new Error("Pass the generated CLI site directory after --cli");
const route = process.argv[4] || "docli-generate";
const widths = process.env.DOCLI_LAYOUT_WIDTHS
  ? process.env.DOCLI_LAYOUT_WIDTHS.split(",").map(Number)
  : [761, 800, 900, 960, 1100, 1440];
if (widths.some(width => !Number.isInteger(width) || width < 761)) throw new Error("Invalid desktop width");

(async () => {
  const options = {headless:true};
  if (process.env.DOCLI_CHROME) options.executablePath = process.env.DOCLI_CHROME;
  const browser = await chromium.launch(options);
  try {
    const url = `${pathToFileURL(path.join(root, "index.html")).href}?route=${encodeURIComponent(route)}#${encodeURIComponent(route)}`;
    for (const width of widths) {
      const page = await browser.newPage({viewport:{width,height:1000}});
      try {
        await page.goto(url, {waitUntil:"load"});
        const layout = await page.evaluate(() => ({
          pageWidth:document.documentElement.scrollWidth,
          mainWidth:document.querySelector("main")?.clientWidth ?? null,
          mainScrollWidth:document.querySelector("main")?.scrollWidth ?? null,
          route:location.hash.slice(1),
          title:document.querySelector("#detail h2")?.textContent.trim() ?? null,
        }));
        if (layout.route !== route || !layout.title || layout.pageWidth > width || layout.mainScrollWidth > layout.mainWidth) {
          throw new Error(JSON.stringify({width,route,...layout}));
        }
      } finally { await page.close(); }
    }
    console.log(`PASS: CLI route ${route} at ${widths.length} widths (${widths.join(", ")})`);
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
