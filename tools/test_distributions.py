"""Check the release plan without contacting a registry or uploading files."""

import base64
import hashlib
from urllib.error import HTTPError

import distributions as release
import pytest

VERSION = "1.2.3"
CRATE = f"bokeh-contour-{VERSION}.crate"
NPM = f"bokeh-contour-{VERSION}.tgz"
SOURCE = f"bokeh_contour-{VERSION}.tar.gz"
WHEELS = tuple(
    f"bokeh_contour-{VERSION}-py3-none-{platform}.whl"
    for platform in sorted(release.PLATFORMS)
)
PYTHON_FILES = (SOURCE, *WHEELS)
ARCHIVES = (CRATE, NPM, *PYTHON_FILES)


@pytest.fixture
def dist(tmp_path):
    for name in ARCHIVES:
        (tmp_path / name).write_bytes(name.encode())
    (tmp_path / "SHA256SUMS").write_bytes(release.checksums(tmp_path))
    return tmp_path


@pytest.fixture
def plan(dist, monkeypatch):
    digest = hashlib.sha256((dist / "SHA256SUMS").read_bytes()).hexdigest()

    def pending(*, rust=None, npm=None, pypi=None):
        responses = {
            f"https://crates.io/api/v1/crates/bokeh-contour/{VERSION}": rust,
            f"https://registry.npmjs.org/@bokeh%2fcontour/{VERSION}": npm,
            f"https://pypi.org/pypi/bokeh-contour/{VERSION}/json": pypi,
        }
        monkeypatch.setattr(release, "lookup", responses.__getitem__)
        return release.pending(dist, VERSION, digest)

    return pending


def pypi_file(name, digest):
    return {"filename": name, "digests": {"sha256": digest}}


def test_new_release(dist, plan):
    assert len(ARCHIVES) == 12
    assert plan() == sorted(dist / name for name in ARCHIVES)


@pytest.mark.parametrize("uploaded", range(len(PYTHON_FILES) + 1))
def test_partial_release(dist, plan, uploaded):
    checksum = hashlib.sha256((dist / CRATE).read_bytes()).hexdigest()
    rust = {"version": {"checksum": checksum}}
    sri = base64.b64encode(hashlib.sha512((dist / NPM).read_bytes()).digest()).decode()
    npm = {"dist": {"integrity": "sha512-" + sri}}
    urls = tuple(
        pypi_file(name, hashlib.sha256((dist / name).read_bytes()).hexdigest())
        for name in PYTHON_FILES[:uploaded]
    )
    assert plan(rust=rust, npm=npm, pypi={"urls": urls}) == sorted(
        dist / name for name in PYTHON_FILES[uploaded:]
    )


@pytest.mark.parametrize(
    "state",
    (
        pytest.param({"rust": {"version": {"checksum": "changed"}}}, id="crates.io"),
        pytest.param({"npm": {"dist": {"integrity": "changed"}}}, id="npm"),
        pytest.param({"pypi": {"urls": (pypi_file(WHEELS[0], "changed"),)}}, id="pypi"),
    ),
)
def test_published_conflict(plan, state):
    with pytest.raises(ValueError, match="Published bytes"):
        plan(**state)


@pytest.mark.parametrize("rewrite_manifest", (False, True))
def test_changed_archive(dist, plan, rewrite_manifest):
    (dist / NPM).write_bytes(b"replacement")
    if rewrite_manifest:
        (dist / "SHA256SUMS").write_bytes(release.checksums(dist))
    with pytest.raises(ValueError, match="changed after verification"):
        plan()


def test_unexpected_file(dist, plan):
    (dist / "other.whl").touch()
    with pytest.raises(ValueError, match="Unexpected"):
        plan()


@pytest.mark.parametrize("name", (WHEELS[0], CRATE))
def test_missing_file(dist, plan, name):
    (dist / name).unlink()
    with pytest.raises(ValueError, match=r"(?i)missing"):
        plan()


def test_tag_mismatch(monkeypatch):
    monkeypatch.setenv("GITHUB_REF_TYPE", "tag")
    monkeypatch.setenv("GITHUB_REF_NAME", "v999.0.0")
    with pytest.raises(ValueError, match="Tag version mismatch"):
        release.release_version()


@pytest.mark.parametrize("code", (404, 403, 503))
def test_only_not_found_means_absent(monkeypatch, code):
    url = "https://example.invalid/"

    def fail(request, timeout):
        raise HTTPError(request.full_url, code, "test", {}, None)

    monkeypatch.setattr(release, "urlopen", fail)
    if code == 404:
        assert release.lookup(url) is None
    else:
        with pytest.raises(HTTPError) as exc:
            release.lookup(url)
        assert exc.value.code == code


@pytest.fixture
def public_files(dist, monkeypatch):
    digest = hashlib.sha256(release.checksums(dist)).hexdigest()
    entries = {
        name: (
            hashlib.sha256((dist / name).read_bytes()).hexdigest(),
            "https://files.pythonhosted.org/" + name,
        )
        for name in ARCHIVES
    }
    npm = base64.b64encode(hashlib.sha512((dist / NPM).read_bytes()).digest()).decode()
    entries[NPM] = ("sha512-" + npm, "https://registry.npmjs.org/" + NPM)
    monkeypatch.setattr(release, "published_files", lambda version: entries)
    monkeypatch.setattr(release, "lookup", lambda url: {"versions": {VERSION: {}}})
    monkeypatch.setattr(release, "fetch", lambda url: url.rsplit("/", 1)[1].encode())
    return dist, VERSION, digest


def test_registry_propagation(public_files, monkeypatch):
    waits = []
    monkeypatch.setattr(release.time, "sleep", waits.append)
    index = iter((None, {"versions": {}}, {"versions": {VERSION: {}}}))
    monkeypatch.setattr(
        release, "lookup", lambda url: next(index, {"versions": {VERSION: {}}})
    )
    attempts = []

    def fetch(url):
        name = url.rsplit("/", 1)[1]
        attempts.append(name)
        if name == NPM:
            if attempts.count(NPM) == 1:
                raise HTTPError(url, 503, "unavailable", {}, None)
            if attempts.count(NPM) == 2:
                return None
        return name.encode()

    monkeypatch.setattr(release, "fetch", fetch)
    release.verify_published(*public_files)
    assert waits == [30] * 4
    assert attempts.count(CRATE) == 1
    assert set(attempts) == set(ARCHIVES)


def test_download_mismatch_stops_immediately(public_files, monkeypatch):
    monkeypatch.setattr(release.time, "sleep", lambda delay: pytest.fail("retry"))
    monkeypatch.setattr(release, "fetch", lambda url: b"different")
    with pytest.raises(ValueError, match="Download differs"):
        release.verify_published(*public_files)


def test_missing_publication_times_out(public_files, monkeypatch):
    waits = []
    monkeypatch.setattr(release.time, "sleep", waits.append)
    monkeypatch.setattr(release, "published_files", lambda version: {})
    with pytest.raises(TimeoutError, match="Missing registry entries"):
        release.verify_published(*public_files)
    assert waits == [30] * 20


def test_notes_for_rehearsal_and_stable_tag(tmp_path, monkeypatch):
    monkeypatch.chdir(tmp_path)
    path = tmp_path / "releases" / f"{VERSION}.md"
    path.parent.mkdir()
    with pytest.raises(ValueError, match="Missing release notes"):
        release.check_notes(VERSION, publishing=False)
    path.write_text(f"# Bokeh Contour {VERSION}\n\nUnreleased\n\nNew features.")
    release.check_notes(VERSION, publishing=False)
    with pytest.raises(ValueError, match="release date"):
        release.check_notes(VERSION, publishing=True)
    path.write_text(f"# Bokeh Contour {VERSION}\n\n2026-02-28\n\nNew features.")
    release.check_notes(VERSION, publishing=True)


@pytest.mark.parametrize("header", ("0.0.0\n\n2026-01-01", f"{VERSION}\n\n2026-02-30"))
def test_invalid_notes(tmp_path, monkeypatch, header):
    monkeypatch.chdir(tmp_path)
    path = tmp_path / "releases" / f"{VERSION}.md"
    path.parent.mkdir()
    path.write_text(f"# Bokeh Contour {header}\n\nNew features.")
    with pytest.raises(ValueError):
        release.check_notes(VERSION, publishing=False)
