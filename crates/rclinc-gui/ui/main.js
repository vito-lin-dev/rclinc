// Shows what the program says and sends back what the user does. It decides nothing,
// keeps nothing, and has no text of its own.
"use strict";

const { invoke } = window.__TAURI__.core;
const page = document.getElementById("page");
const problems = [];
/** What an element was made from, as text, to see whether it is still right. */
const origins = new WeakMap();
/** What was typed into a field and sent, until the program shows it. */
const typed = new WeakMap();
/** What an element does. */
const actions = new WeakMap();
/** When a picture will be there. */
const drawn = new WeakMap();

window.addEventListener("error", (event) => problems.push(event.message));
window.addEventListener("unhandledrejection", (event) => problems.push(String(event.reason)));
document.addEventListener("securitypolicyviolation", (event) =>
  problems.push(`${event.violatedDirective} ${event.blockedURI}`),
);

/** Sends back what the user did, together with everything that was typed. */
function act(action) {
  const inputs = page.querySelectorAll("input[data-field]");
  const fields = Array.from(inputs, (input) => [input.dataset.field, input.value]);
  invoke("act", { action, fields: Object.fromEntries(fields) });
}

/** The only way to create an element. `text` is never taken for anything but text. */
function make(name, { text, kind, label, ...attributes } = {}, children = []) {
  const element = document.createElement(name);
  if (text !== undefined) {
    element.textContent = text;
  }
  if (kind) {
    element.className = kind;
  }
  if (label) {
    element.setAttribute("aria-label", label);
  }
  for (const [attribute, value] of Object.entries(attributes)) {
    element.setAttribute(attribute, value);
  }
  element.append(...children.filter(Boolean));
  return element;
}

function does(element, event, ...list) {
  actions.set(element, list);
  element.addEventListener(event, () => act(list[0]));
  return element;
}

function button({ label, name, action, style, selected }, state) {
  const element = make("button", { text: label, kind: style, label: name, type: "button" });
  if (state) {
    element.setAttribute(state, selected);
  }
  return does(element, "click", action);
}

const buttons = (list) =>
  list.length > 0 && make("div", { kind: "buttons" }, list.map((each) => button(each)));

const details = (each) =>
  each &&
  make("details", {}, [
    make("summary", { text: each.label }),
    ...each.lines.map((text) => make("p", { text })),
  ]);

const paragraph = (text, kind) => text && make("p", { text, kind });

function field({ id, label, value, digits, submit, change }) {
  const input = make("input", { type: "text", "data-field": id, autocomplete: "off" });
  input.spellcheck = false;
  input.value = value;
  if (digits) {
    input.inputMode = "numeric";
  }
  typed.set(input, new Set());
  actions.set(input, [submit, change].filter(Boolean));
  if (submit) {
    input.enterKeyHint = "done";
    input.addEventListener("keydown", (event) => {
      // Return can also end the choice of a Chinese character. Some web views only tell with
      // the number 229.
      if (event.key === "Enter" && !event.isComposing && event.keyCode !== 229) {
        act(submit);
      }
    });
  }
  if (change) {
    input.addEventListener("input", () => {
      typed.get(input).add(input.value);
      act(change);
    });
  }
  return make("label", { kind: "field" }, [make("span", { text: label }), input]);
}

function toggle({ label, hint, on, fixed, action }) {
  const input = make("input", { type: "checkbox", role: "switch" });
  input.checked = on;
  input.disabled = fixed;
  actions.set(input, [action]);
  input.addEventListener("click", (event) => {
    // It changes when the program says so.
    event.preventDefault();
    act(action);
  });
  const row = make("label", {}, [input, make("span", { text: label })]);
  return make("div", { kind: "switch" }, [row, paragraph(hint, "hint")]);
}

/**
 * A small picture. Its bytes never get an address that something else could use, so the
 * policy does not have to allow any.
 */
function picture({ id }) {
  // The title says what there is to say about it.
  const canvas = make("canvas", { kind: "picture", width: 0, height: 0, "aria-hidden": true });
  const draw = async () => {
    const bytes = await invoke("picture", { id });
    const file = new Blob([new Uint8Array(bytes)], { type: "image/png" });
    const image = await createImageBitmap(file);
    [canvas.width, canvas.height] = [image.width, image.height];
    canvas.getContext("2d").drawImage(image, 0, 0);
    image.close();
  };
  // Without it, everything else still works.
  drawn.set(canvas, draw().catch((error) => problems.push(`no picture: ${error}`)));
  return canvas;
}

/** How many dots a square of a QR code has, and how many squares wide the margin is. */
const [DOTS, MARGIN] = [6, 4];
/** The elements with a QR code, and its size in squares. */
const codes = new WeakMap();

/** Drawn without any style sheet, because a camera needs black on white in every theme. */
function scan({ label, squares: { size, dark } }) {
  const width = (size + 2 * MARGIN) * DOTS;
  const canvas = make("canvas", { kind: "scan", label, role: "img", width, height: width });
  const context = canvas.getContext("2d");
  context.fillStyle = "#ffffff";
  context.fillRect(0, 0, width, width);
  context.fillStyle = "#000000";
  Array.from(dark).forEach((square, index) => {
    if (square === "1") {
      const [x, y] = [index % size, Math.floor(index / size)];
      context.fillRect((x + MARGIN) * DOTS, (y + MARGIN) * DOTS, DOTS, DOTS);
    }
  });
  codes.set(canvas, size);
  return canvas;
}

/** What a camera would see, read from the middle of each square. */
function squares(canvas, size) {
  const { data, width } = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height);
  const isDark = (_, index) => {
    const [x, y] = [index % size, Math.floor(index / size)].map((at) => (at + MARGIN + 0.5) * DOTS);
    return data[(y * width + x) * 4] < 128 ? "1" : "0";
  };
  return `(${size} squares ${Array.from({ length: size * size }, isDark).join("")})`;
}

function item({ mood, picture: look, title, lines, open, buttons: list, details: more }) {
  const text = [
    look && picture(look),
    make("span", { text: title, kind: "title" }),
    ...lines.map((line) => make("span", { text: line, kind: "line" })),
  ];
  const content = open
    ? does(
        make("button", { kind: "open", label: open.name || open.label, type: "button" }, text),
        "click",
        open.action,
      )
    : make("div", { kind: "content" }, text);
  return make("li", mood ? { "data-mood": mood } : {}, [content, buttons(list), details(more)]);
}

const kinds = {
  title: ({ text }) => make("h1", { text, tabindex: -1 }),
  heading: ({ text }) => make("h2", { text }),
  text: ({ text }) => make("p", { text }),
  hint: ({ text }) => make("p", { text, kind: "hint" }),
  message: ({ text }) => make("p", { text, kind: "message", role: "status" }),
  working: ({ text }) => make("p", { text, kind: "working", role: "status" }),
  state: ({ mood, text, hint }) =>
    make("div", { kind: "state", "data-mood": mood, role: "status" }, [
      make("p", { text }),
      paragraph(hint, "hint"),
    ]),
  notice: ({ title, lines, buttons: list }) =>
    make("section", { kind: "notice" }, [
      make("h2", { text: title }),
      ...lines.map((text) => make("p", { text })),
      buttons(list),
    ]),
  problem: ({ what, why, fix, buttons: list, details: more }) =>
    make("section", { kind: "problem", role: "alert" }, [
      make("h2", { text: what }),
      make("p", { text: why }),
      make("p", { text: fix }),
      buttons(list),
      details(more),
    ]),
  buttons: ({ buttons: list }) => buttons(list),
  field,
  switch: toggle,
  choice: ({ label, options }) =>
    make("fieldset", {}, [
      make("legend", { text: label }),
      make("div", { kind: "choice" }, options.map((each) => button(each, "aria-pressed"))),
    ]),
  list: ({ label, items }) => {
    const list = make("ul", { label });
    update(list, items, item, () => undefined);
    return list;
  },
  code: ({ label, text }) => make("div", { kind: "code", label, role: "group" }, [make("p", { text })]),
  scan,
  report: ({ label, text }) => {
    const area = make("textarea", { label, readonly: "", rows: 12 });
    area.value = text;
    return area;
  },
  details: ({ details: more }) => details(more),
};

/**
 * Makes the children of `parent` what `wanted` says. Those that are still right stay, so
 * that nothing the user is reading or typing disappears. `keep` may return an element that
 * was changed instead of made anew.
 */
function update(parent, wanted, create, keep) {
  const old = Array.from(parent.children);
  const children = wanted.map((each) => {
    const origin = JSON.stringify(each);
    const same = old.findIndex((element) => origins.get(element) === origin);
    const element = same >= 0 ? old.splice(same, 1)[0] : keep(old, each) || create(each);
    if (element) {
      origins.set(element, origin);
    }
    return element;
  });
  old.forEach((element) => element.remove());
  children.filter(Boolean).forEach((element, index) => {
    // Moving an element would take the focus away from it.
    if (parent.children[index] !== element) {
      parent.insertBefore(element, parent.children[index] || null);
    }
  });
}

/** Changes what is in a field, unless the user has typed that and may already be further. */
function refill(element, value) {
  const input = element.querySelector("input");
  if (!typed.get(input).delete(value)) {
    input.value = value;
  }
}

/** A field that is there already keeps the focus, and a list its other things. */
function keepBlock(old, block) {
  const kept = (matches) => {
    const index = old.findIndex((element) => {
      const origin = origins.get(element);
      return origin && matches(JSON.parse(origin));
    });
    return index >= 0 ? old.splice(index, 1)[0] : undefined;
  };
  if (block.kind === "field") {
    const same = ({ value, ...rest }) => JSON.stringify(rest);
    const field = kept((before) => before.kind === "field" && same(before) === same(block));
    if (field) {
      refill(field, block.value);
    }
    return field;
  }
  if (block.kind === "list") {
    const list = kept((before) => before.kind === "list" && before.label === block.label);
    if (list) {
      update(list, block.items, item, () => undefined);
    }
    return list;
  }
  return undefined;
}

const doing = (element) => JSON.stringify(actions.get(element));

/** What was opened, by its label and the thing it belongs to. */
const openKey = (element) =>
  JSON.stringify([
    element.firstChild.textContent,
    element.closest("li")?.querySelector(".title")?.textContent,
  ]);

function show(view) {
  document.documentElement.lang = view.language;
  const focus = document.activeElement;
  const [focused, wasOnTab] = [doing(focus), Boolean(focus.closest("nav"))];
  const opened = new Set(Array.from(page.querySelectorAll("details[open]"), openKey));
  const isNew = page.dataset.page !== view.page;
  const wasEmpty = page.dataset.page === undefined;
  page.dataset.page = view.page;
  if (isNew) {
    page.replaceChildren();
  }

  const tabs = view.tabs.length > 0 ? [{ kind: "tabs", tabs: view.tabs }] : [];
  const create = (block) =>
    block.kind === "tabs"
      ? make("nav", {}, block.tabs.map((each) => button(each, "aria-pressed")))
      : kinds[block.kind](block);
  update(page, [...tabs, ...view.blocks], create, keepBlock);

  if (isNew) {
    window.scrollTo(0, 0);
  } else {
    for (const element of page.querySelectorAll("details:not([open])")) {
      element.open = opened.has(openKey(element));
    }
  }
  if (!focus.isConnected && !wasEmpty) {
    const same = Array.from(page.querySelectorAll("button, input"), (element) => element).find(
      (element) => focused !== undefined && doing(element) === focused,
    );
    const next =
      isNew && !wasOnTab ? page.querySelector("input[enterkeyhint]") : same;
    (next || page.querySelector("h1"))?.focus();
  }
}

/** The size of a picture and the colour in the middle of it. */
function describe({ width, height }, context) {
  if (width === 0) {
    return "(no picture)";
  }
  const [x, y] = [Math.floor(width / 2), Math.floor(height / 2)];
  const middle = Array.from(context.getImageData(x, y, 1, 1).data).slice(0, 3);
  const digits = middle.map((part) => part.toString(16).padStart(2, "0"));
  return `(picture ${width}x${height} #${digits.join("")})`;
}

/** What is wider than the page, or than the element around it. */
function tooWide(elements) {
  const { clientWidth, scrollWidth } = document.documentElement;
  const found = scrollWidth > clientWidth ? [`a page of ${scrollWidth} pixels`] : [];
  for (const element of elements) {
    const { left, right, width } = element.getBoundingClientRect();
    // Fields can be scrolled, and what is in closed details has no size.
    const isField = ["input", "textarea"].includes(element.localName);
    const isFuller = !isField && element.scrollWidth > element.clientWidth + 1;
    const isInline = getComputedStyle(element).display === "inline";
    if (width > 0 && (left < -1 || right > clientWidth + 1 || (isFuller && !isInline))) {
      found.push(`<${element.localName}> ${element.textContent.slice(0, 40)}`);
    }
  }
  return found;
}

/** Tells a test what can be read on the page. */
async function report(revision) {
  const texts = [];
  const done = [];
  const elements = Array.from(page.querySelectorAll("*"));
  await Promise.all(elements.map((element) => drawn.get(element)));
  for (const element of elements) {
    if (drawn.has(element)) {
      texts.push(describe(element, element.getContext("2d")));
      continue;
    }
    if (codes.has(element)) {
      texts.push(element.getAttribute("aria-label"), squares(element, codes.get(element)));
      continue;
    }
    const isLeaf = element.childElementCount === 0;
    texts.push(element.getAttribute("aria-label"));
    if (element.getAttribute("aria-pressed") === "true") {
      texts.push("(selected)");
    }
    if (element.type === "checkbox") {
      texts.push(element.checked ? "(on)" : "(off)");
      if (element.disabled) {
        texts.push("(fixed)");
      }
    } else if (element.value !== undefined && element.localName !== "li") {
      texts.push(element.value);
    }
    if (isLeaf && element.localName !== "textarea") {
      texts.push(element.textContent);
    }
    done.push(...(actions.get(element) || []));
  }
  return invoke("report", {
    report: {
      revision,
      language: document.documentElement.lang,
      texts: texts.filter(Boolean),
      actions: done,
      names: elements.map((element) => element.localName),
      marked: window.RCLINC_SCRIPT_RAN !== undefined,
      problems,
      cut: tooWide(elements),
    },
  });
}

async function follow() {
  let seen = 0;
  for (;;) {
    const next = await invoke("next_view", { seen });
    if (next) {
      seen = next.revision;
      show(next.view);
      if (next.report) {
        await report(seen);
      }
    }
  }
}

follow();
