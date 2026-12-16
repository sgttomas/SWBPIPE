"""Check process-labelled IP headers independently of the desktop's socket samples."""
import ipaddress
import re
import signal
import subprocess
import time


CONTROL = r'''
fn main() {
    use std::net::{TcpListener,TcpStream};
    let server = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = server.local_addr().unwrap().port();
    let client = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let (peer, addr) = server.accept().unwrap();
    let identity = (std::process::id(), addr.port(), port);
    drop((peer, client, server));
    println!("{} {} {}", identity.0, identity.1, identity.2);
}
'''


def command(labels):
    if len(labels) != 5 or len(set(labels)) != 5 or not all(re.fullmatch(r"swb[0-9a-f]{10}", s) for s in labels):
        raise ValueError("Expected five different test process names")
    scope = " or ".join(f"proc = '{s}' or eproc = '{s}'" for s in labels)
    # Why: Restrict the observer to these binaries and delegated traffic, with no packet file.
    return ["/usr/sbin/tcpdump", "-i", "pktap,all", "-B", "4096", "-s", "256",
            "-p", "-nn", "-q", "-K", "-l", "-tt", "-k", "DNP",
            "-Q", scope, "ip or ip6"]


def endpoint(text):
    try:
        ip, port = text.rsplit(".", 1)
        address = ipaddress.ip_address(ip.split("%", 1)[0])
        if port.isdecimal() and 0 <= int(port) <= 65535:
            return str(address), int(port)
    except ValueError:
        pass
    raise ValueError("Unreadable packet endpoint")


def packets(lines, labels):
    for row in lines:
        if not row.strip():
            continue
        matches = [(role, label) for role, label in labels.items() if label in row]
        route = re.search(r"(\S+) > (\S+):\s", row)
        if len(matches) != 1 or not route:
            raise ValueError("Unclassified packet metadata")
        role, label = matches[0]
        pid = re.search(rf"\b{label}[:.](\d+)\b", row)
        sender = re.search(r"\bproc ([^, ]+):(\d+)\b", row)
        if not pid or not sender:
            raise ValueError(f"No process for {label}")
        yield role, int(pid[1]), endpoint(route[1]), endpoint(route[2]), sender[1], int(sender[2])


def socket_endpoints(flow):
    name, local, ip, port = flow
    host, source = local.rsplit(":", 1)
    host = str(ipaddress.ip_address(host.strip("[]").split("%", 1)[0]))
    return name, frozenset(((host, int(source)), (ip, port)))


def validate(records, diagnostic, controls, observations):
    if re.findall(r"(?m)^(\d+) packets dropped by kernel\s*$", diagnostic) != ["0"]:
        raise ValueError("Missing or lossy packet observation")
    observed = {role: {socket_endpoints(flow) for flow in data[1]} for role, data in observations.items()}
    seen = set()
    probes = set(controls)
    count = 0
    for role, pid, source, target, sender, actual in records:
        count += 1
        if role == "short":
            if actual != pid or source[0] != "127.0.0.1" or target[0] != "127.0.0.1":
                raise ValueError("Unexpected control address")
            pair = (pid, source[1], target[1])
            if pair not in controls and (pid, target[1], source[1]) not in controls:
                raise ValueError("Unknown loopback control")
            probes.discard(pair)
            continue
        roles, _, lookups = observations[role]
        if pid not in roles.values():
            raise ValueError(f"Unexpected process {pid} in {role}")
        if sender == "mDNSResponder":
            clients = {roles[name] for name, _ in lookups}
            if any(name == "networking" for name, _ in lookups):
                clients.add(roles["app"])
            if pid not in clients or 53 not in (source[1], target[1]):
                raise ValueError(f"Unaccounted resolver traffic in {role}")
            print(f"Resolver {actual} on behalf of {pid} in {role}")
            continue
        for name, pair in observed[role]:
            if pid != roles[name] and not (name == "networking" and pid == roles["app"]):
                continue
            if actual == roles[name] and pair == {source, target}:
                seen.add((role, name, pair))
                break
        else:
            raise ValueError(f"Unmatched packet endpoints in {role} for process {pid}")
    if re.findall(r"(?m)^(\d+) packets captured\s*$", diagnostic) != [str(count)]:
        raise ValueError("Packet count disagrees with the header records")
    if len(set(controls)) != 2 or probes:
        raise ValueError("A short loopback connection escaped the packet observation")
    if any(not observed.get(role) for role in ("native", "worker", "web")):
        raise ValueError("Missing control sockets")
    for role, sockets in observed.items():
        for name, pair in sockets:
            if (role, name, pair) not in seen:
                raise ValueError(f"Missing packet evidence for {role} from {name}")


def pulse(binary):
    reply = subprocess.check_output([binary], timeout=6, text=True)
    pid, client, server = map(int, reply.split())
    return pid, client, server


def start(args, output, log):
    return subprocess.Popen(args, stdout=output, stderr=log)


def check(folder, labels, observe, launch=start):
    probe = folder / labels["short"]
    subprocess.run(["rustc", "--edition=2024", "-", "-o", probe], input=CONTROL, text=True, check=True)
    metadata = folder / "headers"
    messages = folder / "capture.log"
    with metadata.open("wb") as output, messages.open("wb") as log:
        with launch(command(list(labels.values())), output, log) as observer:
            try:
                end = time.monotonic() + 12
                while "listening on" not in messages.read_text():
                    if observer.poll() is not None or time.monotonic() > end:
                        raise ValueError(f"Cannot start process-filtered packet observation: {messages.read_text()[:250]}")
                    time.sleep(0.05)
                first = pulse(probe)
                print(f"Initial loopback control {first}", flush=True)
                measurements = observe()
                last = pulse(probe)
                print(f"Final loopback control {last}", flush=True)
                time.sleep(0.5)
                if observer.poll() is not None:
                    raise ValueError("Packet observation stopped during the run")
            finally:
                if observer.poll() is None:
                    observer.send_signal(signal.SIGINT)
                    try:
                        observer.wait(timeout=310)
                    except subprocess.TimeoutExpired as error:
                        observer.kill()
                        raise ValueError("The packet observer did not finish its accounting") from error
    if observer.returncode:
        raise ValueError(f"Packet observer failed with {observer.returncode}")
    validate(packets(metadata.read_text().splitlines(), labels), messages.read_text(), [first, last], measurements)
