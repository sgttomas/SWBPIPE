"""Pass typed solver publications through IF-04 in an extra, isolated comparison build."""
from collections import Counter
import json
from pathlib import Path
import shutil

from product.checks import changeset
from .admission import probes
from .expected.population import require


def selected(root, base, head):
    paths = ("product/app/src/native_replay_tests.rs", "product/app/tests/support/published.rs",
             "product/app/src/session/recorded_pages.rs", "product/reference/browser/readback.py",
             "product/runner/verification/worker.py",
             "product/crates/results/Cargo.toml", "product/runner/verification/numerical.py",
             "product/runner/verification/replay.py",
             "product/runner/verification/expected/live.py", "product/runner/verification/expected/__main__.py",
             "product/crates/results/src/reader", "product/crates/results/src/lib.rs",
             "product/crates/results/kinds", "product/runner/verification/result_reader.py",
             "product/runner/verification/result_reader.rs")
    return bool(changeset.git(root, "diff", "--name-only", "--no-renames", base, head, "--", *paths))


def instrument(exported):
    """Observe the final publication, after any republication due to a source refusal."""
    crate = exported / probes.CRATE
    source = crate / "src/lib.rs"
    marker = "fn run_linear_static_preview_captured("
    data = source.read_text(encoding="utf8")
    first = data.index(marker)
    end = data.index(") -> MechanicsEnvelope {", first) + len(") -> MechanicsEnvelope {")
    wrapper = data[first:end] + """
    result_reader::read(produce_for_reader(request, solver_mode, capture, source_budget))
}

mod result_reader;
const READER_INPUTS: &str = """ + json.dumps(str(crate.resolve()), ensure_ascii=False) + """;
fn produce_for_reader("""
    addition = source.with_name("result_reader.rs")
    trace = crate / "observed-reads"
    require(not addition.exists() and not trace.exists(), "reader observation requires a fresh export")
    source.write_text(probes.replace_once(data, marker, wrapper), encoding="utf8")
    shutil.copyfile(Path(__file__).with_suffix(".rs"), addition)
    return trace


def readings(trace, minimum):
    total = Counter()
    for line in trace.read_text(encoding="ascii").splitlines():
        rows, arrays, indexed = map(int, line.split())
        require(0 <= arrays <= indexed <= rows and bool(arrays) == bool(indexed), "bad reader observation")
        total.update(solves=1, rows=rows, arrays=arrays, indexed=indexed)
    require(total["solves"] >= minimum and total["indexed"] > 0, "missing solver observations")
    return dict(total)
