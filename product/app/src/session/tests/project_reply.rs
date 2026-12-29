//! Measure the actual project history and its response while unrelated work owns part of the pool.
use super::*;
use swbpipe_project_store::Annotation;
use swbpipe_solve_process::{allocation_envelope, counting::measure};

const READ: &str = "read_project_history";

#[test]
fn project_history_retains_its_grant_through_the_encoded_reply() {
    let list = Capabilities::installed().unwrap();
    let pool = MemoryPool::new(ScriptedHost::normal());
    let jobs = SolveJobRegistry::new(pool.clone()).unwrap();
    let session = build(&list, jobs.clone());
    let model = session.current().1;
    let project = session.state().project().unwrap();
    let state = project.record_state(&model, &jobs).unwrap();
    let label = Annotation {
        name: "Assembly の".into(),
        tags: vec![String::new(); 65_537],
        notes: "line\n\"\\\t".repeat(8192),
    };
    project.label_state(&state, &label, &jobs).unwrap();
    let other = pool.acquire_interactive(8 << 20).unwrap();
    let before = pool.reserved_total();
    let raw = packet(json!({}));
    let ingress = admit_raw(&jobs, raw.as_bytes()).unwrap().bytes();
    let expected = json!({"revision":2,"states":project.history(&jobs).unwrap()});
    let source = project
        .with_history(&jobs, |states| {
            assert_eq!(states[0].label, label);
            pool.reserved_total() - before
        })
        .unwrap();
    let read = || session.window_with_reply(READ, &raw, &|_| unreachable!());
    let (answer, measured) = measure(read);
    let answer = answer.unwrap();
    let held = pool.reserved_total() - before;
    assert_eq!(answer.value(), &expected);
    assert!(measured.live_requested > 2_000_000);
    assert!(measured.live_priced as u64 <= held);
    assert!(measured.peak_priced <= held + source);
    let encoded = expected.to_string();
    let buffer = allocation_envelope(encoded.len() as u64).unwrap();
    let (sent, measured) = measure(|| answer.into_text(|_| 0));
    let (text, reservation) = sent.unwrap();
    assert_eq!(text, encoded);
    assert_eq!(text.capacity(), text.len());
    assert!(measured.peak_priced <= buffer);
    assert_eq!(pool.reserved_total(), before + buffer);
    drop((text, reservation));
    assert_eq!(pool.reserved_total(), before);

    let limit = |room| pool.configure(before + room, before + room, false).unwrap();
    for room in [0, ingress + source - 1, held + source - 1] {
        limit(room);
        let (result, measured) = measure(read);
        let reason = result.err().expect("a short grant");
        if room == held + source - 1 {
            assert!(reason.contains("project reply"), "{reason}");
        } else {
            assert!(measured.peak_requested < 512 * 1024);
        }
        assert_eq!(pool.reserved_total(), before);
    }
    for room in [buffer - 1, buffer] {
        limit(held + source);
        let reply = read().unwrap();
        limit(held + room);
        let (result, measured) = measure(|| reply.into_text(|_| 0));
        if room == buffer {
            let (text, reservation) = result.unwrap();
            assert_eq!(text, encoded);
            assert_eq!(pool.reserved_total(), before + buffer);
            drop((text, reservation));
        } else {
            assert!(result.unwrap_err().contains("project reply"));
            assert!(measured.peak_requested < 4096);
        }
        assert_eq!(pool.reserved_total(), before);
    }
    limit(held + source);
    assert_eq!(session.window(READ, &raw).unwrap(), expected);
    let actor = session.begin("history", "R").unwrap();
    assert_eq!(actor.call(READ, &raw).unwrap(), expected);
    let reply = actor.call_with_reply(READ, &raw).unwrap();
    assert_eq!(pool.reserved_total(), before + held);
    let (text, reservation) = reply.into_text(|_| 65_536).unwrap();
    assert_eq!(text, encoded);
    assert_eq!(pool.reserved_total(), before + buffer + 65_536);
    drop((text, reservation));
    actor.end("done").unwrap();
    assert!(actor.call_with_reply(READ, &raw).is_err());
    assert!(
        session
            .window(READ, &request(json!({}), 1).to_string())
            .is_err()
    );
    assert_eq!(pool.reserved_total(), before);
    drop((actor, other, project, session));
    assert_eq!(pool.reserved_total(), 0);
}
