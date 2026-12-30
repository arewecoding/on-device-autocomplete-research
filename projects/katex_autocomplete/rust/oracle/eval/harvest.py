"""Harvests math from the fetched sources (docs/rust-release-design.md, 4.2).

Usage: python -I rust/oracle/eval/harvest.py <folder> [--sources FILE]

Reads <folder>/<origin>/<path> for every .py, .rst and .yaml file of
sources.json and writes one JSON object per formula to stdout, in the order of
sources.json and then of the text; counts go to stderr. The input of
filter.mjs. Nothing read is imported or run.
"""

import argparse
import ast
import inspect
import io
import json
import pathlib
import re
import sys
import tokenize
import warnings

DIRECTIVE = re.compile(r"^([ \t]*)\.\. math::(.*)$")
OPTION = re.compile(r"^[ \t]+:[A-Za-z-]+:(?:[ \t].*)?$")
# As in reStructuredText, no space comes before the closing backtick, so that an
# unclosed role does not run on to the next one.
ROLE = re.compile(r":math:`([^`]+)(?<!\s)`")
CODE = re.compile(r"^[ \t]*\.\. (?:code-block|code|sourcecode)::")
# A `..` line that is no directive, target, footnote or substitution.
COMMENT = re.compile(r"^[ \t]*\.\.(?:[ \t]+(?![_\[|])(?![\w:+.-]+::(?:[ \t]|$)).*)?$")
INLINE_LITERAL = re.compile(r"(?<![\w`:\\])``(?!`)(?:(?!\n[ \t]*\n).)+?``", re.S)
# "\t" and the like in a string without r"": Python ate the start of a command.
SWALLOWED = re.compile(r"(?<!\\)((?:\\\\)*)(\\[abfnrtv])(?=[A-Za-z])")
MARK = "\ue000"
UNDERLINE = re.compile(r"^([=\-~^\"'`#*+:._])\1{2,}[ \t]*$")
BLANK_LINE = re.compile(r"\n[ \t]*\n")
YAML_KEY = re.compile(r"^([^\s#][^:]*):(?:[ \t]+(.*))?$")


def indent_of(line):
    return len(line) - len(line.lstrip(" \t"))


def titles(lines):
    """(line number, title) of every underlined section title."""
    found = []
    for number in range(len(lines) - 1):
        title, under = lines[number].rstrip(), lines[number + 1].rstrip()
        if not title or title[0] in " \t" or title.startswith(".. "):
            continue
        if UNDERLINE.match(title) or not UNDERLINE.match(under):
            continue
        if len(under) >= min(len(title), 4):
            found.append((number, title))
    return found


def equations(argument, body):
    """The formulas of one directive: blank lines separate equations."""
    while body and OPTION.match(body[0]):
        body = body[1:]
    filled = [indent_of(line) for line in body if line.strip()]
    cut = min(filled, default=0)
    text = "\n".join(line[cut:].rstrip() for line in body)
    parts = [argument] + BLANK_LINE.split(text)
    return [part.strip() for part in parts if part.strip()]


def block_end(lines, number, depth):
    """The first line after `number` that is not indented beyond `depth`."""
    end = number + 1
    while end < len(lines) and (not lines[end].strip() or indent_of(lines[end]) > depth):
        end += 1
    return end


def without_literals(lines):
    """The lines with what Sphinx shows as it is, or not at all, blanked: code
    blocks, `::` literal blocks, doctests, comments and ``literals``."""
    lines = list(lines)
    number = 0
    while number < len(lines):
        line = lines[number]
        stripped = line.strip()
        depth = indent_of(line)
        math = DIRECTIVE.match(line)
        start = end = number
        if math:
            number = block_end(lines, number, depth)
            continue
        if CODE.match(line) or COMMENT.match(line):
            # An empty comment takes no block after a blank line.
            if stripped != ".." or (number + 1 < len(lines) and lines[number + 1].strip()):
                end = block_end(lines, number, depth)
            else:
                end = number + 1
        elif stripped.startswith(">>>"):
            while end < len(lines) and lines[end].strip():
                end += 1
        elif stripped.endswith("::") and not stripped.startswith(".. "):
            start = number + 1
            end = block_end(lines, number, depth)
        lines[start:end] = [""] * (end - start)
        number = max(end, number + 1)
    text = "\n".join(lines)
    return INLINE_LITERAL.sub(lambda match: "\n" * match.group().count("\n"), text).split("\n")


def extract(text):
    """(line number, source, display) of the math of one reStructuredText."""
    lines = without_literals(text.split("\n"))
    prose = list(lines)
    found = []
    number = 0
    while number < len(lines):
        match = DIRECTIVE.match(lines[number])
        if not match:
            number += 1
            continue
        end = block_end(lines, number, len(match.group(1)))
        for source in equations(match.group(2).strip(), lines[number + 1 : end]):
            found.append((number, source, True))
        prose[number:end] = [""] * (end - number)
        number = end
    rest = "\n".join(prose)
    for match in ROLE.finditer(rest):
        content = match.group(1)
        if BLANK_LINE.search(content):
            continue
        source = re.sub(r"[ \t]*\n[ \t]*", " ", content).strip()
        if source:
            found.append((rest.count("\n", 0, match.start()), source, False))
    # A stable sort: the text's order, equations of one directive kept.
    return sorted(found, key=lambda item: item[0])


def call_name(node):
    function = node.func
    return getattr(function, "id", None) or getattr(function, "attr", None)


def python_strings(tree):
    """(object, node) of every string constant, in source order.

    The object is the innermost class or function, qualified by the ones around
    it; inside add_newdoc(...) it is the naming arguments instead: up to two
    leading strings before the last argument, the documentation.
    """
    scopes = (ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef)
    stack = [(tree, "", None)]
    while stack:
        node, scope, newdoc = stack.pop()
        if isinstance(node, ast.Constant) and isinstance(node.value, str):
            yield newdoc or scope or "<module>", node
            continue
        if isinstance(node, scopes):
            scope = f"{scope}.{node.name}" if scope else node.name
        elif isinstance(node, ast.Call) and call_name(node) == "add_newdoc":
            names = []
            keyword = any(item.arg == "doc" for item in node.keywords)
            for argument in (node.args if keyword else node.args[:-1])[:2]:
                if not (isinstance(argument, ast.Constant) and isinstance(argument.value, str)):
                    break
                names.append(argument.value)
            newdoc = ".".join(names) or None
        children = list(ast.iter_child_nodes(node))
        stack.extend((child, scope, newdoc) for child in reversed(children))


def marked(text, node):
    """The string of `node`, with MARK before every swallowed escape."""
    if ":math:" not in node.value and ".. math::" not in node.value:
        return node.value
    try:
        # In parentheses, so that implicitly joined parts may span lines.
        code = f"({ast.get_source_segment(text, node)})"
        starts = [0]
        for line in io.StringIO(code):
            starts.append(starts[-1] + len(line))
        parts, done = [], 0
        for token in tokenize.generate_tokens(io.StringIO(code).readline):
            if token.type != tokenize.STRING or "r" in re.match("[A-Za-z]*", token.string)[0].lower():
                continue
            start, end = (starts[row - 1] + column for row, column in (token.start, token.end))
            parts += [code[done:start], SWALLOWED.sub(rf"\1{MARK}\2", token.string)]
            done = end
        value = ast.literal_eval("".join(parts) + code[done:])
    except (SyntaxError, ValueError, tokenize.TokenError):
        return node.value  # a piece of an f-string
    return value if value.replace(MARK, "") == node.value else node.value


def from_python(text):
    # The line ends that ast counts.
    text = text.replace("\r\n", "\n").replace("\r", "\n")
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")  # invalid escapes in the sources
        for name, node in python_strings(ast.parse(text)):
            for _, source, display in extract(inspect.cleandoc(marked(text, node))):
                yield name, source, display


def from_rst(text):
    headings = titles(text.split("\n"))
    for number, source, display in extract(text):
        above = [title for line, title in headings if line < number]
        yield above[-1] if above else "<top>", source, display


def folded(lines):
    """YAML line folding: a break is a space, a blank line a break."""
    text = ""
    for line in (line.strip() for line in lines):
        if not line:
            text += "\n"
        else:
            text += line if not text or text.endswith("\n") else " " + line
    return text.strip()


def scalar(first, rest):
    """A YAML string of the forms the screenshot data uses, else None."""
    if first[:1] in ("|", ">"):
        cut = min((indent_of(line) for line in rest if line.strip()), default=0)
        body = [line[cut:] for line in rest]
        return ("\n".join(body) if first[0] == "|" else folded(body)).strip()
    text = folded([first, *rest])
    if text[:1] == "'":
        match = re.match(r"^'((?:[^']|'')*)'[ \t]*(?:#.*)?$", text, re.S)
        return match and match.group(1).replace("''", "'")
    if text[:1] == '"':
        match = re.match(r'^("(?:[^"\\]|\\.)*")[ \t]*(?:#.*)?$', text, re.S)
        try:
            return match and json.loads(match.group(1), strict=False)
        except ValueError:
            return None
    if text[:1] in ("&", "*", "[", "{", "!"):
        return None
    return re.split(r"[ \t]#", text)[0].strip()


def yaml_entries(lines, skipped=None):
    """(key, value on the key's line, indented lines) of one mapping; other
    lines are added to `skipped`."""
    number = 0
    while number < len(lines):
        line = lines[number]
        match = YAML_KEY.match(line)
        number += 1
        if not match:
            other = line.strip() and not line.startswith(("#", "---", "..."))
            if other and skipped is not None:
                skipped.append(line.strip())
            continue
        rest = []
        while number < len(lines) and (not lines[number].strip() or lines[number][0] in " \t"):
            rest.append(lines[number])
            number += 1
        while rest and not rest[-1].strip():
            rest.pop()
        key = re.sub(r"""^(['"])(.*)\1$""", r"\2", match.group(1).strip())
        yield key, (match.group(2) or "").strip(), rest


def from_yaml(text, skipped):
    """The formulas of KaTeX's screenshot data: `Name: tex`, or a mapping with
    `tex` and perhaps `display`."""
    for key, first, rest in yaml_entries(text.split("\n"), skipped):
        value, display = None, False
        filled = [line for line in rest if line.strip() and not line.lstrip().startswith("#")]
        if not first and filled and YAML_KEY.match(filled[0].lstrip()):
            cut = indent_of(filled[0])
            inner = [line[cut:] if line.strip() else "" for line in rest]
            for name, inline, more in yaml_entries(inner):
                if name == "tex":
                    value = scalar(inline, more)
                elif name == "display":
                    display = inline.lower() in ("1", "true")
        elif first.startswith("- ") or (not first and filled and filled[0].lstrip().startswith("- ")):
            pass  # a sequence
        elif first or filled:
            value = scalar(first, rest)
        if value:
            yield key, value, display
        else:
            skipped.append(key)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=pathlib.Path)
    parser.add_argument("--sources", type=pathlib.Path, default=pathlib.Path(__file__).with_name("sources.json"))
    args = parser.parse_args()
    counts = {"files": 0, "block": 0, "inline": 0, "skippedYamlEntries": 0}
    for entry in json.loads(args.sources.read_text(encoding="utf-8")):
        origin, path = entry["origin"], entry["path"]
        kind = pathlib.PurePosixPath(path).suffix
        if kind not in (".py", ".rst", ".yaml"):
            continue  # license texts
        file = args.folder / origin / path
        if not file.is_file():
            sys.exit(f"missing: {origin}/{path}")
        text = file.read_text(encoding="utf-8-sig")
        skipped = []
        if kind == ".py":
            rows = from_python(text)
        elif kind == ".rst":
            rows = from_rst(text)
        else:
            rows = from_yaml(text, skipped)
        counts["files"] += 1
        for name, source, display in rows:
            row = {
                "source": source,
                "display": display,
                "origin": origin,
                "path": path,
                "object": name,
                "unit": f"{origin}:{path}:{name}",
            }
            # Sphinx aligns such a block itself; filter.mjs tries that too.
            if display and kind != ".yaml" and ("\\\\" in source or "&" in source):
                row["wrap"] = True
            if kind == ".py" and MARK in source:
                row["source"] = source.replace(MARK, "").strip()
                row["swallowed"] = True  # filter.mjs rejects and counts it
            line = json.dumps(row, ensure_ascii=False) + "\n"
            # Bytes, so that the line ends are "\n" on every platform. A lone
            # surrogate from an escape becomes "?".
            sys.stdout.buffer.write(line.encode("utf-8", "replace"))
            counts["block" if display else "inline"] += 1
        counts["skippedYamlEntries"] += len(skipped)
    sys.stdout.flush()
    print(json.dumps(counts), file=sys.stderr)


if __name__ == "__main__":
    main()
