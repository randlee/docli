// Schema mode of check-argument-layout.cjs. Pass generated site roots after --schema.
"use strict";
const { chromium } = require("playwright-core");
const { pathToFileURL } = require("url");
const fs = require("fs");
const path = require("path");
const roots = process.argv.slice(3);
if (!roots.length) throw new Error("Pass at least one generated site root after --schema");
function pages(dir) {
  return fs.readdirSync(dir, {withFileTypes:true}).flatMap(entry => {
    const p = path.join(dir, entry.name);
    return entry.isDirectory() ? pages(p) : entry.name.endsWith(".html") ? [p] : [];
  }).sort();
}
(async () => {
  const browser = await chromium.launch({headless:true, ...(process.env.DOCLI_CHROME ? {executablePath: process.env.DOCLI_CHROME} : {})});
  let checks = 0, tabs = 0, searches = 0, hostile = 0;
  try {
    for (const root of roots) {
      const files = pages(path.join(root, "schema"));
      if (!files.length) throw new Error(`No schema pages in ${root}`);
      for (const width of [761, 960, 1440]) for (const file of files) {
        const page = await browser.newPage({viewport:{width,height:1000}});
        try {
          await page.goto(pathToFileURL(file).href, {waitUntil:"load"});
          const result = await page.evaluate(() => ({
            pageWidth: document.documentElement.scrollWidth,
            bad: [...document.querySelectorAll("th,td")].filter(e => e.getClientRects().length && e.scrollWidth > e.clientWidth).map(e => e.textContent),
            injected: window.__x,
            images: document.querySelectorAll("img").length,
            literal: document.body.textContent.includes("</script><script>window.__x=1</script>")
          }));
          if (result.pageWidth > width || result.bad.length || result.injected !== undefined || result.images) throw new Error(JSON.stringify({file,width,...result}));
          const buttons = page.locator('[role="tab"]');
          if (await buttons.count() > 1) {
            for (let i = 0; i < await buttons.count(); i++) {
              await buttons.nth(i).click();
              if (await buttons.nth(i).getAttribute("aria-selected") !== "true" || await page.locator('[data-panel]:visible').count() !== 1) throw new Error(`Broken tabs in ${file}`);
              const selected = await buttons.nth(i).evaluate(button => getComputedStyle(button).backgroundColor);
              const other = await buttons.nth((i + 1) % await buttons.count()).evaluate(button => getComputedStyle(button).backgroundColor);
              if (selected === other) throw new Error(`Selected tab is not visually distinct in ${file}`);
              const panelLayout = await page.evaluate(() => ({pageWidth:document.documentElement.scrollWidth, bad:[...document.querySelectorAll('th,td')].filter(e=>e.getClientRects().length && e.scrollWidth>e.clientWidth).map(e=>e.textContent)}));
              if (panelLayout.pageWidth > width || panelLayout.bad.length) throw new Error(JSON.stringify({file,width,tab:i,...panelLayout}));
              tabs++;
            }
          }
          const search = page.locator('#schema-search');
          if (await search.count()) {
            await search.fill('no-such-schema-item-xxxxxxxx');
            if (await page.locator('[data-search]:visible, .searchable:visible').count()) throw new Error(`Search failed in ${file}`);
            await search.fill(''); searches++;
          }
          if (result.literal) hostile++;
          checks++;
        } finally { await page.close(); }
      }
      const context = await browser.newContext({javaScriptEnabled:false});
      try {
        for (const file of files) {
          const page = await context.newPage();
          await page.goto(pathToFileURL(file).href, {waitUntil:"load"});
          const counts = await page.evaluate(() => ({all:document.querySelectorAll('[data-panel]').length, visible:[...document.querySelectorAll('[data-panel]')].filter(e=>e.getClientRects().length).length, injected:window.__x, literal:document.body.textContent.includes('</script><script>window.__x=1</script>')}));
          if (counts.all !== counts.visible || counts.injected !== undefined) throw new Error(`JS-disabled check failed: ${file}`);
          if (counts.literal) hostile++;
          await page.close();
        }
      } finally { await context.close(); }
    }
    if (process.env.DOCLI_EXPECT_HOSTILE && !hostile) throw new Error("Hostile fixture did not render literal text");
    console.log(`PASS: ${checks} page-width checks; ${tabs} tab checks; ${searches} search checks; ${hostile} hostile literal checks; widths 761, 960, 1440`);
  } finally { await browser.close(); }
})().catch(error => {console.error(error); process.exitCode = 1;});
