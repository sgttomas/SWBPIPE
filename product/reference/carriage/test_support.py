"""P-14b stays outside product parts, even when the mechanics benchmarks run."""
import json
from pathlib import Path
import subprocess
import unittest


def check_graph(cargo, packages, support):
    product = support.parents[3]
    deps = {node["id"]: node["dependencies"] for node in cargo["resolve"]["nodes"]}
    parts, restricted = set(), set()
    for package in cargo["packages"]:
        folder = Path(package["manifest_path"]).parent
        if folder.is_relative_to(product / "crates") or folder.is_relative_to(product / "app"):
            parts.add(package["id"])
        if package["name"] == "open_pipe_stress_user_loads" or folder == support:
            restricted.add(package["id"])
    if restricted.intersection(cargo["workspace_members"]):
        raise ValueError("user-loads is an active workspace member")
    visited = set()
    while parts:
        key = parts.pop()
        if key in restricted:
            raise ValueError("user-loads in the product graph")
        visited.add(key)
        parts.update(set(deps[key]) - visited)
    for path in packages:
        manifest = json.loads(path.read_text())
        for group in ("dependencies", "devDependencies", "peerDependencies", "optionalDependencies"):
            for name, spec in manifest.get(group, {}).items():
                if name == "open_pipe_stress_user_loads" or (
                    spec.startswith(("link:", "file:")) and (path.parent / spec.split(":", 1)[1]).resolve() == support
                ):
                    raise ValueError(f"{path} depends on user-loads")


class SupportTests(unittest.TestCase):
    def test_no_product_membership_or_dependency(self):
        product = Path(__file__).resolve().parents[2]
        support = product / "reference/core/loads/user_loads"
        self.assertTrue((support / "Cargo.toml").is_file())
        cargo = json.loads(subprocess.check_output(
            ["cargo", "metadata", "--locked", "--format-version=1"], cwd=product))
        packages = [product / "app/package.json", *product.glob("window/*/package.json")]
        check_graph(cargo, packages, support)
        cargo["packages"].append({"id": "support", "name": "test", "manifest_path": str(support / "Cargo.toml")})
        cargo["resolve"]["nodes"][0]["dependencies"].append("support")
        with self.assertRaisesRegex(ValueError, "user-loads"):
            check_graph(cargo, packages, support)
