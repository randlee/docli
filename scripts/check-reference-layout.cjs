#!/usr/bin/env node
// Browser regression check for a generated site containing CLI, schema, and errors/ pages.
// Usage: NODE_PATH=/path/to/node_modules DOCLI_CHROME=/path/to/chrome node scripts/check-reference-layout.cjs SITE
"use strict";
const {chromium} = require("playwright-core");
const {pathToFileURL, fileURLToPath} = require("url");
const fs = require("fs"), path = require("path");
const root = process.argv[2];
if (!root) throw new Error("Pass a generated site root");
function htmlFiles(dir) {
  return fs.readdirSync(dir, {withFileTypes:true}).flatMap(entry => {
    const p=path.join(dir,entry.name);
    return entry.isDirectory() ? htmlFiles(p) : entry.name.endsWith(".html") ? [p] : [];
  }).sort();
}
(async()=>{
  const all=[...htmlFiles(path.join(root,"schema")), ...htmlFiles(path.join(root,"errors"))];
  const widths=[761,800,900,901,960,1440];
  const cli=path.join(root,"index.html");
  if (!fs.existsSync(cli) || !all.length) throw new Error("Expected CLI, schema and errors pages");
  const browser=await chromium.launch({headless:true,...(process.env.DOCLI_CHROME?{executablePath:process.env.DOCLI_CHROME}:{})});
  let checks=0,links=0,routes=0;
  try {
    for(const width of widths) {
      const page=await browser.newPage({viewport:{width,height:1000}});
      try {
        for(const file of all) {
          await page.goto(pathToFileURL(file).href,{waitUntil:"load"});
          const result=await page.evaluate(()=>({
            width:document.documentElement.scrollWidth,
            bad:[...document.querySelectorAll("th,td")].filter(e=>e.getClientRects().length && e.scrollWidth>e.clientWidth).map(e=>e.textContent.trim()),
            current:document.querySelectorAll('#tree [aria-current="page"]').length,
            hrefs:[...document.querySelectorAll('a[href]')].map(a=>new URL(a.getAttribute("href"), document.baseURI).href)
          }));
          if(result.width>width || result.bad.length || result.current!==1) throw new Error(JSON.stringify({file,width,...result}));
          if(width>=761 && width<=901) {
            await page.evaluate(()=>window.scrollTo(0,900));
            const shell=await page.evaluate(()=>{
              const aside=document.querySelector("main > aside").getBoundingClientRect();
              const article=document.querySelector("main > article").getBoundingClientRect();
              const position=getComputedStyle(document.querySelector("main > aside")).position;
              return {
                position,
                verticalOverlap:aside.bottom>article.top && article.bottom>aside.top,
                horizontalOverlap:aside.right>article.left && article.right>aside.left,
              };
            });
            if(width<=900 && (shell.position!=="static" || shell.verticalOverlap)) {
              throw new Error(JSON.stringify({file,width,scrollCheck:shell}));
            }
            if(width===901 && (shell.position!=="sticky" || shell.horizontalOverlap)) {
              throw new Error(JSON.stringify({file,width,scrollCheck:shell}));
            }
          }
          for(const href of result.hrefs) {
            if(!href.startsWith("file:")) continue;
            const target=fileURLToPath(new URL(href));
            if(!fs.existsSync(target)) throw new Error(`Broken link from ${file}: ${href}`);
            links++;
          }
          checks++;
        }
        const url=pathToFileURL(cli).href;
        await page.goto(url,{waitUntil:"load"});
        const anchors=await page.evaluate(()=>JSON.parse(document.getElementById("docli-search").textContent).map(x=>x.anchor));
        for(const anchor of anchors) {
          await page.goto(`${url}?route=${encodeURIComponent(anchor)}#${encodeURIComponent(anchor)}`,{waitUntil:"load"});
          const result=await page.evaluate(()=>({width:document.documentElement.scrollWidth,bad:[...document.querySelectorAll("th,td")].filter(e=>e.getClientRects().length && e.scrollWidth>e.clientWidth).map(e=>e.textContent.trim())}));
          if(result.width>width || result.bad.length) throw new Error(JSON.stringify({file:cli,width,anchor,...result}));
          routes++;
        }
      } finally { await page.close(); }
    }
    console.log(`PASS: ${checks} schema/error page-width checks, ${routes} CLI route checks, ${links} local links; widths ${widths.join(", ")}`);
  } finally {await browser.close();}
})().catch(error=>{console.error(error);process.exitCode=1;});
