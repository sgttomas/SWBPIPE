"""Only the assistant host may use the operating system's keychain or sandbox."""
from pathlib import Path, PurePosixPath
import re
import subprocess
import tempfile
import tomllib
import unittest

from product.checks import hygiene

ROOT = Path(__file__).resolve().parents[2]
HOST = "product/crates/assistant-host/"
HOST_PACKAGE = "swbpipe-assistant-host"
OWN = "product/checks/host_boundary.py"
LIBRARY = re.compile(
    r"\bsecurity[-_]framework|\bobjc2[-_]security\b|keyring|\bkeytar\b|\bkeychain[-_]services\b"
    r"|\bKeychainAccess\b|\bseatbelt\b", re.I)
KEYCHAIN = re.compile(
    r"\b(?:Sec(?:Item|Key|Access|ACL|Identity|TrustedApplication)\w*|kSec[A-Z]\w*)|\bSecurity/Security\.h\b"
    r"|(?i:/usr/bin/security\b|\b(?:find|add|delete|set)-(?:generic|internet)-password"
    r"|\b(?:create|default|delete|dump|list|lock|login|set|show|unlock)-keychain)")
SANDBOX = re.compile(r"(?<![A-Za-z0-9])sandbox_[a-z]\w*|(?i:\bsandbox-exec\b)|\blibsandbox\b|\bsandbox\.h\b")
# Why: These tests run themselves under the system's sandbox to observe what a part reads, writes or connects to.
OBSERVERS = ("product/crates/project-store/tests/project.rs",)
OBSERVES = b'Command::new("/usr/bin/sandbox-exec")'
TEST = re.compile(r"product/(?:app|crates/[\w-]+)/tests/(?:[\w-]+/)*[\w-]+\.rs")
# Why: The tree holds over 200 MB of text, so a file is searched only if it holds the fixed part of some pattern.
MARKS = ("secitem", "seckey", "secaccess", "secacl", "secidentity", "sectrustedapplication", "ksec", "bin/security",
         "security/security.h", "-password", "-keychain", "security-framework", "security_framework", "objc2-security",
         "objc2_security", "keyring", "keytar", "keychain-services", "keychain_services", "keychainaccess", "seatbelt",
         "sandbox_", "sandbox-exec", "libsandbox", "sandbox.h")


def starts(text):
    """Where a Rust file builds the sandbox command and launches it in the same expression, as byte ranges."""
    found = []
    for node in hygiene._walk(hygiene.parse_source("test.rs", text.encode()).root_node):
        if node.type != "call_expression" or node.text != OBSERVES:
            continue
        call = node
        while call.parent.type == "field_expression" and call.parent.parent.type == "call_expression":
            if call.parent.child_by_field_name("field").text in (b"output", b"status", b"spawn"):
                found.append((node.start_byte, node.end_byte))
                break
            call = call.parent.parent
    return sorted(found)


def without_starts(text):
    data = text.encode()
    for start, stop in reversed(starts(text)):
        data = data[:start] + data[stop:]
    return data.decode()


def uses(files, observers=OBSERVERS):
    """Each use outside the host, from pairs of a path and its text, whatever language the file is in."""
    found = []
    for path, text in files:
        name = PurePosixPath(path)
        if path.startswith(HOST) or path == OWN or name.suffix == ".md":
            continue
        if path in observers and TEST.fullmatch(path):
            text = without_starts(text)
        lowered = text.lower()
        if not any(mark in lowered for mark in MARKS):
            continue
        if name.name == "Cargo.lock":
            # Why: A lock file lists the host's own library, so what counts is which package asks for one.
            for package in tomllib.loads(text).get("package", []):
                asks = [item for item in package.get("dependencies", []) if LIBRARY.search(item)]
                if asks and package["name"] != HOST_PACKAGE and not LIBRARY.search(package["name"]):
                    found.append(f"{path}: {package['name']} asks for {asks[0]}")
        elif hit := KEYCHAIN.search(text) or LIBRARY.search(text) or SANDBOX.search(text):
            found.append(f"{path}: {hit[0]}")
    return found


def unfounded(files, observers=OBSERVERS):
    """Each allowance for a file that is not a part's test or does not start the command."""
    texts = dict(files)
    return [path for path in observers if not TEST.fullmatch(path) or not starts(texts.get(path, ""))]


def tracked(root):
    listing = subprocess.check_output(["git", "-C", str(root), "ls-files", "-z", "--", "product"], text=True)
    for path in listing.split("\0"):
        if path:
            yield path, (root / path).read_text(encoding="utf-8", errors="replace")


class HostBoundary(unittest.TestCase):
    def test_no_other_part_uses_the_keychain_or_the_sandbox(self):
        files = list(tracked(ROOT))
        host = [text for path, text in files if path.startswith(HOST)]
        for interface in (KEYCHAIN, SANDBOX):
            self.assertTrue(any(interface.search(text) for text in host))
        self.assertGreater(len({PurePosixPath(path).parts[:3] for path, _ in files}), 20)
        self.assertIn("product/Cargo.lock", dict(files))
        self.assertEqual(uses(files), [])
        self.assertEqual(unfounded(files), [])

    def test_a_use_in_another_part_is_named(self):
        lock = '[[package]]\nname = "{}"\nversion = "1.0.0"\ndependencies = ["libc", "security-framework"]\n'
        for path, text in {
            "product/app/src/key.rs": "unsafe { SecItemCopyMatching(query, &mut out) }",
            "product/app/src/query.rs": "let class = kSecClassGenericPassword;",
            "product/crates/assistant-tools/src/key.rs": "use security_framework::passwords;",
            "product/crates/project-store/Cargo.toml": 'security-framework = "3"',
            "product/crates/operations/Cargo.toml": 'keyring = "3"',
            "product/runner/src/main.rs": 'Command::new("/usr/bin/sandbox-exec")',
            "product/window/shell/src/key.ts": 'spawn("/usr/bin/security", ["find-generic-password"])',
            "product/window/shell/package.json": '{"dependencies": {"keytar": "7.9.0"}}',
            "product/window/shell/src/key.mts": 'import keytar from "keytar"',
            "product/crates/solve-process/src/limit.rs": "sandbox_init(profile, 0, &mut error)",
            "product/crates/solve-process/src/release.rs": "sandbox_free_error(error)",
            "product/crates/solve-process/src/limit.cpp": "sandbox_check(getpid(), nullptr, 0);",
            "product/crates/solve-process/src/key.mm": "SecItemAdd((__bridge CFDictionaryRef)query, nil);",
            "product/crates/solve-process/src/limit": "#include <sandbox.h>",
            "product/tools/key.py": "import keyring",
            "product/tools/cli.rs": 'Command::new("security").args(["find-internet-password", "-s", name])',
            "product/tools/dump.rs": 'Command::new("security").arg("dump-keychain")',
            "product/tools/objc/Cargo.toml": 'objc2-security = "0.3"',
            "product/tools/link.h": "#import <Security/Security.h>",
            "product/tools/profile/Cargo.toml": 'seatbelt = "0.1"',
            "product/tools/case.rs": 'Command::new("/usr/bin/SANDBOX-EXEC")',
            "product/tools/key.sh": "security add-generic-password -a user",
            "product/tools/key.swift": "let store = KeychainAccess.Keychain()",
            "product/tools/access.m": "SecAccessCreate(name, NULL, &access);",
            "product/tools/list.m": "SecACLCreateWithSimpleContents(access, apps, name, prompt, &acl);",
            "product/tools/identity.m": "SecIdentityCopyPreferred(name, NULL, NULL);",
            "product/tools/trusted.m": "SecTrustedApplicationCreateFromPath(NULL, &application);",
            "product/tools/chain.c": "SecKeychainFindGenericPassword(NULL, 0, NULL, 0, NULL, 0, NULL, NULL);",
            "product/tools/Cargo.toml": 'keychain-services = "0.1"',
            "product/tools/src/key.rs": "use keychain_services::Keychain;",
            "product/Cargo.lock": lock.format("another-part"),
        }.items():
            with self.subTest(path=path):
                found = uses([(path, text)])
                self.assertEqual(len(found), 1)
                self.assertTrue(found[0].startswith(path))
        self.assertEqual(uses([(HOST + "src/key.rs", "SecItemAdd(query)")]), [])
        self.assertEqual(uses([("product/Cargo.lock", lock.format(HOST_PACKAGE))]), [])
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            planted = {"product/app/src/key.mm": "SecItemDelete(query);", "product/tools/limit": "sandbox-exec -f x"}
            for path, text in planted.items():
                (root / path).parent.mkdir(parents=True, exist_ok=True)
                (root / path).write_text(text)
            for command in (["init", "-q"], ["add", "-A"]):
                subprocess.run(["git", "-C", folder, *command], check=True)
            self.assertEqual(uses(tracked(root)),
                             ["product/app/src/key.mm: SecItemDelete", "product/tools/limit: sandbox-exec"])
        self.assertEqual(uses([("product/app/src/key.rs", "a sandbox for the harness, and a keychain item")]), [])

    def test_a_named_test_may_start_the_sandbox_command_and_nothing_else(self):
        named = "product/crates/part/tests/observer.rs"
        build = 'Command::new("/usr/bin/sandbox-exec")'
        start = "fn a() { " + build + '.args(["-p", &profile]).arg(test()).output().unwrap(); }\n'
        for launch in ("output", "status", "spawn"):
            self.assertEqual(uses([(named, start.replace("output", launch) * 2)], [named]), [])
        for other in ("fn b() { SecItemAdd(query); }", "use security_framework::passwords;",
                      "fn b() { sandbox_init(profile, 0, &mut error); }", "// #include <sandbox.h>",
                      'const B: &str = "libsandbox.dylib";', 'const B: &str = "/usr/bin/security";',
                      "fn b() { seatbelt::apply(); }", 'const B: &str = "sandbox-exec -f x y";',
                      'fn b() { Command::new("/usr/bin/SANDBOX-EXEC").output(); }', "// " + build + ".output();",
                      "fn b() { let _ = " + build + "; }", "fn b() { run(" + build + '.arg("-p")); }'):
            for text in (start + other, other + "\n" + start):
                with self.subTest(text=text):
                    found = uses([(named, text)], [named])
                    self.assertEqual(len(found), 1)
                    self.assertIn(found[0].removeprefix(named + ": "), other)
        for path in ("product/crates/part/src/observer.rs", "product/crates/part/tests/another.rs",
                     "product/crates/other/tests/observer.rs", "product/app/src/observer.rs"):
            with self.subTest(path=path):
                self.assertEqual(uses([(path, start)], [named]), [path + ": sandbox-exec"])

    def test_an_allowance_must_name_a_test_that_still_starts_the_command(self):
        named = "product/crates/part/tests/observer.rs"
        build = 'Command::new("/usr/bin/sandbox-exec")'
        start = "fn a() { " + build + ".output(); }"
        self.assertEqual(unfounded([(named, start)], [named]), [])
        self.assertEqual(unfounded([("product/app/tests/other.rs", start)], [named]), [named])
        for text in ("", "// This once ran under sandbox-exec.", "// " + start, "/*\n" + start + "\n*/",
                     f'const A: &str = r#"{start}"#;', "fn a() { let _ = " + build + '.arg("-p"); }',
                     "fn a() { run(" + build + "); other().output(); }"):
            with self.subTest(text=text):
                self.assertEqual(unfounded([(named, text)], [named]), [named])
        for path in ("product/crates/part/src/observer.rs", "product/crates/part/src/tests/observer.rs",
                     "product/checks/tests/observer.rs", "product/runner/tests/observer.rs", "tools/tests/observer.rs",
                     "tools/" + named, named + ".txt", "product/crates/part/tests/observer.py",
                     "product/crates/part/tests/../src/observer.rs"):
            with self.subTest(path=path):
                self.assertEqual(unfounded([(path, start)], [path]), [path])
                self.assertEqual(uses([(path, start)], [path]), [path + ": sandbox-exec"])
        for path in ("product/app/tests/observer.rs", "product/crates/a-part/tests/support/observer.rs"):
            with self.subTest(path=path):
                self.assertEqual(unfounded([(path, start)], [path]), [])
