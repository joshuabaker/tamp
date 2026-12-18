#!/usr/bin/env python3
"""Lists the Rust crates and npm packages compiled into Tamp, with their
licences and licence texts, as MIT, Apache-2.0 and similar licences require
for binary distributions. Release builds write it into the app.

Usage: scripts/dependency-licences.py <output.txt>
"""

import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LICENCE_FILES = ("LICENSE", "LICENCE", "COPYING", "NOTICE")


def licence_texts(directory: Path) -> list[str]:
    texts = []
    for path in sorted(directory.iterdir()) if directory.is_dir() else []:
        if path.is_file() and path.name.upper().startswith(LICENCE_FILES):
            texts.append(path.read_text(errors="replace").strip())
    return texts


def rust_crates() -> list[dict]:
    """Crates linked into the app for Apple Silicon (not build or dev ones)."""
    meta = json.loads(
        subprocess.check_output(
            [
                "cargo", "metadata", "--format-version", "1", "--locked",
                "--manifest-path", str(ROOT / "src-tauri/Cargo.toml"),
                "--filter-platform", "aarch64-apple-darwin",
            ]
        )
    )
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    root = meta["resolve"]["root"]
    seen, stack = set(), [root]
    while stack:
        node = nodes[stack.pop()]
        for dep in node["deps"]:
            normal = any(k["kind"] is None for k in dep["dep_kinds"])
            if normal and dep["pkg"] not in seen:
                seen.add(dep["pkg"])
                stack.append(dep["pkg"])
    crates = []
    for pid in seen:
        p = packages[pid]
        crates.append(
            {
                "name": p["name"],
                "version": p["version"],
                "licence": p.get("license") or "see licence text",
                "texts": licence_texts(Path(p["manifest_path"]).parent),
            }
        )
    return crates


# npm packages whose package.json doesn't name a licence, with the licence
# their project gives (checked by hand).
NPM_LICENCES = {
    # The JavaScript half of the tauri-plugin-drag crate, same repository.
    "@crabnebula/tauri-plugin-drag": "Apache-2.0 OR MIT",
}


def npm_packages() -> list[dict]:
    """Production npm packages, bundled into the app's web view."""
    listing = json.loads(
        subprocess.check_output(["pnpm", "licenses", "list", "--prod", "--json"], cwd=ROOT)
    )
    out = []
    for licence, entries in listing.items():
        for e in entries:
            for version, path in zip(e.get("versions", []), e.get("paths", [])):
                out.append(
                    {
                        "name": e["name"],
                        "version": version,
                        "licence": NPM_LICENCES.get(e["name"], licence)
                        if licence == "Unknown"
                        else licence,
                        "texts": licence_texts(Path(path)),
                    }
                )
    return out


def main() -> None:
    out = Path(sys.argv[1])
    entries = sorted(rust_crates() + npm_packages(), key=lambda e: (e["name"], e["version"]))
    missing = [e for e in entries if not e["texts"]]
    lines = [
        "Open-source components compiled into Tamp",
        "=========================================",
        "",
        "Generated at release time from the exact Rust crates and npm",
        "packages built into this version. The programs Tamp bundles",
        "(ffmpeg and its libraries) are listed in THIRD_PARTY_NOTICES.",
        "",
    ]
    lines += [f"{e['name']} {e['version']}: {e['licence']}" for e in entries]
    lines += ["", "", "Licence texts", "-------------", ""]
    for e in entries:
        for text in e["texts"]:
            lines += [f"--- {e['name']} {e['version']} ---", "", text, ""]
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("\n".join(lines) + "\n")
    print(f"Wrote {out}: {len(entries)} components, {len(missing)} without a licence file.")


if __name__ == "__main__":
    main()
