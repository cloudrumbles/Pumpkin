from __future__ import annotations

import tempfile
import tomllib
import unittest
from pathlib import Path

from tools.ironore.lod_probe import parser, write_config


class ConfigTests(unittest.TestCase):
    def test_the_chosen_generator_reaches_the_terrain_table(self) -> None:
        for generator in ("vanilla", "tectonic"):
            with tempfile.TemporaryDirectory() as directory:
                run_dir = Path(directory)
                write_config(run_dir, 25565, 2, generator)
                config = tomllib.loads(
                    (run_dir / "pumpkin.toml").read_text(encoding="utf-8")
                )
                self.assertEqual(config["terrain"], {"generator": generator})

    def test_probes_vanilla_terrain_unless_told_otherwise(self) -> None:
        required = ["--executable", "pumpkin", "--run-dir", "run"]
        self.assertEqual(parser().parse_args(required).generator, "vanilla")
        self.assertEqual(
            parser().parse_args([*required, "--generator", "tectonic"]).generator,
            "tectonic",
        )


if __name__ == "__main__":
    unittest.main()
