"""Exercise the release badge refresh without calling Shields or GitHub."""

from contextlib import nullcontext

import pytest

from tools import refresh_badges as badges

VERSION = "1.2.3"


def camo(url):
    return "https://camo.githubusercontent.com/abcd/" + url.encode().hex()


def image(url, cached):
    return f'<img src="{cached}" data-canonical-src="{url}">'


def svg(version):
    return f'<svg aria-label="package: {version}"></svg>'.encode()


def test_only_refresh_stale_images_with_current_sources(monkeypatch, capsys):
    crate, npm, pypi = badges.BADGES.values()
    unrelated = "https://img.shields.io/badge/docs-guide-146b87"
    html = "".join(image(url, camo(url)) for url in (crate, npm, pypi, unrelated, npm))
    current = svg("v" + VERSION)
    images = {
        camo(crate): current,
        camo(npm): svg("v1.2.30"),
        npm: current,
        camo(pypi): svg("package or version not found"),
        pypi: svg("v1.2.2"),
    }
    purged = []

    def purge(request, timeout):
        assert request.get_method() == "PURGE"
        purged.append(request.full_url)
        images[request.full_url] = current
        return nullcontext()

    monkeypatch.setattr(badges, "fetch", images.__getitem__)
    monkeypatch.setattr(badges, "urlopen", purge)
    badges.refresh(html, VERSION)
    assert purged == [camo(npm)]
    assert "::warning::PyPI" in capsys.readouterr().out
    images[pypi] = current
    badges.refresh(html, VERSION)
    assert purged == [camo(npm), camo(pypi)]


def test_ignore_unrecognized_image_locations(monkeypatch):
    crate, npm, pypi = badges.BADGES.values()
    html = (
        image(crate, "https://example.org/image")
        + image(npm, camo(crate))
        + image(pypi, camo(pypi) + "?other")
    )
    monkeypatch.setattr(badges, "fetch", lambda url: pytest.fail(url))
    badges.refresh(html, VERSION)


def test_badge_errors_do_not_block_other_badges(monkeypatch, capsys):
    crate, npm, pypi = badges.BADGES.values()
    html = "".join(image(url, camo(url)) for url in (crate, npm, pypi))
    images = {
        camo(crate): b"invalid",
        camo(npm): None,
        camo(pypi): svg("v1.2.2"),
        pypi: svg("v" + VERSION),
    }

    def fail(url):
        assert url == camo(pypi)
        raise TimeoutError("offline")

    monkeypatch.setattr(badges, "fetch", images.__getitem__)
    monkeypatch.setattr(badges, "purge", fail)
    badges.refresh(html, VERSION)
    output = capsys.readouterr().out
    assert output.count("::warning::") == 3
    assert "offline" in output
