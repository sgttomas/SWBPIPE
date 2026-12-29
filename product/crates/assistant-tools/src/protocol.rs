//! Bounded MCP messages. A continuation drains the same answer and never repeats an operation.
use chirality_engine_core::api::ToolOutput;
use serde::{Deserialize, Serialize};

pub const MAX_TEXT_BYTES: usize = 64 * 1024;
pub const CATALOG_BYTES: usize = 128 * 1024;
pub const MAX_CALLS_PER_TURN: usize = 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Continue {
    pub next: String,
}

#[derive(Serialize)]
struct Packet<'a> {
    swbpipe_page: Page<'a>,
}

#[derive(Serialize)]
struct Page<'a> {
    text: &'a str,
    next: Option<String>,
}

struct Answer {
    name: String,
    text: String,
    offset: usize,
    item: String,
    solve: Option<(String, u64)>,
    _held: Option<swbpipe_app::Reservation>,
}

#[derive(Default)]
pub struct Replies(Option<Answer>);

impl Replies {
    pub fn start(
        &mut self,
        name: &str,
        item: &str,
        reply: impl Into<swbpipe_app::Reply>,
        project: bool,
    ) -> ToolOutput {
        self.0 = None;
        let reply = reply.into();
        let value = reply.value();
        // Why: IF-04 pages and arrays nest the identity. Solved views and records carry it directly.
        let source = value.get("identity").unwrap_or(value);
        // Why: A recorded reading belongs to the open project, independent of any live preview.
        let recorded = project
            && value["project_revision"].is_u64()
            && value["current"] == false
            && value["identity"]["state"].is_string()
            && value["identity"]["revision"].is_u64()
            && value["identity"]["solve"].is_string();
        let solve = match (source["solve"].as_str(), source["revision"].as_u64()) {
            (Some(job), Some(revision))
                if !recorded && source["state"].is_string() && value["current"].is_boolean() =>
            {
                Some((job.to_owned(), revision))
            }
            _ => None,
        };
        // Why: A quoted 8 KiB fragment can double. Keep its growing packet buffer and cursor beside the full text.
        let packet = |length| {
            if length < MAX_TEXT_BYTES / 3 {
                0
            } else {
                MAX_TEXT_BYTES as u64
            }
        };
        let (text, held) = match reply.into_text(packet) {
            Ok(encoded) => encoded,
            Err(reason) => return ToolOutput::failure(reason),
        };
        self.send(name, item, text, solve, held)
    }

    fn send(
        &mut self,
        name: &str,
        item: &str,
        text: String,
        solve: Option<(String, u64)>,
        held: Option<swbpipe_app::Reservation>,
    ) -> ToolOutput {
        // Why: The encoded MCP result quotes this text again and includes the caller's request ID.
        if text.len() < MAX_TEXT_BYTES / 3 {
            return ToolOutput::text(text);
        }
        self.0 = Some(Answer {
            _held: held,
            name: name.into(),
            text,
            offset: 0,
            item: item.to_owned(),
            solve,
        });
        self.advance()
    }
    pub fn pending_solve(&self) -> Option<(&str, u64)> {
        let (job, revision) = self.0.as_ref()?.solve.as_ref()?;
        Some((job, *revision))
    }
    pub fn continuation(&mut self, name: &str, next: &str) -> ToolOutput {
        if !self
            .0
            .as_ref()
            .is_some_and(|a| a.name == name && a.cursor() == next)
        {
            return ToolOutput::failure(
                "This page belongs to another reply or has already been read.",
            );
        }
        self.advance()
    }
    fn advance(&mut self) -> ToolOutput {
        let response = self.0.as_mut().unwrap();
        // Why: A JSON string nested inside another can quadruple a run of backslashes.
        let end = response
            .text
            .floor_char_boundary((response.offset + MAX_TEXT_BYTES / 8).min(response.text.len()));
        let fragment = &response.text[response.offset..end];
        let more = end < response.text.len();
        response.offset = end;
        let cursor = more.then(|| response.cursor());
        let packet = serde_json::to_string(&Packet {
            swbpipe_page: Page {
                text: fragment,
                next: cursor,
            },
        })
        .unwrap();
        let output = ToolOutput::text(packet);
        if !more {
            self.0 = None;
        }
        output
    }
}

impl Answer {
    fn cursor(&self) -> String {
        format!("{}@{}", self.item, self.offset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chirality_engine_core::api::ToolContent;
    use serde_json::Value;

    fn text(answer: &ToolOutput) -> &str {
        let [ToolContent::Text(text)] = answer.content.as_slice() else {
            panic!("expected one text value")
        };
        text
    }

    #[cfg(feature = "scripted-memory")]
    impl Replies {
        pub(crate) fn trial_page(
            &mut self,
            grant: &swbpipe_app::MemoryGrant,
            size: usize,
        ) -> ToolOutput {
            let reservation = grant.reserve(size as u64 + MAX_TEXT_BYTES as u64).unwrap();
            let body = Value::String("Δ".repeat(size / 2)).to_string();
            self.send("read_project_history", "one", body, None, Some(reservation))
        }
    }

    #[cfg(feature = "scripted-memory")]
    #[test]
    fn only_a_pending_answer_keeps_the_project_reservation() {
        let memory = swbpipe_app::ScriptedMemory::new(1 << 20);
        let grant = memory.grant();
        let other = grant.reserve(1024).unwrap();
        let mut replies = Replies::default();
        let name = "read_project_history";
        assert!(replies.trial_page(&grant, 40).success);
        assert_eq!(memory.reserved_bytes(), other.bytes());
        for (replace, size, expected_pages) in [
            (true, MAX_TEXT_BYTES, 1),
            (false, MAX_TEXT_BYTES, 9),
            (false, 12 * MAX_TEXT_BYTES, 97),
        ] {
            let mut output = replies.trial_page(&grant, size);
            let mut pages = 0;
            loop {
                pages += 1;
                let packet: Value = serde_json::from_str(text(&output)).unwrap();
                let Some(cursor) = packet["swbpipe_page"]["next"].as_str() else {
                    break;
                };
                assert_eq!(
                    memory.reserved_bytes(),
                    other.bytes() + (size + MAX_TEXT_BYTES) as u64
                );
                assert!(!replies.continuation("read_project_page", cursor).success);
                if replace {
                    assert!(replies.start(name, "two", Value::Null, true).success);
                    assert!(!replies.continuation(name, cursor).success);
                    break;
                }
                output = replies.continuation(name, cursor);
                assert!(output.success);
            }
            assert_eq!(pages, expected_pages);
            assert_eq!(memory.reserved_bytes(), other.bytes());
        }
        assert!(replies.trial_page(&grant, MAX_TEXT_BYTES).success);
        drop(replies);
        assert_eq!(memory.reserved_bytes(), other.bytes());
    }

    #[test]
    fn a_reply_at_the_cutoff_is_paged_and_the_last_page_releases_the_stored_answer() {
        let mut pending = Replies::default();
        let content = |size| Value::String("x".repeat(size - 2));
        let edge = MAX_TEXT_BYTES / 3;
        let ordinary = pending.start("read", "one", content(edge - 1), false);
        assert!(ordinary.success);
        assert_eq!(text(&ordinary), content(edge - 1).to_string());
        let mut output = pending.start("read", "two", content(edge), false);
        let mut parts = Vec::new();
        loop {
            assert!(output.success);
            let packet: Value = serde_json::from_str(text(&output)).unwrap();
            parts.push(packet["swbpipe_page"]["text"].as_str().unwrap().to_owned());
            let Some(next) = packet["swbpipe_page"]["next"].as_str() else {
                break;
            };
            assert!(pending.0.is_some());
            output = pending.continuation("read", next);
        }
        assert_eq!(parts.len(), 3);
        assert_eq!(parts.concat(), content(edge).to_string());
        assert!(pending.0.is_none());
        let stale = pending.continuation("read", &format!("two@{edge}"));
        assert!(!stale.success);
        assert_eq!(
            text(&stale),
            "This page belongs to another reply or has already been read."
        );
    }

    #[test]
    fn a_paged_solve_keeps_its_identity_even_when_it_is_no_longer_current() {
        let mut pending = Replies::default();
        let identity = serde_json::json!({"solve":"job","revision":3,"state":"original"});
        for mut answer in [identity.clone(), serde_json::json!({"identity":identity})] {
            answer["current"] = Value::Bool(false);
            answer["data"] = Value::String("x".repeat(MAX_TEXT_BYTES));
            pending.start("read", "one", answer, false);
            assert_eq!(pending.pending_solve(), Some(("job", 3)));
        }
        let input =
            serde_json::json!({"solve":"job","revision":3,"note":"x".repeat(MAX_TEXT_BYTES)});
        pending.start("echo", "two", input, false);
        assert!(pending.pending_solve().is_none());
    }

    #[test]
    fn long_recorded_warning_lists_continue_without_a_live_preview() {
        let mut replies = Replies::default();
        let body = serde_json::json!({
            "identity":{"solve":"earlier","revision":1,"state":"saved"},
            "project_revision":3,"current":false,
            "warnings_of_no_case":["W".repeat(MAX_TEXT_BYTES)]
        });
        let name = "read_project_warnings";
        let mut part = replies.start(name, "one", body.clone(), true);
        let mut answer = String::new();
        loop {
            assert!(replies.pending_solve().is_none());
            let packet: Value = serde_json::from_str(text(&part)).unwrap();
            answer.push_str(packet["swbpipe_page"]["text"].as_str().unwrap());
            let Some(next) = packet["swbpipe_page"]["next"].as_str() else {
                break;
            };
            assert!(!replies.continuation("read_project_page", next).success);
            part = replies.continuation(name, next);
        }
        assert_eq!(answer, body.to_string());
    }

    #[test]
    fn a_short_reply_replaces_a_partly_read_long_one() {
        let mut pending = Replies::default();
        let first = pending.start(
            "report",
            "one",
            Value::String("x".repeat(MAX_TEXT_BYTES)),
            false,
        );
        let body: Value = serde_json::from_str(text(&first)).unwrap();
        let cursor = body["swbpipe_page"]["next"].as_str().unwrap();
        assert_eq!(
            text(&pending.start("report", "two", Value::Bool(true), false)),
            "true"
        );
        assert!(pending.0.is_none());
        assert!(!pending.continuation("report", cursor).success);
    }
}
