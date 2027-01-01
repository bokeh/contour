"""Check the tested archives before approval and plan safe retries after approval."""

import argparse
import base64
import hashlib
import json
import os
import re
import tarfile
import time
import tomllib
import zipfile
from datetime import date
from email.parser import BytesParser
from pathlib import Path
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen

# Two Linux policies per architecture. Pyodide uses a separate Wasm ABI.
PLATFORMS = {
    "macosx_11_0_arm64",
    "macosx_11_0_x86_64",
    "win_amd64",
    "win_arm64",
    "manylinux_2_28_aarch64",
    "manylinux_2_28_x86_64",
    "musllinux_1_2_aarch64",
    "musllinux_1_2_x86_64",
    "pyemscripten_2026_0_wasm32",
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def check_notes(version, *, publishing):
    path = Path("releases") / f"{version}.md"
    require(path.is_file(), f"Missing release notes in {path}")
    parts = re.split(r"\n{2,}", path.read_text(encoding="utf-8").strip(), maxsplit=3)
    require(
        len(parts) >= 3 and parts[0] == f"# Bokeh Contour {version}", f"Update {path}"
    )
    if parts[1] == "Unreleased":
        require(not publishing, f"Set the release date in {path} before tagging")
    else:
        require(
            date.fromisoformat(parts[1]).isoformat() == parts[1],
            f"Invalid date in {path}",
        )


def version_parts(version):
    require(
        re.fullmatch(r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}", version),
        "Expected a stable release version",
    )
    return tuple(map(int, version.split(".")))


def release_version():
    version = tomllib.loads(Path("rust/Cargo.toml").read_text(encoding="utf-8"))[
        "package"
    ]["version"]
    tagged = os.environ.get("GITHUB_REF_TYPE") == "tag"
    if tagged:
        require(os.environ["GITHUB_REF_NAME"] == "v" + version, "Tag version mismatch")
    version_parts(version)
    check_notes(version, publishing=tagged)
    lock = json.loads(Path("typescript/package-lock.json").read_bytes())
    require(
        lock["version"] == lock["packages"][""]["version"] == version,
        "Update the npm lockfile",
    )
    return version


def check_metadata(data, version):
    info = BytesParser().parsebytes(data)
    require(
        info["Name"] == "bokeh-contour" and info["Version"] == version,
        "Python metadata mismatch",
    )


def check_wheel(path, version):
    info = f"bokeh_contour-{version}.dist-info"
    with zipfile.ZipFile(path) as wheel:
        check_metadata(wheel.read(f"{info}/METADATA"), version)
        tag = path.stem.split("-", 2)[2]
        require(
            f"Tag: {tag}" in wheel.read(f"{info}/WHEEL").decode().splitlines(),
            path.name,
        )
        for file in ("__init__.py", "errors.py", "native.py", "py.typed"):
            name = "bokeh_contour/" + file
            require(wheel.read(name) == (Path("python/src") / name).read_bytes(), name)
        libs = tuple(
            p
            for p in wheel.namelist()
            if "contour_ctypes" in p and p.endswith((".dll", ".so", ".dylib"))
        )
        require(len(libs) == 1 and wheel.testzip() is None, path.name)
        library = wheel.read(libs[0])
        require(b"contour_abi_version" in library, "Missing ctypes ABI")
        require(
            library.startswith(b"\0asm") == ("pyemscripten" in tag), "Wrong wheel ABI"
        )


def check_names(dist, version, local=False):
    crate = f"bokeh-contour-{version}"
    python = f"bokeh_contour-{version}"
    names = {p.name for p in dist.iterdir()} - {"SHA256SUMS"}
    archives = {crate + ".crate", crate + ".tgz", python + ".tar.gz"}
    require(archives <= names, f"Missing distributions: {sorted(archives - names)}")
    wheels = names - archives
    if local:
        # A host build can also have a plain linux tag before auditwheel repair.
        require(
            len(wheels) == 1
            and all(
                w.startswith(python + "-py3-none-") and w.endswith(".whl")
                for w in wheels
            ),
            "Expected one host wheel",
        )
    else:
        expected = {f"{python}-py3-none-{platform}.whl" for platform in PLATFORMS}
        require(
            wheels == expected,
            f"Unexpected or missing distributions: {sorted(wheels ^ expected)}",
        )
    return wheels


def check_archives(dist, version, wasm, local):
    crate = f"bokeh-contour-{version}"
    python = f"bokeh_contour-{version}"
    for name in sorted(check_names(dist, version, local)):
        check_wheel(dist / name, version)

    with tarfile.open(dist / (crate + ".crate")) as rust:
        package = tomllib.loads(
            rust.extractfile(f"{crate}/Cargo.toml").read().decode()
        )["package"]
        require(
            package["name"] == "bokeh-contour" and package["version"] == version,
            "Crate mismatch",
        )
        require(
            package.get("publish") == ["crates-io"], "Kernel must publish to crates.io"
        )
    with tarfile.open(dist / (crate + ".tgz")) as npm:
        package = json.load(npm.extractfile("package/package.json"))
        require(
            package["name"] == "@bokeh/contour" and package["version"] == version,
            "npm mismatch",
        )
        require(
            not package.get("private")
            and package["publishConfig"]["access"] == "public",
            "Private npm package",
        )
        embedded = npm.extractfile("package/dist/kernel.js").read()
        require(
            embedded
            == b'export default "' + base64.b64encode(wasm.read_bytes()) + b'"\n',
            "npm kernel differs from tested Wasm",
        )
    with tarfile.open(dist / (python + ".tar.gz")) as source:
        check_metadata(source.extractfile(f"{python}/PKG-INFO").read(), version)
        for file in (
            "src/bokeh_contour/py.typed",
            "rust/Cargo.toml",
            "python/native/src/lib.rs",
        ):
            source.getmember(f"{python}/{file}")


def fetch(url):
    request = Request(
        url,
        headers={
            "User-Agent": "bokeh-contour-release (https://github.com/bokeh/contour)"
        },
    )
    try:
        with urlopen(request, timeout=30) as response:
            return response.read()
    except HTTPError as error:
        if error.code != 404:
            raise
        error.close()
        return None


def lookup(url):
    data = fetch(url)
    return None if data is None else json.loads(data)


def checksums(dist):
    return "".join(
        f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}\n"
        for p in sorted(dist.iterdir())
        if p.name != "SHA256SUMS"
    ).encode()


def check_manifest(dist, version, digest):
    check_names(dist, version)
    manifest = checksums(dist)
    require(
        (dist / "SHA256SUMS").read_bytes() == manifest
        and hashlib.sha256(manifest).hexdigest() == digest,
        "Distributions changed after verification",
    )


def published_files(version):
    rust = lookup(f"https://crates.io/api/v1/crates/bokeh-contour/{version}")
    npm = lookup(f"https://registry.npmjs.org/@bokeh%2fcontour/{version}")
    pypi = lookup(f"https://pypi.org/pypi/bokeh-contour/{version}/json")
    published = {}
    if rust is not None:
        name = f"bokeh-contour-{version}.crate"
        published[name] = (
            rust["version"]["checksum"],
            f"https://static.crates.io/crates/bokeh-contour/{name}",
        )
    if npm is not None:
        published[f"bokeh-contour-{version}.tgz"] = (
            npm["dist"]["integrity"],
            npm["dist"].get("tarball"),
        )
    if pypi is not None:
        for file in pypi["urls"]:
            published[file["filename"]] = file["digests"]["sha256"], file.get("url")
    return published


def compare_registry(dist, version, digest):
    """A failed upload can leave only part of a PyPI release visible."""
    check_manifest(dist, version, digest)
    published = published_files(version)
    require(
        published.keys() <= {p.name for p in dist.iterdir()} - {"SHA256SUMS"},
        "Unexpected published files",
    )

    missing = []
    downloads = {}
    for path in sorted(dist.iterdir()):
        if path.name == "SHA256SUMS":
            continue
        if path.name not in published:
            missing.append(path)
            continue
        data = path.read_bytes()
        if path.suffix == ".tgz":
            digest = (
                "sha512-" + base64.b64encode(hashlib.sha512(data).digest()).decode()
            )
        else:
            digest = hashlib.sha256(data).hexdigest()
        checksum, url = published[path.name]
        require(checksum == digest, f"Published bytes differ for {path.name}")
        downloads[path] = url
    return missing, downloads


def pending(dist, version, digest):
    missing, _ = compare_registry(dist, version, digest)
    return missing


def verify_downloads(dist, version, digest, verified):
    missing, downloads = compare_registry(dist, version, digest)
    if missing:
        return "Missing registry entries: " + ", ".join(p.name for p in missing)

    # npm's version endpoint can be live before its install index and tarball.
    index = lookup("https://registry.npmjs.org/@bokeh%2fcontour")
    if not index or version not in index["versions"]:
        return f"npm install index is missing {version}"

    origins = (
        "https://static.crates.io/",
        "https://registry.npmjs.org/",
        "https://files.pythonhosted.org/",
    )
    for path, url in downloads.items():
        if path in verified:
            continue
        require(
            url and url.startswith(origins), f"Unexpected download URL for {path.name}"
        )
        data = fetch(url)
        if data is None:
            return f"Download unavailable: {path.name}"
        require(data == path.read_bytes(), f"Download differs for {path.name}")
        verified.add(path)
    return None


def verify_published(dist, version, digest):
    """Wait for public metadata and downloads. Never retry a checksum mismatch."""
    verified = set()
    retries = 20
    for attempt in range(retries + 1):
        try:
            problem = verify_downloads(dist, version, digest, verified)
            if problem is None:
                print(f"Verified {len(verified)} public downloads for {version}")
                return
        except HTTPError as error:
            if error.code not in (408, 429) and error.code < 500:
                raise
            problem = str(error)
        except (URLError, TimeoutError) as error:
            problem = str(error)
        if attempt == retries:
            raise TimeoutError(problem)
        print(f"{problem}. Retrying in 30 seconds.", flush=True)
        time.sleep(30)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dist", type=Path)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument(
        "--wasm", type=Path, help="Verify the archives and write SHA256SUMS"
    )
    mode.add_argument(
        "--pending",
        metavar="MANIFEST_DIGEST",
        help="List missing uploads after verifying SHA256SUMS",
    )
    mode.add_argument(
        "--verify-published",
        metavar="MANIFEST_DIGEST",
        help="Check public downloads against the approved distributions",
    )
    parser.add_argument(
        "--local",
        action="store_true",
        help="Check one host wheel during a local rehearsal",
    )
    args = parser.parse_args()
    version = release_version()
    require(
        not args.local or args.wasm is not None, "A local rehearsal is never a release"
    )
    if args.verify_published is not None:
        verify_published(args.dist, version, args.verify_published)
    elif args.pending is not None:
        for path in pending(args.dist, version, args.pending):
            print(path)
    else:
        check_archives(args.dist, version, args.wasm, args.local)
        manifest = checksums(args.dist)
        (args.dist / "SHA256SUMS").write_bytes(manifest)
        print(f"Checked {len(manifest.splitlines())} distributions for {version}")


if __name__ == "__main__":
    main()
