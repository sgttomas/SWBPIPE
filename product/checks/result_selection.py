"""Select the extra result-reader comparison from the committed change."""
from . import changeset


def selected(root, base, head):
    # Why: The check knows the locations of both comparisons. The runner never needs the archived capture.
    paths = (
        "product/checks/result_selection.py",
        "product/app/src/native_replay_tests.rs",
        "product/app/src/native_replay_tests/project.rs",
        "product/app/src/session/project.rs",
        "product/crates/project-store/src",
        "product/crates/project-store/Cargo.toml",
        "product/app/src/session/recorded_pages.rs",
        "product/app/tests/support/published.rs",
        "product/reference/browser/readback.py",
        "product/crates/results/Cargo.toml",
        "product/crates/results/kinds",
        "product/crates/results/src/lib.rs",
        "product/crates/results/src/reader",
        "product/runner/verification/expected/__main__.py",
        "product/runner/verification/expected/live.py",
        "product/runner/verification/numerical.py",
        "product/runner/verification/product_source.py",
        "product/runner/verification/replay.py",
        "product/runner/verification/result_reader.py",
        "product/runner/verification/result_reader.rs",
        "product/runner/verification/worker.py",
    )
    return bool(changeset.git(root, "diff", "--name-only", "--no-renames", base, head, "--", *paths))
