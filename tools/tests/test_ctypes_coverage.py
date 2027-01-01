"""Check how wheel and Rust unit test coverage are combined."""

import pytest

from tools.ctypes_coverage import SOURCE, combine


def test_combine_counts_only_shipped_lines_once():
    wheel = f"SF:{SOURCE}\nDA:8,0\nDA:9,5\nDA:10,0\nLF:4\nend_of_record\n"
    unit = f"SF:{SOURCE}\nDA:8,1\nDA:9,2\nDA:45,1\nend_of_record\n"
    assert combine(wheel, unit) == {8: 1, 9: 7, 10: 0}


@pytest.mark.parametrize(
    "bad",
    (
        "",
        "DA:9,1",
        "SF:rust/src/lib.rs\nDA:9,1\nend_of_record\n",
        f"SF:{SOURCE}\nDA:9,0\nend_of_record\n",
    ),
)
def test_require_both_runs_to_exercise_the_adapter(bad):
    good = f"SF:{SOURCE}\nDA:9,1\nend_of_record\n"
    with pytest.raises(ValueError):
        combine(bad, good)
    with pytest.raises(ValueError):
        combine(good, bad)
