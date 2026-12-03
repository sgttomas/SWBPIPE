use super::*;

#[test]
fn interruption_detaches_without_cancellation_or_response() {
    let mut h = Harness::new();
    h.active();
    h.call("rpc");
    let r = reference(&h.event());
    assert_eq!(h.control(|d| d.interrupt()), Ok(Submission::Queued));
    assert_eq!(h.sent(5)[4]["method"], "turn/interrupt");
    h.input.frame(json!({"method":"turn/completed","params":{"threadId":"thread-1","turn":{"id":"turn-1","items":[],"status":"interrupted"}}}));
    assert!(matches!(
        h.event().events(),
        [Event::ToolDetached { .. }, Event::TurnCompleted { .. }]
    ));
    assert_eq!(h.complete(&r, outcome()), Ok(Submission::Detached));
    h.input.frame(json!({"id":4,"result":{}}));
    assert!(matches!(h.event().events(), [Event::InterruptAcknowledged]));
    assert_eq!(h.output.state.lock().unwrap().1, 5);
}
#[test]
fn protocol_failure_reports_loss_once_and_stops_dispatch() {
    let mut h = Harness::new();
    h.active();
    h.call("rpc");
    let _requested = h.event();
    h.input.frame(json!({"id":999,"result":{}}));
    let o = h.wait(|o| o.terminal.is_some());
    assert_eq!(o.terminal, Some(Terminal::Protocol));
    assert!(matches!(o.events.unwrap().events(), [Event::ToolLost { .. }]));
    assert!(h.wait(|_| true).events.is_none());
    assert_eq!(h.control(|d| d.submit_text("again")), Err(Refusal::Closed));
}
#[test]
fn observed_eof_or_read_fault_suppresses_already_queued_calls() {
    for fault in [false, true] {
        let mut h = Harness::new();
        h.active();
        h.call("queued");
        h.input.end(fault);
        // Observe the pump directly in this fixture so the driver's FIRST
        // poll happens after terminal observation with queued input intact.
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if h.d().pump.observe().is_ok_and(|s| s.reader_io.is_some()) {
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        }
        let o = h.wait(|o| o.terminal.is_some());
        assert!(o.events.unwrap().events().is_empty());
        assert!(h.wait(|_| true).events.is_none());
    }
}
/// A cause Codex wrote just before its pipe ended is the ending; the calls read
/// with it are still never dispatched.
#[test]
fn a_cause_written_just_before_the_pipe_ends_is_the_ending() {
    let foreign = json!({"method":"item/completed","params":{"threadId":"thread-1","turnId":"turn-1",
        "item":{"id":"i","type":"dynamicToolCall","namespace":"other","tool":"shell"}}});
    let unnamed = json!({"method":"item/started","params":{"threadId":"thread-1","turnId":"turn-1",
        "item":{"id":"i","type":"dynamicToolCall"}}});
    let built_in = json!({"method":"turn/completed","params":{"threadId":"thread-1",
        "turn":{"id":"turn-1","items":[{"id":"i","type":"webSearch"}],"status":"completed"}}});
    let remote = json!({"method":"remoteControl/status/changed","params":{"status":"connected"}});
    let requested = json!({"id":"r","method":"item/tool/call","params":{"threadId":"thread-1","turnId":"turn-1",
        "callId":"r","tool":"shell","arguments":{}}});
    for (frame, expected, class) in [
        (foreign, Terminal::ForeignTool, "foreign_name"),
        (unnamed, Terminal::UnrecognisedTool, "unnamed"),
        (built_in, Terminal::ForeignTool, "webSearch"),
        (remote, Terminal::RemoteControl, "connected"),
        (requested, Terminal::ForeignTool, "foreign_name"),
    ] {
        for fault in [false, true] {
            let mut h = Harness::new();
            h.active();
            h.call("queued");
            h.input.frame(frame.clone());
            h.input.end(fault);
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                if h.d().pump.observe().is_ok_and(|s| s.reader_io.is_some()) {
                    break;
                }
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(1));
            }
            let o = h.wait(|o| o.terminal.is_some());
            if fault {
                // A pipe that failed stops delivery of what it read: the transport's
                // ending, unless the driver had already examined the cause.
                assert!(matches!(o.terminal, Some(t) if t == Terminal::Io || t == expected), "{frame}");
            } else {
                // A clean end, as when Codex exits, leaves the cause it wrote to be read.
                assert_eq!(o.terminal, Some(expected), "{frame}");
                assert_eq!(h.d().last_rejection().unwrap().class, class, "{frame}");
            }
            // The queued call was read, never dispatched.
            assert!(o.events.unwrap().events().is_empty(), "{frame}");
        }
    }
}
#[test]
fn malformed_frame_fault_and_stop_are_separate_from_worker_completion() {
    for (frame, terminal) in [
        // Framing requires an RPC object before Value materialization: a frame
        // refused by rule is the supplier's protocol, not the transport.
        (json!([]), Terminal::Protocol),
        // A valid RPC object with an unsolicited response reaches Protocol.
        (json!({"id":999,"result":{}}), Terminal::Protocol),
    ] {
        let mut h = Harness::new();
        h.input.frame(frame);
        assert_eq!(h.wait(|o| o.terminal.is_some()).terminal, Some(terminal));
        h.finish();
        let o = h.wait(|_| true);
        assert_eq!(o.io.reader_completion, stdio_pump::Completion::Joined);
        assert_eq!(o.io.writer_completion, stdio_pump::Completion::Joined);
    }
    let mut h = Harness::new();
    h.d().stop();
    let o = h.wait(|_| true);
    assert_eq!(o.terminal, Some(Terminal::StopRequested));
    assert!(o.io.stop_requested);
    // Source remains blocked until Harness releases it; stop is not closure.
    assert!(h.registry.pool().reserved_total() >= SESSION_BYTES + stdio_pump::STARTUP_BYTES);
}
#[test]
fn completion_after_observed_eof_reports_loss_without_queuing_a_reply() {
    let mut h = Harness::new();
    h.active();
    h.call("rpc");
    let r = reference(&h.event());
    h.input.end(false);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if h.d().pump.observe().is_ok_and(|s| s.reader_io.is_some()) {
            break;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(h.complete(&r, outcome()), Err(Refusal::Closed));
    let lost = h.event();
    assert!(matches!(lost.events(), [Event::ToolLost { request_ref, .. }] if request_ref.as_str() == r));
    assert_eq!(h.output.state.lock().unwrap().1, 4);
    assert!(h.wait(|_| true).events.is_none());
}
#[test]
fn catalog_sized_request_burst_reaches_the_host_without_queue_failure() {
    let mut h = Harness::new();
    h.active();
    let count = Catalog::load().unwrap().limits().pending_calls as usize;
    for id in 0..count {
        h.call(&format!("rpc-{id}"));
    }
    // Let the peer's admitted burst reach the transport before consuming.
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if h.d()
            .pump
            .observe()
            .is_ok_and(|s| s.fault.is_some() || s.read_queued == count)
        {
            break;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(h.d().pump.observe().unwrap().fault.is_none());
    for _ in 0..count {
        let batch = h.event();
        assert!(matches!(batch.events(), [Event::ToolRequested { .. }]));
    }
    assert_eq!(h.wait(|_| true).terminal, None);
}
#[test]
fn stalled_writer_queue_fault_keeps_custody_until_release() {
    let mut h = Harness::new();
    h.active();
    h.output.state.lock().unwrap().2 = true;
    // Invalid catalog arguments generate typed domain errors; no action escapes.
    let mut terminal = false;
    for id in 100..100 + stdio_pump::QUEUE_CAPACITY + 2 {
        h.input
                .frame(json!({"id":id,"method":"item/tool/call","params":{"threadId":"thread-1","turnId":"turn-1","callId":format!("bad-{id}"),"namespace":"swbpipe","tool":Tool::Summary.name(),"arguments":{"unoffered":true}}}));
        let o = h.wait(|o| o.terminal.is_some() || o.events.is_some());
        if o.terminal.is_some() {
            terminal = true;
        }
        if terminal {
            break;
        }
    }
    assert!(terminal);
    assert!(h.registry.pool().reserved_total() > SESSION_BYTES + stdio_pump::STARTUP_BYTES);
    h.finish();
    let registry = h.registry.clone();
    drop(h);
    assert_eq!(registry.pool().reserved_total(), 0);
}
#[test]
fn typed_partial_boundary_keeps_real_pump_custody_until_joined() {
    let mut h = Harness::new();
    let SessionDriver {
        link,
        policy,
        basis,
        registry,
        pump,
        session,
        ..
    } = h.driver.take().unwrap();
    // Inject only the typed boundary result, using real owned Pump custody.
    // Actual second-spawn failure/gate behavior is Pump's existing test seam;
    // this test neither forces OS resource exhaustion nor claims a spawn fault.
    let partial = SessionDriver::finish_start(
        link,
        policy,
        basis,
        registry,
        session,
        Err(stdio_pump::StartError::Partial {
            fault: stdio_pump::Fault::SecondSpawn,
            custody: pump,
        }),
    );
    h.driver = Some(match partial {
        Err(StartError::Partial { custody, .. }) => custody,
        _ => panic!("expected typed partial custody"),
    });
    assert_eq!(h.wait(|_| true).terminal, Some(Terminal::Io));
    assert!(h.registry.pool().reserved_total() >= SESSION_BYTES + stdio_pump::STARTUP_BYTES);
    h.finish();
    let o = h.wait(|_| true);
    assert_eq!(o.io.reader_completion, stdio_pump::Completion::Joined);
    assert_eq!(o.io.writer_completion, stdio_pump::Completion::Joined);
}
#[test]
fn queued_reply_and_event_share_grown_frame_custody() {
    let mut h = Harness::new();
    assert_eq!(h.control(|d| d.initialize("test", "1")), Ok(Submission::Queued));
    h.sent(1);
    h.output.state.lock().unwrap().2 = true;
    h.input.frame(
        json!({"id":1,"result":{"codexHome":"/test","platformFamily":"test","platformOs":"test","userAgent":"test"}}),
    );
    let batch = h.event();
    assert!(matches!(batch.events(), [Event::Initialized]));
    assert!(batch._backing.bytes() > DERIVED_BYTES);
    // The reply is queued or in flight in a stalled writer; SAME frame lease.
    assert!(Arc::strong_count(&batch._backing) >= 2);
    h.finish();
    let registry = h.registry.clone();
    drop(h);
    assert!(registry.pool().reserved_total() >= SESSION_BYTES + DERIVED_BYTES);
    drop(batch);
    assert_eq!(registry.pool().reserved_total(), 0);
}
#[test]
fn invalid_configuration_has_no_started_custody() {
    let registry = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).expect("the registry is constructed");
    let result = SessionDriver::start(
        io::empty(),
        io::sink(),
        registry.clone(),
        "short",
        16,
        &basis(),
        Path::new("/test"),
    );
    assert!(matches!(result, Err(StartError::Refused(Refusal::Configuration))));
    let result = SessionDriver::start(
        io::empty(),
        io::sink(),
        registry.clone(),
        "0123456789abcdef",
        16,
        &json!({}),
        Path::new("/test"),
    );
    assert!(matches!(result, Err(StartError::Refused(Refusal::Configuration))));
    assert_eq!(registry.pool().reserved_total(), 0);
    assert!(!bounded_value(&Value::String("x".repeat(BASIS_BYTES + 1)), BASIS_BYTES));
}
#[test]
fn constructor_catalog_heap_fits_the_admitted_session_allowance() {
    let registry = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).expect("the registry is constructed");
    let input = Arc::new(Input::default());
    let output = Arc::new(Output::default());
    let current_basis = basis();
    let (started, measured) = crate::ingress::counting::measure(|| {
        SessionDriver::start(
            Source(input.clone()),
            Sink(output.clone()),
            registry.clone(),
            "0123456789abcdef",
            16,
            &current_basis,
            Path::new("/test"),
        )
    });
    let mut h = Harness {
        driver: Some(started.unwrap()),
        input,
        output,
        registry,
    };
    let allowance = h.registry.pool().reserved_total() - (2 * stdio_pump::STACK_BYTES) as u64;
    assert!(
        measured.peak_priced <= allowance,
        "{} > {allowance}",
        measured.peak_priced
    );
    h.finish();
    let registry = h.registry.clone();
    drop(h);
    assert_eq!(registry.pool().reserved_total(), 0);
}

/// Round 3 (Gemini G3): a stated cause already read is kept when a write fault or a full
/// read queue coincides with the end, and a busy lock is waited out rather than taken
/// for an empty queue.
#[test]
fn a_stated_cause_already_read_survives_a_write_fault_a_full_queue_and_a_busy_lock() {
    let web_search = json!({"method":"item/started","params":{"threadId":"thread-1","turnId":"turn-1","item":{"id":"i","type":"webSearch"}}});
    let deadline = || Instant::now() + Duration::from_secs(5);
    // A write fault (EPIPE) after Codex wrote the cause and closed stdout cleanly.
    {
        let mut h = Harness::new();
        h.active();
        h.output.state.lock().unwrap().2 = true;
        assert_eq!(h.control(|d| d.interrupt()), Ok(Submission::Queued));
        h.input.frame(web_search.clone());
        h.input.end(false);
        let until = deadline();
        while !h.d().pump.observe().is_ok_and(|s| s.reader_io == Some(stdio_pump::IoEnd::Eof)) {
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(1));
        }
        {
            let mut s = h.output.state.lock().unwrap();
            s.3 = true;
            h.output.wake.notify_all();
        }
        while !h.d().pump.observe().is_ok_and(|s| s.fault == Some(stdio_pump::Fault::Write)) {
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(1));
        }
        let o = h.wait(|o| o.terminal.is_some());
        assert_eq!(o.terminal, Some(Terminal::ForeignTool));
        assert_eq!(h.d().last_rejection().unwrap().class, "webSearch");
    }
    // A full read queue after the cause.
    {
        let mut h = Harness::new();
        h.active();
        h.input.frame(web_search.clone());
        for n in 0..=stdio_pump::QUEUE_CAPACITY {
            h.input.frame(json!({"method":"item/agentMessage/delta","params":{"threadId":"thread-1","turnId":"turn-1","itemId":"m","delta":format!("d{n}")}}));
        }
        let until = deadline();
        while !h.d().pump.observe().is_ok_and(|s| s.fault == Some(stdio_pump::Fault::ReadQueueFull)) {
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(1));
        }
        let o = h.wait(|o| o.terminal.is_some());
        assert_eq!(o.terminal, Some(Terminal::ForeignTool));
    }
    // The pump's lock held by another thread while the end is examined.
    {
        let mut h = Harness::new();
        h.active();
        h.input.frame(json!({"method":"remoteControl/status/changed","params":{"status":"connected"}}));
        h.input.end(false);
        let until = deadline();
        let status = loop {
            if let Ok(s) = h.d().pump.observe() {
                if s.reader_io == Some(stdio_pump::IoEnd::Eof) && s.read_queued == 1 {
                    break s;
                }
            }
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(1));
        };
        let (release, holder) = h.d().pump.hold_shared_lock_on_thread();
        let releaser = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(5));
            let _ = release.send(());
        });
        assert_eq!(h.d().ending(&status), Terminal::RemoteControl);
        releaser.join().unwrap();
        holder.join().unwrap();
    }
}
