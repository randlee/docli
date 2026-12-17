"use strict";
const surface = Object.freeze({
  document: ["getElementById", "createElement", "querySelectorAll"],
  element: ["querySelector", "append", "before", "replaceChildren", "remove", "dataset", "hidden", "className", "type", "value", "id", "setAttribute", "getAttribute", "textContent", "classList", "addEventListener"],
  selectors: [":scope > .children", ":scope > .docli-caret", "#tree .docli-cmd", "#tree li.node"],
  classList: ["add", "toggle"], window: ["addEventListener"], events: ["click", "input", "hashchange"],
  jquery: ["fn.fancytree", "ui.fancytree.getTree", "getNodeByKey", "getRootNode", "visit", "key", "parent", "isRootNode", "show", "hide", "setExpanded", "setActive", "makeVisible"]
});
function strict(target) { return new Proxy(target, { get(o, k, r) { if (typeof k === "symbol" || k in o) return Reflect.get(o,k,r); throw Error("unsupported API: " + String(k)); }, set(o,k,v,r) { if (!(k in o)) throw Error("unsupported API: " + String(k)); return Reflect.set(o,k,v,r); } }); }
function create(model, search) {
  const listeners = new Map(), queue = [];
  function on(target, type, fn) { if (!surface.events.includes(type)) throw Error("unsupported event: " + type); const key = target + ":" + type; (listeners.get(key) || (listeners.set(key, []), listeners.get(key))).push(fn); }
  let seq = 0;
  class Element {
    constructor(tag) { this.tag=tag; this.children=[]; this.parent=null; this.dataset={}; this.hidden=false; this.className=""; this.type=""; this.value=""; this.id=""; this.textContent=""; this.attrs={}; this.token=String(++seq); const self=this; this.classList=strict({ add(name) { const set=new Set(self.className.split(/\s+/).filter(Boolean)); set.add(name); self.className=[...set].join(" "); }, toggle(name,force) { const set=new Set(self.className.split(/\s+/).filter(Boolean)); const enabled=force===undefined ? !set.has(name) : !!force; if(enabled)set.add(name);else set.delete(name); self.className=[...set].join(" "); return enabled; } }); }
    append(...nodes) { for(const node of nodes){ node.parent=this; this.children.push(node); } }
    before(node) { if(this.parent){ node.parent=this.parent; this.parent.children.splice(this.parent.children.indexOf(this),0,node); } }
    replaceChildren(...nodes) { for(const child of this.children)child.parent=null; this.children=[]; this.append(...nodes); }
    remove() { if(this.parent){ const i=this.parent.children.indexOf(this); if(i>=0)this.parent.children.splice(i,1); this.parent=null; } }
    setAttribute(name,value) { this.attrs[name]=String(value); }
    getAttribute(name) { return this.attrs[name] ?? null; }
    addEventListener(type,fn) { on(this.token,type,fn); }
    querySelector(selector) { if(!surface.selectors.slice(0,2).includes(selector))throw Error("unsupported selector: "+selector); const cls=selector.split(".").pop(); return this.children.find(x=>x.className.split(/\s+/).includes(cls)) || null; }
  }
  function el(tag) { return strict(new Element(tag)); }
  const body=el("body"), tree=el("nav"), detail=el("main"), searchEl=el("input"), layout=el("div"), toggle=el("button"), data=el("script"), searchNode=el("script");
  for(const [e,id] of [[tree,"tree"],[detail,"detail"],[searchEl,"search"],[layout,"quarto-content"],[toggle,"sidebar-toggle"],[data,"docli-data"],[searchNode,"docli-search"]]) { e.id=id; body.append(e); }
  data.textContent=JSON.stringify(model); searchNode.textContent=JSON.stringify(search);
  function all(node) { return [node,...node.children.flatMap(all)]; }
  const document=strict({ getElementById(id) { return all(body).find(x=>x.id===id) || null; }, createElement:el, querySelectorAll(selector) { if(!surface.selectors.slice(2).includes(selector))throw Error("unsupported selector: "+selector); const list=all(tree); if(selector==="#tree .docli-cmd") return list.filter(x=>x.className.split(/\s+/).includes("docli-cmd")); return list.filter(x=>x.tag==="li" && x.className.split(/\s+/).includes("node")); } });
  const window=strict({ addEventListener(type,fn){on("window",type,fn);} });
  let hash="";
  const location=strict({ get hash(){return hash;}, set hash(value){const next=value.startsWith("#")?value:"#"+value; if(next!==hash){hash=next;queue.push(()=>dispatch("window","hashchange"));}} });
  function dispatch(target,type){for(const fn of listeners.get(target+":"+type)||[])fn({type});}
  let fancyTree=null;
  function jQuery(arg){ if(typeof arg==="function"){arg();return;} if(arg!==tree)throw Error("unsupported jquery target"); return strict({fancytree(options){ const root={key:"",parent:null,isRootNode(){return true;},children:[]}; function node(source,parent){ const n={key:source.key,parent,children:[],isRootNode(){return false;},show(){},hide(){},setExpanded(){},setActive(){},makeVisible(){}}; n.children=(source.children||[]).map(x=>node(x,n)); return strict(n); } root.children=options.source.map(x=>node(x,root)); root.visit=fn=>{function walk(n){fn(n);n.children.forEach(walk);}root.children.forEach(walk);}; fancyTree=strict({getNodeByKey(key){let found=null;root.visit(n=>{if(n.key===key)found=n;});return found;},getRootNode(){return root;}}); }}); }
  jQuery.fn={fancytree(){}}; jQuery.ui={fancytree:{getTree(){return fancyTree;}}};
  function drain(){let count=0; while(queue.length){if(++count>100)throw Error("hashchange loop");queue.shift()();}}
  function anchors(){if(fancyTree){const result=[];fancyTree.getRootNode().visit(n=>result.push(n.key));return result;}return document.querySelectorAll("#tree .docli-cmd").map(e=>e.dataset.anchor);}
  return {document,window,location,jQuery,drain,anchors, dispatch(element,type){dispatch(element.token,type);}, surface};
}
module.exports={surface,create};
