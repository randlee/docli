"use strict";
const fs=require("fs"),vm=require("vm"),stub=require("./dom-stub.js");
const request=JSON.parse(fs.readFileSync(0,"utf8"));
const paths=request.paths||["templates/html/default/script.js","templates/html/cli-doc/script.js","templates/html/quarto-docs/script.js","templates/html/fancytree-nav/docli-app.js"];
const output=[];
for(const [modelIndex,model] of request.models.entries()){
 for(const path of paths){
  const env=stub.create(model,[]); const context=vm.createContext({document:env.document,window:env.window,location:env.location,jQuery:env.jQuery,__docliReserveAnchors: request.reserve !== false});
  vm.runInContext(fs.readFileSync(path,"utf8"),context,{filename:path}); env.drain();
  if(request.targetHash){env.location.hash=request.targetHash;env.drain();}
  const sections=env.sections();
  if(model.sections){
   const definitions=[
    ["environment","Environment",[["Name","name"],["Description","description"],["Option","option"]]],
    ["exit_codes","Exit codes",[["Code","code"],["Meaning","meaning"]]],
    ["error_codes","Error codes",[["Code","code"],["Meaning","meaning"],["Exit code","exit_code"]]]
   ];
   for(const [key,title,columns] of definitions){
    for(const row of model.sections[key]||[]){
     const section=sections.find(item=>item.section===key);
     if(!section||!section.aria.includes(title))throw Error("reserved section DOM was not rendered: "+key+" in "+path);
     for(const [label,field] of columns){
      const expected=row[field]==null?"":String(row[field]);
      if(!section.cells.some(cell=>cell.label===label&&cell.text===expected))throw Error("reserved section cell was not rendered: "+key+"."+field+" in "+path);
     }
    }
   }
  }
  const anchors=env.anchors(); const hashes=[]; if(request.targetHash){hashes.push(env.location.hash);}else{for(const anchor of anchors) { env.activate(anchor); env.drain(); hashes.push(env.location.hash); }}
  output.push({modelIndex,path,anchors,hashes,sections,choices:env.choices(),identifiers:env.identifiers(),seeAlso:env.seeAlso()});
 }
}
if(request.selfTest){const env=stub.create({name:"a"},[]); for(const fn of [()=>env.document.nonexistent,()=>env.document.querySelectorAll("unsupported"),()=>env.document.createElement("div").nonexistent(),()=>{env.document.extra=1;},()=>env.window.extra,()=>env.location.extra,()=>env.document.createElement("div").classList.extra,()=>env.document.createElement("div").querySelector("unsupported"),()=>env.document.createElement("div").addEventListener("unsupported",()=>{}),()=>env.document.createElement("div").children,()=>env.document.createElement("div").parent,()=>env.document.createElement("div").attrs,()=>env.jQuery.extra,()=>env.jQuery.fn.extra,()=>env.jQuery.ui.extra,()=>env.jQuery.ui.fancytree.extra,()=>env.window.toString,()=>env.document.createElement("div").constructor,()=>env.document.createElement("div").classList.toString,()=>env.jQuery.fn.toString,()=>env.document.createElement("div").dataset.extra,()=>env.document.createElement("div").setAttribute("onclick","x")]) {let threw=false;try{fn();}catch{threw=true;}if(!threw)throw Error("unsupported API accepted");} if(!stub.surface.element.includes("append") || !stub.surface.dataset.includes("section") || !stub.surface.dataset.includes("label") || (!stub.surface.attributes.includes("aria-label") || !stub.surface.attributes.includes("href")))throw Error("surface list missing section operations");
 const host=env.document.getElementById("tree"), child=env.document.createElement("button"); child.id="dynamic"; child.className="docli-caret"; host.append(child);
 if(env.document.getElementById("dynamic")!==child || host.querySelector(":scope > .docli-caret")!==child)throw Error("DOM lookup failed");
 child.classList.add("open"); if(child.classList.toggle("open",false)!==false)throw Error("classList failed");
 let clicked=0, hashes=0; child.addEventListener("click",()=>clicked++); env.dispatch(child,"click"); if(clicked!==1)throw Error("click dispatch failed");
 env.window.addEventListener("hashchange",()=>hashes++); env.location.hash="route"; if(hashes!==0)throw Error("hashchange was synchronous"); env.drain(); if(hashes!==1)throw Error("hashchange did not drain");
 child.remove(); if(env.document.getElementById("dynamic"))throw Error("remove failed");
}
process.stdout.write(JSON.stringify(output));
