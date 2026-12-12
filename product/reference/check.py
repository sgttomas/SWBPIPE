"""Cheap reference checks for changes, without building the historical solver."""
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1]))


def main():
    suite = unittest.TestSuite()
    for name in ("test_baseline", "capture.test_groups", "raw.test_raw",
                 "records.test_records", "comparison.test_recorded", "comparison.test_expected",
                 "translator.test_models"):
        module = unittest.defaultTestLoader.loadTestsFromName("product.reference." + name)
        if not module.countTestCases():
            raise SystemExit(f"no tests in {name}")
        suite.addTests(module)
    result = unittest.TextTestRunner().run(suite)
    if not result.testsRun or result.skipped or not result.wasSuccessful():
        raise SystemExit(1)


if __name__ == "__main__":
    main()
