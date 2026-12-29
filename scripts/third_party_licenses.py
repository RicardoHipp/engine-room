"""Sammelt die Lizenztexte aller eingebauten Bibliotheken in eine Datei."""

import json
import pathlib
import subprocess
import sys

TARGET = "x86_64-pc-windows-msvc"


def main(output: str) -> None:
    command = ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET]
    metadata = json.loads(subprocess.run(command, check=True, capture_output=True).stdout)
    packages = {package["id"]: package for package in metadata["packages"]}
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}

    # Nur was wirklich in der exe landet, keine Test- und Bauwerkzeuge.
    root = metadata["resolve"]["root"]
    found, waiting = {root}, [root]
    while waiting:
        for dependency in nodes[waiting.pop()]["deps"]:
            is_normal = any(kind["kind"] is None for kind in dependency["dep_kinds"])
            if is_normal and dependency["pkg"] not in found:
                found.add(dependency["pkg"])
                waiting.append(dependency["pkg"])
    found.remove(root)

    parts = ["Engine Room contains the following third-party libraries.\n"]
    for package in sorted((packages[id] for id in found), key=lambda package: package["name"]):
        folder = pathlib.Path(package["manifest_path"]).parent
        files = sorted(
            file
            for file in folder.rglob("*")
            if file.is_file()
            and file.suffix.lower() in ("", ".txt", ".md")
            and any(word in file.name.lower() for word in ("license", "licence", "copying", "notice", "ofl", "unlicense"))
        )
        parts.append(f"{'=' * 78}\n{package['name']} {package['version']}  ({package['license']})")
        parts.append(f"{package['repository'] or ''}\n")
        parts += [f"--- {file.name}\n{file.read_text(encoding='utf-8', errors='replace').strip()}\n" for file in files]
    pathlib.Path(output).write_text("\n".join(parts), encoding="utf-8", newline="\n")
    print(f"{len(found)} Bibliotheken")


main(sys.argv[1])
