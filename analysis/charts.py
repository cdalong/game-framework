"""Charts of recorded runs. Each function takes the folder that `gf` wrote."""

from pathlib import Path

import polars as pl
from matplotlib.figure import Figure

BLUE = "#257de0"
INK = "#191919"
MUTED = "#666666"
GRID = "#e7e7e7"
SURFACE = "#ffffff"

# The engine flags the same share in its own output.
MAX_UNFINISHED = 0.01


def aggression_chart(run_folder: Path) -> Figure:
    """Win rate against aggression for a `gf sweep`, with 95% intervals."""
    settings = _swept_settings(Path(run_folder))
    aggression = settings["aggression"].to_list()
    baseline = settings["opponents"][0]
    games = settings["games"][0]

    figure = Figure(figsize=(8, 4.8), dpi=200, facecolor=SURFACE, layout="constrained")
    axes = figure.add_subplot(facecolor=SURFACE)
    axes.axhline(50, color=MUTED, linewidth=1, linestyle=(0, (4, 3)), label="Even")
    axes.plot(aggression, settings["mean"] * 100, color=BLUE, linewidth=2, label="_line")
    axes.vlines(
        aggression,
        settings["low"] * 100,
        settings["high"] * 100,
        color=INK,
        linewidth=1.5,
        zorder=4,
        label="95% interval",
    )
    reliable = pl.col("unfinished") <= MAX_UNFINISHED
    _points(axes, settings.filter(reliable), "Win rate", BLUE)
    _points(axes, settings.filter(~reliable), "Over 1% unfinished, not reliable", SURFACE)

    axes.set_title(
        f"Win rate by aggression, against {baseline}", loc="left", color=INK, fontweight="bold"
    )
    axes.set_xlabel("Aggression (1 is the default rule, higher takes more risk)", color=MUTED)
    axes.set_ylabel(f"Games won, {games:,} per setting", color=MUTED)
    axes.yaxis.set_major_formatter("{x:.0f}%")
    axes.set_ylim(bottom=0, top=max(60, settings["high"].max() * 110))
    axes.grid(axis="y", color=GRID, linewidth=0.8)
    axes.set_axisbelow(True)
    axes.tick_params(colors=MUTED, length=0)
    axes.spines[["top", "right", "left"]].set_visible(False)
    axes.spines["bottom"].set_color(GRID)
    axes.legend(loc="lower left", facecolor=SURFACE, edgecolor="none", framealpha=1, labelcolor=MUTED)
    return figure


def _swept_settings(run_folder: Path) -> pl.DataFrame:
    """The first-pass rate of each setting, in order of aggression."""
    rates = pl.read_parquet(run_folder / "rates.parquet").filter(pl.col("stage") == "first")
    if rates.is_empty():
        raise ValueError(f"{run_folder} has no aggression sweep in it")
    # The setting comes first in each match, and the baseline after it.
    settings = rates.unique("match", keep="first", maintain_order=True)
    aggression = pl.col("entrant").str.split(":").list.get(1).cast(pl.Float64)
    return settings.with_columns(aggression=aggression).sort("aggression")


def _points(axes, settings: pl.DataFrame, label: str, fill: str) -> None:
    if settings.is_empty():
        return
    axes.scatter(
        settings["aggression"],
        settings["mean"] * 100,
        s=48,
        facecolor=fill,
        edgecolor=BLUE,
        linewidth=1.5,
        zorder=3,
        label=label,
    )
