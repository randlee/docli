#!/usr/bin/env node
// Verify generated site-{default,quarto-docs,fancytree-nav}/{camera,discover}.html.
// Usage: NODE_PATH=/path/to/node_modules DOCLI_CHROME=/path/to/chrome \
//   node scripts/check-argument-layout.cjs /path/to/sites-root
// Requires playwright-core 1.66.1 and Chrome. This optional browser check is not run in CI.
// Consumer: doc-quality, gating argument-table layout against card overflow and clipped cells.
// Retire when equivalent browser coverage runs in CI.
"use strict";
const { chromium } = require("playwright-core");
const { pathToFileURL } = require("url");
const path = require("path");

const root = process.argv[2];
if (!root) throw new Error("Pass the directory containing site-default, site-quarto-docs and site-fancytree-nav");
const defaultWidths = [...new Set(Array.from({length: 21}, (_, i) => 761 + i * 40).concat([960, 1100, 1440, 1600]))].sort((a, b) => a - b);
const widths = process.env.DOCLI_LAYOUT_WIDTHS
  ? process.env.DOCLI_LAYOUT_WIDTHS.split(",").map(Number)
  : defaultWidths;
if (widths.some(width => !Number.isInteger(width) || width < 761)) throw new Error("Invalid desktop width");

(async () => {
  const options = {headless: true};
  if (process.env.DOCLI_CHROME) options.executablePath = process.env.DOCLI_CHROME;
  const browser = await chromium.launch(options);
  let pages = 0, tables = 0, cells = 0;
  try {
    for (const pack of ["default", "quarto-docs", "fancytree-nav"]) {
      for (const width of widths) {
        for (const model of ["camera", "discover"]) {
          const url = pathToFileURL(path.join(root, `site-${pack}`, `${model}.html`)).href;
          const page = await browser.newPage({viewport: {width, height: 1000}});
          try {
            await page.goto(url, {waitUntil: "load"});
            const anchors = await page.evaluate(() => JSON.parse(document.getElementById("docli-search").textContent).map(item => item.anchor));
            for (const anchor of anchors) {
              // A fresh navigation executes the renderer synchronously; no timing or event-order assumptions.
              await page.goto(`${url}?route=${encodeURIComponent(anchor)}#${encodeURIComponent(anchor)}`, {waitUntil: "load"});
              const result = await page.evaluate(() => {
                const table = document.querySelector(".docli-argument-table");
                if (!table) return null;
                const card = table.closest(".card");
                const allCells = [...table.querySelectorAll("th,td")];
                const headers = [...table.querySelectorAll("thead th")];
                const cardBox = card.getBoundingClientRect(), tableBox = table.getBoundingClientRect();
                const clipped = allCells.filter(cell => cell.scrollWidth > cell.clientWidth).map(cell => cell.textContent.trim());
                const clippedIdentifiers = [...table.querySelectorAll(".docli-identifier")].filter(item => item.scrollWidth > item.clientWidth).map(item => item.textContent);
                const headerOverlap = headers.some((header, index) => index > 0 && header.getBoundingClientRect().left < headers[index - 1].getBoundingClientRect().right - 0.5);
                const headerOutside = headers.filter(header => {
                  const box = header.getBoundingClientRect(), range = document.createRange();
                  range.selectNodeContents(header);
                  return [...range.getClientRects()].some(rect => rect.left < box.left - 0.5 || rect.right > box.right + 0.5);
                }).map(header => header.textContent);
                const names = [...table.querySelectorAll("td:first-child .docli-identifier")].map(item => {
                  const spans = [...item.querySelectorAll("span")].filter(span => span.firstChild);
                  const rects = spans.flatMap(span => { const range = document.createRange(); range.selectNodeContents(span.firstChild); return [...range.getClientRects()]; });
                  return {text: item.textContent, lines: new Set(rects.map(rect => Math.round(rect.y))).size,
                    intrinsicWidth: rects.reduce((sum, rect) => sum + rect.width, 0), availableWidth: item.clientWidth,
                    maxWidth: parseFloat(getComputedStyle(item).maxWidth)};
                });
                const description = headers[headers.length - 1], descriptionText = document.createRange();
                descriptionText.selectNodeContents(description);
                const descriptionSpare = Math.max(0, description.clientWidth - descriptionText.getBoundingClientRect().width - 2);
                return {cellCount: allCells.length, pageWidth: document.documentElement.scrollWidth, descriptionSpare,
                  cardWidth: card.clientWidth, cardScrollWidth: card.scrollWidth, tableWidth: table.offsetWidth,
                  crossesCard: tableBox.right > cardBox.right + 0.5 || tableBox.left < cardBox.left - 0.5,
                  clipped, clippedIdentifiers, headerOverlap, headerOutside, names};
              });
              pages++;
              if (!result) continue;
              tables++; cells += result.cellCount;
              const unexpectedlyWrapped = width >= 1440 && result.names.filter(name => name.lines > 1 && name.intrinsicWidth <= name.maxWidth + 0.5 && name.intrinsicWidth <= name.availableWidth + result.descriptionSpare);
              if (result.pageWidth > width || result.tableWidth > result.cardWidth || result.cardScrollWidth > result.cardWidth || result.crossesCard || result.clipped.length || result.clippedIdentifiers.length || result.headerOverlap || result.headerOutside.length || (unexpectedlyWrapped && unexpectedlyWrapped.length)) {
                throw new Error(JSON.stringify({pack, width, model, anchor, ...result, unexpectedlyWrapped}));
              }
            }
          } finally { await page.close(); }
        }
      }
      console.log(`${pack}: ${widths.length} widths passed`);
    }
    console.log(`PASS: ${pages} routes, ${tables} argument tables, ${cells} cells; widths ${widths.join(", ")}`);
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
