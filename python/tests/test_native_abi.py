import ctypes as ct
import sys
from importlib import import_module
from types import SimpleNamespace

import pytest


@pytest.mark.parametrize("version", (None, 0, 2))
def test_incompatible_native_library(monkeypatch, version):
    # No engine symbols are available until the ABI check succeeds.
    library = SimpleNamespace()
    if version is not None:
        library.contour_abi_version = lambda: version
    monkeypatch.setattr(ct, "CDLL", lambda path: library)
    monkeypatch.delitem(sys.modules, "bokeh_contour.native", raising=False)

    found = "unversioned" if version is None else str(version)
    with pytest.raises(ImportError, match=f"native ABI 1, found {found}"):
        import_module("bokeh_contour.native")
