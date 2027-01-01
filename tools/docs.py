"""Prepare rustdoc, the offline demo and the inputs to the Starlight site."""

import argparse
import base64
import re
import shutil
from pathlib import Path
from subprocess import PIPE

from .package_sizes import readme_table
from .workspace import WASM_RELEASE, demo_modules, run, run_cli

BUILD = Path("target/interactive")
DOC = BUILD / "doc"
SITE = Path("site")


def read(path):
    return Path(path).read_text(encoding="utf-8")


def write(path, text):
    path.write_text(text, encoding="utf-8", newline="\n")


def docs():
    demo_modules()
    run("cargo", "clean", "--doc", "--target-dir", BUILD)
    BUILD.mkdir(parents=True, exist_ok=True)
    css = BUILD / "contour.css"
    header = BUILD / "header.html"
    write(css, read("site/src/styles/palette.css") + read("site/rustdoc/theme.css"))
    write(header, "<script>\n" + read("site/rustdoc/header.mjs") + "\n</script>\n")
    run(
        "cargo",
        "rustdoc",
        "-p",
        "bokeh-contour",
        "--locked",
        "--lib",
        "--target-dir",
        BUILD,
        "--",
        "--extend-css",
        css,
        "--html-in-header",
        header,
        "--html-before-content",
        "site/rustdoc/header.html",
    )
    shutil.copy("site/src/contour.svg", DOC)
    # Rustdoc's shared help pages link to an index that Cargo does not emit.
    write(
        DOC / "index.html",
        '<!doctype html><html lang="en"><meta charset="utf-8"><title>Rust API</title>'
        '<meta http-equiv="refresh" content="0;url=contour/"><a href="contour/">Bokeh Contour Rust API</a></html>\n',
    )
    offline_demo(DOC / "contour")
    print(
        f"Open {DOC / 'contour/index.html'} for Rust reference or {DOC / 'contour/wasm.html'} for the browser demo"
    )


def offline_demo(directory):
    for script in ("wasm.mjs", "wasm-browser.mjs"):
        shutil.copy(Path("wasm/examples") / script, directory)
    notices = read("LICENSE.txt") + read("demos/mesher/THIRD_PARTY_LICENSES.txt")
    write(directory / "demo-licenses.txt", notices)
    samples = run(
        "cargo",
        "run",
        "--locked",
        "--release",
        "--target-dir",
        "target",
        "-p",
        "contour-demo",
        "--no-default-features",
        "--example",
        "web",
        stdout=PIPE,
        encoding="utf-8",
    ).stdout
    html = (
        read("demos/wasm.html")
        + f"<!-- Demo licensing notices\n{notices}\n-->\n"
        + samples
    )
    for name, target, file in (
        ("kernel", "target", "contour.wasm"),
        ("mesher", "target/mesher", "contour_demo_mesher.wasm"),
    ):
        module = Path(target) / WASM_RELEASE / file
        shutil.copy(module, directory)
        data = base64.b64encode(module.read_bytes()).decode("ascii")
        html += f'<script type="application/wasm" id="{name}">{data}</script>\n'
    write(directory / "wasm.html", html)


def guide_page(title, source):
    body = source.partition("\n")[2]
    # The TypeScript guide has its own interactive example.
    body = re.sub(
        r"<!-- package demos -->.*?<!-- end package demos -->\n",
        "",
        body,
        flags=re.DOTALL,
    )
    body = body.replace("](https://contour.bokeh.org/", "](../")
    return f"---\ntitle: {title}\n---\n{body}"


def prepare_site():
    docs()
    run("node", "site/node_modules/typescript/bin/tsc", "--project", "typescript")
    run("node", "embed.mjs", cwd="typescript")
    public = SITE / "public"
    screenshots = public / "screenshots"
    for dest in (public / "api", screenshots):
        if dest.exists():
            shutil.rmtree(dest)
    shutil.copytree(DOC, public / "api")
    screenshots.mkdir()
    for image in Path("demos/screenshots").glob("*.webp"):
        shutil.copy(image, screenshots)
    shutil.copy("LICENSE.txt", public)
    shutil.copy("site/src/contour.svg", public)
    pages = SITE / "src/content/docs"
    write(pages / "abi.md", guide_page("WebAssembly interface", read("wasm/ABI.md")))
    write(
        pages / "typescript.md", guide_page("TypeScript", read("typescript/README.md"))
    )
    run("node", "site/releases.mjs")
    sizes = readme_table(read("README.md"))
    write(SITE / "src/package-sizes.md", sizes.partition("\n")[2] + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--site", action="store_true", help="Also prepare the Starlight site inputs"
    )
    args = parser.parse_args()
    run_cli(prepare_site if args.site else docs)
