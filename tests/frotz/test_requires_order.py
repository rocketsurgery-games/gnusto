"""``frotz requires`` must not depend on string hashing (gnusto-21cf).

The backward analysis walks the behaviors that can achieve a state and the doors
that gate movement. Both come in a fixed order (behaviors as the effect analysis
found them, doors as the rooms name them), so two interpreters with different
hash seeds print the same text.
"""

import os
import subprocess
import sys
from pathlib import Path

from frotz.effects import doors_in_exit_order
from grue import parse_grue

ROOT = Path(__file__).resolve().parents[2]


def requires(seed: str) -> str:
    result = subprocess.run(
        [sys.executable, "-m", "frotz.cli", "requires", "--victory", "games/lurkinghorror"],
        cwd=ROOT,
        env={**os.environ, "PYTHONHASHSEED": seed},
        capture_output=True,
        text=True,
        check=True,
    )
    return result.stdout


def test_requires_output_is_the_same_under_every_hash_seed():
    outputs = {seed: requires(seed) for seed in ("0", "1", "2")}
    assert outputs["0"], "requires printed nothing"
    assert outputs["0"] == outputs["1"] == outputs["2"]


def test_doors_come_in_the_order_the_rooms_name_them():
    world = parse_grue(
        """
        (world :player @player)
        (room @a :exits ((north :to @b :via @zeta) (east :to @b :via @alpha)))
        (room @b :exits ((south :to @a :via @mid) (west :to @a :via @zeta)))
        (object @player :location @a)
        """
    )
    assert doors_in_exit_order(world) == ["@zeta", "@alpha", "@mid"]
