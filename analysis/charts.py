"""Charts of recorded runs. Each function takes the folder that `gf` wrote."""

from pathlib import Path

import polars as pl
from matplotlib.figure import Figure

BLUE = "#257de0"
ORANGE = "#f47230"
AQUA = "#00b894"
COLORS = [BLUE, ORANGE, AQUA]
INK = "#191919"
MUTED = "#666666"
FAINT = "#b5b5b5"
GRID = "#e7e7e7"
SURFACE = "#ffffff"

# The engine flags the same share in its own output.
MAX_UNFINISHED = 0.01
UNRELIABLE = "Over 1% unfinished, not reliable"


def aggression_chart(*run_folders: Path) -> Figure:
    """Win rate against aggression for up to three `gf sweep` runs, with 95% intervals."""
    if len(run_folders) > len(COLORS):
        raise ValueError(f"at most {len(COLORS)} sweeps fit on one chart")
    sweeps = [_swept_settings(Path(folder)) for folder in run_folders]
    baselines = [sweep["opponents"][0] for sweep in sweeps]
    alone = len(sweeps) == 1
    games = sweeps[0]["games"][0]

    figure = Figure(figsize=(8, 4.8), dpi=200, facecolor=SURFACE, layout="constrained")
    axes = figure.add_subplot(facecolor=SURFACE)
    axes.axhline(50, color=MUTED, linewidth=1, linestyle=(0, (4, 3)), label="Even")
    reliable = pl.col("unfinished") <= MAX_UNFINISHED
    for sweep, baseline, color in zip(sweeps, baselines, COLORS):
        aggression = sweep["aggression"].to_list()
        axes.plot(aggression, sweep["mean"] * 100, color=color, linewidth=2, label="_line")
        axes.vlines(
            aggression,
            sweep["low"] * 100,
            sweep["high"] * 100,
            color=INK,
            linewidth=1.5,
            zorder=4,
            label="95% interval",
        )
        name = "Win rate" if alone else f"Against {baseline}"
        _points(axes, sweep.filter(reliable), name, color, color)
    for sweep, color in zip(sweeps, COLORS):
        _points(axes, sweep.filter(~reliable), UNRELIABLE, SURFACE, color)

    title = "Win rate by aggression" + (f", against {baselines[0]}" if alone else "")
    axes.set_title(title, loc="left", color=INK, fontweight="bold")
    axes.set_xlabel("Aggression (1 is the default rule, higher takes more risk)", color=MUTED)
    axes.set_ylabel(f"Games won, {games:,} per setting", color=MUTED)
    axes.yaxis.set_major_formatter("{x:.0f}%")
    axes.set_ylim(bottom=0, top=max(60, *(sweep["high"].max() * 110 for sweep in sweeps)))
    axes.grid(axis="y", color=GRID, linewidth=0.8)
    axes.set_axisbelow(True)
    axes.tick_params(colors=MUTED, length=0)
    axes.spines[["top", "right", "left"]].set_visible(False)
    axes.spines["bottom"].set_color(GRID)
    handles, labels = axes.get_legend_handles_labels()
    entries = dict(zip(labels, handles))
    style = dict(frameon=False, labelcolor=MUTED)
    below = dict(loc="upper center", bbox_to_anchor=(0.5, -0.14), ncols=len(entries))
    axes.legend(entries.values(), entries, **below, **style)
    return figure


def seat_chart(run_folder: Path) -> Figure:
    """How far each seat is above or below an equal share of wins, for one `gf seats` run."""
    share = 1 / pl.col("players")
    seats = pl.read_json(Path(run_folder) / "seats.json").with_columns(
        (pl.col("mean", "low", "high") / share - 1) * 100
    )
    first = seats.filter(pl.col("seat") == 1)
    last = seats.filter(pl.col("seat") == pl.col("players"))
    between = seats.filter(pl.col("seat").is_between(1, pl.col("players"), closed="none"))
    games = seats["games"].min()

    figure = Figure(figsize=(8, 4.8), dpi=200, facecolor=SURFACE, layout="constrained")
    axes = figure.add_subplot(facecolor=SURFACE)
    axes.axhline(0, color=MUTED, linewidth=1, linestyle=(0, (4, 3)), label="Equal share")
    axes.scatter(
        between["players"], between["mean"], s=30, color=FAINT, zorder=2, label="Seats in between"
    )
    for ends, name, color in [(first, "First to roll", BLUE), (last, "Last to roll", ORANGE)]:
        axes.plot(
            ends["players"], ends["mean"], color=color, linewidth=2, marker="o", markersize=8,
            label=name,
        )
        axes.annotate(
            f"{ends['mean'][-1]:+.0f}%",
            (ends["players"][-1], ends["mean"][-1]),
            xytext=(10, 0), textcoords="offset points", va="center", color=INK,
        )
    both = pl.concat([first, last])
    axes.vlines(
        both["players"], both["low"], both["high"],
        color=INK, linewidth=1.5, zorder=4, label="95% interval",
    )

    axes.set_title("Win rate by seat, against an equal share", loc="left", color=INK, fontweight="bold")
    axes.set_xlabel("Players", color=MUTED)
    axes.set_ylabel(f"More or fewer wins, {games:,} games per table", color=MUTED)
    axes.set_xticks(seats["players"].unique().sort())
    axes.yaxis.set_major_formatter("{x:+.0f}%")
    axes.grid(axis="y", color=GRID, linewidth=0.8)
    axes.set_axisbelow(True)
    axes.tick_params(colors=MUTED, length=0)
    axes.spines[["top", "right", "left"]].set_visible(False)
    axes.spines["bottom"].set_color(GRID)
    axes.legend(
        loc="upper center", bbox_to_anchor=(0.5, -0.14), ncols=5, frameon=False, labelcolor=MUTED
    )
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


def _points(axes, settings: pl.DataFrame, label: str, fill: str, edge: str) -> None:
    if settings.is_empty():
        return
    axes.scatter(
        settings["aggression"],
        settings["mean"] * 100,
        s=48,
        facecolor=fill,
        edgecolor=edge,
        linewidth=1.5,
        zorder=3,
        label=label,
    )
