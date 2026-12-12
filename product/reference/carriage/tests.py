"""Run the named reference modules and reject a partial or skipped suite."""
import sys
import unittest


def main(names):
    loader = unittest.TestLoader()
    result = unittest.TestSuite()
    for name in names:
        module = loader.loadTestsFromName("product.reference." + name)
        if not module.countTestCases():
            raise SystemExit(f"no tests in {name}")
        result.addTests(module)
    verdict = unittest.TextTestRunner().run(result)
    if not verdict.testsRun or verdict.skipped or not verdict.wasSuccessful():
        raise SystemExit(1)


if __name__ == "__main__":
    main(sys.argv[1:])
