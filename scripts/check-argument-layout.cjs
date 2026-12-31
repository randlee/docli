#!/usr/bin/env node
// Verify generated site-{default,quarto-docs,fancytree-nav}/{camera,discover,layout-stress,synth4}.html.
// Usage: NODE_PATH=/path/to/node_modules DOCLI_CHROME=/path/to/chrome \
//   node scripts/check-argument-layout.cjs /path/to/sites-root
//   node scripts/check-argument-layout.cjs --cli /path/to/generated-site [route]
// Requires playwright-core 1.66.1 and Chrome. This optional browser check is not run in CI.
// Consumer: doc-quality, gating argument-table, schema-page, and CLI-route layout against overflow.
// Retire when equivalent argument, schema, and CLI-route browser coverage runs in CI.
"use strict";
if (process.argv[2] === "--cli") { require("./check-cli-route-layout.cjs"); return; }
if (process.argv[2] === "--schema") { require("./check-schema-layout.cjs"); return; }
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
// #107 intentionally caps unbreakable identifiers in section cells and lets
// those cells scroll. These exact fixture values exercise that contract.
const allowedScrollableSectionIdentifiers = new Set([
  "DOCLI_EXTREMELY_LONG_ENVIRONMENT_VARIABLE_NAME_FOR_LAYOUT_TESTING",
  "DOCLI.LAYOUT_STRESS_ERROR_CODE_WITH_LONG_SUFFIX",
  "DOCLI_LONG_HYPHENATED_ENVIRONMENT_NAME_FOR_SYNTH4_ALPHA",
  "DOCLI_LONG_HYPHENATED_ENVIRONMENT_NAME_FOR_SYNTH4_BRAVO",
  "DOCLI_LONG_HYPHENATED_ENVIRONMENT_NAME_FOR_SYNTH4_CHARLIE",
]);

(async () => {
  const options = {headless: true};
  if (process.env.DOCLI_CHROME) options.executablePath = process.env.DOCLI_CHROME;
  const browser = await chromium.launch(options);
  let pages = 0, tables = 0, cells = 0, sectionTables = 0, containedIdentifiers = 0, stressChecks = 0;
  try {
    for (const pack of ["default", "quarto-docs", "fancytree-nav"]) {
      for (const width of widths) {
        for (const model of ["camera", "discover", "layout-stress", "synth4"]) {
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
                const clippedIdentifiers = [...table.querySelectorAll(".docli-identifier")].filter(item => getComputedStyle(item).display !== "inline" && item.scrollWidth > item.clientWidth).map(item => item.textContent);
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
                const sections = [...document.querySelectorAll(".docli-section-table")].map(section => {
                  const sectionCard = section.closest(".card"), box = section.getBoundingClientRect(), cardRect = sectionCard.getBoundingClientRect();
                  return {tableWidth: section.offsetWidth, cardWidth: sectionCard.clientWidth, cardScrollWidth: sectionCard.scrollWidth,
                    crossesCard: box.left < cardRect.left - 0.5 || box.right > cardRect.right + 0.5,
                    clipped: [...section.querySelectorAll("th,td")].filter(cell => cell.scrollWidth > cell.clientWidth).map(cell => cell.textContent.trim()),
                    contained: [...section.querySelectorAll(".docli-identifier")].filter(item => item.scrollWidth > item.clientWidth).map(item => item.textContent)};
                });
                const choices = [...table.querySelectorAll("td.docli-choices")].map(cell => ({
                  text: cell.textContent, items: [...cell.querySelectorAll(":scope > .docli-identifier")].map(item => item.textContent),
                  lines: new Set([...cell.querySelectorAll(":scope > .docli-identifier")].flatMap(item => [...item.getClientRects()].map(rect => Math.round(rect.y)))).size
                }));
                const defaults = [...table.querySelectorAll("tbody tr td:nth-child(5)")].map(cell => cell.textContent);
                const description = headers[headers.length - 1], descriptionText = document.createRange();
                descriptionText.selectNodeContents(description);
                const descriptionSpare = Math.max(0, description.clientWidth - descriptionText.getBoundingClientRect().width - 2);
                return {cellCount: allCells.length, pageWidth: document.documentElement.scrollWidth, descriptionSpare,
                  cardWidth: card.clientWidth, cardScrollWidth: card.scrollWidth,
                  cardOverflowX: getComputedStyle(card).overflowX, tableWidth: table.offsetWidth,
                  crossesCard: tableBox.right > cardBox.right + 0.5 || tableBox.left < cardBox.left - 0.5,
                  clipped, clippedIdentifiers, headerOverlap, headerOutside, names, sections, choices, defaults};
              });
              pages++;
              if (!result) continue;
              tables++; cells += result.cellCount;
              sectionTables += result.sections.length;
              containedIdentifiers += result.sections.reduce((count, section) => count + section.contained.length, 0);
              const badSections = result.sections.filter(section => section.tableWidth > section.cardWidth || section.cardScrollWidth > section.cardWidth || section.crossesCard || section.clipped.length || section.contained.some(text => !allowedScrollableSectionIdentifiers.has(text)));
              if (badSections.length) throw new Error(JSON.stringify({pack, width, model, anchor, badSections}));
              if (model === "layout-stress" && anchor === "layout-stress") {
                const expected = ["json", "text", "yaml", "pretty-print", "html", "csv", "raw-data", "structured-output"];
                const first = result.choices[0];
                if (!first || JSON.stringify(first.items) !== JSON.stringify(expected) || first.text !== expected.join(", ") || (width === 761 && first.lines < 2) || !result.defaults.includes("LONG_DEFAULT_VALUE_WITH_UNDERSCORES_AND_NO_NATURAL_BREAKPOINTS_1234567890") || result.sections.length < 3) {
                  throw new Error(JSON.stringify({pack, width, model, anchor, choices: result.choices, defaults: result.defaults, sections: result.sections}));
                }
                stressChecks++;
              }
              const unexpectedlyWrapped = width >= 1440 && result.names.filter(name => name.lines > 1 && name.intrinsicWidth <= name.maxWidth + 0.5 && name.intrinsicWidth <= name.availableWidth + result.descriptionSpare);
              const scrollContainedOverflow = result.cardOverflowX === "auto"
                && result.cardScrollWidth > result.cardWidth
                && result.pageWidth <= width;
              const expectedSynth4Scroll = model === "synth4" && width >= 1440
                && (pack === "quarto-docs" || pack === "fancytree-nav")
                && anchor === "synth4";
              const tableExceedsCard = result.tableWidth > result.cardWidth || result.cardScrollWidth > result.cardWidth || result.crossesCard;
              if ((expectedSynth4Scroll && !scrollContainedOverflow) || result.pageWidth > width || (tableExceedsCard && !scrollContainedOverflow) || result.clipped.length || result.clippedIdentifiers.length || result.headerOverlap || result.headerOutside.length || (unexpectedlyWrapped && unexpectedlyWrapped.length)) {
                throw new Error(JSON.stringify({pack, width, model, anchor, ...result, unexpectedlyWrapped}));
              }
            }
          } finally { await page.close(); }
        }
      }
      console.log(`${pack}: ${widths.length} widths passed`);
    }
    console.log(`PASS: ${pages} routes, ${tables} argument tables, ${cells} cells, ${sectionTables} section tables, ${stressChecks} stress cases, ${containedIdentifiers} contained long identifiers; widths ${widths.join(", ")}`);
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
