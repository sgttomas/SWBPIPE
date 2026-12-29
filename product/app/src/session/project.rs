//! A completed job belongs to the project and model that started it.
use super::*;
use crate::memory_pool::Lease;
use serde::Deserialize;
use swbpipe_project_store::{CaseEnd, CaseOutcome, Memory, NewSolve, Project, Solver};
use swbpipe_results::reader::{Basis, Kinds};

impl swbpipe_project_store::Lease for Lease {
    fn shrink_to(&mut self, bytes: u64) {
        Lease::shrink_to(self, bytes);
    }
}

impl Memory for SolveJobRegistry {
    fn reserve(
        &self,
        _: &str,
        bytes: u64,
    ) -> Result<Box<dyn swbpipe_project_store::Lease>, String> {
        self.pool()
            .acquire_interactive(bytes)
            .map(|lease| Box::new(lease) as Box<dyn swbpipe_project_store::Lease>)
            .map_err(|reason| format!("{reason:?}"))
    }
}

impl<D> Open<'_, D> {
    pub(super) fn guard(&self) -> MutexGuard<'_, CloseGuard> {
        self.close.lock().unwrap()
    }

    pub(super) fn project(&mut self) -> Result<Project, String> {
        if let Some(project) = &self.project {
            return Ok(project.clone());
        }
        let project = Project::new().map_err(|error| error.to_string())?;
        self.project = Some(project.clone());
        Ok(project)
    }

    pub(super) fn publishing(
        &mut self,
        jobs: &SolveJobRegistry,
        source: &Arc<Held<Model>>,
        kinds: &Arc<Kinds>,
        writer: Author,
        mode: &str,
        project_writer: Arc<Mutex<()>>,
    ) -> Result<SolveJobRegistry, String> {
        // Why: Numerical comparisons also run translations without editable model records.
        if source.label_source().is_none() {
            return Ok(jobs.clone());
        }
        let project = self.project()?;
        let guard = Arc::clone(&self.close);
        let model = Arc::clone(source);
        let kinds = Arc::clone(kinds);
        let mode = mode.to_owned();
        let solver = match writer {
            Author::Person => Solver::Person,
            Author::Assistant => Solver::Assistant,
        };
        let memory = jobs.clone();
        // Why: Never wait for a project write while holding the session, job table or guard.
        Ok(jobs.recording(Arc::new(move |result, admit| {
            let _writer = project_writer.lock().unwrap();
            if guard.lock().unwrap().closing {
                return Err("The project has been closed.".into());
            }
            let model = model.records()?;
            result.with_reader(kinds.clone(), |table| {
                // Why: The frame grant excludes the diagnostics and case summaries held beside it.
                let bytes = summary_bytes(model, table, result.context());
                let _summary = memory
                    .reserve("the case outcomes", bytes)
                    .map_err(|e| format!("Not enough memory for the case outcomes. {e}"))?;
                let messages: Messages =
                    serde_json::from_str(result.context()).map_err(|e| e.to_string())?;
                let _copies = memory
                    .reserve("the recorded case messages", messages.copy_bytes(model))
                    .map_err(|e| {
                        format!("Not enough memory for the recorded case messages. {e}")
                    })?;
                let solve = NewSolve {
                    state: &result.state,
                    model,
                    table,
                    mode: &mode,
                    solver,
                    build: env!("CARGO_PKG_VERSION"),
                    cases: outcomes(model, table, &result.frame, &messages)?,
                };
                let mut closing = None;
                project
                    .record_solved_state_if(solve, &memory, || {
                        #[cfg(test)]
                        if let Some(observe) = &memory.before_record_commit {
                            observe();
                        }
                        let close = guard.lock().unwrap();
                        if close.closing {
                            return Err("The project has been closed.".into());
                        }
                        admit()?;
                        closing = Some(close);
                        Ok(())
                    })
                    .map_err(|e| e.to_string())?;
                closing
                    .expect("recording requires admission")
                    .changed(Work::Solve(table.identity().solve.clone()));
                Ok(())
            })
        })))
    }
}

fn case_bytes(model: &Model) -> u64 {
    let cases = model
        .records()
        .records
        .iter()
        .filter(|row| matches!(row.kind.as_str(), "case" | "combination"));
    cases.fold(0u64, |bytes, row| {
        bytes.saturating_add(1024 + 8 * row.id.len() as u64)
    })
}

fn summary_bytes(model: &Model, table: &swbpipe_results::reader::Held, context: &str) -> u64 {
    // Why: Account for the warning lookup beside the quantity groups.
    case_bytes(model)
        .saturating_add(512 * 1024)
        .saturating_add((context.len() as u64).saturating_mul(32))
        .saturating_add((table.len() as u64).saturating_mul(512))
        .saturating_add((table.bytes() as u64).saturating_mul(2))
}

#[derive(Deserialize)]
struct Messages {
    status: Option<swbpipe_model_records::records::StatusEnvelope>,
    #[serde(default)]
    diagnostics: Vec<Diagnostic>,
}

#[derive(Deserialize)]
struct Diagnostic {
    #[serde(default)]
    id: String,
    code: String,
    severity: String,
    message: String,
    #[serde(default)]
    affected_refs: Vec<String>,
}

impl Diagnostic {
    // Why: Each solver route puts the withheld combination first and its exact name in the message id.
    fn withheld_combination(&self) -> Option<&str> {
        let id = self.affected_refs.first()?;
        let (family, _) = self.id.split_once(&format!(":{}:{id}", id.len()))?;
        (self.severity == "warning" && family.contains("combination")).then_some(id)
    }
}

impl Messages {
    // Why: One document-wide blocker can be copied into every case, including all its places.
    fn copy_bytes(&self, model: &Model) -> u64 {
        let count = model
            .records()
            .records
            .iter()
            .filter(|r| matches!(r.kind.as_str(), "case" | "combination"))
            .count() as u64;
        let mut blocker = 0;
        let mut warnings = 0u64;
        for issue in &self.diagnostics {
            if issue.severity == "blocking" || issue.withheld_combination().is_some() {
                let bytes = issue
                    .affected_refs
                    .iter()
                    .fold(issue.message.len() as u64, |bytes, place| {
                        bytes.saturating_add((size_of::<String>() + place.len()) as u64)
                    });
                blocker = blocker.max(bytes);
            }
            if issue.severity == "warning" {
                // Why: Allow for each warning in the index and the recorded list of every case.
                warnings = warnings.saturating_add(256 + 2 * issue.code.len() as u64);
            }
        }
        count.saturating_mul(warnings.saturating_add(blocker))
    }

    fn missing(&self, case: &Basis, cases: &[Basis], published: bool) -> CaseEnd {
        let combination = case.ref_type == "combination";
        // Why: A combination that has results may still warn about some rows. That does not explain a failed solve.
        if combination
            && !published
            && let Some(withheld) = self
                .diagnostics
                .iter()
                .find(|d| d.withheld_combination() == Some(case.ref_id.as_str()))
        {
            return CaseEnd::NotSolved {
                reason: withheld.message.clone(),
                places: withheld.affected_refs.clone(),
            };
        }
        let mut blocking = self.diagnostics.iter().filter(|d| d.severity == "blocking");
        let named = |d: &&Diagnostic| d.affected_refs.contains(&case.ref_id);
        // Why: A blocker naming another case cannot explain this case's failure.
        let issue = blocking.clone().find(named).or_else(|| {
            blocking.find(|d| {
                !cases
                    .iter()
                    .any(|other| d.affected_refs.contains(&other.ref_id))
            })
        });
        match issue {
            Some(issue) => CaseEnd::NotSolved {
                reason: issue.message.clone(),
                places: issue.affected_refs.clone(),
            },
            None if self.diagnostics.iter().any(|d| d.severity == "blocking") => {
                CaseEnd::NotSolved {
                    reason: "Another case blocked the solve before this result could be published."
                        .into(),
                    places: vec![case.ref_id.clone()],
                }
            }
            None => CaseEnd::NotSolved {
                reason: if combination {
                    "The solve gave neither results nor a reason for this combination."
                } else {
                    "The solve gave no results for this case."
                }
                .into(),
                places: vec![case.ref_id.clone()],
            },
        }
    }
}

// Why: These outcomes stay inside publication until the store has validated every row and committed.
fn outcomes(
    model: &Model,
    table: &swbpipe_results::reader::Held,
    frame: &swbpipe_results::reader::Frame,
    context: &Messages,
) -> Result<Vec<CaseOutcome>, String> {
    let cases = case_bases(model);
    let warnings = context
        .diagnostics
        .iter()
        .filter(|d| d.severity == "warning");
    let count = warnings.clone().map(|d| d.affected_refs.len()).sum();
    if count == 0 {
        return case_outcomes(&cases, table, context, |_, _| Vec::new());
    }
    let mut links = Vec::with_capacity(count);
    for issue in warnings {
        for name in &issue.affected_refs {
            links.push((name.as_str(), issue.code.as_str()));
        }
    }
    links.sort_unstable();
    links.dedup();
    // Why: Many rows can share one id. Expand its codes only once per case.
    let mut names = vec![BTreeSet::new(); cases.len()];
    let positions: BTreeMap<_, _> = cases
        .iter()
        .enumerate()
        .map(|(i, case)| ((case.ref_type.as_str(), case.ref_id.as_str()), i))
        .collect();
    let mut assign = |name: &str, kind: &str, id: &str| {
        let start = links.partition_point(|(key, _)| *key < name);
        if links.get(start).is_some_and(|(key, _)| *key == name)
            && let Some(&index) = positions.get(&(kind, id))
        {
            names[index].insert(start);
        }
    };
    // Why: One name can identify a case directly and results of several other cases.
    for case in &cases {
        assign(&case.ref_id, &case.ref_type, &case.ref_id);
    }
    frame.visit_bases(assign)?;
    case_outcomes(&cases, table, context, |index, _| {
        let mut codes = BTreeSet::new();
        for &start in &names[index] {
            let name = links[start].0;
            for &(key, code) in &links[start..] {
                if key != name {
                    break;
                }
                codes.insert(code);
            }
        }
        codes.into_iter().map(str::to_owned).collect()
    })
}

fn case_bases(model: &Model) -> Vec<Basis> {
    model
        .records()
        .records
        .iter()
        .filter_map(|row| {
            let basis = match row.kind.as_str() {
                "case" => "load_case",
                "combination" => "combination",
                _ => return None,
            };
            Some(Basis::new(basis, &row.id))
        })
        .collect()
}

impl services::ProjectRead<'_> {
    pub(crate) fn unassigned_warnings(
        &self,
        model: &Model,
        table: &swbpipe_results::reader::Held,
    ) -> Result<BTreeSet<String>, String> {
        let _cases = self.memory
            .reserve("the recorded case names", case_bytes(model))
            .map_err(|reason| format!("Not enough memory for the recorded case names. {reason}"))?;
        table.warnings_of_no_case(&case_bases(model))
    }
}

#[cfg(test)]
impl SolveBytes {
    pub(crate) fn translated_outcomes(
        &self,
        model: &Value,
        table: &swbpipe_results::reader::Held,
    ) -> Result<Vec<CaseOutcome>, String> {
        let mut cases = Vec::new();
        for (field, kind) in [("load_cases", "load_case"), ("combinations", "combination")] {
            if let Some(entries) = model.get(field) {
                for entry in entries.as_array().ok_or("Expected case records")? {
                    cases.push(Basis::new(
                        kind,
                        entry["id"].as_str().ok_or("Missing case id")?,
                    ));
                }
            }
        }
        let messages: Messages = serde_json::from_str(self.context()).map_err(|e| e.to_string())?;
        let warnings = if messages.diagnostics.iter().any(|d| d.severity == "warning") {
            table.warnings(&cases)?
        } else {
            Default::default()
        };
        case_outcomes(&cases, table, &messages, |_, case| {
            warnings.of(case).map(String::from).collect()
        })
    }
}

fn case_outcomes(
    cases: &[Basis],
    table: &swbpipe_results::reader::Held,
    context: &Messages,
    codes: impl Fn(usize, &Basis) -> Vec<String>,
) -> Result<Vec<CaseOutcome>, String> {
    let solved = context
        .status
        .as_ref()
        .is_some_and(|status| status.mechanics == "MECHANICS_SOLVED");
    let quantities = table.case_quantities()?;
    let mut outcomes = Vec::new();
    for (index, case) in cases.iter().enumerate() {
        // Why: A withheld subtraction or range can still carry its operands' modulus basis records.
        let published = quantities.iter().any(|q| {
            q.basis.as_ref() == Some(case) && q.kind != "combination_modulus_basis_record"
        });
        let result = if !solved || !published {
            context.missing(case, cases, published)
        } else {
            let warnings = codes(index, case);
            if warnings.is_empty() {
                CaseEnd::Solved {}
            } else {
                CaseEnd::SolvedWithWarning { warnings }
            }
        };
        outcomes.push(CaseOutcome {
            basis: case.ref_type.clone(),
            id: case.ref_id.clone(),
            result,
        });
    }
    Ok(outcomes)
}

impl<D: Document + Serialize> Session<'_, D> {
    pub(super) fn read_project(
        &self,
        owner: Arc<Mutex<CloseGuard>>,
        assistant: Option<&RequestKey>,
        request: &Request,
        read: fn(services::ProjectRead<'_>, &Request) -> services::Answer,
        reply: &mut Lease,
    ) -> services::Answer {
        let check = || {
            let state = self.state();
            if !Arc::ptr_eq(&owner, &state.close) || state.guard().closing {
                return Err("The project has been closed.".to_string());
            }
            if assistant.is_some() && state.active_key() != assistant {
                return Err("The assistant request has ended.".to_string());
            }
            state.document.records()?;
            check_revision("model", request.expected.model, state.revision)?;
            Ok((state.project.clone(), state.revision))
        };
        let _writer = self.0.project_writer.lock().unwrap();
        let (project, revision) = check()?;
        let answer = read(
            services::ProjectRead {
                reply,
                project: project.as_ref(),
                revision,
                memory: &self.0.jobs,
                catalogue: self.0.list,
            },
            request,
        );
        check()?;
        answer
    }
}
