import json

import polars as pl
import pytest

from charts import aggression_chart, seat_chart


def write_rates(folder, rows, baseline="threshold:1.0"):
    """Saves a sweep. Each row is (aggression, mean, low, high, unfinished), and like a real run
    each match also has a row for the baseline."""
    records = []
    for match, (aggression, mean, low, high, unfinished) in enumerate(rows):
        setting = f"threshold:{aggression}"
        shared = {
            "stage": "first",
            "match": match,
            "run_seed": 1,
            "games": 1_000,
            "unfinished": unfinished,
        }
        ours = {"entrant": setting, "opponents": baseline, "mean": mean, "low": low, "high": high}
        theirs = {
            "entrant": baseline,
            "opponents": setting,
            "mean": 1 - mean,
            "low": 1 - high,
            "high": 1 - low,
        }
        records += [shared | ours, shared | theirs]
    # A re-test of the first setting, which must not add a point.
    records.append(records[0] | {"stage": "retest", "match": len(rows), "mean": 0.99})
    pl.DataFrame(records).write_parquet(folder / "rates.parquet")


ROWS = [
    (0, 0.25, 0.22, 0.28, 0.0),
    (1.5, 0.5, 0.47, 0.53, 0.01),
    (3, 0.4, 0.37, 0.43, 0.02),
]


@pytest.fixture
def axes(tmp_path):
    write_rates(tmp_path, ROWS)
    return aggression_chart(tmp_path).axes[0]


def points(axes, name):
    [found] = [c for c in axes.collections if c.get_label() == name]
    return found


def test_points_are_at_the_right_values(axes):
    solid = points(axes, "Win rate").get_offsets().tolist()
    hollow = points(axes, "Over 1% unfinished, not reliable").get_offsets().tolist()
    assert solid == [[0, 25], [1.5, 50]]
    assert hollow == [[3, 40]]


def test_only_unreliable_points_are_hollow(axes):
    def fill(name):
        return points(axes, name).get_facecolor()[0].tolist()

    background = list(axes.get_facecolor())
    assert fill("Over 1% unfinished, not reliable") == background
    assert fill("Win rate") != background


def test_intervals_are_drawn(axes):
    bars = points(axes, "95% interval").get_segments()
    ends = [[bar[0][0], bar[0][1], bar[1][1]] for bar in bars]
    for (aggression, _, low, high, _), end in zip(ROWS, ends, strict=True):
        assert end == pytest.approx([aggression, low * 100, high * 100])


def test_an_even_match_is_marked(axes):
    [even] = [line for line in axes.lines if line.get_label() == "Even"]
    assert list(even.get_ydata()) == [50, 50]


def test_the_title_names_the_baseline(tmp_path):
    write_rates(tmp_path, ROWS, baseline="random")
    figure = aggression_chart(tmp_path)
    assert "random" in figure.axes[0].get_title(loc="left")


def test_sweeps_against_different_baselines_share_a_chart(tmp_path):
    folders = []
    for name, baseline, rows in [("a", "threshold:1.0", ROWS), ("b", "optimal", ROWS[:2])]:
        folder = tmp_path / name
        folder.mkdir()
        write_rates(folder, rows, baseline=baseline)
        folders.append(folder)
    axes = aggression_chart(*folders).axes[0]

    default, optimal = (points(axes, f"Against {name}") for name in ["threshold:1.0", "optimal"])
    assert default.get_offsets().tolist() == [[0, 25], [1.5, 50]]
    assert optimal.get_offsets().tolist() == [[0, 25], [1.5, 50]]
    assert default.get_edgecolor().tolist() != optimal.get_edgecolor().tolist()
    labels = [text.get_text() for text in axes.get_legend().get_texts()]
    assert sorted(labels) == sorted(set(labels)), "nothing is listed twice"
    assert axes.get_title(loc="left") == "Win rate by aggression"


def test_a_reliable_sweep_has_no_note_about_unreliable_points(tmp_path):
    write_rates(tmp_path, ROWS[:2])
    legend = aggression_chart(tmp_path).axes[0].get_legend()
    assert "Over 1% unfinished, not reliable" not in [t.get_text() for t in legend.get_texts()]


def test_a_run_without_a_sweep_is_an_error(tmp_path):
    rates = pl.DataFrame({"stage": ["match"], "match": [0], "entrant": ["random"]})
    rates.write_parquet(tmp_path / "rates.parquet")
    with pytest.raises(ValueError, match="no aggression sweep"):
        aggression_chart(tmp_path)


def write_seats(folder, tables):
    """Saves a `gf seats` run. Each table is a list of win rates in seat order."""
    rows = [
        {
            "players": len(rates),
            "seat": seat,
            "mean": mean,
            "low": mean - 0.01,
            "high": mean + 0.01,
            "games": 1_000,
            "unfinished": 0.0,
        }
        for rates in tables
        for seat, mean in enumerate(rates, start=1)
    ]
    (folder / "seats.json").write_text(json.dumps(rows))


@pytest.fixture
def seat_axes(tmp_path):
    write_seats(tmp_path, [[0.55, 0.45], [0.3, 0.26, 0.24, 0.2]])
    return seat_chart(tmp_path).axes[0]


def test_seats_are_compared_with_an_equal_share(seat_axes):
    lines = {line.get_label(): line for line in seat_axes.lines}
    first, last = lines["First to roll"], lines["Last to roll"]
    assert list(first.get_xdata()) == [2, 4]
    assert list(first.get_ydata()) == pytest.approx([10, 20])
    assert list(last.get_ydata()) == pytest.approx([-10, -20])


def test_seats_between_first_and_last_are_shown(seat_axes):
    between = points(seat_axes, "Seats in between").get_offsets().tolist()
    assert between == [pytest.approx([4, 4]), pytest.approx([4, -4])]


def test_seat_intervals_are_drawn(seat_axes):
    bars = points(seat_axes, "95% interval").get_segments()
    ends = sorted([bar[0][0], bar[0][1], bar[1][1]] for bar in bars)
    assert ends[1] == pytest.approx([2, 8, 12])
    assert len(ends) == 4, "one each for the first and last at both tables"


def test_an_equal_share_is_marked(seat_axes):
    [even] = [line for line in seat_axes.lines if line.get_label() == "Equal share"]
    assert list(even.get_ydata()) == [0, 0]
