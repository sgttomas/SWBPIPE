//! The route rule behind `open_pipe_stress_export_decision::ContentRule`: the summary decision a
//! native caller binds to the bytes it decided.

use open_pipe_stress_export_decision::{
    BlockingFinding, Content, ContentRule, FindingCount, ReasonCode, RouteRequest, RuleError, SummaryDecision, WithheldReason,
};

use crate::record::Records;
use crate::vocab::{finding_class, Action};
use crate::control_route;

/// This rule's revision. It is raised by any change that can alter the presence, contents or
/// order of a finding (the interface's `ContentRule::rule_revision`). The order of findings
/// changed while this crate was under review in pull request 633 (decoded objects came to be
/// walked in UTF-16 order), before anything called the rule; nothing has ever been decided under
/// an earlier form, so the revision is 1 at first merge. From then on every such change raises
/// it.
pub const RULE_REVISION: &str = "swbpipe-export-control/route-rule/1";

/// The generic route exporter as a [`ContentRule`]. It refuses the `user_released_report`
/// context and the user-release route. Route admission is the caller's, before it asks.
#[derive(Debug, Clone, Copy, Default)]
pub struct RouteRule;

impl ContentRule for RouteRule {
    fn rule_revision(&self) -> &'static str {
        RULE_REVISION
    }

    fn decide_summary(&self, content: Content<'_>, request: &RouteRequest<'_>, blocking_bound: usize) -> Result<SummaryDecision, RuleError> {
        let controlled = control_route(content, request, Records::Blocking(blocking_bound), false)?;
        let withheld_reason = if controlled.decisions_block {
            Some(WithheldReason::DecisionBlocked)
        } else if controlled.materialization_withheld {
            Some(WithheldReason::LosslessMaterializationWithheld)
        } else if controlled.controlled_copy_differs {
            Some(WithheldReason::ControlledCopyDiffers)
        } else {
            None
        };
        let mut finding_counts: Vec<FindingCount> = ReasonCode::ALL
            .iter()
            .filter_map(|reason| {
                let count: u64 = Action::ALL.iter().filter(|action| **action != Action::Include).map(|action| controlled.tally.count(*action, *reason)).sum();
                (count > 0).then(|| FindingCount { code: *reason, class: finding_class(*reason), count })
            })
            .collect();
        finding_counts.sort_by(|a, b| a.summary_order(b));
        Ok(SummaryDecision {
            route_id: request.route_id.to_owned(),
            export_context: request.export_context,
            explicit_local_private_intent: request.explicit_local_private_intent,
            rule_revision: RULE_REVISION.to_owned(),
            withheld: withheld_reason.is_some(),
            withheld_reason,
            decision_total: controlled.summary.decision_count,
            finding_counts,
            blocking_findings: controlled
                .blocking_records()
                .map(|record| BlockingFinding { reason_code: record.reason_code, path: record.path.clone() })
                .collect(),
            blocking_finding_total: controlled.summary.blocking_count,
        })
    }
}
