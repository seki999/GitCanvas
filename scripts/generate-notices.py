"""Collect dependency notices for the Windows x64 build."""
from collections import defaultdict
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
TARGET = "x86_64-pc-windows-msvc"


def rust_dependencies():
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET],
        cwd=ROOT,
    ))
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    packages = {package["id"]: package for package in metadata["packages"]}
    pending = list(metadata["workspace_members"])
    visited = set()
    while pending:
        package_id = pending.pop()
        if package_id in visited:
            continue
        visited.add(package_id)
        package = packages[package_id]
        if package["source"]:
            yield (
                f"{package['name']} {package['version']} (Rust)",
                package.get("license"), Path(package["manifest_path"]).parent,
                package.get("license_file"),
                package.get("repository") or f"https://crates.io/crates/{package['name']}",
            )
        pending.extend(
            dependency["pkg"] for dependency in nodes[package_id]["deps"]
            if any(kind["kind"] is None for kind in dependency["dep_kinds"])
        )


def frontend_dependencies():
    lock = json.loads((ROOT / "package-lock.json").read_text(encoding="utf-8"))
    for name, package in lock["packages"].items():
        manifest = ROOT / name / "package.json"
        if not name or package.get("dev") or not manifest.is_file():
            continue
        info = json.loads(manifest.read_text(encoding="utf-8"))
        yield (
            f"{info['name']} {info['version']} (npm)", info.get("license"),
            manifest.parent, None, f"https://www.npmjs.com/package/{info['name']}",
        )


def notices():
    entries = sorted((*rust_dependencies(), *frontend_dependencies()), key=lambda item: item[0].lower())
    inventory = ["GitCanvas dependency notices", "Windows x64 runtime dependency inventory", ""]
    texts = defaultdict(set)
    for label, license_expression, directory, license_file, url in entries:
        inventory.append(f"{label} | {license_expression or 'See source license'} | {url}")
        candidates = [
            file for file in directory.iterdir()
            if file.is_file() and file.name.split(".")[0].split("-")[0].split("_")[0].upper()
            in {"LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT"}
        ]
        if license_file:
            candidates.append(directory / license_file)
        for file in candidates:
            if file.is_file():
                texts[file.read_text(encoding="utf-8", errors="replace").strip()].add(label)
    for text, labels in sorted(texts.items(), key=lambda item: sorted(item[1])):
        inventory.extend(["", "-" * 70, ", ".join(sorted(labels)), "", text])
    return "\n".join(inventory) + "\n"


if __name__ == "__main__":
    output = ROOT / "target" / "notices" / "THIRD_PARTY_NOTICES.txt"
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(notices(), encoding="utf-8")
    print(output)
