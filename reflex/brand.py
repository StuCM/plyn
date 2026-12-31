#!/usr/bin/env python3
"""Put Reflex's name on this checkout, for a FLAVOR=reflex build.

    python3 reflex/brand.py          rewrite the tree in place (CI, or a throwaway worktree)
    python3 reflex/brand.py --check  report what it would do, and change nothing

Upstream's name may not identify a fork (TRADEMARKS.md). Its name stands in ~90 translated files that
upstream edits all the time, so the rename is applied at build time and never committed: a committed
rename would conflict on most weekly syncs.

The legal texts (`settings.legal.*`, `settings.consent.*`) keep upstream's wording and notices. The
About page keeps upstream's credit and copyright whole, under a line that says this is a modified version.
Every rule fails loudly when the text it expects has moved.
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NAME = "Reflex"
SOURCE = "github.com/StuCM/plyn"
UPSTREAM = re.compile(r"Plyn|Płyń|Плынь|PlxNative")
KEEP = ("settings.legal.", "settings.consent.")
MODIFIED = (f"{NAME} is a modified version of Płyń, changed since December 2026.\n"
            f"Source: {SOURCE}\n\nThe original:\n")

# (file, exact text, replacement): the names the program itself carries.
CODE = [
    ("rust-modules/plex/src/plex/identity.rs", 'pub const PRODUCT: &str = "Plyn";', f'pub const PRODUCT: &str = "{NAME}";'),
    ("rust-modules/plex/src/plex/identity.rs", 'None => format!("Plyn ({hw})"),', f'None => format!("{NAME} ({{hw}})"),'),
    ("rust-modules/plex/src/plex/identity.rs", 'Some(f) => format!("Plyn {f} ({hw})"),',
     f'Some("reflex") => format!("{NAME} ({{hw}})"),\n        Some(f) => format!("{NAME} {{f}} ({{hw}})"),'),
    ("rust-modules/appkit/src/hud_format.rs", 'pub const REASON_NEWER: &str = "Made for a newer Plyn";',
     f'pub const REASON_NEWER: &str = "Made for a newer {NAME}";'),
    ("rust-modules/src/app/platform.rs", 'title: c"Plyn",', f'title: c"{NAME}",'),
    ("rust-modules/platform-webos/src/port.rs", 'WindowPlan { title: c"Plyn",', f'WindowPlan {{ title: c"{NAME}",'),
]


def rename(key: str, text: str) -> str:
    if key == "settings.about.body":
        return MODIFIED + text
    if key == "settings.legal.source.body":
        return text.replace("github.com/plyn-tv/plyn", SOURCE)
    if key == "settings.about.heading":
        return NAME
    if key.startswith(KEEP):
        return text
    return UPSTREAM.sub(NAME, text)


def branded_locale(path: Path) -> "tuple[str, int]":
    raw = path.read_text(encoding="utf-8")
    data, changed = json.loads(raw), 0
    for key, entry in data.items():
        # English entries are {"value": …, "description": …}; the translations are bare strings. A
        # plural is a dict of forms in either.
        def walk(node):
            if isinstance(node, str):
                return rename(key, node)
            if isinstance(node, dict):
                return {k: (v if k in ("description", "args") else walk(v)) for k, v in node.items()}
            return node
        new = walk(entry)
        changed += new != entry
        data[key] = new
    return json.dumps(data, ensure_ascii=False, indent=2) + "\n", changed


def main() -> int:
    check = sys.argv[1:] == ["--check"]
    if sys.argv[1:] and not check:
        print(__doc__)
        return 2
    writes, total = {}, 0
    for path in sorted((ROOT / "locales").glob("*/*.json")):
        text, changed = branded_locale(path)
        if changed:
            writes[path] = text
            total += changed
    english = json.loads((ROOT / "locales/en/settings.json").read_text(encoding="utf-8"))
    for key in ("settings.about.body", "settings.about.heading", "settings.legal.source.body"):
        if key not in english:
            raise SystemExit(f"brand: {key} has gone from locales/en/settings.json")
    for name, old, new in CODE:
        path = ROOT / name
        text = writes.get(path) or path.read_text(encoding="utf-8")
        if text.count(old) != 1:
            raise SystemExit(f"brand: {name}: expected exactly one {old!r}, found {text.count(old)}")
        writes[path] = text.replace(old, new)
    print(f"brand: {total} strings in {sum(p.suffix == '.json' for p in writes)} locale files, "
          f"{len(CODE)} names in code{' (check only)' if check else ''}")
    if not check:
        for path, text in writes.items():
            path.write_text(text, encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
