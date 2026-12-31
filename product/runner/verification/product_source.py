"""Check that a reply read as the product's names the producer its input calls for."""
import json
import re

from functools import lru_cache
from hashlib import sha256
from pathlib import Path
from .expected.population import require

EARLIER = "openpipestress.result_semantics/0.3.0/preview-physics-2"
EXACT = {"openpipestress.result_semantics/0.3.0/" + name for name in ("pressure-3", "pressure-source-1")}
PRODUCER = re.compile(rb'"producer":\{"component_name":"[^"]*","component_version":"[^"]*",'
                      rb'"semantic_contract_id":"([^"]*)"\}')


ENTRIES = ("value", "typed", "openpipestress-runner", "weight", "units", "documents")


def exact(envelope, label):
    require(envelope["status"]["mechanics"] == "MECHANICS_SOLVED" and envelope["results"]
            and envelope["producer"]["semantic_contract_id"] in EXACT, label + " missing exact solve")


@lru_cache(maxsize=128)
def _digest(path, *version):
    value = sha256()
    with path.open("rb") as source:
        while block := source.read(1 << 20):
            value.update(block)
    return value.hexdigest()


def binary_digest(path):
    info = path.stat()
    return _digest(path, info.st_dev, info.st_ino, info.st_size, info.st_mtime_ns, info.st_ctime_ns)


def build_files(profile):
    profile = Path(profile).resolve()
    files = [profile / name for name in ENTRIES]
    files.extend(sorted((profile / "deps").glob("lib*.rlib")))
    require(all(p.is_file() and p.resolve() == p for p in files), "missing or redirected solver artifact")
    return {p.relative_to(profile).as_posix(): binary_digest(p) for p in files}


def bind(root, target, *, measurement=False):
    profile = target.resolve() / "release"
    with (target / "solver-build.json").open("x") as f:
        json.dump(dict(root=str(root.resolve()), files=build_files(profile), measurement=measurement), f)


def verify(root, profile, *, measurement=False):
    profile = Path(profile).resolve()
    record = json.loads((profile.parent / "solver-build.json").read_bytes())
    require(record["root"] == str(Path(root).resolve()) and profile.name == "release"
            and record["measurement"] is measurement
            and all((profile / name).resolve().parent == profile for name in ENTRIES)
            and record["files"] == build_files(profile), "solver programs differ from their build")
    return tuple((profile / name, record["files"][name]) for name in record["files"])


def identities(model):
    """The producer an ordinary build names. It follows the input, never the reply."""
    contract = model.get("pressure_contract")
    current = contract is None or (contract.get("version"), contract.get("mode")) == ("3.0.0", "exact_pressure_v3")
    return EXACT if model.get("schema_version") == "0.9.0" and current else {EARLIER}


def check_producer(model, found, label):
    # Why: Historical replay often gives the same values, and most of the same refusals and places.
    require(found in identities(model), f"{label} is not the product's reply, but from {found}")


def product_refusal(model, envelope, label):
    producer = envelope.get("producer")
    require(isinstance(producer, dict), f"{label} names no producer")
    check_producer(model, producer.get("semantic_contract_id"), label)


def check_reply(entry, data, reply):
    """Read the producer without parsing the results. Only an error before the solve may lack one."""
    found = PRODUCER.findall(reply)
    if not found:
        error = json.loads(reply)
        require(entry == "value" and isinstance(error, list) and len(error) == 2 and error[0] == error[1]
                and isinstance(error[0], dict) and error[0].keys() == {"Err"}
                and isinstance(error[0]["Err"], str) and error[0]["Err"], f"{entry} reply names no producer")
        return
    require(len(found) == 1, f"{entry} reply names {len(found)} producers")
    check_producer(json.loads(data)["model"], found[0].decode(), entry + " reply")


def probe_path(path):
    # Why: On macOS the temporary directory can have an alias even when the executable is a regular file.
    return path.parent.resolve(strict=True) / path.name


class ProductBuild:
    """Bind a comparison to the ordinary build unless measuring switches explicitly."""

    def __init__(self, build, *, measurement=False):
        self.build = build.build if isinstance(build, ProductBuild) else build
        # Why: The reply cannot show its source on inputs where both builds name the same producer.
        profile = getattr(self.build, "bin", None) or self.build.profile
        self.measurement = measurement
        self.built = dict(verify(self.build.root, profile, measurement=measurement))
        self.profile = profile.resolve()
        self.probes = {}

    def check(self, entry):
        name = str(entry)
        if name in ENTRIES:
            path = self.profile / name
            digest = self.built.get(path)
        else:
            path = probe_path(Path(entry))
            digest = self.probes.get(path)
        require(digest is not None, f"unbound solver program {entry}")
        require(path.is_file() and path.resolve() == path and binary_digest(path) == digest,
                f"changed solver program {path}")
        return name if name in ENTRIES else path

    def probe(self, source, crates, target, *args, **kwargs):
        # Why: A new library can change which file the compiler picks even when the old files are intact.
        require(dict(verify(self.build.root, self.profile, measurement=self.measurement)) == self.built,
                "changed solver libraries")
        target = probe_path(target)
        require(not target.is_symlink(), "wrong probe output")
        output = self.build.probe(source, crates, target, *args, **kwargs)
        require(output == target and output.is_file() and output.resolve() == output, "wrong probe output")
        self.probes[output] = binary_digest(output)
        return output

    def suite(self, *args, **kwargs):
        self.check("openpipestress-runner")
        return self.build.suite(*args, **kwargs)

    def command(self, verb, body, *options):
        self.check("openpipestress-runner")
        code, reply = self.build.command(verb, body, *options)
        if verb == "solve":
            envelope = reply["mechanics_envelope"]
            if envelope is None:
                validation = reply.get("request_validation") or {}
                diagnostics = reply["diagnostics"] + validation.get("diagnostics", [])
                require(code in (1, 2) and reply["runner_result"] is None
                        and any(d["severity"] == "blocking" for d in diagnostics), "runner solve has no envelope")
            else:
                request = json.loads(body) if isinstance(body, bytes) else body
                product_refusal(request["solve"]["preview_model"]["model"], envelope, "runner reply")
        return code, reply

    def generate(self, *args, **kwargs):
        self.check("weight")
        return self.build.generate(*args, **kwargs)

    def __getattr__(self, name):
        if name == "build":
            raise AttributeError(name)
        return getattr(self.build, name)

    def invoke(self, command, *args, data=None, **options):
        command = self.check(command)
        reply = self.build.invoke(command, *args, data=data, **options)
        if command in ("value", "typed"):
            check_reply(command, data, reply)
        return reply

    def call(self, entry, data, *args):
        entry = self.check(entry)
        reply = self.build.call(entry, data, *args)
        if entry in ("value", "typed"):
            check_reply(entry, data, reply)
        return reply

    def runner_solve(self, request, mode, metadata):
        self.check("openpipestress-runner")
        envelope = self.build.runner_solve(request, mode, metadata)
        product_refusal(request["model"], envelope, "runner reply")
        return envelope
