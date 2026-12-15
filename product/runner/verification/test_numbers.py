"""Exercise changes to stored numbers independently of equality of the old receipts."""
from hashlib import sha256
from unittest import TestCase
from unittest.mock import Mock, patch
from product.reference.archive import encode
from . import extraction, numbers, replay


def readings(text, receipt=None, transport=None):
    received = receipt or {"Ok": text}
    return encode([received, None]), encode([received, [text, sha256(text.encode()).hexdigest(), transport or text]])


class NumberTests(TestCase):
    def test_first_change_needs_the_full_comparison(self):
        with patch.object(numbers.changeset, "git", side_effect=[b"new", b"", b"new", b"old", b""]):
            self.assertTrue(numbers.introduced(None, "old", "new"))
            self.assertFalse(numbers.introduced(None, "old", "new"))
            with self.assertRaisesRegex(ValueError, "missing model encoding"):
                numbers.introduced(None, "old", "new")

    def test_hash_and_bytes_must_both_match(self):
        old, same = readings("[1,2]")
        self.assertEqual(numbers.checked("test", [1, 2], old, same), (b"[1,2]", True))
        for previous, after in ((old, readings("[1,3]")[1]),
                                (old, readings("[1,3]", {"Ok": "[1,2]"})[1]),
                                (old, same.replace(sha256(b"[1,2]").hexdigest().encode(), b"changed"))):
            with self.assertRaises(ValueError):
                numbers.checked("test", [1, 2], previous, after)

    def test_the_specific_negative_zero_survives(self):
        original = {"Err": "BINARY64-JSON-NEGATIVE-ZERO"}
        request = [-0., 0., -0.]
        old, candidate = readings("[-0.0,0,-0.0]", original)
        self.assertEqual(numbers.checked("test", request, old, candidate), (b"[-0.0,0,-0.0]", False))
        for changed in ("[-0.0,0,0]", "[0,-0.0,-0.0]", "[-0.0,-0.0]"):
            with self.assertRaisesRegex(ValueError, "changed signed"):
                numbers.checked("test", request, old, readings(changed, original)[1])
        with self.assertRaisesRegex(ValueError, "unexpected original"):
            numbers.checked("test", request, *readings("[1]", {"Err": "new refusal"}))

    def test_storage_and_replay_only_differ_in_the_representation_of_a_number(self):
        raw = '{"factor":9007199254740992}'
        restored = '{"factor":9007199254740992.0}'
        self.assertEqual(numbers.checked("factor", {}, *readings(raw, transport=restored)), (restored.encode(), True))
        with self.assertRaisesRegex(ValueError, "changed transported request"):
            numbers.checked("factor", {}, *readings(raw, transport='{"factor":9007199254740994.0}'))

    def test_the_runner_reads_the_stored_number_token(self):
        solver = Mock()
        solver.command.return_value = 0, {"mechanics_envelope": {"answer": 7}}
        stored = b'{"factor":1000000000000000100}'
        with patch.object(replay, "extract", return_value=[]):
            replay.check_bound(solver, "id", {}, {}, {}, stored=stored)
        self.assertEqual(solver.command.call_args.args,
                         ("solve", b'{"request":{},"solve":{"preview_model":' + stored + b'}}'))
        old, new = Mock(), Mock()
        old.call.return_value = b'[[],{"Err":"x"}]'
        new.call.side_effect = [old.call.return_value, b'[[],{"Err":"y"}]']
        req = {"model": {"pressure_contract": {}}}
        pair = {"id": "example", "request": req}, req
        with self.assertRaisesRegex(ValueError, "canonical encoding"):
            extraction.check(pair, (old, new), {}, {}, stored)
        self.assertEqual(new.call.call_args.args, ("value", stored))
