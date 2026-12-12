"""Cheap reference checks for changes, without building the historical solver."""
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1]))


def main():
    suite = unittest.defaultTestLoader.discover(str(HERE), top_level_dir=str(HERE.parents[1]))
    result = unittest.TextTestRunner().run(suite)
    if not result.testsRun or result.skipped or not result.wasSuccessful():
        raise SystemExit(1)


if __name__ == "__main__":
    main()
