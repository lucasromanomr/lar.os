"""Check product names in public copy while preserving technical identifiers."""
from pathlib import Path
import json
import re
import sys


def pattern(credits):
    # The credits are the single source of product names. Keys, archive
    # formats and URLs in the adapters must stay byte-compatible.
    section = credits.split("Third-party material included", 1)[0]
    names = re.findall(r"\*\*\[([^]]+)\]\([^)]+\)\*\*|\*\*([\w ]+)\*\*", section)
    if not names:
        raise ValueError("expected the product names in Credits")
    variants = set()
    for link, label in names:
        name = link or label
        words = [re.escape(part) for part in name.split()]
        variants.add(r"[\s._-]*".join(words))
        if name.endswith("OS"):
            variants.add(re.escape(name[:-2]) + r"[\s._-]*OS")
    return re.compile("|".join(sorted(variants)), re.IGNORECASE)


def check(root):
    forbidden = pattern((root / "CREDITS.md").read_text(encoding="utf-8"))
    paths = [*root.glob("*.md"), *root.glob("docs/**/*.md"), *root.glob(".github/**/*.md"),
             *root.glob("site/**/*.html"), *root.glob("site/**/*.js")]
    errors = []
    for path in paths:
        if path == root / "CREDITS.md":
            continue
        for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            if forbidden.search(line):
                errors.append(f"{path.relative_to(root)}:{number}")
    for path in (root / "web/src/i18n").glob("*.json"):
        for key, message in json.loads(path.read_text(encoding="utf-8")).items():
            if forbidden.search(str(message)):
                errors.append(f"{path.relative_to(root)}: {key}")
    if errors:
        print("Describe the feature here and keep product references in Credits:", file=sys.stderr)
        print(*errors, sep="\n", file=sys.stderr)
        return 1
    print("Public copy checks passed.")
    return 0


if __name__ == "__main__":
    sys.exit(check(Path(__file__).resolve().parents[1]))
