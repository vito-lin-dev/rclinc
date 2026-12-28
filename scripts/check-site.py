#!/usr/bin/env python3
"""Checks the pages of the introduction site.

Usage: scripts/check-site.py [directory]

- The HTML is complete: every element is closed in order, and every picture has a description.
- Nothing is loaded from elsewhere, and there are no scripts. Only <a href> may lead to other
  sites, and only to the project on GitHub.
- Every link to a page, a section, a picture or a document of the project leads to something.
- Both languages have the same structure.
"""

import re
import sys
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PROJECT = "https://github.com/vito-lin-dev/rclinc"
PAGES = {"index.html": "en", "zh-hant.html": "zh-Hant"}
# Elements that have no end.
EMPTY = {"meta", "link", "img", "br", "hr"}
KNOWN = EMPTY | set(
    "html head title body header main footer section div h1 h2 h3 p ul ol li a strong code".split()
)
# None of the others can load something unnoticed.
ATTRIBUTES = set(
    "lang charset name content http-equiv rel href type class id src width height alt hreflang".split()
)
# The browser itself then refuses whatever these checks may have missed.
RULE = "default-src 'none'; style-src 'self'; img-src 'self'"


def sections(document):
    """The names under which GitHub offers the sections of a document."""
    titles = re.findall(r"^#+ (.*)$", document.read_text(encoding="utf-8"), re.MULTILINE)
    return {re.sub(r"[^\w\- ]", "", title.lower()).replace(" ", "-") for title in titles}


class Page(HTMLParser):
    def __init__(self, path):
        super().__init__(convert_charrefs=True)
        self.path = path
        self.problems = []
        self.open = []
        self.ids = set()
        self.links = []
        self.shape = []
        self.titles = 0
        self.rule = False
        text = path.read_text(encoding="utf-8")
        if not text.startswith("<!DOCTYPE html>\n"):
            self.problem("does not begin with <!DOCTYPE html>")
        self.feed(text)
        self.close()
        if self.open:
            self.problem(f"<{self.open[-1]}> is not closed")
        if self.titles != 1:
            self.problem(f"has {self.titles} elements <h1>")
        if not self.rule:
            self.problem("has no rule that keeps out everything from elsewhere")

    def problem(self, text):
        self.problems.append(f"{self.path.name}:{self.getpos()[0]}: {text}")

    def handle_starttag(self, tag, attrs):
        values = dict(attrs)
        self.shape.append((tag, values.get("class")))
        if tag not in KNOWN:
            self.problem(f"<{tag}> is not allowed")
        if len(values) != len(attrs):
            self.problem(f"<{tag}> has an attribute twice")
        for name, value in attrs:
            if name not in ATTRIBUTES:
                self.problem(f"the attribute {name} is not allowed")
            if name != "href" and re.search(r"//|^\w+:", value or ""):
                self.problem(f"{name} has an address: {value}")
        if tag == "html" and values.get("lang") != PAGES[self.path.name]:
            self.problem("has the wrong language")
        if tag == "img" and not {"alt", "width", "height", "src"} <= values.keys():
            self.problem("a picture needs src, alt, width and height")
        if values.get("http-equiv") == "Content-Security-Policy":
            self.rule = values.get("content") == RULE
        if "id" in values:
            if values["id"] in self.ids:
                self.problem(f"the id {values['id']} is there twice")
            self.ids.add(values["id"])
        for name in ("href", "src"):
            if name in values:
                self.links.append((self.getpos()[0], tag, values[name] or ""))
        self.titles += tag == "h1"
        if tag not in EMPTY:
            self.open.append(tag)

    def handle_startendtag(self, tag, attrs):
        if tag not in EMPTY:
            self.problem(f"<{tag}/> does not close the element")
        self.handle_starttag(tag, attrs)

    def handle_endtag(self, tag):
        if not self.open or self.open.pop() != tag:
            self.problem(f"</{tag}> closes nothing")

    def check_links(self, pages):
        for line, tag, link in self.links:
            if not self.leads_somewhere(tag, link, pages):
                self.problems.append(f"{self.path.name}:{line}: <{tag}> leads nowhere: {link}")

    def leads_somewhere(self, tag, link, pages):
        if link.startswith("https:"):
            if tag != "a" or not (link + "/").startswith(PROJECT + "/"):
                return False
            path, _, section = link[len(PROJECT) :].partition("#")
            if path in ("", "/releases", "/issues"):
                return not section
            document = ROOT / path[len("/blob/main/") :]
            return (
                path.startswith("/blob/main/")
                and document.is_file()
                and (not section or section in sections(document))
            )
        if "//" in link or ":" in link:
            return False
        name, _, section = link.partition("#")
        name = name or self.path.name
        if section:
            return name in pages and section in pages[name].ids
        return (self.path.parent / name).is_file()


def main():
    site = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "site").resolve()
    pages = {name: Page(site / name) for name in PAGES}
    problems = []
    for page in pages.values():
        page.check_links(pages)
        problems += page.problems
    first, *others = pages.values()
    for page in others:
        if page.shape != first.shape:
            problems.append(f"{page.path.name}: has another structure than {first.path.name}")
    used = {link for page in pages.values() for _, _, link in page.links} | set(PAGES)
    for path in sorted(site.rglob("*")):
        name = path.relative_to(site).as_posix()
        if path.is_dir():
            continue
        if name not in used:
            problems.append(f"{name}: no page uses it")
        text = path.read_text(encoding="utf-8") if path.suffix in {".css", ".svg"} else ""
        # The name of the format of a picture is no address that gets loaded.
        text = text.replace('xmlns="http://www.w3.org/2000/svg"', "")
        if re.search(r"//|url\(|@import|<script|href", text):
            problems.append(f"{name}: may load something from elsewhere")
    for problem in problems:
        print(problem, file=sys.stderr)
    if problems:
        sys.exit(1)
    print("site: ok")


main()
