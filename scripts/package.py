"""Assemble desktop and web bundles. Invoke via scripts/package.sh."""
from pathlib import Path
from tempfile import TemporaryDirectory
import json
import shutil
import subprocess
import tarfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
README = (ROOT / "README.md").read_text(encoding="utf-8")


def metadata(target):
    data = subprocess.check_output([
        "cargo", "metadata", "--locked", "--format-version", "1",
        "--filter-platform", target,
    ], cwd=ROOT)
    return json.loads(data)


def notices(graph, destination):
    """List resolved dependencies and collect notices included by their authors."""
    nodes = {n["id"]: n for n in graph["resolve"]["nodes"]}
    pending = graph["workspace_members"][:]
    seen = set()
    while pending:
        key = pending.pop()
        if key in seen:
            continue
        seen.add(key)
        for dep in nodes[key]["deps"]:
            if any(k["kind"] is None for k in dep["dep_kinds"]):
                pending.append(dep["pkg"])
    packages = [p for p in graph["packages"] if p["id"] in seen and p["source"]]
    lines = ["Sonora · Rust dependencies", "",
             "License identifiers from Cargo manifests and notices supplied in the crates.",
             "See the accompanying files for the sound bank and typeface credits.", ""]
    texts = {}
    for pkg in sorted(packages, key=lambda p: (p["name"], p["version"])):
        name = pkg["name"] + " " + pkg["version"]
        url = f'https://crates.io/crates/{pkg["name"]}/{pkg["version"]}'
        lines.append(f'{name} · {pkg["license"] or "See license file"} · {url}')
        folder = Path(pkg["manifest_path"]).parent
        files = {p for p in folder.iterdir() if p.name.upper().startswith(
            ("LICENCE", "LICENSE", "UNLICENSE", "COPYING", "NOTICE"))}
        if pkg["license_file"]:
            files.add(folder / pkg["license_file"])
        for file in sorted(files):
            if file.is_file():
                text = file.read_text(encoding="utf-8", errors="replace").strip()
                if text:
                    texts.setdefault(text, []).append(f"{name} · {file.name}")
    for text, packages in texts.items():
        lines.extend(["", "="*72, *packages, "", text])
    destination.write_text("\n".join(lines)+"\n", encoding="utf-8")


def section(start, stop):
    return README[README.index(start):].split(stop, 1)[0].strip()


def bundle(target, web):
    graph = metadata(target)
    build = Path(graph["target_directory"])
    output = build / "packages"
    output.mkdir(exist_ok=True)
    name = "sonora-web" if web else f"sonora-{target}"
    exe = "piano.exe" if "windows" in target else "piano"
    with TemporaryDirectory() as tmp:
        app = Path(tmp) / name
        app.mkdir()
        for file in (ROOT / "scores").glob("*"):
            if file.suffix in {".mid", ".musicxml"}:
                (app / "scores").mkdir(exist_ok=True)
                shutil.copy2(file, app / "scores")
        book = Path("output/pdf/sonora-songbook.pdf")
        destination = Path("dist") / book.name if web else book
        (app / destination).parent.mkdir(parents=True)
        shutil.copy2(ROOT / book, app / destination)
        if web:
            (app / "scripts").mkdir()
            shutil.copy2(ROOT / "scripts/serve.py", app / "scripts")
            dist = app / "dist"
            for filename in ("index.html","mark.svg","app.js","decode.js","worklet.js",
                             "piano.js","piano_bg.wasm","piano_engine.wasm","grand.bank"):
                shutil.copy2(ROOT / "dist" / filename, dist)
            intro = ("Run `python3 scripts/serve.py` from this folder and open "
                     "[localhost:8080](http://localhost:8080/). For HTTPS hosting, serve the "
                     "contents of `dist/` with the `application/wasm` MIME type.\n\n"
                     + section("Click or touch", "## Launchkey 61"))
        else:
            shutil.copy2(build / "release" / exe, app / exe)
            intro = (f"This build targets `{target}`. Launch `./{exe}` from this folder. "
                     "The instrument and score library are embedded. On Linux, the system "
                     "needs ALSA, a graphical session and a compatible graphics driver.")
        credits = (app / "dist" if web else app) / "licenses"
        credits.mkdir()
        for file in [*sorted((ROOT / "assets/fonts").glob("*.txt")),
                     ROOT / "assets/sounds/CREDITS.md", ROOT / "assets/sounds/LICENSE.txt"]:
            shutil.copy2(file, credits)
        notices(graph, credits / "THIRD-PARTY.txt")
        guide = ["# Sonora", intro, "## Play a first phrase",
                 section("1. Connect the Launchkey.", "Tested with Rust")]
        if not web:
            guide.append(section("### Audio buffers on desktop", "## Browser"))
        guide.extend([section("## Launchkey 61", "## Sound and implementation"),
                      "## Credits", "Recordings adapted from Salamander Grand Piano v3 by Alexander Holm "
                      "(CC BY 3.0). Bravura, Inter and Lora use the SIL Open Font License. "
                      f"See [{credits.name}]({credits.relative_to(app).as_posix()}/) for notices and credits."])
        readme = "\n\n".join(guide).replace(book.as_posix(), destination.as_posix())
        (app/"README.md").write_text(readme+"\n", encoding="utf-8")
        if web or "windows" in target:
            path=output / (name+".zip")
            with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_DEFLATED) as archive:
                for file in sorted(app.rglob("*")):
                    if file.is_file():
                        archive.write(file, file.relative_to(app.parent))
        else:
            path=output / (name+".tar.gz")
            with tarfile.open(path, "w:gz", compresslevel=6) as archive:
                archive.add(app, arcname=name)
        print(f"{path} · {path.stat().st_size/1e6:.1f} MB")


if __name__ == "__main__":
    host = next(line[6:] for line in subprocess.check_output(
        ["rustc", "-vV"], text=True).splitlines() if line.startswith("host: "))
    bundle(host, False)
    bundle("wasm32-unknown-unknown", True)
