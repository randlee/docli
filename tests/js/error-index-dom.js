const fs = require("node:fs");
const vm = require("node:vm");

const request = JSON.parse(fs.readFileSync(0, "utf8"));

class Input {
  constructor() {
    this.value = "";
    this.listeners = new Map();
  }

  addEventListener(type, listener) {
    this.listeners.set(type, listener);
  }

  dispatch(type) {
    this.listeners.get(type)();
  }
}

function makeHierarchy(groups) {
  const rows = [];
  const classes = [];
  const crates = [];
  for (const crate of groups) {
    crate.hidden = false;
    crates.push(crate);
    crate.classes = crate.classes.map((group) => {
      group.hidden = false;
      classes.push(group);
      group.rows = group.rows.map((row) => {
        row.hidden = false;
        rows.push(row);
        return row;
      });
      group.querySelectorAll = (selector) =>
        selector === "[data-error-row]" ? group.rows : [];
      return group;
    });
    crate.querySelectorAll = (selector) =>
      selector === "[data-error-class]" ? crate.classes : [];
  }
  return { rows, classes, crates };
}

const hierarchy = makeHierarchy(request.groups);
const search = new Input();
const moduleFilter = new Input();
const noMatches = { hidden: true };
const document = {
  getElementById(id) {
    return {
      "error-search": search,
      "module-filter": moduleFilter,
      "no-error-matches": noMatches,
    }[id];
  },
  querySelectorAll(selector) {
    return {
      "[data-error-row]": hierarchy.rows,
      "[data-error-class]": hierarchy.classes,
      "[data-error-crate]": hierarchy.crates,
    }[selector] || [];
  },
};

vm.runInNewContext(request.script, { document });

function snapshot() {
  return {
    visibleRows: hierarchy.rows.filter((row) => !row.hidden).map((row) => row.id),
    visibleClasses: hierarchy.classes
      .filter((group) => !group.hidden)
      .map((group) => group.id),
    visibleCrates: hierarchy.crates
      .filter((crate) => !crate.hidden)
      .map((crate) => crate.id),
    noMatches: !noMatches.hidden,
  };
}

const states = [snapshot()];
moduleFilter.value = "module-a";
moduleFilter.dispatch("change");
states.push(snapshot());
moduleFilter.value = "";
search.value = "beta";
search.dispatch("input");
states.push(snapshot());
search.value = "no match";
search.dispatch("input");
states.push(snapshot());
search.value = "";
search.dispatch("input");
states.push(snapshot());

process.stdout.write(JSON.stringify(states));
