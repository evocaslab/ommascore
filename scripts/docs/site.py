#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.14"
# dependencies = ["markdown-it-py>=4", "pygments>=2.19",
#     "types-pygments>=2.19", "typer>=0.15"]
# ///
"""Build the docs site of docs/site/ from docs/site-src/, the README and the method documents.

Usage: scripts/docs/site.py build      write the pages of docs/site/
       scripts/docs/site.py check      exit 1 when a page or a diagram is not what `build` and `diagrams` would write
       scripts/docs/site.py diagrams   render the Atlas diagrams (needs evocaslab-atlas; ATLAS_BIN names it)

Every page is committed. The menu, the icons and the page frame are written here once; a page's own text comes from a
file in docs/site-src/, from sections of README.md and docs/usage.md or from a method document, so the site cannot
drift from them.
"""

import hashlib
import html as entities
import json
import os
import re
import shutil
import subprocess
from collections.abc import MutableMapping, Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Annotated, Final

import typer
from markdown_it import MarkdownIt
from markdown_it.renderer import RendererHTML
from markdown_it.token import Token
from markdown_it.utils import OptionsDict
from pygments import highlight
from pygments.formatters.html import HtmlFormatter
from pygments.lexers import find_lexer_class_by_name

ROOT: Final = Path(__file__).resolve().parents[2]
SITE: Final = ROOT / "docs/site"
SOURCES: Final = ROOT / "docs/site-src"
LOCK: Final = SOURCES / "diagrams.lock.json"
REPOSITORY: Final = "https://github.com/evocaslab/ommascore"
PUBLISHED: Final = "https://docs.evocaslab.com/ommascore/"
CSP: Final = (
    "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; "
    "frame-src 'self'; base-uri 'none'; form-action 'none'"
)

# 24 by 24 line drawings, drawn for this site. Every one is decoration: the words beside it say the same.
ICONS: Final = {
    "book": "M12 6c-2-1.5-5-2-8-1.5v14c3-.5 6 0 8 1.5 2-1.5 5-2 8-1.5v-14c-3-.5-6 0-8 1.5zM12 6v14",
    "bot": "M6 9h12v10H6zM12 9V5M10 13h.01M14 13h.01",
    "box": "M12 3l8 4v10l-8 4-8-4V7zM4 7l8 4 8-4M12 11v10",
    "break": "M13 3L5 13h6l-1 8 8-10h-6z",
    "check": "M5 13l4 4 10-10",
    "clock": "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18M12 7v5l3 2",
    "code": "M9 7l-5 5 5 5M15 7l5 5-5 5",
    "cross": "M6 6l12 12M18 6L6 18",
    "dash": "M6 12h12",
    "desktop": "M3 5h18v11H3zM9 20h6M12 16v4",
    "download": "M12 4v11M7 10l5 5 5-5M5 20h14",
    "globe": "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18M3 12h18M12 3c4 4 4 14 0 18c-4-4-4-14 0-18",
    "hook": "M13 4v10a4 4 0 0 1-8 0v-2M13 4h4",
    "layers": "M12 4l9 5-9 5-9-5zM3 14l9 5 9-5",
    "library": "M5 4v16M10 4v16M14 5l5 14",
    "list": "M9 6h11M9 12h11M9 18h11M4 6h.01M4 12h.01M4 18h.01",
    "notes": "M7 3h7l4 4v14H7zM14 3v4h4M10 12h5M10 16h5",
    "page": "M5 4h14v16H5zM5 9h14",
    "phone": "M8 3h8v18H8zM11 18h2",
    "play": "M8 5l11 7-11 7z",
    "question": "M9 9a3 3 0 1 1 4 2.8c-.8.3-1 .9-1 1.7M12 18h.01",
    "spark": "M12 4l2 6 6 2-6 2-2 6-2-6-6-2 6-2z",
    "tag": "M4 12V4h8l8 8-8 8zM8 8h.01",
    "terminal": "M4 5h16v14H4zM7 9l3 3-3 3M13 15h4",
    "trash": "M5 7h14M9 7V4h6v3M7 7l1 13h8l1-13",
    "warn": "M12 4l9 16H3zM12 10v4M12 17h.01",
}


@dataclass(frozen=True)
class Diagram:
    name: str
    model: str
    view: str
    alt: str
    caption: str


@dataclass(frozen=True)
class Page:
    file: str
    menu: str
    icon: str
    title: str
    description: str
    source: str
    sections: tuple[str, ...] = ()
    script: str = ""
    lead: str = ""
    diagram: Diagram | None = None
    # A second document whose sections follow those of `source`.
    more: str = ""
    more_sections: tuple[str, ...] = ()


SCORE: Final = Diagram(
    name="score",
    model="docs/architecture/score",
    view="score",
    alt=(
        "How a verdict is made: the records are read; a set that cannot be judged is undecidable. Active suppressions "
        "are set aside, health and coverage are computed, and the rules of a named policy answer accept or reject."
    ),
    caption="From records to a verdict, generated from the Atlas model in docs/architecture/score/.",
)

PAGES: Final = (
    Page(
        "index.html",
        "Try it",
        "play",
        "OmmaScore: try it",
        "An open standard for quality assurance: check results, a health score 0 to 100, accept/reject verdicts.",
        "docs/site-src/index.html",
        script="app.js",
    ),
    Page(
        "method.html",
        "How it works",
        "layers",
        "OmmaScore: how a verdict is made",
        "The steps from check results to health, coverage and an accept or reject verdict.",
        "docs/method.md",
        diagram=SCORE,
    ),
    Page(
        "spec.html",
        "Specification",
        "book",
        "OmmaScore: specification",
        "The whole rule set of OmmaScore: the record, health, coverage, suppressions, policies and the report.",
        "docs/spec.md",
    ),
    Page(
        "start.html",
        "Get started",
        "download",
        "OmmaScore: get started",
        "Run the command, read its output, import SARIF and use OmmaScore from Rust or an agent.",
        "README.md",
        sections=("Quick start", "Install"),
        lead="# Get started",
        more="docs/usage.md",
        more_sections=(
            "Machine-readable output",
            "Import from SARIF",
            "Use as a dependency",
            "Use with AI agents",
        ),
    ),
)

# The icon of a section, by its heading's anchor; any other section has the plain page.
SECTION_ICONS: Final = {
    "quick-start": "play",
    "machine-readable-output": "code",
    "import-from-sarif": "download",
    "use-as-a-dependency": "box",
    "use-with-ai-agents": "bot",
    "terms": "book",
    "the-record-check-result1": "notes",
    "before-judging": "question",
    "suppressions": "dash",
    "health-and-coverage": "clock",
    "policies": "list",
    "the-report-verdict-report1": "page",
    "conformance": "check",
    "the-steps": "list",
    "the-answers": "check",
}


def icon(name: str) -> str:
    return f'<svg class="icon" aria-hidden="true" focusable="false"><use href="#i-{name}"/></svg>'


def slug(heading: str) -> str:
    """The anchor GitHub gives a heading, so the documents' own links work here too."""
    return re.sub(r"[^\w\- ]", "", heading.strip().lower()).replace(" ", "-")


def sections_of(source: str, names: Sequence[str]) -> str:
    """The named `##` sections of a document, in that order; a missing one stops the build.

    A sign at the end of a heading (the README has them) is not part of its name: the site draws its own icons.
    """
    text = (ROOT / source).read_text(encoding="utf-8")
    parts = dict[str, str]()
    for block in re.split(r"(?m)^(?=## )", text):
        heading, newline, rest = block.partition("\n")
        name = re.sub(r"\s+[^\w\s().`'\"?!]+$", "", heading.removeprefix("## ").strip())
        parts[name] = f"## {name}{newline}{rest}"
    missing = [name for name in names if name not in parts]
    if missing:
        message = f"{source} has no section: {', '.join(missing)}"
        raise typer.BadParameter(message)
    return "".join(parts[name] for name in names)


def link(target: str, source: str) -> str:
    """A link of a document, as the site needs it: another page of the site, or the file on GitHub."""
    if re.match(r"[a-z]+:", target) or target.startswith("#"):
        return target
    path, mark, anchor = target.partition("#")
    resolved = os.path.normpath(Path(source).parent / path)
    for page in PAGES:
        if page.source == resolved and not page.sections:
            return f"{page.file}{mark}{anchor}"
    kind = "tree" if (ROOT / resolved).is_dir() else "blob"
    return f"{REPOSITORY}/{kind}/main/{resolved}{mark}{anchor}"


def frame(diagram: Diagram, suffix: str) -> str:
    """One drawing as its own document: its script lights and plays; without scripts it is the still picture."""
    return (
        f'<iframe class="{diagram.name}{suffix}" src="diagrams/{diagram.name}{suffix}.svg" '
        f'title="{diagram.alt}" sandbox="allow-scripts"></iframe>'
    )


def figure(diagram: Diagram) -> str:
    # The wide drawing has readable text only on a wide screen; anything narrower gets the tall one (style.css).
    return (
        f'<figure class="diagram">{frame(diagram, "")}{frame(diagram, "-tall")}'
        f"<figcaption>{diagram.caption} Point at or focus a box to light its neighbours, or play the path; "
        f'<a href="diagrams/{diagram.name}-tall.svg">open the diagram by itself</a>.</figcaption></figure>\n'
    )


# The word over a code block, and the Pygments lexer that colours it; any other language is shown uncoloured.
LANGUAGES: Final = {
    "bash": ("Shell", "bash"),
    "json": ("JSON", "json"),
    "python": ("Python", "python"),
    "rust": ("Rust", "rust"),
    "toml": ("TOML", "toml"),
    "yaml": ("YAML", "yaml"),
    "markdown": ("Markdown", "markdown"),
    "text": ("Text", "text"),
}


def code_block(code: str, language: str, attributes: str = "") -> str:
    """The shared code block of evocaslab/ui (code.css): language, `<ui-copy>`, coloured text; `numbered` ids it."""
    label, lexer = LANGUAGES.get(language, ("Text", "text"))
    body_ = code.rstrip("\n")
    formatter: HtmlFormatter[str] = HtmlFormatter(nowrap=True)
    coloured = highlight(body_, find_lexer_class_by_name(lexer)(), formatter).rstrip("\n")
    return (
        f'<div class="code"><div class="code-bar"><span>{label}</span>'
        f'<ui-copy data-target="#{CODE_ID}"><button type="button" aria-label="Copy the {label} code">'
        '<span data-when="idle">Copy</span><span data-when="copied" role="status">Copied</span>'
        '<span data-when="failed" role="status">Not copied: select the text</span></button></ui-copy></div>'
        f'<pre tabindex="0"{attributes}><code id="{CODE_ID}">{coloured}</code></pre></div>\n'
    )


# Stands for a block's id until the page is whole; Markdown input cannot hold this character.
CODE_ID: Final = "\0"


def numbered(html: str) -> str:
    """Give each block of a page its id: the copy element's target and the code it names."""
    first, *rest = html.split(CODE_ID)
    return first + "".join(f"code-{position // 2 + 1}{part}" for position, part in enumerate(rest))


def fence(
    _renderer: RendererHTML,
    tokens: Sequence[Token],
    position: int,
    _options: OptionsDict,
    _env: MutableMapping[str, object],
) -> str:
    token = tokens[position]
    return code_block(token.content, token.info.strip().partition(" ")[0])


def written_blocks(text: str) -> str:
    """The `<pre data-lang="…">` blocks of a hand-written page, made like the fenced ones."""

    def block(found: re.Match[str]) -> str:
        return code_block(entities.unescape(str(found[3])), str(found[1]), str(found[2])).rstrip("\n")

    return re.sub(r'(?s)<pre data-lang="([a-z]+)"([^>]*)>(.*?)</pre>', block, text)


# One heading is no list.
LIST_FROM: Final = 2


def contents(html: str) -> str:
    """The table of contents of a page, from its `h2` and `h3`; none for a page with fewer than two."""
    found = re.finditer(r'(?s)<h([23]) id="([^"]+)"[^>]*>(.*?)</h\1>', html)
    headings = [(str(one[1]), str(one[2]), str(one[3])) for one in found]
    if len(headings) < LIST_FROM:
        return ""
    items = "\n".join(
        f'        <li class="level-{level}"><a href="#{anchor}">{re.sub(r"<[^>]+>", "", text).strip()}</a></li>'
        for level, anchor, text in headings
    )
    return (
        '    <nav class="toc" aria-labelledby="toc-title">\n      <p id="toc-title">On this page</p>\n'
        f"      <ul>\n{items}\n      </ul>\n    </nav>\n"
    )


def anchors(text: str) -> str:
    """Anchors for the headings of a hand-written page, as a rendered document has them."""

    def anchored(found: re.Match[str]) -> str:
        level, inner = str(found[1]), str(found[2])
        words = re.sub(r"<[^>]+>|\{\{[^}]*\}\}", "", inner)
        # Prefixed: the page's own scripts look elements up by id, and "Rules" is also a table of theirs.
        return f'<h{level} id="part-{slug(words)}">{inner}</h{level}>'

    return re.sub(r"(?s)<h([23])>(.*?)</h\1>", anchored, text)


def decorate(tokens: list[Token], source: str) -> None:
    """Give headings an anchor and an icon, and point links where the site has them."""
    for position, token in enumerate(tokens):
        if token.type == "heading_open" and token.tag in {"h2", "h3"}:
            inline = tokens[position + 1]
            anchor = slug(inline.content.replace("`", ""))
            token.attrSet("id", anchor)
            if token.tag == "h2" and inline.children is not None:
                mark = Token("html_inline", "", 0)
                mark.content = icon(SECTION_ICONS.get(anchor, "page"))
                inline.children.insert(0, mark)
        for child in token.children or []:
            if child.type == "link_open":
                child.attrSet("href", link(str(child.attrGet("href")), source))


def markdown(text: str, source: str) -> str:
    parser = MarkdownIt("commonmark", {"html": False}).enable("table")
    parser.add_render_rule("fence", fence)
    tokens = parser.parse(text)
    decorate(tokens, source)
    renderer = parser.renderer
    if not isinstance(renderer, RendererHTML):
        message = "the Markdown parser has no HTML renderer"
        raise TypeError(message)
    html = renderer.render(tokens, parser.options, {})
    # A wide table or code block scrolls by itself and takes the keyboard focus, so it can be scrolled without a mouse.
    html = html.replace("<table>", '<div class="scroll" tabindex="0" role="group" aria-label="Table"><table>')
    return html.replace("</table>", "</table></div>")


def body(page: Page) -> str:
    text = (ROOT / page.source).read_text(encoding="utf-8")
    if page.source.endswith(".html"):
        text = written_blocks(anchors(text))
        return re.sub(r"\{\{icon:([a-z]+)\}\}", lambda found: icon(found[1]), text)
    if page.sections:
        text = f"{page.lead}\n\n{sections_of(page.source, page.sections)}"
    html = markdown(text, page.source)
    if page.more:
        html += markdown(sections_of(page.more, page.more_sections), page.more)
    if page.diagram:
        html = html.replace("</h1>\n", f"</h1>\n{figure(page.diagram)}", 1)
    return html


def sprite() -> str:
    symbols = "".join(
        f'<symbol id="i-{name}" viewBox="0 0 24 24"><path d="{path}"/></symbol>' for name, path in sorted(ICONS.items())
    )
    return f'<svg class="sprite" aria-hidden="true" focusable="false">{symbols}</svg>'


def menu(current: Page) -> str:
    items = list[str]()
    for page in PAGES:
        here = ' aria-current="page"' if page == current else ""
        items.append(f'        <li><a href="{page.file}"{here}>{icon(page.icon)}{page.menu}</a></li>')
    items.append(f'        <li><a href="{REPOSITORY}">{icon("code")}Source</a></li>')
    return "\n".join(items)


def render(page: Page) -> str:
    script = f'\n    <script type="module" src="{page.script}"></script>' if page.script else ""
    content = numbered(body(page)).rstrip()
    canonical = PUBLISHED if page.file == "index.html" else f"{PUBLISHED}{page.file}"
    written_from = " and ".join(filter(None, (page.source, page.more)))
    return f"""<!doctype html>
<!-- Written by scripts/docs/site.py from {written_from}; change that and run `just docs-site`. -->
<html lang="en">
  <head>
    <meta charset="utf-8">
    <meta http-equiv="Content-Security-Policy"
      content="{CSP}">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <meta name="description" content="{page.description}">
    <link rel="canonical" href="{canonical}">
    <link rel="icon" href="favicon.svg" type="image/svg+xml">
    <link rel="stylesheet" href="layout.css">
    <link rel="stylesheet" href="ui.css">
    <link rel="stylesheet" href="code.css">
    <link rel="stylesheet" href="style.css">
    <link rel="stylesheet" href="diagrams.css">
    <script defer src="ui.js"></script>
    <title>{page.title}</title>{script}
  </head>
  <body>
    <a class="skip" href="#main">Skip to the content</a>
    {sprite()}
    <header>
      <img src="logo.svg" alt="" width="56" height="56">
      <p class="brand"><a href="index.html">OmmaScore</a> <span>An open standard for a checking score.</span></p>
      <nav aria-label="Site">
        <ul>
{menu(page)}
        </ul>
      </nav>
    </header>
    <div class="page">
{contents(content)}    <main id="main" tabindex="-1">
{content}
    </main>
    </div>
    <footer>
      <p>MIT or Apache-2.0; text CC BY 4.0. <a href="{REPOSITORY}/blob/main/CHANGELOG.md">Changelog</a>
        <a href="{REPOSITORY}/blob/main/SECURITY.md">Security policy</a></p>
    </footer>
  </body>
</html>
"""


def tidy(text: str) -> str:
    """What the whitespace hooks accept, so a generated file stays as written."""
    return "\n".join(line.rstrip() for line in text.rstrip().splitlines()) + "\n"


# The height the drawing's script adds under it for its controls, in the drawing's units, measured in a browser
# (wide, and tall at a phone's width). A frame without this room shrinks the whole drawing to fit, labels and all.
CONTROLS: Final = {"": 72, "-tall": 60}


def sizes() -> str:
    """Each frame's shape, from its drawing: a frame does not take it from the SVG, and the CSP allows no `style`."""
    rules = ["/* Written by scripts/docs/site.py build. */"]
    for diagram in diagrams_of_pages():
        for suffix in ("", "-tall"):
            drawing = (SITE / f"diagrams/{diagram.name}{suffix}.svg").read_text(encoding="utf-8")
            box = re.search(r'viewBox="0 0 (\d+) (\d+)"', drawing)
            if box is None:
                message = f"{diagram.name}{suffix}.svg has no viewBox"
                raise typer.BadParameter(message)
            height = int(box[2]) + CONTROLS[suffix]
            rules.append(f".diagram iframe.{diagram.name}{suffix} {{\n  aspect-ratio: {box[1]} / {height};\n}}")
            if suffix:
                rules.append(f".diagram iframe.{diagram.name}{suffix} {{\n  max-width: {box[1]}px;\n}}")
    return "\n".join(rules) + "\n"


def outputs() -> dict[Path, str]:
    files = {SITE / page.file: tidy(render(page)) for page in PAGES}
    for name, mark in (("favicon.svg", "logo-mark.svg"), ("logo.svg", "logo-mark-animated.svg")):
        files[SITE / name] = tidy((ROOT / "brand" / mark).read_text(encoding="utf-8"))
    files[SITE / "diagrams.css"] = sizes()
    return files


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def diagrams_of_pages() -> list[Diagram]:
    return [page.diagram for page in PAGES if page.diagram]


def lock() -> dict[str, str]:
    """The model files and the rendered pictures, by content: a stale or hand-edited picture changes this."""
    paths = list[Path]()
    for diagram in diagrams_of_pages():
        paths += sorted((ROOT / diagram.model).rglob("*.yaml"))
        paths += [SITE / f"diagrams/{diagram.name}{suffix}.svg" for suffix in ("", "-tall")]
    return {str(path.relative_to(ROOT)): digest(path) if path.is_file() else "missing" for path in paths}


app: Final = typer.Typer(add_completion=False, no_args_is_help=True)


@app.command()
def build() -> None:
    """Write the pages of docs/site/."""
    for path, text in outputs().items():
        _ = path.write_text(text, encoding="utf-8")


@app.command()
def check() -> None:
    """Exit 1 when a page or a diagram is stale."""
    stale = [
        str(path.relative_to(ROOT))
        for path, text in outputs().items()
        if not path.is_file() or path.read_text(encoding="utf-8") != text
    ]
    known = {page.file for page in PAGES}
    stale += [f"docs/site/{path.name} (no page writes it)" for path in SITE.glob("*.html") if path.name not in known]
    for path in stale:
        typer.echo(f"stale: {path}: run `just docs-site`")
    pictures_stale = not LOCK.is_file() or json.loads(LOCK.read_text(encoding="utf-8")) != lock()
    if pictures_stale:
        typer.echo("stale: the diagrams differ from their model: run `just docs-site-diagrams`")
    if stale or pictures_stale:
        raise typer.Exit(1)


@app.command()
def diagrams(
    atlas: Annotated[str, typer.Option(envvar="ATLAS_BIN", help="The atlas binary.")] = "evocaslab-atlas",
) -> None:
    """Render every diagram, wide and tall (views NAME and NAME-tall), and record what it was rendered from."""
    binary = shutil.which(atlas)
    if binary is None:
        typer.echo(f"no {atlas}: cargo install --locked --git https://github.com/evocaslab/atlas evocaslab-atlas")
        raise typer.Exit(2)
    (SITE / "diagrams").mkdir(parents=True, exist_ok=True)
    for diagram in diagrams_of_pages():
        # A second view of the same model, top to bottom, for a phone.
        for suffix in ("", "-tall"):
            target = SITE / f"diagrams/{diagram.name}{suffix}.svg"
            command = [binary, "render", f"{diagram.view}{suffix}", str(ROOT / diagram.model), "--format", "svg"]
            # Both light and play inside the page's frames.
            _ = subprocess.run([*command, "--interactive", "-o", str(target)], check=True)  # noqa: S603 (a resolved path, no shell)
            _ = target.write_text(tidy(target.read_text(encoding="utf-8")), encoding="utf-8")
    _ = LOCK.write_text(json.dumps(lock(), indent=2, sort_keys=True) + "\n", encoding="utf-8")


if __name__ == "__main__":
    app()
