"""Check that documentation links and referenced repository paths still exist.

    python3 v2/tools/check_docs.py [repo-root]
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "/workspace/auth")
# legacy v1 pages are kept for reference and are not maintained
SKIP = {"Build.md", "ServiceConfig.md", "UiConfig.md", "CUTOVER.md", "OAuth2.1-OIDC.md", "OAuth2.1-OIDC-EN.md"}
DOCS = [p for p in sorted((ROOT / "docs").glob("*.md")) if p.name not in SKIP] + [
    ROOT / "README.md",
    ROOT / "v2" / "deploy" / "helm" / "auth" / "README.md",
]
LINK = re.compile(r"\[[^\]]*\]\(([^)]+)\)")
PATHY = re.compile(r"`((?:v2|docs)/[A-Za-z0-9_./-]+\.(?:md|yaml|yml|sh|py|sql|json))`")

problems = []

for doc in DOCS:
    if not doc.exists():
        continue
    text = doc.read_text()
    for target in LINK.findall(text):
        target = target.split("#")[0].split("?")[0].strip()
        if any(ch in target for ch in "{}[]\\"):
            continue
        if not target or target.startswith(("http://", "https://", "mailto:")):
            continue
        resolved = (doc.parent / target).resolve()
        if not resolved.exists():
            problems.append(f"{doc.relative_to(ROOT)}: broken link -> {target}")
    for target in PATHY.findall(text):
        if not (ROOT / target).exists():
            problems.append(f"{doc.relative_to(ROOT)}: missing path -> {target}")

if problems:
    print(f"{len(problems)} documentation problem(s):")
    for problem in problems:
        print("  " + problem)
    sys.exit(1)

print(f"docs ok: {len(DOCS)} files, no broken links or missing paths")
