"use strict";
const surface = Object.freeze({
  document: ["getElementById", "createElement", "querySelectorAll"],
  element: ["querySelector", "append", "before", "replaceChildren", "remove", "dataset", "hidden", "className", "type", "value", "id", "setAttribute", "getAttribute", "textContent", "classList", "addEventListener"],
  selectors: [":scope > .children", ":scope > .docli-caret", "#tree .docli-cmd", "#tree li.node"],
  dataset: ["anchor", "section", "label"], attributes: ["aria-current", "aria-expanded", "aria-label", "href"],
  classList: ["add", "toggle"], window: ["addEventListener"], events: ["click", "input", "hashchange"],
  jquery: ["fn.fancytree", "ui.fancytree.getTree", "getNodeByKey", "getRootNode", "visit", "key", "parent", "isRootNode", "show", "hide", "setExpanded", "setActive", "makeVisible"]
});
function strict(target, allowed, bindMethods=false) { return new Proxy(target, { get(o, k, r) { if (typeof k === "symbol" || (allowed ? allowed.includes(k) : Object.prototype.hasOwnProperty.call(o,k))) { const value=Reflect.get(o,k,r); return bindMethods && typeof value === "function" ? value.bind(o) : value; } throw Error("unsupported API: " + String(k)); }, set(o,k,v,r) { if (!(allowed ? allowed.includes(k) : Object.prototype.hasOwnProperty.call(o,k))) throw Error("unsupported API: " + String(k)); return Reflect.set(o,k,v,r); } }); }
function create(model, search) {
  const listeners = new Map(), queue = [];
  function on(target, type, fn) { if (!surface.events.includes(type)) throw Error("unsupported event: " + type); const key = target + ":" + type; (listeners.get(key) || (listeners.set(key, []), listeners.get(key))).push(fn); }
  let seq = 0;
  const raw = new WeakMap();
  function unwrap(node) { return raw.get(node) || node; }
  class Element {
    constructor(tag) { this.tag=tag; this.children=[]; this.parent=null; this.dataset=strict({anchor:undefined, section:undefined, label:undefined}, surface.dataset); this.hidden=false; this.className=""; this.type=""; this.value=""; this.id=""; this._text=""; this.attrs={}; this.token=String(++seq); const self=this; this.classList=strict({ add(name) { const set=new Set(self.className.split(/\s+/).filter(Boolean)); set.add(name); self.className=[...set].join(" "); }, toggle(name,force) { const set=new Set(self.className.split(/\s+/).filter(Boolean)); const enabled=force===undefined ? !set.has(name) : !!force; if(enabled)set.add(name);else set.delete(name); self.className=[...set].join(" "); return enabled; } }); }
    get textContent() { const node=unwrap(this); return node._text + node.children.map(child => child.textContent).join(""); }
    set textContent(value) { const node=unwrap(this); node._text=String(value); node.children=[]; }
    append(...nodes) { for(const node of nodes){ unwrap(node).parent=this; this.children.push(node); } }
    before(node) { if(this.parent){ unwrap(node).parent=this.parent; this.parent.children.splice(this.parent.children.findIndex(x=>unwrap(x)===this),0,node); } }
    replaceChildren(...nodes) { for(const child of this.children)unwrap(child).parent=null; this.children=[]; this.append(...nodes); }
    remove() { if(this.parent){ const i=this.parent.children.findIndex(x=>unwrap(x)===this); if(i>=0)this.parent.children.splice(i,1); this.parent=null; } }
    setAttribute(name,value) { if(!surface.attributes.includes(name))throw Error("unsupported attribute: "+name); this.attrs[name]=String(value); }
    getAttribute(name) { return this.attrs[name] ?? null; }
    addEventListener(type,fn) { on(this.token,type,fn); }
    querySelector(selector) { if(!surface.selectors.slice(0,2).includes(selector))throw Error("unsupported selector: "+selector); const cls=selector.split(".").pop(); return this.children.find(x=>x.className.split(/\s+/).includes(cls)) || null; }
  }
  function el(tag) { const state=new Element(tag); const proxy=strict(state,surface.element,true); raw.set(proxy,state); return proxy; }
  const body=el("body"), tree=el("nav"), detail=el("main"), searchEl=el("input"), layout=el("div"), toggle=el("button"), data=el("script"), searchNode=el("script");
  for(const [e,id] of [[tree,"tree"],[detail,"detail"],[searchEl,"search"],[layout,"quarto-content"],[toggle,"sidebar-toggle"],[data,"docli-data"],[searchNode,"docli-search"]]) { e.id=id; body.append(e); }
  data.textContent=JSON.stringify(model); searchNode.textContent=JSON.stringify(search);
  const staticNode=el("ul"); staticNode.id="preexisting-static-tree"; tree.append(staticNode);
  function all(node) { return [node,...unwrap(node).children.flatMap(all)]; }
  const document=strict({ getElementById(id) { return all(body).find(x=>x.id===id) || null; }, createElement:el, querySelectorAll(selector) { if(!surface.selectors.slice(2).includes(selector))throw Error("unsupported selector: "+selector); const list=all(tree); if(selector==="#tree .docli-cmd") return list.filter(x=>x.className.split(/\s+/).includes("docli-cmd")); return list.filter(x=>unwrap(x).tag==="li" && x.className.split(/\s+/).includes("node")); } });
  const window=strict({ addEventListener(type,fn){on("window",type,fn);} });
  let hash="";
  const location=strict({ get hash(){return hash;}, set hash(value){const next=value.startsWith("#")?value:"#"+value; if(next!==hash){hash=next;queue.push(()=>dispatch("window","hashchange"));}} });
  function dispatch(target,type){for(const fn of listeners.get(target+":"+type)||[])fn({type});}
  let fancyTree=null, fancyActivate=null;
  function jQuery(arg){ if(typeof arg==="function"){arg();return;} if(arg!==tree)throw Error("unsupported jquery target"); return strict({fancytree(options){ fancyActivate=options.activate; if(unwrap(tree).children.length)throw Error("fancytree host was not cleared"); const childMap=new WeakMap(); const root={isRootNode(){return true;},visit(fn){function walk(n){fn(n);childMap.get(n).forEach(walk);}childMap.get(rootProxy).forEach(walk);}}; const rootProxy=strict(root,["isRootNode","visit"]); function node(source,parent){ const n=strict({key:source.key,parent,isRootNode(){return false;},show(){},hide(){},setExpanded(){},setActive(){},makeVisible(){}},["key","parent","isRootNode","show","hide","setExpanded","setActive","makeVisible"]); childMap.set(n,(source.children||[]).map(x=>node(x,n))); return n; } childMap.set(rootProxy,options.source.map(x=>node(x,rootProxy))); fancyTree=strict({getNodeByKey(key){let found=null;root.visit(n=>{if(n.key===key)found=n;});return found;},getRootNode(){return rootProxy;}}); }}); }
  jQuery.fn=strict({fancytree(){}}); jQuery.ui=strict({fancytree:strict({getTree(){return fancyTree;}})});
  const strictJQuery=strict(jQuery, ["fn", "ui"]);
  function activate(anchor) { if(fancyTree) { if(!fancyTree.getNodeByKey(anchor)) throw Error("missing fancy node"); fancyActivate({}, {node: fancyTree.getNodeByKey(anchor)}); } else { const button=document.querySelectorAll("#tree .docli-cmd").find(x=>x.dataset.anchor===anchor); if(!button)throw Error("missing button"); dispatch(unwrap(button).token,"click"); } }
  function drain(){let count=0; while(queue.length){if(++count>100)throw Error("hashchange loop");queue.shift()();}}
  function anchors(){if(fancyTree){const result=[];fancyTree.getRootNode().visit(n=>result.push(n.key));return result;}return document.querySelectorAll("#tree .docli-cmd").map(e=>e.dataset.anchor);}
  return {document,window,location,jQuery:strictJQuery,drain,anchors,activate,choices(){return all(detail).filter(node=>node.className.split(/\s+/).includes("docli-choices")).map(node=>({text:node.textContent, parts:unwrap(node).children.map(child=>({className:child.className,text:child.textContent}))}));},identifiers(){return all(detail).filter(node=>node.className.split(/\s+/).includes("docli-identifier")).map(node=>({text:node.textContent, parts:unwrap(node).children.map(child=>({tag:unwrap(child).tag,text:child.textContent}))}));},detailText(){return detail.textContent;}, sections(){return all(detail).filter(node=>node.dataset.section !== undefined).map(node=>({section:node.dataset.section, text:node.textContent, labels:all(node).filter(item=>item.dataset.label !== undefined).map(item=>item.dataset.label), cells:all(node).filter(item=>item.dataset.label !== undefined).map(item=>({label:item.dataset.label,text:item.textContent})), aria:all(node).map(item=>item.getAttribute("aria-label")).filter(Boolean)}));}, seeAlso(){return all(detail).filter(node=>node.dataset.section==="see_also").flatMap(card=>all(card).filter(node=>unwrap(node).tag==="li").map(row=>{const nodes=all(row);const link=nodes.find(node=>unwrap(node).tag==="a");return {text:row.textContent,href:link?link.getAttribute("href"):null};}));}, dispatch(element,type){dispatch(unwrap(element).token,type);}, surface};
}
module.exports={surface,create};
