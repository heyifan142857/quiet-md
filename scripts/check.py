#!/usr/bin/env python3
"""Build and test the local Linux application without using a personal library."""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile

parser = argparse.ArgumentParser()
mode = parser.add_mutually_exclusive_group()
mode.add_argument("--full", action="store_true")
mode.add_argument("--dev", nargs="?", const="", metavar="FILTER")
args = parser.parse_args()
os.chdir(Path(__file__).resolve().parent.parent)
with tempfile.TemporaryDirectory(prefix="inkfold-check-") as scratch:
    root = Path(scratch)
    env = dict(os.environ, QUIET_MD_HOME=str(root / "notes"), XDG_CONFIG_HOME=str(root / "config"),
               XDG_DATA_HOME=str(root / "data"), XDG_CACHE_HOME=str(root / "cache"))
    env.pop("QUIET_MD_FOLDERS", None)
    if args.full:
        env["FDL_FUZZ_SEEDS"] = "2000"
    options = ["--workspace", "--locked", "--profile", "quick" if args.dev is not None else "dist"]
    subprocess.run(["cargo", "clippy", *options, "--tests"], env=env, check=True)
    subprocess.run(["cargo", "test", *options, *([args.dev] if args.dev else [])], env=env, check=True)
    if args.full:
        subprocess.run(["scripts/package-rpm.sh"], env=env, check=True)
