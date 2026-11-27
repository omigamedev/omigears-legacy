"""Prints THIRD-PARTY-LICENSES.txt: the licence of every Rust crate compiled into the plugin's
WebAssembly component, from Cargo's own records. Proc-macros and build scripts only run while
compiling, so they and the crates only they use are left out. A crate that offers MIT is used
under it and its MIT text is quoted. One that ships no MIT text but offers Apache-2.0 WITH
LLVM-exception (wit-bindgen's crates ship no licence files at all) is used under that licence,
whose exception lets code compiled from it be shared without a notice, and is listed for credit.
Any other crate fails the build instead of shipping an incomplete list."""
import json
import re
import subprocess
import sys
from pathlib import Path

TARGET = "wasm32-unknown-unknown"
ROOT = Path(__file__).resolve().parent.parent


def main() -> None:
    meta = json.loads(subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--filter-platform", TARGET],
        cwd=ROOT, capture_output=True, text=True, check=True).stdout)
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    root = meta["resolve"]["root"]

    def proc_macro(pid: str) -> bool:
        return any("proc-macro" in t["kind"] for t in packages[pid]["targets"])

    # Normal dependencies reachable from the plugin without passing through a proc-macro.
    linked, stack = set(), [root]
    while stack:
        pid = stack.pop()
        if pid in linked:
            continue
        linked.add(pid)
        for dep in nodes[pid]["deps"]:
            if any(k["kind"] is None for k in dep["dep_kinds"]) and not proc_macro(dep["pkg"]):
                stack.append(dep["pkg"])
    linked.discard(root)

    manifest = json.loads((ROOT / "package/plugin.json").read_text(encoding="utf-8"))
    out = [f"{manifest['name']} includes code from these Rust crates, compiled into "
           f"{manifest['runtime']['module']}. Each is listed with the licence it is used under here.",
           ""]
    missing = []
    for pid in sorted(linked, key=lambda i: (packages[i]["name"], packages[i]["version"])):
        pkg = packages[pid]
        folder = Path(pkg["manifest_path"]).parent
        expression = pkg.get("license") or ""
        files = sorted(folder.iterdir())
        texts = [f for f in files if re.fullmatch(r"LICEN[CS]E[-_.]?MIT(\.md|\.txt)?", f.name, re.I)]
        if not texts and expression.strip() == "MIT":
            texts = [f for f in files if re.fullmatch(r"LICEN[CS]E(\.md|\.txt)?", f.name, re.I)]
        if "MIT" in expression and texts:
            used, body = "MIT", texts[0].read_text(encoding="utf-8", errors="replace").strip()
        elif "Apache-2.0 WITH LLVM-exception" in expression:
            used, body = "Apache-2.0 WITH LLVM-exception", (
                "Used under Apache-2.0 WITH LLVM-exception, whose exception lets code compiled from it be "
                "shared without this notice; listed for credit. Licence text: "
                "https://spdx.org/licenses/LLVM-exception.html")
        else:
            missing.append(f"{pkg['name']} {pkg['version']} ({expression or 'no licence given'})")
            continue
        authors = ", ".join(re.sub(r"\s*<[^>]*>", "", a) for a in pkg.get("authors", [])) or "its authors"
        source = f", {pkg['repository']}" if pkg.get("repository") else ""
        out += ["=" * 100, f"{pkg['name']} {pkg['version']}: {used} (offered: {expression})",
                f"By {authors}{source}", "-" * 100, body, ""]
    if missing:
        sys.exit("third_party_licenses.py: no usable licence for " + "; ".join(missing))
    sys.stdout.buffer.write(("\n".join(out) + "\n").encode("utf-8"))


main()
