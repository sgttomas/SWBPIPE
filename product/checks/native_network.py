"""Observe the macOS desktop and its workers during an isolated edit and solve."""
from collections import Counter
from contextlib import ExitStack
import csv
import ctypes
import ipaddress
import json
import os
from pathlib import Path
import re
import secrets
import shutil
import subprocess
import tempfile
import time
import xml.etree.ElementTree as ET

from tools.software_workflow.software_workflow_common import handle_stops
from . import assurance_run, changeset, native_files, native_recording, verdict, window_assets, workspace


ROOT = Path(__file__).resolve().parents[2]
WEBKIT = {"WebContent": "content", "Networking": "networking", "GPU": "gpu"}
EXPECTED = {"clean": None, "native": "app", "worker": "worker", "web": "networking"}

# Why: The control opens a bare socket before the test model is available and sends no application data.
CONNECT = '''
fn trial_connection() {
    use std::net::{IpAddr, TcpStream, ToSocketAddrs};
    use std::time::Duration;
    // Why: The host may reach the control site over IPv6 alone. Keep the resolver's order.
    let addr = ("example.com", 443).to_socket_addrs().unwrap().find(|a| match a.ip(){
        IpAddr::V4(ip) => !(ip.is_private() || ip.is_loopback() || ip.is_multicast()
            || ip.is_unspecified() || ip.is_link_local()),
        IpAddr::V6(ip) => !ip.is_loopback() && !ip.is_multicast() && !ip.is_unspecified()
            && !ip.is_unique_local() && !ip.is_unicast_link_local() && ip.to_ipv4_mapped().is_none(),
    }).unwrap();
    let socket = TcpStream::connect_timeout(&addr, Duration::from_secs(6)).unwrap();
    std::thread::sleep(Duration::from_secs(3));
    drop(socket);
}
'''


def variant(source, security, role):
    if role in ("native", "worker"):
        site = "swbpipe_app::run()" if role == "native" else "std::process::exit(swbpipe_app::run_solve_worker());"
        if source.count(site) != 1:
            raise ValueError(f"Cannot place {role} control")
        source = source.replace(site, "trial_connection();\n    " + site) + CONNECT
    elif role == "web":
        policy = "http://ipc.localhost;"
        if security.count(policy) != 1:
            raise ValueError("Cannot place WebKit control")
        security = security.replace(policy, "http://ipc.localhost https://example.com;")
    elif role != "clean":
        raise ValueError(f"Unknown build {role}")
    return source, security


def build(work, head):
    product = assurance_run.export(ROOT, head, work / "source", native_inputs=True)
    window_assets.assemble(product)
    main = product / "app/src/main.rs"
    config = product / "app/tauri.conf.json"
    original = main.read_text(), config.read_text()
    target = work / "target"
    command = ["cargo", "build", "--profile", "test", "--offline", "--locked", "--bin", "swbpipe-app",
               "-p", "swbpipe-app", "--features", "native-smoke", "--target-dir", str(target),
               *workspace.CHECKED, *workspace.ORDINARY]
    for role in EXPECTED:
        code, security = variant(*original, role)
        main.write_text(code)
        config.write_text(security)
        subprocess.run(command, cwd=product, check=True, env=verdict.isolate_cargo(dict(os.environ), command))
        (work / role).mkdir()
        for file in ("swbpipe-app", "THIRD_PARTY_NOTICES.md"):
            shutil.copy2(target / "debug" / file, work / role / file)


class Processes:
    def __init__(self, app):
        self.app = str(app)
        self.proc = ctypes.CDLL("/usr/lib/libproc.dylib")
        self.responsible = ctypes.CDLL(None).responsibility_get_pid_responsible_for_pid
        self.responsible.argtypes = [ctypes.c_int]
        self.responsible.restype = ctypes.c_int
        self.roles = {}
        self.before = self.pids()

    def pids(self):
        size = self.proc.proc_listallpids(None, 0)
        if size <= 0:
            raise ValueError("Cannot read the process census")
        array = (ctypes.c_int * (size + 256))()
        count = self.proc.proc_listallpids(array, ctypes.sizeof(array))
        if count <= 0 or count >= len(array):
            raise ValueError("Incomplete process census")
        return set(array[:count])

    def sample(self):
        path = ctypes.create_string_buffer(4096)
        for pid in self.pids() - self.before - set(self.roles.values()):
            if not self.proc.proc_pidpath(pid, path, len(path)):
                continue
            exe = os.fsdecode(path.value)
            if exe == self.app and self.responsible(pid) == pid:
                role = "app"
            elif "app" in self.roles and self.responsible(pid) == self.roles["app"]:
                if exe == self.app:
                    role = "worker"
                elif Path(exe).name.startswith("com.apple.WebKit."):
                    role = WEBKIT.get(Path(exe).name.removeprefix("com.apple.WebKit."))
                    if not role:
                        raise ValueError(f"Unclassified WebKit process {pid}")
                elif Path(exe).name == "xpcproxy":
                    continue
                elif exe.startswith("/System/Library/"):
                    role = f"service-{Path(exe).name}-{pid}"
                else:
                    raise ValueError(f"Unexpected process attributed to the app: {Path(exe).name} ({pid})")
            else:
                continue
            if role in self.roles:
                raise ValueError(f"Ambiguous {role} process")
            self.roles[role] = pid


def socket_address(endpoint):
    # Why: nettop writes an unbracketed IPv6 address and port as e.g. 2001:db8::9.443.
    if endpoint.startswith("["):
        raw, port = endpoint[1:].rsplit("]:", 1)
    else:
        raw, port = endpoint.rsplit("." if endpoint.count(":") > 1 else ":", 1)
    if not port.isdecimal() or not 0 <= int(port) <= 65535:
        raise ValueError("Invalid port in nettop")
    return str(ipaddress.ip_address(raw.split("%", 1)[0])), int(port)


def addresses(text, roles):
    participants = {pid: name for name, pid in roles.items()}
    client = None
    endpoints = set()
    if not text.startswith("time,,interface,"):
        raise ValueError("Missing nettop output")
    for row in csv.reader(text.splitlines()):
        if not row or row[0] == "time":
            continue
        if len(row) < 4:
            raise ValueError("Truncated nettop output")
        if "<->" not in row[1] and (match := re.fullmatch(r".+\.(\d+)", row[1])):
            client = int(match[1])
            if client not in participants:
                raise ValueError("Unattributed process in nettop")
            continue
        if client is None or not re.fullmatch(r"(?:tcp|udp|quic)[46] .+<->.+", row[1]):
            raise ValueError("Unrecognized network record")
        local, remote = row[1].split(" ", 1)[1].split("<->")
        if remote in ("*:*", "*.*") and row[3] == "Listen":
            continue
        host, source = socket_address(local)
        address, port = socket_address(remote)
        endpoints.add((participants[client], f"{host}:{source}", address, port))
    return endpoints


def queries(text, roles):
    names = {pid: role for role, pid in roles.items()}
    seen = set()
    if not text:
        raise ValueError("Missing resolver log")
    for line in text.splitlines():
        if line.startswith("Filtering the log data"):
            continue
        item = json.loads(line)
        message = item.get("eventMessage", "")
        if item.get("eventType") == "lossEvent":
            raise ValueError("Resolver events lost")
        if not re.search(r"(?i)(?:queryrecord|getaddrinfo) start", message):
            continue
        client = re.search(r"client pid: (\d+) ", message)
        if not client or int(client[1]) not in names:
            raise ValueError("Unattributed name lookup")
        if delegate := re.search(r"delegator pid: (\d+) ", message):
            if int(delegate[1]) != roles["app"]:
                raise ValueError("Lookup delegated by another application")
        # Why: macOS can redact the hostname. Keep the resolver's identifier, never infer a name.
        identity = re.search(r"\[R(\d+)\]", message)
        if not identity:
            raise ValueError("Missing lookup identity")
        seen.add((names[int(client[1])], identity[1]))
    return seen


def check_observation(role, roles, flows, lookups):
    if not {"app", "worker", *WEBKIT.values()} <= roles.keys() or len(set(roles.values())) != len(roles):
        raise ValueError("Missing or ambiguous application process")
    remote = set()
    for participant, local, address, port in sorted(flows):
        if ipaddress.ip_address(address).is_loopback:
            peer = next((name for name, endpoint, _, _ in flows if endpoint == f"{address}:{port}"), None)
            if not peer:
                raise ValueError(f"Unidentified local peer of {participant} on port {port}")
            print(f"Local connection {participant} ({roles[participant]}) to {peer} ({roles[peer]}) port {port}")
        else:
            remote.add(participant)
            print(f"External connection from {participant} ({roles[participant]}) to {address} port {port}")
    for name, number in sorted(lookups):
        print(f"Name lookup {number} for {name} ({roles[name]})")
    expected = EXPECTED[role]
    targets = {expected} if expected else set()
    if remote != targets or {name for name, _ in lookups} != targets:
        raise ValueError(f"{role} observed connections or lookups outside the expected set {targets}")


def start(stack, args, log):
    out = stack.enter_context(log.open("wb"))
    process = stack.enter_context(subprocess.Popen(args, cwd=log.parent, stdout=out, stderr=subprocess.STDOUT))

    def finish():
        if process.poll() is None:
            process.terminate()
            try:
                process.wait(timeout=4)
            except subprocess.TimeoutExpired:
                process.kill()

    stack.callback(finish)
    return process


def app_trace(folder, roles):
    for name in ("toc", "syscall"):
        query = ["--toc"] if name == "toc" else ["--xpath", '/trace-toc/run[@number="1"]/data/table[@schema="syscall"]']
        subprocess.run(["xcrun", "xctrace", "export", "--input", folder / "app.trace",
                        "--output", folder / (name + ".xml"), *query], timeout=90, check=True, stdout=subprocess.DEVNULL)
    process, = ET.parse(folder / "toc.xml").findall("./run/info/target/process")
    if process.get("type") != "launched" or int(process.attrib["pid"]) != roles["app"]:
        raise ValueError("Did not observe the launched desktop")
    calls = list(native_files.rows(folder / "syscall.xml", roles["app"]))
    counts = Counter(row["call"] for row in calls if not native_files.number(row, "errno"))
    if counts["posix_spawn"] != 1 or counts["fork"] or counts["vfork"] or counts["execve"]:
        raise ValueError("Unexpected process tree for the desktop solve")
    if process.get("termination-reason") != "exit(0)":
        raise ValueError("The observed desktop did not exit successfully")
    return calls, process.attrib["return-exit-status"]


def nettop(stack, folder, name, *targets):
    options = [part for pid in targets for part in ("-p", str(pid))]
    return start(stack, ["nettop", "-n", "-x", "-L", "18", *options], folder / f"{name}.csv")


def observe(folder, binary, label, role):
    helper = ROOT / "product/checks/native_network.mjs"
    folder.mkdir()
    result = subprocess.check_output(["node", helper, "prepare", binary, folder, label, role])
    launch = json.loads(result)
    app = launch["app"]
    processes = Processes(app)
    env = [part for name, value in launch["env"].items() for part in ("--env", f"{name}={value}")]
    with ExitStack() as stack:
        dns = folder / "dns.log"
        # Why: WebKit names the desktop as the delegator even when the resolver's client is a service.
        predicate = f'process == "mDNSResponder" AND eventMessage CONTAINS "{label}"'
        resolver = start(stack, ["/usr/bin/log", "stream", "--level", "debug", "--style", "ndjson",
                                 "--predicate", predicate], dns)
        monitors = {"app": nettop(stack, folder, "app", label)}
        output = stack.enter_context((folder / "record.log").open("wb"))
        args = ["--time-limit", "35s", *env, "--launch", "--", app]
        trace = stack.enter_context(native_recording.record(folder / "app.trace", args, cwd=folder,
                                                             stdout=output, stderr=subprocess.STDOUT))
        deadline = time.monotonic() + 60
        while trace.poll() is None:
            if time.monotonic() >= deadline or resolver.poll() is not None:
                raise ValueError("Incomplete desktop or name observation")
            processes.sample()
            for name, pid in processes.roles.items():
                if name != "worker" and name not in monitors:
                    monitors[name] = nettop(stack, folder, name, pid)
            time.sleep(0.02)
        if trace.returncode or not set(WEBKIT.values()) <= monitors.keys():
            raise ValueError(f"Incomplete trace for {role}: {processes.roles}")
        if any(proc.wait(timeout=23) for proc in monitors.values()):
            raise ValueError("Cannot read the socket samples")
    roles = processes.roles
    calls, status = app_trace(folder, roles)
    reply = json.loads(subprocess.check_output(["node", helper, "judge", status], input=result))
    if roles["worker"] != reply["worker"] or (role == "web" and reply.get("observation") != "opaque"):
        raise ValueError("The worker or web control did not run as requested")
    flows = set().union(*(addresses((folder / f"{name}.csv").read_text(), roles) for name in monitors))
    lookups = queries(dns.read_text(), roles)
    print(f"{role} observed {roles}, {len(calls)} desktop system calls")
    check_observation(role, roles, flows, lookups)
    return roles, flows, lookups


def trials(work, *, samples=False, capture=None):
    from . import native_packets
    labels = {role: "swb" + secrets.token_hex(5) for role in [*EXPECTED, "short"]}

    def run():
        return {role: observe(work / role / "trial", work / role / "swbpipe-app", labels[role], role)
                for role in EXPECTED}

    if samples:
        run()
        print("Sampled connections and resolver controls only. Short connections remain unverified.")
    else:
        native_packets.check(work, labels, run, capture or native_packets.start)
        print("All observed flows accounted for, including both short connection controls.")


def main():
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--samples", action="store_true", help="diagnostic run without continuous packet evidence")
    args = parser.parse_args()
    if os.geteuid() == 0:
        raise ValueError("Run the application and tests as an ordinary user")
    with handle_stops(), tempfile.TemporaryDirectory(prefix="swbpipe-network-") as temp:
        work = Path(temp).resolve()
        head = changeset.commit(ROOT, "HEAD")
        build(work, head)
        print(f"Observing desktop builds from {head}", flush=True)
        trials(work, samples=args.samples)


if __name__ == "__main__":
    main()
