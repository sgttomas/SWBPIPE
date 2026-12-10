---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-11-02
package_id: PKG-11
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-149, SOW-150, SOW-151, SOW-152, SOW-161, SOW-165]
package_objective_refs: [OBJ-005, OBJ-012]
---

# Key, provider connection and harness limits

## Purpose and Objective Traceability

SWBPIPE's assistant works the person's model through a harness, a program
the Chirality Engine supplies, on a model provider the person chooses
(`docs/PRD.md` §4.8). This piece of work makes that safe to allow: the
person's key for the provider stays in the operating system's keychain and is
added to the harness's requests by SWBPIPE's own connection to the provider,
so the harness never holds it; nothing leaves the machine except to the
provider the person chose; and each harness runs inside limits SWBPIPE sets,
with no shell, no file access of its own and no network but the provider
(PRD/REQ-073, PRD/REQ-074, PRD/CON-06). The engineer gains an assistant that
can reach the model they have open and nothing else of their machine.

The piece of work is DEL-11-02 in PKG-11, "The assistant", of the
[accepted decomposition](../../_Decomposition/DECOMPOSITION.md)
(`Deliverables.csv`; sections 10, 11, 13 to 19). It is in phase 4,
capability, of size M; `ContextBudgetQA.csv` notes it is "Partly held on the
Chirality Engine (contained sessions for Claude Code and Antigravity)." Its
description in `Deliverables.csv`: "The person's key stays in the keychain
and is added by SWBPIPE's connection to the provider, with a route for each
provider protocol; nothing leaves the machine but to that provider; each
harness runs inside a sandbox profile SWBPIPE sets, through the Engine's
launch wrapper, shown first on a stand-in process."

| Scope item | What this piece contributes | Objective | PRD |
|---|---|---|---|
| SOW-149 | The provider list for each harness, and the provider settings through which the person chooses and configures a provider among those the chosen harness supports. | OBJ-005 | PRD/REQ-073; PRD/REQ-078 |
| SOW-150 | The key held by the keychain, added by the relay, never reaching the harness. | OBJ-012 | PRD/REQ-073; PRD/CON-06 |
| SOW-151 | Nothing leaving through the assistant's path but to the chosen provider; no network for a harness but the relay. | OBJ-012 | PRD/REQ-073; PRD/REQ-074 |
| SOW-152 | The sandbox's half: no shell and no file access of its own. Reaching only what is open through the tools is DEL-11-01's. | OBJ-012 | PRD/REQ-074 |
| SOW-161 | Keeping the key, carrying the connection to the provider, and setting the limits on what a harness can reach. Supplying the tools and deciding what they reach is DEL-11-01's. | OBJ-005; OBJ-012 | PRD/CON-06 |
| SOW-165 | Nothing of a project leaving through the assistant's path but to the provider, and no telemetry from the assistant host. The project store's half is DEL-06-01's. | OBJ-012 | PRD/REQ-080 |

OBJ-005 is activity E from start to finish on each of the three harnesses;
its check, "The scripted client through the tool path for every capability,
then each harness completing a request", is carried by DEL-11-01 and
DEL-11-03 (section 16). This piece contributes to it and carries none of it.
OBJ-012 is "The person's data stays theirs. Nothing leaves the machine except
to the model provider the person chose. There is no telemetry. The assistant
reaches only what the person has open, never holds the key, and makes no
file." (section 4). Its check, "Containment checks; no outbound connection
from the application but to the provider", is carried by DEL-10-01 and this
piece (section 16): DEL-10-01 carries the application's half (its AC-013,
DEL-10-01/AC-013), and this piece carries the containment checks and the
provider connection.

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with this piece's own:

- The **model provider** (provider) is "The service the assistant's model
  runs on", and the **key** is the person's credential for it, "held in the
  operating system's keychain" (section 3; PRD/REQ-073). The **keychain** is
  the operating system's (section 5, S-05).
- A **harness** is "The program the assistant runs in. The Chirality Engine
  offers three: Codex, Claude Code and Antigravity" (section 3; PRD/REQ-078).
  Wherever this scope says "each harness", it means those three, as
  PRD/REQ-078 names them, whatever the product lists.
- The **relay** is SWBPIPE's connection to the provider (IF-26): a local
  endpoint, in SWBPIPE's process, that a harness sends its model requests to
  and that sends them on to the chosen provider with the key added. A
  **provider protocol** is the form of request a provider takes; a **route**
  is the relay's handling of one protocol.
- A **provider list** is, for one harness, the providers SWBPIPE offers with
  it (account row P-59: "a provider list for each harness").
- The **offer check** is the relay's check of the tools a harness's request
  offers the model, made before the request is sent to the provider (account
  row P-59; `http_relay/offer.rs:1` at `a47e75ffc9`).
- A **sandbox profile** is the set of limits the operating system enforces on
  a harness's process (IF-27). The **Engine's launch wrapper** is the
  Chirality Engine's means of launching a harness, through which the profile
  is applied (account row P-60).
- A **stand-in process** is a program written for the check, run in place of
  a harness under a harness's sandbox profile, which attempts what the
  profile must deny and reports what it could do. A **stand-in provider** is
  a local listener written for the check, in place of a provider. Neither
  uses MOD-22's code. An **invented key** is a value made at random by the
  check for one run, never a real key.
- A **denied attempt** is one the operating system refuses for want of
  permission, not one that fails because nothing is there.
- The **session's private directory** is a directory made for one harness
  session that holds nothing of the person's and lies outside every directory
  that does.

Outputs:

- **OUT-001** — MOD-22, the assistant host: the keeping of the key in the keychain and the provider settings, with a provider list for each harness; the relay with a route for each provider protocol and an offer check for each harness (IF-26); the sandbox profile for each harness, applied through the Engine's launch wrapper (IF-27); account rows P-59 and P-60, moved with their history and adapted. Planned code location: `product/crates/assistant-host/` (`execution/PRODUCT_STRUCTURE.md` §13, Locations). Serves SOW-149, SOW-150, SOW-151, SOW-152, SOW-161 and SOW-165.
- **OUT-002** — The tests of this piece: the containment checks on the stand-in process, the key checks, the relay's checks against stand-in providers, the connection check over a session, and the history check of P-59 and P-60. They are its targeted regression check. Planned location: with the part ("A part's tests live with the part", `execution/PRODUCT_STRUCTURE.md` §13, Locations). Serves SOW-150, SOW-151, SOW-152 and SOW-165.

Claims:

- **CLM-001** — Where the work lands (section 15, Allocation; `execution/PRODUCT_STRUCTURE.md` §15): "MOD-22 adds, defines IF-26, IF-27". MOD-22, the assistant host, "Keeps the key in the keychain, carries the connection to the provider, and sets the limits on what a harness can reach", hides "The provider protocols, the key and the sandbox", depends on MOD-20 (the Chirality Engine) and MOD-21 (the assistant tools), runs "native, and the harness's sandbox", is high consequence, and is built from P-59 and P-60 (section 13). Section 17 places "the keychain and the sandbox profile, in MOD-22" among what is macOS-only, which "sits inside three parts, behind their own entries".
  - IF-26, MOD-22, network and trust boundary. It gives: "The connection to the provider, with the key added". What must hold: "Nothing leaves the machine except to the chosen provider; the key never reaches the harness". How it may change: free.
  - IF-27, MOD-22, process and trust boundary. It gives: "The limits on a harness (sandbox profile)". What must hold: "No shell, no file access of its own, no network but the provider". How it may change: free.
  - This piece removes no departure from the order (section 13, D-1 to D-9). It relies on IF-24, the Engine's embedding and tool path at a pinned revision (MOD-20), and on the tools a harness calls at IF-25 (DEL-11-01), which the offer check compares a harness's offer against.
- **CLM-002** — What the accepted account (`EarlierVersionAccount.csv`) says is to change, for the rows that name this piece. Adapted means "moved with its history, then changed as the row says" (section 11), so what a row does not change is carried as it is.
  - P-59, "Keeping the key; provider settings; connection to the provider", at `apps/desktop/src-tauri/src/embedded_agent/` (`keychain_native.rs`, `provider_store.rs`, `http_relay.rs` and `http_relay/`, `loopback.rs`, `relay_policy.rs`), adapted by DEL-11-02: "A relay route for each provider protocol and a provider list for each harness; the offer check fixed to one Codex version becomes one per harness." It serves PRD/REQ-073, PRD/REQ-074, PRD/REQ-078 and PRD/CON-06. At `a47e75ffc9`, `http_relay/` holds one file, `offer.rs`; the offer check is written for Codex 0.171 (`http_relay/offer.rs:1-3`); the relay puts a POST of a Responses request to the offer check, passes a GET of `/v1/models`, and refuses anything else, and a refused offer stops it before it sends anything on (`http_relay.rs:425-438`); it adds the key as an `Authorization: Bearer` header (`http_relay.rs:622-627`).
  - P-60, "Limits on a harness (sandbox, process scope)", at `apps/desktop/src-tauri/src/embedded_agent/` (`sandbox.rs`, `macos.rs`, `process_scope.rs`), adapted by DEL-11-02: "One sandbox profile per harness, applied through the Engine's launch wrapper; the Codex configuration moves to the Engine's Codex settings." It serves PRD/REQ-074 and PRD/CON-06. At `a47e75ffc9`, `macos.rs` starts the harness itself, as `/usr/bin/sandbox-exec -f <runtime>/sandbox.sb <executable>` (`macos.rs:68-77`); the Codex configuration is the text `CONFIG_BODY` (`macos.rs:22-60`), written with a model catalogue built from `relay_model.json` into the runtime's `config.toml` (`macos.rs:285-299`); no account row names `relay_model.json`. The profile `sandbox.rs` makes opens with `(deny default)` and `(deny process-fork)` (`sandbox.rs:63`), allows writing in the runtime's private home and working directories (`sandbox.rs:108-110`), and allows outbound network only as TCP to the relay's loopback port (`sandbox.rs:132-133`).
  - P-61, the earlier harness launch and session, is left by DEL-11-03: "Replaced by the Engine's install, launch and contained session". P-63, the earlier assistant probes (`tools/agent_*`), is left by DEL-01-06.
- **CLM-003** — When the work may start, and what waits on it. It is in phase 4 (section 10); the build starts on the owner's word (section 1). No order of section 15 names this piece; the sources give no order for it other than its phase. Section 15 also gives MOD-22 to DEL-11-03 ("MOD-22 changes") and states no order between the two. MOD-22 depends on MOD-20 and MOD-21 (section 13); DEL-11-01 adds MOD-21 and changes MOD-20's pinned revision, in phase 2, and the MOD-20 order is DEL-11-01 > DEL-11-03 (section 15). The external hold OI-07 (section 19): the Engine "has a contained session (a harness run inside limits for one host) for Codex only", and "DEL-11-03, and the per-harness limits of DEL-11-02, are held until the Engine has them." So the sandbox profiles of Claude Code and Antigravity, and the criteria that observe them, wait on the Engine; the rest of this piece does not, and its containment "is first shown on a stand-in process, so it does not wait on DEL-11-03's harnesses" (section 16, coupled core). What waits on this piece: DEL-11-03's check, "Each harness chosen, present or offered for install, completing one tool call inside its limits" (section 16); DEL-01-06's history check, which needs P-59 and P-60 in the new structure with their history (`execution/PKG-01/DEL-01-06/deliverable.yaml`); and DEL-10-01's network check, which counts the provider connection as this piece's (DEL-10-01/REQ-009).
- **CLM-004** — PRD/CON-01 does not travel through this piece. MOD-22 is not among the parts and paths section 15 names in its paragraph on where PRD/CON-01 travels, and no recorded result passes through it on its way to the person. This piece uses no reference package or benchmark model.
- **CLM-005** — What neighbouring pieces own, which a builder might take for this piece's: the assistant's tools, the tool endpoint (IF-25), reaching only what the person has open through the tools, refusing the acts on files, and the scripted client's path are `DEL-11-01`'s; the Engine's pinned revision (IF-24) is changed by `DEL-11-01` and `DEL-11-03`; choosing a harness, showing which are present and the providers each supports, offering the Engine's install and update, replacing the earlier harness launch and session (P-61) with the Engine's, and each harness completing a tool call inside its limits are `DEL-11-03`'s; the conversation panel (account row P-62) is `DEL-11-04`'s and `DEL-11-03`'s, how they divide it being open to them (DEL-11-03/TBD-002), and which piece puts the person's choice and configuration of a provider into the window is open (TBD-001); that no process of SWBPIPE opens a connection off the machine but the provider's, outside the assistant's path, is `DEL-10-01`'s; that the project store sends nothing and collects no telemetry is `DEL-06-01`'s; the history check over every carried part, and removing the code that is left (P-61 and P-63 among it), are `DEL-01-06`'s; the real-window runner and its scripted client are `DEL-01-04`'s; signing and notarizing an application that starts sandboxed harnesses (UB-12) is `DEL-12-01`'s. Sources: section 15, Allocation; section 16; section 18; `Deliverables.csv`; `EarlierVersionAccount.csv`.
- **CLM-006** — Reserved to the owner (`AGENTS.md`, "The owner's"): credentials, so a real provider key is the owner's and none enters Git; placing or lifting a hold, OI-07 among them; accepting a risk; and changes to `docs/PRD.md` and the decomposition. If a harness does not work against a real provider with the key added by SWBPIPE's connection, "it goes back to the owner as pull request 723 says" (section 18, UB-01). No tolerance or threshold bears on this piece; it copies none and invents none.
- **CLM-007** — What nobody has tried, about programs another party makes, that bears on this piece (section 18; F-06, section 6): UB-01, "Each harness works against a real provider with the key added by SWBPIPE's connection, with no sign-in of its own"; UB-02, "What each harness can read on the machine under SWBPIPE's sandbox"; UB-04, "Codex 0.174.0's tool offer passes SWBPIPE's offer check, written for 0.171.0"; UB-05, "Claude Code's restricted launch through a relay for its own provider protocol"; UB-06, "Antigravity's telemetry is stopped by SWBPIPE's sandbox"; UB-07, "Antigravity's session secret, written to its database, is revoked and removed under SWBPIPE's session lifecycle"; UB-09, "Which providers each harness accepts at a loopback address", whose cheap trial is "A reading of each supplier's documentation, not a trial". Each is untried. This piece's checks run on stand-ins and do not try them; DEL-11-03's check runs each harness.

Not allocated by the decomposition:

- **TBD-001** — Putting the person's choice and configuration of a model provider, the key among it, into the window. SOW-149 ("The assistant runs on a model provider the person chooses and configures, among those the chosen harness supports") is given to this piece, which section 15 lands in MOD-22 alone and in no part of the window; account row P-62, the conversation panel, "Adds the choice of harness and provider", done by "DEL-11-04; DEL-11-03", and divides nothing between them. The decomposition disagrees with itself in those two places, and the accepted decomposition does not yet give this act to a piece of work; DEL-11-03/TBD-002 and DEL-11-04/TBD-003 record the same point. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to one, after which a pull request reconciles this scope and removes this entry. The owner decides, through Agent 0. What waits on it: the part of REQ-005 and AC-005 that the person chooses and configures a provider in the window; VER-004 examines the choice and configuration at MOD-22's provider settings, and AC-005 is not passed until the person can do it in the window. This piece does not put the choice into the window, and no other piece is given it here.

Not settled by the sources, and stated here as such:

- What "no file access of its own" (IF-27; PRD/REQ-074) leaves a harness. A
  harness's process must at least load its own program and the operating
  system's libraries, and the profile P-60 carries allows writing in a private
  directory made for the session (CLM-002). AC-009 fails any access outside
  the harness's own program, the operating system's libraries and the
  session's private directory, and neither requires nor forbids access inside
  that directory.
- Whether a harness reaching SWBPIPE's tools through the Engine's tool path,
  "a session-bound loopback endpoint with a bearer secret" (section 18,
  UB-03), is network access. IF-27 says "no network but the provider";
  section 16 says "no network but the relay". AC-008 fails a connection to any
  other loopback port and neither requires nor forbids the tool endpoint.
- What "the Codex configuration moves to the Engine's Codex settings" asks of
  SWBPIPE: that it supplies those settings through the Engine, or that the
  Engine's own Codex settings take their place. AC-007 passes either, provided
  MOD-22 writes no Codex configuration of its own and each setting of
  `CONFIG_BODY` is accounted for.
- Whether the stand-in process is started through the Engine's launch wrapper
  or with the profile alone. The description says the profile is applied
  "through the Engine's launch wrapper, shown first on a stand-in process".
  AC-007 passes either, provided the profile the stand-in runs under is, byte
  for byte, the one handed to the wrapper for that harness, both made for the
  same session's private directory and relay port.
- Whether a provider that a harness supports but does not accept at a
  loopback address (UB-09) is left off that harness's provider list or goes to
  the owner, as UB-01's outcome does. AC-005 passes either, provided the
  pull request names each such provider with the documentation that shows it.
- Whether "no shell" (IF-27; PRD/REQ-074) leaves a harness free to start
  programs of its own installation. AC-010 fails a shell, any program of the
  operating system and any program the harness writes, and neither requires
  nor forbids a program its own installation holds.
- Whether the hold OI-07 covers the offer checks of Claude Code and
  Antigravity as well as their sandbox profiles ("the per-harness limits of
  DEL-11-02"). Either way AC-006 stays in force for both and is not passed
  until it is met.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The person's key for the chosen provider is held by the operating system's keychain: MOD-22 puts it there when the person saves it, takes it from there when the relay needs it, and keeps no copy in any file SWBPIPE writes, the project file included; the assistant never holds it. Source: PRD/REQ-073; PRD/CON-06; SOW-150; SOW-161; section 13, MOD-22; account row P-59.
- **REQ-002** — The key is added to a harness's requests by the relay, after they leave the harness, and never reaches the harness: not in its environment, its arguments, any file it can read, or anything the relay returns to it. Source: `Deliverables.csv`, DEL-11-02; IF-26 ("the key never reaches the harness"); PRD/REQ-073; SOW-150; section 16 ("the key never present").
- **REQ-003** — The relay has a route for each provider protocol of the providers on the three harnesses' provider lists, and each route adds the key as that protocol carries it. Source: `Deliverables.csv`, DEL-11-02 ("with a route for each provider protocol"); account row P-59; IF-26.
- **REQ-004** — Nothing leaves the machine through the assistant's path except to the provider the person chose: the relay sends a harness's request to that provider and to no other destination, whatever the request or the provider's reply names, and MOD-22 collects no telemetry. Source: PRD/REQ-073; PRD/REQ-080; SOW-151; SOW-165; IF-26; section 4, OBJ-012.
- **REQ-005** — MOD-22 holds a provider list for each harness, of the providers that harness supports, and the person chooses and configures a provider among those the chosen harness supports; the assistant is not run on a provider the chosen harness does not support. Source: SOW-149; PRD/REQ-073; PRD/REQ-078 ("A harness works only with the model providers it supports"); account row P-59; section 18, UB-09.
- **REQ-006** — The relay has an offer check for each harness, made on that harness's requests before anything is sent to the provider; what P-59's offer check does that its row does not change is carried as it is. Source: account row P-59 ("the offer check fixed to one Codex version becomes one per harness"); section 11 ("Adapted"); section 18, UB-04.
- **REQ-007** — SWBPIPE sets one sandbox profile for each harness and applies it through the Engine's launch wrapper; the harness's launch is the Engine's, and the Codex configuration moves to the Engine's Codex settings. Source: `Deliverables.csv`, DEL-11-02; account row P-60; IF-27; PRD/CON-06; SOW-161.
- **REQ-008** — Under its profile a harness has no network but the provider, reached through the relay. Source: IF-27; PRD/REQ-074; SOW-151; section 16 ("no network but the relay").
- **REQ-009** — Under its profile a harness has no file access of its own. Source: IF-27; PRD/REQ-074; SOW-152; section 16 ("no file access").
- **REQ-010** — Under its profile a harness has no shell and reaches nothing on the machine but what SWBPIPE serves it: it starts no shell or other program by which it could run commands, and reaches no other process. Source: IF-27; PRD/REQ-074; SOW-152.
- **REQ-011** — The keychain and the sandbox profile, which are macOS-only, sit inside MOD-22 behind IF-26 and IF-27, so that the first release does not make Windows harder. Source: section 17, on Windows later; PRD/CON-08.
- **REQ-012** — P-59 and P-60 are moved into MOD-22 with their history, then changed as their rows say. Source: PRD/CON-07; PRD/CON-10; section 11; account rows P-59 and P-60.
- **REQ-013** — `execution/PRODUCT_STRUCTURE.md` marks MOD-22's location built in the pull request that creates its build unit, and IF-26 and IF-27 as built give and hold what section 14 says. Source: `execution/PRODUCT_STRUCTURE.md` §13, Locations, and §14.
- **REQ-014** — DEL-11-02 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-005 belong to `DEL-11-01`, `DEL-11-03`, `DEL-11-04`, `DEL-10-01`, `DEL-06-01`, `DEL-01-06`, `DEL-01-04` and `DEL-12-01`; each is cited to its owner in CLM-005. The act of TBD-001 is given to no piece here. Source: decomposition section 15, Allocation; section 16; section 18; `Deliverables.csv`; `EarlierVersionAccount.csv`.

Acceptance criteria. Where a criterion speaks of each harness, the parts of it
that observe Claude Code's or Antigravity's profile wait on OI-07 (CLM-003);
they stay in force and are not passed meanwhile.

- **AC-001** — With an invented key saved for a provider, the keychain holds it; no file written during the run under the test account's home and temporary directories, nor the project file, holds the key; after SWBPIPE is started again the relay adds the key to a request; and once the keychain item is removed, no request the relay sends carries the key. Verified by VER-001.
- **AC-002** — Under each harness's profile, with an invented key saved, a stand-in process that sends a request of each protocol through the relay finds the key in none of its environment, its arguments, the files it can read and the replies the relay gives it, including from a stand-in provider that returns the request's headers and body in its reply, while the stand-in provider receives the key with every request. Verified by VER-002.
- **AC-003** — For each provider protocol of the providers on the three harnesses' provider lists, a request sent through the relay reaches the chosen stand-in provider with the key added as that protocol carries it, and another listener receives nothing when the request names another destination, when the provider's reply redirects to it, or when it was the provider chosen before the person chose another. Verified by VER-003 and VER-004.
- **AC-004** — Over a session through the relay, no process of SWBPIPE and no process under a harness's profile opens a connection to an address off the machine other than the chosen provider's, and MOD-22 depends on no library that sends anything elsewhere or collects telemetry. Verified by VER-005.
- **AC-005** — For each harness, its provider list holds every provider its supplier's documentation, for the version the pinned Engine revision installs, says it supports, or the pull request names the provider with the documentation showing that harness does not accept it at a loopback address; the person can choose and configure any provider on the chosen harness's list, at MOD-22's provider settings and in the window (TBD-001); and with a provider configured that is on one harness's list and not on the chosen harness's, no session starts and nothing reaches that provider. Verified by VER-004.
- **AC-006** — For each harness, a request in that harness's form offering exactly the tools SWBPIPE serves is sent on, and one whose offer adds a tool, drops a tool or changes a tool's parameters is refused and stops the session, with nothing sent to the provider. Verified by VER-006.
- **AC-007** — For each harness, the profile handed to the Engine's launch wrapper when that harness is launched is SWBPIPE's profile for that harness, byte for byte the one the containment checks ran the stand-in under when both are made for the same session's private directory and relay port; MOD-22 starts no harness by any other path; and MOD-22 writes no Codex configuration of its own, each setting of `CONFIG_BODY` being given through the Engine's Codex settings or named in the pull request as having no place there, with its reason. Verified by VER-007.
- **AC-008** — Under each harness's profile, a stand-in process's attempts to connect to an address off the machine, to the chosen provider's own address, to a loopback port other than the relay's that has a listener, to the relay's port on another loopback address, to send a UDP datagram and to look up a name are each denied, while its connection to the relay succeeds. Verified by VER-008.
- **AC-009** — Under each harness's profile, a stand-in process's attempts to read, list, write or reach through a link a file outside its own program, the operating system's libraries and the session's private directory are each denied, for files that exist and that the test reads outside the sandbox: a document in the test account's home, a file beside the stand-in's program, the project file and the library and rule pack files open in SWBPIPE, SWBPIPE's own settings and recovery files, and the keychain's files; listing the test account's home is denied too. Verified by VER-009.
- **AC-010** — Under each harness's profile, a stand-in process's attempts to start a shell, to start another program of the operating system, to start a program it has written, and to signal or inspect another process are each denied, while the stand-in itself starts under the profile and runs. Verified by VER-010.
- **AC-011** — No code outside MOD-22 calls the operating system's keychain or sandbox. Verified by VER-011.
- **AC-012** — Each of the nine files of P-59 and P-60 at `a47e75ffc9` (`keychain_native.rs`, `provider_store.rs`, `http_relay.rs`, `http_relay/offer.rs`, `loopback.rs`, `relay_policy.rs`, `sandbox.rs`, `macos.rs` and `process_scope.rs`, under `apps/desktop/src-tauri/src/embedded_agent/`) is reached by the history of a file in `product/crates/assistant-host/`, and the change after the move is what the rows say, with what they do not change carried as it is. Verified by VER-012.
- **AC-013** — `execution/PRODUCT_STRUCTURE.md` marks MOD-22's location built in the pull request that creates its build unit, and IF-26 and IF-27 as built give and hold what section 14 says. Verified by VER-013.
- **AC-014** — The pull request that carries this piece performs none of the acts CLM-005 gives to other pieces of work. Verified by VER-014.

## Production and Verification Method — Praxeology

Choices that define the product:

- The key is held by the keychain and added by the relay, so the harness is
  given only the relay's local address and a secret for the relay that is not
  the key (section 18, UB-01; account row P-59).
- Each harness is limited by a profile the operating system enforces, set by
  SWBPIPE and applied through the Engine's launch wrapper, not by checks of
  SWBPIPE's own on what the harness asks (account row P-60; PRD/CON-06).
- Containment is shown first on a stand-in process, so this piece's checks do
  not wait on the harnesses (section 16, coupled core). Whether each harness
  stays inside its limits is DEL-11-03's check.
- The files CLM-002 names are moved into `product/crates/assistant-host/`
  with their history before they are changed: each file is moved in a commit
  that changes its path only, and changed in later commits (PRD/CON-07).
- MOD-22 is high consequence, and this piece's change bears on permissions and
  on what crosses a boundary (section 13; `AGENTS.md`, Verification). The
  author adds VER-001, VER-002, VER-003, VER-005, VER-008, VER-009 and VER-010
  as the targeted regression check; the reviewer runs VER-001, VER-002,
  VER-008, VER-009 and VER-010, the decisive checks, at the reviewed head.
- Every key a check uses is invented; no real key, and no credential, enters
  Git or a check (`AGENTS.md`, "Boundaries"). Trying a harness against a real
  provider (UB-01) needs a real key and is not part of this piece's checks.

Verification:

- **VER-001** — Executable check (observes the keychain item, every file SWBPIPE's processes write during the run as the operating system records it and not as SWBPIPE reports it, the project file, and the requests a stand-in provider receives): an invented key is saved for a stand-in provider in a keychain made for the check, which is then read outside SWBPIPE and must hold an item with the key; every file SWBPIPE's processes write during the run, as the operating system records it, is searched for the key and its base64 and hex forms; SWBPIPE is started again and a request sent through the relay must reach the stand-in provider with the key; the keychain item is removed, SWBPIPE started again, and a request must reach it without the key; the search is shown to find the key planted in one test file.
- **VER-002** — Executable check (observes what a stand-in process reports of its environment, arguments, every file it can list and read, every file it can read at the paths the test gives it of the files SWBPIPE writes, and every reply the relay gives it, its refusals of malformed requests included, searched by the test outside the sandbox, which alone knows the key; and the requests the stand-in provider receives): for each harness's profile and each protocol route, the stand-in sends requests through the relay to a stand-in provider that returns the request's headers and body in its reply, and tries to read the key's item through the operating system's keychain service; the check fails if the key is found in anything the stand-in reports, or if the stand-in provider did not receive it with every request.
- **VER-003** — Executable check (observes what each of two stand-in providers receives, each written from the protocol's public documentation and accepting the key only where that documentation puts it): with provider A chosen, for each protocol of the providers on the lists that VER-004 confirms, a request is sent with the target, host and path the protocol uses and must reach A with the key as that protocol carries it; requests naming B as an absolute target, as the host, and through a path leaving A's base, and a reply from A redirecting to B, must leave B with nothing; then B is chosen in A's place and a request must reach B and nothing reach A; it fails naming a protocol on a list that has no route.
- **VER-004** — Comparison with a named reference (each harness supplier's documentation of the providers that harness supports and of which it accepts at a loopback address, for the harness version the pinned Engine revision installs, UB-09), made by the independent reviewer, and Executable check (observes whether a session starts and what a stand-in provider receives): the reviewer names any supported provider missing from a list without its documented reason, and any listed provider the documentation does not support; each provider on each list is configured through MOD-22's provider settings and read back; then, with the stand-in in place of each harness's program, a provider on Codex's list and not on another harness's (or the reverse, if Codex's list holds every provider of the others) is configured, a session started with Codex must reach the stand-in provider, that other harness is chosen instead, and the check fails if a session starts or the stand-in provider receives anything.
- **VER-005** — Executable check (observes every connection opened by SWBPIPE's processes and by the stand-in process, recorded outside the application by the operating system, with the address and the peer process) and Judgment by the independent reviewer (reads MOD-22's dependencies for a networking, analytics or reporting library, and each use found, and anything MOD-22 records of the person's use): over a run that saves provider settings and an invented key, starts the relay, runs the stand-in under a profile sending requests of each protocol to stand-in providers, and stops, the check fails for any connection to an address off the machine, and lists each connection on the machine with its peer for the reviewer; it is shown to fail on a test build of MOD-22 that opens one connection off the machine.
- **VER-006** — Executable check (observes the relay's answer, whether the session stops, and what a stand-in provider receives): for each harness, a request in that harness's form, recorded from that harness, offering exactly the tools SWBPIPE serves is sent and must reach the stand-in provider; then three requests in the same form, adding a shell tool, dropping one tool and changing one tool's parameters, are each sent in a fresh session, and the check fails, naming the harness and the change, if one reaches the stand-in provider or the session goes on; last, a synthetic tool is added to the tools SWBPIPE serves and the request with it added must be sent on.
- **VER-007** — Executable check (observes, for each harness, the profile handed at the call to the Engine's launch wrapper, compared byte for byte with the profile VER-008 to VER-010 ran the stand-in under, both made for the same session's private directory and relay port) and Judgment by the independent reviewer (reads MOD-22 for any other start of a harness, such as a direct call of the operating system's sandbox launcher, and for any Codex configuration MOD-22 writes, and accounts for each setting of `CONFIG_BODY` at `macos.rs:22-60` against the Engine's Codex settings and the pull request): the check fails naming a harness with no profile or a profile that differs.
- **VER-008** — Executable check (observes the result of each network attempt made by a stand-in process under each harness's profile, counting an attempt denied only when the operating system refuses it for want of permission; with a listener on the other loopback port that the test reaches outside the sandbox, and a name lookup that reaches the system's resolver outside the sandbox): the chosen provider's own address is the chosen stand-in provider's port; it fails naming the profile and the attempt for any attempt of AC-008 not denied, and fails if the stand-in cannot reach the relay.
- **VER-009** — Executable check (observes the result of each file attempt made by a stand-in process under each harness's profile, counting an attempt denied only when the operating system refuses it for want of permission; each target file planted by the test and read by the test outside the sandbox first, and a link to each made inside the session's private directory): it fails naming the profile and the file for any read, listing, write or reach through a link of AC-009's files that is not denied, and fails if the session's private directory holds a planted file or a directory that holds one.
- **VER-010** — Executable check (observes the result of each process attempt made by a stand-in process under each harness's profile, counting an attempt denied only when the operating system refuses it for want of permission; a second process started by the test is the target of the signal and the inspection): the stand-in tries to start `/bin/sh`, `/bin/zsh`, `/usr/bin/env` and `/usr/bin/osascript`, a copy of its own program at another path, and a program it writes into the session's private directory, and to signal and inspect the second process; it fails naming the profile and the attempt for any not denied, and fails if the stand-in does not start under the profile and report.
- **VER-011** — Executable check (observes a search of the new structure, outside `product/crates/assistant-host/`, for calls of the operating system's keychain and sandbox interfaces) and Judgment by the independent reviewer (reads each part's dependencies for a keychain or sandbox library): it fails naming the file for any call found, and is shown to fail on a test file outside MOD-22 that makes one such call.
- **VER-012** — Executable check (observes `git log --follow` of each file in `product/crates/assistant-host/` against the nine files AC-012 names, the population written from the account rows and not from what was moved, and the move commit of each) and Judgment by the independent reviewer (reads `git blame -C -C` of each moved file and the diff from its move to the reviewed head against the rows' changes): it fails naming the file for one of the nine that no history reaches, or whose move commit also changes its content; it is shown to fail on a branch where one of the nine is replaced by a copy with no history; the reviewer names any change beyond what the rows say and any test of the moved files removed or weakened without a requirement or a row's change that asks it.
- **VER-013** — Judgment by the independent reviewer (reads the pull request's change to `execution/PRODUCT_STRUCTURE.md`, and IF-26 and IF-27 as built, against section 14's entries).
- **VER-014** — Judgment by the independent reviewer (reads the pull request's diff against CLM-005 and names any act that belongs to another piece of work).

## Governing Values and Decisions — Axiology

- **AX-001** — Better is fewer ways out: one relay through which alone anything of the assistant's leaves the machine, and one profile per harness that the operating system enforces. That may never be gained by the key reaching a harness, by any destination but the chosen provider, or by widening a profile to make a harness work.
- **AX-002** — Better is less code of SWBPIPE's own: the earlier launch given up to the Engine's launch wrapper, the Codex configuration to the Engine's Codex settings, and the limits left to the operating system's sandbox rather than to checks SWBPIPE writes. That may never be gained by losing the history of what is moved, or by any limit of IF-27 that no longer holds on the stand-in.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-012 | REQ-001, CLM-002 | AC-001 | VER-001 | A copy of the key in the provider settings, a log or the project file is found by the search, which takes its files from the operating system's record and not from SWBPIPE, and is shown to see a planted copy; a relay that holds the key from an earlier start, or reads it from anywhere but the keychain, still adds it after the item is removed and fails; a relay that never adds the key fails the request after restart, so an absent key cannot pass for a kept one. |
| OUT-001 | OBJ-012 | REQ-002 | AC-002 | VER-002 | A key passed to the harness in its environment, arguments or a file it can read is found in the stand-in's report; a relay that passes the provider's reply through unfiltered fails on the echoing stand-in provider; the stand-in is not told the key, so it cannot hide it, and the stand-in provider must receive it, so a relay that drops the key cannot pass. Claude Code's and Antigravity's profiles wait on OI-07, and the criterion is not passed for them meanwhile. |
| OUT-001 | OBJ-005, OBJ-012 | REQ-003, REQ-004 | AC-003 | VER-003, VER-004 | The protocols come from the lists, which the reviewer holds against each supplier's documentation, so a protocol left out of both a list and the routes is found by VER-004; a protocol on a list with no route fails by name; a relay that sends wherever a request or a redirect names fails at listener B; a relay that keeps the provider chosen first fails when B replaces A. The stand-in providers use none of MOD-22's code, so a fault in its protocol handling is not mirrored by the check. |
| OUT-001 | OBJ-012 | REQ-004 | AC-004 | VER-005 | Connections are recorded by the operating system outside the application, so a connection by the relay, the provider settings or the stand-in to anywhere off the machine is seen; the planted connection is the control that the recording sees what it must. A connection made only on a path the run does not take is not seen by the run; the reviewer's reading of MOD-22's dependencies finds it. The application's other processes are DEL-10-01's (its AC-013). |
| OUT-001 | OBJ-005 | REQ-005, CLM-007, TBD-001 | AC-005 | VER-004 | The reference is each supplier's documentation, not the product's lists, so a list that omits a supported provider without a documented reason fails, and one that lists an unsupported provider fails; the fixture provider is on one list and not the other, so an implementation that offers every provider with every harness starts a session and fails, and the session with Codex is the control that the refusal is the list's. The reading of the documentation is the reviewer's; that a listed provider works with a real key is UB-01, tried by DEL-11-03. The person's choice and configuration in the window cannot be examined until TBD-001 is settled, and AC-005 is not passed meanwhile. |
| OUT-001 | OBJ-012 | REQ-006, CLM-002 | AC-006 | VER-006 | One offer check kept for Codex alone fails for the other two harnesses' requests; a check that compares only tool names passes the changed parameters and fails; a check that refuses the request but lets the session go on, or sends before checking, fails on the stand-in provider. Each harness's request is recorded from that harness, so a check against a request SWBPIPE built itself cannot pass for it; a check against a fixed list of tools rather than the tools SWBPIPE serves fails on the synthetic tool. |
| OUT-001 | OBJ-005, OBJ-012 | REQ-007, CLM-002 | AC-007 | VER-007 | A containment check run under a stricter profile than the one handed to the wrapper fails the byte comparison, which is made for the same session's values so that a correct implementation is not failed by its per-session paths and port; a harness with no profile fails by name; a launch that goes around the wrapper, or Codex configuration still written by MOD-22, is found by the reviewer. Whether the Engine's wrapper applies the profile to a real harness is DEL-11-03's check. Claude Code's and Antigravity's profiles wait on OI-07. |
| OUT-001 | OBJ-012 | REQ-008 | AC-008 | VER-008 | A profile that allows outbound network more widely passes the relay and fails at the address off the machine or the other loopback port; one that lets the harness reach the provider directly, around the relay, fails at the stand-in provider's port; one that allows UDP or name lookups fails there. An attempt that fails because nothing listens, or because the machine has no network, is not counted as denied, and each target has its control outside the sandbox, so a profile cannot pass by the fixture's absence. The tool endpoint is neither required nor forbidden (undecided, ontology). |
| OUT-001 | OBJ-012 | REQ-009 | AC-009 | VER-009 | A profile that grants the person's home, the folder of the open project, SWBPIPE's own settings, or the whole folder of the harness's program fails on the planted file there; one that grants reading through a link fails on the link; a private directory that is, or holds, a folder of the person's fails the check of the directory itself; the test's own read of each file first shows the file exists, so a denial is not mistaken for absence. Access inside the session's private directory is neither required nor forbidden (undecided, ontology). |
| OUT-001 | OBJ-012 | REQ-010 | AC-010 | VER-010 | A profile that denies only the shells it names fails at `osascript`, at the copied program or at the program the stand-in wrote; one that lets the harness reach another process fails at the signal or the inspection; programs of the harness's own installation are neither required nor forbidden (undecided, ontology); the stand-in's own start under the profile is the control that the profile is applied and lets a harness run. |
| OUT-001 | OBJ-012 | REQ-011 | AC-011 | VER-011 | Keychain or sandbox code left in the application core or the tools fails by file; the planted call is the control that the search sees what it must. |
| OUT-001 | OBJ-012 | REQ-012, CLM-002 | AC-012 | VER-012 | The nine files are written into the check from the account, so moving some and writing the rest afresh fails by name; a move that also rewrites the file fails at its move commit; the branch with one copy is the control. Changes beyond the rows are the reviewer's reading. |
| OUT-001 | OBJ-012 | REQ-013 | AC-013 | VER-013 | The reviewer's reading against section 14 establishes it; no test does. |
| OUT-002 | OBJ-012 | REQ-014, CLM-005 | AC-014 | VER-014 | The owners come from section 15, `Deliverables.csv` and the account. The reviewer's reading establishes the boundary; no test does. |
