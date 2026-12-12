"""Add the missing request writer to an isolated a47e75ffc9 source tree."""
import re
from pathlib import Path

HERE = Path(__file__).parent


def derive(match):
    header, name, body = match.groups()
    if "Serialize" in header or name == "ShearModelSetting":
        return match[0]
    header = "#[derive(serde::Serialize)]\n" + header
    # Null and absent have different meanings on these wires.
    body = re.sub(r"(?m)^(    pub \w+: Option<)", r'    #[serde(skip_serializing_if = "Option::is_none")]\n\1', body)
    body = re.sub(r"(?m)^(    pub \w+: Authored<)", r'    #[serde(skip_serializing_if = "crate::absent")]\n\1', body)
    body = re.sub(r"(?m)^(    pub \w+: serde::de::IgnoredAny)", r'    #[serde(skip_serializing)]\n\1', body)
    body = re.sub(r"(?m)^(    pub \w+: f64,)", r'    #[serde(serialize_with = "crate::number::serialize")]\n\1', body)
    if name == "PreviewModel":
        body = body.replace("#[doc(hidden)]", "#[serde(skip_serializing)]")
        for field in ("material_expansion_laws", "request_material_expansion_laws"):
            body = re.sub(rf"(?m)^(    pub.*? {field}:)", r"    #[serde(skip_serializing)]\n\1", body)
    return header + name + body


def install(checkout: Path):
    if (checkout / ".git").exists() or HERE.resolve().is_relative_to(checkout.resolve()):
        raise ValueError("instrument only the temporary export")
    src = checkout / "core/product_physics/src"
    for file, stop in [
        ("lib.rs", "pub enum PreviewSolverMode"),
        ("model_settings.rs", "pub struct ModelSettingError"),
        ("pressure_runtime.rs", "#[derive(Debug)]"),
        ("operating_conditions.rs", "#[derive(Clone, Copy)]"),
        ("case_state/input.rs", None),
        ("spectra.rs", None),
    ]:
        path = src / file
        data = path.read_text()
        end = data.index(stop) if stop else len(data)
        target = data[:end]
        pattern = r"(#\[derive\(Debug, Clone[^\n]*\)\]\n(?:#\[serde[^\n]+\]\n)*pub (?:struct|enum) )(\w+)( \{.*?\n\})"
        path.write_text(re.sub(pattern, derive, target, flags=re.S) + data[end:])
    (src / "number.rs").write_bytes((HERE / "number.rs").read_bytes())
    lib = src / "lib.rs"
    code = lib.read_text()
    entry = code.index("fn run_linear_static_preview_captured_once(")
    body = code.index("{", entry) + 1
    code = code[:body] + "\n    log_typed(&request, solver_mode);\n" + code[body:]
    lib.write_text(code + "\n" + (HERE / "writer.rs").read_text())
    binary = checkout / "core/runner/headless/src/bin/serialize-requests.rs"
    binary.write_text((HERE / "serialize-requests.rs").read_text())
    for file, types in [
        ("document_members.rs", ["DifferenceBasisSetting", "SubtrahendSupportStateSetting"]),
        ("model_settings.rs", ["ShearModelSetting"]),
    ]:
        path = src / file
        code = path.read_text()
        for name in types:
            code = code.replace(f"pub enum {name} {{", f'#[derive(serde::Serialize)]\n#[serde(rename_all = "snake_case")]\npub enum {name} {{')
        path.write_text(code)
