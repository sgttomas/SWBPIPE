"""DEL-02-01 raw observations and independent frozen-source checks (VER-021)."""

from pathlib import Path

from .reconcile import inventory
from .sources import frozen


def install(checkout: Path) -> None:
    """Instrument the isolated a47e75ffc9 copy after installing capture_request."""
    checkout = checkout.resolve()
    if (checkout / ".git").exists() or Path(__file__).resolve().is_relative_to(checkout):
        raise ValueError("raw instrumentation requires an isolated temporary export")
    lib = checkout / "core/product_physics/src/lib.rs"
    text = lib.read_text()
    start = text.index("pub fn run_linear_static_preview_with_mode(")
    end = text.index("fn run_linear_static_preview_observed_inner(", start)
    section = text[start:end]
    # Preserve the original internal call graph. Only the outside callers see
    # the shims. Observe the actual input again inside each original entry.
    for function, stage, value in [
        ("run_linear_static_preview_with_mode", "typed", "capture_request(&request)"),
        ("run_linear_static_preview_value_with_mode", "value", "actual_request"),
        ("run_linear_static_preview_captured", "captured", "capture_request(&request)"),
        ("run_linear_static_preview_captured_once", "once", "capture_request(&request)"),
        ("republication", "republication", "capture_request(&request)"),
    ]:
        signature = f"fn {function}("
        pos = section.index("{", section.index(signature)) + 1
        section = section[:pos] + f' caller::raw("{stage}", solver_mode, &{value});' + section[pos:]
        if stage in ("captured", "once"):
            section = section.replace(signature, "pub(super) " + signature, 1)
    text = (
        text[:start]
        + "mod caller; pub use caller::*; mod original { use super::*; "
        + section
        + "} "
        + text[end:]
    )
    text = text.replace("pub fn run_linear_static_preview(", "#[track_caller] pub fn run_linear_static_preview(", 1)
    with lib.with_name("caller.rs").open("x") as out:
        out.write(Path(__file__).with_name("caller.rs").read_text())
    lib.write_text(text)
