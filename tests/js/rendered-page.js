"use strict";
const fs = require("fs"), vm = require("vm"), stub = require("./dom-stub.js");
const input = JSON.parse(fs.readFileSync(0, "utf8"));
const html = input.html;
function embedded(id) {
  const start = `<script id="${id}" type="application/json">`;
  const begin = html.indexOf(start);
  if (begin < 0) throw Error("missing embedded " + id);
  const end = html.indexOf("</script>", begin + start.length);
  return JSON.parse(html.slice(begin + start.length, end));
}
const app = html.match(/<script>\s*([\s\S]*?)<\/script>/);
if (!app) throw Error("missing app script");
const env = stub.create(embedded("docli-data"), embedded("docli-search"));
env.location.hash = input.hash;
const context = vm.createContext({document:env.document, window:env.window, location:env.location, jQuery:env.jQuery});
vm.runInContext(app[1], context, {filename:"rendered-page"});
env.drain();
process.stdout.write(JSON.stringify({anchors:env.anchors(),hash:env.location.hash,detail:env.detailText()}));
