from __future__ import annotations

import struct
import tempfile
import tomllib
import unittest
from pathlib import Path

from tools.ironore.lod_probe import (
    ProgressReport,
    parser,
    read_progress,
    write_config,
)
from tools.ironore.qualify import QualificationError, encode_varint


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


class ProgressTests(unittest.TestCase):
    payload = (
        encode_varint(300)
        + encode_varint(2)
        + encode_varint(1)
        + struct.pack(">iiq", -1, 5, 77)
        + encode_varint(400)
    )

    def test_reads_the_progress_the_server_writes(self) -> None:
        self.assertEqual(
            read_progress(self.payload),
            ProgressReport(
                total=300,
                generated=2,
                sent=1,
                centre_x=-1,
                centre_z=5,
                complete_through=77,
                complete_radius=400,
            ),
        )

    def test_refuses_bytes_left_over(self) -> None:
        with self.assertRaises(QualificationError):
            read_progress(self.payload + b"\0")


if __name__ == "__main__":
    unittest.main()
