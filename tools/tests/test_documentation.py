"""Check the parts of the package guides reused in the docs build."""

import pytest

from tools.docs import guide_page
from tools.package_sizes import readme_table


def test_package_guide_keeps_snippets_and_uses_internal_links():
    source = """# Package

<!-- package demos -->
![Gallery](https://contour.bokeh.org/plate.webp)
<!-- end package demos -->
[Usage](https://contour.bokeh.org/typescript/) and [source](https://github.com/bokeh/contour).

```ts
const values = [1, 2]
```
"""
    result = guide_page("TypeScript", source)
    assert result.startswith("---\ntitle: TypeScript\n---\n")
    assert "# Package" not in result and "Gallery" not in result
    assert "[Usage](../typescript/)" in result
    assert "[source](https://github.com/bokeh/contour)" in result
    assert result.endswith("```ts\nconst values = [1, 2]\n```\n")


def test_package_sizes_are_shared_with_release_checks():
    section = (
        "## Package sizes\n\n| File | Size |\n\nThese sizes are for 0.1.1 builds.\n"
    )
    assert readme_table("# Intro\n\n" + section + "\n## Next\n") == section
    with pytest.raises(ValueError, match="one README"):
        readme_table(section + section)
