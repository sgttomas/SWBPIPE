"""Only the assistant host may use the operating system's keychain or sandbox."""
from pathlib import Path, PurePosixPath
import re
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[2]
HOST = "product/crates/assistant-host/"
SOURCE = {".rs", ".c", ".h", ".m", ".swift", ".py", ".js", ".jsx", ".mjs", ".cjs", ".ts", ".tsx", ".sh", ".toml", ".json"}
INTERFACE = re.compile(
    r"\bSec(?:Item(?:Add|CopyMatching|Delete|Update)|Keychain\w*)\b|\bsecurity[-_]framework(?:[-_]sys)?\b|\bkeyring\b"
    r"|/usr/bin/security\b|\bsandbox[-_]exec\b|\bsandbox_(?:init\w*|apply\w*|check\w*|compile\w*|extension\w*)\b")


def uses(files):
    """Each use outside the host, from pairs of a path and its text."""
    return [f"{path}: {hit[0]}" for path, text in files
            if not path.startswith(HOST) and path != "product/checks/host_boundary.py"
            and PurePosixPath(path).suffix in SOURCE and (hit := INTERFACE.search(text))]


def tracked(root):
    listing = subprocess.check_output(["git", "-C", str(root), "ls-files", "-z", "--", "product"], text=True)
    for path in listing.split("\0"):
        if path and PurePosixPath(path).suffix in SOURCE:
            yield path, (root / path).read_text(encoding="utf-8", errors="replace")


class HostBoundary(unittest.TestCase):
    def test_no_other_part_uses_the_keychain_or_the_sandbox(self):
        files = list(tracked(ROOT))
        self.assertTrue(any(path.startswith(HOST) and INTERFACE.search(text) for path, text in files))
        self.assertGreater(len({PurePosixPath(path).parts[:3] for path, _ in files}), 20)
        self.assertEqual(uses(files), [])

    def test_a_use_in_another_part_is_named(self):
        for path, text in {
            "product/app/src/key.rs": "unsafe { SecItemCopyMatching(query, &mut out) }",
            "product/crates/assistant-tools/src/key.rs": "use security_framework::passwords;",
            "product/crates/project-store/Cargo.toml": 'security-framework = "3"',
            "product/crates/operations/Cargo.toml": 'keyring = "3"',
            "product/runner/src/main.rs": 'Command::new("/usr/bin/sandbox-exec")',
            "product/window/shell/src/key.ts": 'spawn("/usr/bin/security", ["find-generic-password"])',
            "product/crates/solve-process/src/limit.rs": "sandbox_init(profile, 0, &mut error)",
        }.items():
            with self.subTest(path=path):
                found = uses([(path, text)])
                self.assertEqual(len(found), 1)
                self.assertTrue(found[0].startswith(path))
        self.assertEqual(uses([(HOST + "src/key.rs", "SecItemAdd(query)")]), [])
        self.assertEqual(uses([("product/app/src/key.rs", "a sandbox for the harness, and a keychain item")]), [])
