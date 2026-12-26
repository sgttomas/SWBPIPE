"""Adverse controls for the scoped macOS network observer."""
import json
import shutil

import pytest

from product.checks import native_network as net
from product.checks import native_packets as packets
from product.checks import window_assets


ROLES = {"app": 12, "worker": 13, "content": 14, "networking": 15, "gpu": 16}
LABELS = {role: f"swb{i:010x}" for i, role in enumerate([*net.EXPECTED, "short"])}
REMOTE = "198.51.100.2"


def summary(count):
    return f"{count} packets captured\n{count} packets received by filter\n0 packets dropped by kernel\n"


CLEAN = summary(5)
SHORT = [(50, 12345, 12346), (51, 12347, 12348)]


def socket_table():
    return ("time,,interface,state,bytes_in,bytes_out,\n"
            "12:47:09.108767,com.apple.WebKi.15,,,10,9,\n"
            f"12:47:09.108762,tcp4 192.0.2.3:51000<->{REMOTE}:443,en0,Established,10,9,\n")


def scenario():
    result = {}
    for role, source in net.EXPECTED.items():
        flows = {(source, "192.0.2.3:51000", REMOTE, 443)} if source else set()
        lookups = {(source, "54")} if source else set()
        result[role] = (ROLES, flows, lookups)
    return result


def headers():
    lines = [f"1.2 (lo0, proc {LABELS['short']}:{pid}, out) IP 127.0.0.1.{a} > 127.0.0.1.{b}: tcp 0"
             for pid, a, b in SHORT]
    for role, pid in [("native", 12), ("worker", 13), ("web", 12)]:
        owner = f"proc {LABELS[role]}:{pid}"
        if role == "web":
            owner = f"proc com.apple.WebKit:15, eproc {LABELS[role]}:{pid}"
        lines.append(f"1.2 (en0, {owner}, out) IP 192.0.2.3.51000 > {REMOTE}.443: tcp 0")
    return lines


def test_process_selection_and_name_delegation():
    command = packets.command(list(LABELS.values()))
    predicate = command[command.index("-Q") + 1]
    for label in LABELS.values():
        assert f"proc = '{label}'" in predicate and f"eproc = '{label}'" in predicate
    assert "-w" not in command and "-p" in command
    assert command[command.index("-s") + 1] == "256"
    assert command[command.index("-B") + 1] == "4096"
    for labels in [[], ["swb0000000001"] * 5, [*list(LABELS.values())[1:], "other' or pid=1"]]:
        with pytest.raises(ValueError):
            packets.command(labels)
    text = "[R111] getaddrinfo start -- hostname: <private>, client pid: 15 (web), delegator pid: 12 (desktop)"
    assert net.queries(json.dumps({"eventMessage": text}), ROLES) == {("networking", "111")}
    for bad in [text.replace("pid: 15", "pid: 25"), text.replace("pid: 12", "pid: 99"), text[7:]]:
        with pytest.raises(ValueError):
            net.queries(json.dumps({"eventMessage": bad}), ROLES)
    with pytest.raises(ValueError, match="lost"):
        net.queries('{"eventType":"lossEvent"}', ROLES)


def test_observed_endpoints_and_connection_controls():
    result = scenario()
    assert net.addresses(socket_table(), ROLES) == result["web"][1]
    for bad in ["", socket_table().replace("WebKi.15", "WebKi.21"), socket_table().replace("tcp4", "other")]:
        with pytest.raises(ValueError):
            net.addresses(bad, ROLES)
    for role, data in result.items():
        net.check_observation(role, *data)
        if role != "clean":
            with pytest.raises(ValueError):
                net.check_observation("clean", *data)
            with pytest.raises(ValueError):
                net.check_observation(role, ROLES, data[1], set())
            with pytest.raises(ValueError):
                net.check_observation(role, ROLES, set(), data[2])
    for key in ROLES:
        with pytest.raises(ValueError):
            net.check_observation("clean", {k: v for k, v in ROLES.items() if k != key}, set(), set())
    local = {("app", "127.0.0.1:90", "127.0.0.1", 91)}
    with pytest.raises(ValueError, match="peer"):
        net.check_observation("clean", ROLES, local, set())
    local.add(("worker", "127.0.0.1:91", "127.0.0.1", 90))
    net.check_observation("clean", ROLES, local, set())


def test_ipv6_control_must_still_match_the_desktop_process_and_the_packet_endpoints():
    result = scenario()
    table = (socket_table().replace("tcp4", "tcp6").replace("192.0.2.3:51000", "2001:db8::3.51000")
             .replace(f"{REMOTE}:443", "2001:db8::9.443"))
    flows = net.addresses(table, ROLES)
    assert flows == {("networking", "2001:db8::3:51000", "2001:db8::9", 443)}
    for protocol in ("tcp6", "udp6", "quic6"):
        assert net.addresses(table.replace("tcp6", protocol), dict(ROLES, extra=443)) == flows
    bracketed = table.replace("::3.51000", "::3]:51000").replace("::9.443", "::9]:443").replace("2001:", "[2001:")
    assert net.addresses(bracketed, ROLES) == flows
    result["web"] = ROLES, flows, result["web"][2]
    net.check_observation("web", *result["web"])
    with pytest.raises(ValueError):
        net.check_observation("clean", *result["web"])
    data = headers()
    data[-1] = (data[-1].replace(" IP ", " IP6 ").replace("192.0.2.3", "2001:db8::3")
                .replace(REMOTE, "2001:db8::9"))
    packets.validate(packets.packets(data, LABELS), CLEAN, SHORT, result)
    for different in [data[-1].replace("::9", "::8"), data[-1].replace("WebKit:15", "WebKit:16")]:
        with pytest.raises(ValueError):
            packets.validate(packets.packets([*data[:-1], different], LABELS), CLEAN, SHORT, result)


def test_ipv6_listener_does_not_supply_the_missing_loopback_peer():
    table = ("time,,interface,state,bytes_in,bytes_out,\n"
             "09:41:11.577740,app.12,,,0,0,\n"
             "09:41:11.577741,tcp6 ::1.56097<->*.*,lo0,Listen,0,0,\n"
             "09:41:11.577787,tcp6 ::1.56097<->::1.56098,lo0,Established,10,9,\n")
    with pytest.raises(ValueError, match="peer"):
        net.check_observation("clean", ROLES, net.addresses(table, ROLES), set())
    table += ("09:41:11.577788,worker.13,,,0,0,\n"
              "09:41:11.577789,tcp6 ::1.56098<->::1.56097,lo0,Established,9,10,\n")
    flows = net.addresses(table, ROLES)
    assert len(flows) == 2
    net.check_observation("clean", ROLES, flows, set())


def test_short_connections_and_both_directions_need_exact_process_and_port_evidence():
    result = scenario()
    data = headers()
    records = list(packets.packets(data, LABELS))
    packets.validate(records, CLEAN, SHORT, result)
    role, pid, source, target, sender, actual = records[-1]
    packets.validate([*records[:-1], (role, pid, target, source, sender, actual)], CLEAN, SHORT, result)
    for i in range(len(records)):
        with pytest.raises(ValueError):
            packets.validate(records[:i] + records[i+1:], CLEAN, SHORT, result)
    for status in ["", summary(4), CLEAN.replace("0 packets dropped", "2 packets dropped"),
                   CLEAN + "7646 packets dropped by kernel\n"]:
        with pytest.raises(ValueError):
            packets.validate(records, status, SHORT, result)
    for row in ["unknown process", data[2].replace(".51000", ".52000"),
                data[2].replace(":12", ":13"), data[2].replace(":12", ":91"),
                data[0].replace(".12345", ".12349"), data[2].replace(REMOTE, "2001:db8::1"),
                data[-1].replace("WebKit:15", "WebKit:16")]:
        with pytest.raises(ValueError):
            packets.validate(packets.packets([*data, row], LABELS), CLEAN, SHORT, result)
    assert packets.endpoint("2001:db8::1.80") == ("2001:db8::1", 80)


def test_delegated_resolver_packet_needs_a_corresponding_lookup_and_the_application():
    row = (f"1.2 (proc mDNSResponder:23, eproc {LABELS['web']}:12, out) "
           "IP 192.0.2.3.51004 > 192.0.2.1.53: UDP, length 29")
    packets.validate(packets.packets([*headers(), row], LABELS), summary(6), SHORT, scenario())
    for invalid in (row.replace(".53:", ".54:"), row.replace(":12,", ":16,"),
                    row.replace(LABELS["web"], LABELS["clean"])):
        with pytest.raises(ValueError, match="resolver"):
            packets.validate(packets.packets([*headers(), invalid], LABELS), CLEAN, SHORT, scenario())


def test_only_the_disposable_browser_control_expands_the_connection_policy():
    body = (net.ROOT / "product/app/src/main.rs").read_text()
    policy = (net.ROOT / "product/app/tauri.conf.json").read_text()
    assert "example.com" not in body + policy
    assert net.variant(body, policy, "clean") == (body, policy)
    for role in ("native", "worker"):
        changed, same = net.variant(body, policy, role)
        assert same == policy and changed.count("trial_connection();") == 1
        assert (changed.index("trial_connection();") < changed.index("std::process::exit")) == (role == "worker")
    same, changed = net.variant(body, policy, "web")
    assert same == body and changed.replace(" https://example.com", "") == policy


def test_every_network_trial_build_includes_the_assembled_window(tmp_path, monkeypatch):
    product = tmp_path / "source/product"
    for name in ("app/src/main.rs", "app/tauri.conf.json", "app/bootstrap/index.html"):
        (product / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(net.ROOT / "product" / name, product / name)
    built = []

    def assemble(stage):
        assert stage == product
        (stage / "app/bootstrap/window.js").write_bytes(b"assembled shell")

    def compile_app(command, *, cwd, **kwargs):
        assert command[:2] == ["cargo", "build"]
        built.append((cwd / "app/bootstrap/window.js").read_bytes())
        target = tmp_path / "target/debug"
        target.mkdir(parents=True, exist_ok=True)
        for file in ("swbpipe-app", "THIRD_PARTY_NOTICES.md"):
            (target / file).touch()

    monkeypatch.setattr(net.assurance_run, "export", lambda *args, **kwargs: product)
    monkeypatch.setattr(window_assets, "assemble", assemble)
    monkeypatch.setattr(net.subprocess, "run", compile_app)
    net.build(tmp_path, "HEAD")
    assert built == [b"assembled shell"] * 4
