// Shows what the program says and sends back what the user does. It decides nothing,
// keeps nothing, and has no text of its own.
"use strict";

const { invoke } = window.__TAURI__.core;
const page = document.getElementById("page");
const problems = [];

window.addEventListener("error", (event) => problems.push(event.message));
window.addEventListener("unhandledrejection", (event) => problems.push(String(event.reason)));
document.addEventListener("securitypolicyviolation", (event) =>
  problems.push(`${event.violatedDirective} ${event.blockedURI}`),
);

function show(view) {
  document.documentElement.lang = view.language;
  const lines = view.lines.map((line) => {
    const paragraph = document.createElement("p");
    paragraph.textContent = line;
    return paragraph;
  });
  page.replaceChildren(...lines);
}

/** Tells a test what can be read on the page. */
function report(revision) {
  const lines = Array.from(page.children, (child) => child.textContent);
  const names = Array.from(page.querySelectorAll("*"), (child) => child.localName);
  const marked = window.RCLINC_SCRIPT_RAN !== undefined;
  return invoke("report", { report: { revision, lines, names, marked, problems } });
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
