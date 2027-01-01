"""Refresh stale GitHub image copies after verifying a stable release."""

import re
import sys
from html.parser import HTMLParser
from http.client import HTTPException
from urllib.request import Request, urlopen
from xml.etree import ElementTree

from .distributions import fetch, release_version

BADGES = {
    "crates.io": "https://img.shields.io/crates/v/bokeh-contour",
    "npm": "https://img.shields.io/npm/v/@bokeh/contour",
    "PyPI": "https://img.shields.io/pypi/v/bokeh-contour",
}


class Readme(HTMLParser):
    def __init__(self):
        super().__init__()
        self.images = {}

    def handle_starttag(self, tag, attrs):
        if tag != "img":
            return
        image = dict(attrs)
        source = image.get("data-canonical-src")
        cached = image.get("src") or ""
        # Only act on a Camo URL that encodes the exact expected Shields URL.
        if source in BADGES.values() and re.fullmatch(
            r"https://camo\.githubusercontent\.com/[0-9a-f]+/" + source.encode().hex(),
            cached,
        ):
            self.images[source] = cached


def shows_version(url, version):
    svg = fetch(url)
    if svg is None:
        raise ValueError("Badge missing")
    label = ElementTree.fromstring(svg).get("aria-label", "")
    return label.endswith(f": v{version}")


def purge(url):
    with urlopen(Request(url, method="PURGE"), timeout=10):
        pass


def refresh(html, version):
    readme = Readme()
    readme.feed(html)
    readme.close()
    for name, source in BADGES.items():
        try:
            cached = readme.images.get(source)
            if not cached:
                raise ValueError("No matching GitHub image")
            if shows_version(cached, version):
                print(f"{name} already shows v{version}")
                continue
            if not shows_version(source, version):
                raise ValueError(f"Shields does not yet show v{version}")
            purge(cached)
            if not shows_version(cached, version):
                raise ValueError("GitHub still serves the previous image")
            print(f"Refreshed {name} for v{version}")
        except (OSError, HTTPException, ElementTree.ParseError, ValueError) as error:
            print(f"::warning::{name} badge refresh skipped or pending. {error}")


if __name__ == "__main__":
    refresh(sys.stdin.read(), release_version())
