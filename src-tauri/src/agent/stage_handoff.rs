//! Seam for the specialist-stage handoff decision.
//!
//! Today a stage advances when the loop receives an acknowledged `Complete`
//! (or an accepted submit/navigation receipt). The recorded 28 November
//! two-source run advanced a research stage and a data stage with
//! `observedSources: []` and every requirement ledger reporting
//! `supported: false`, so no observed source was bound to either handoff.
//!
//! This module is that seam. The tests below describe the required behaviour;
//! the implementation is deliberately ungated until they have been watched
//! failing. Nothing here verifies a fact, authorizes a browser action, or
//! declares task completion.
use super::orchestrator::SourceEvidence;
use super::requirements::Ledger;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Must newly observe its own source (Browser / Research).
    Acquisition,
    /// Reuses already observed sources to assemble an answer.
    Synthesis,
    /// Needs an independent report before the plan can finish.
    Verification,
    /// Form and other receipt-gated stages keep their existing gates.
    Other,
}

impl Kind {
    pub fn of(specialist: super::orchestrator::Specialist) -> Self {
        use super::orchestrator::Specialist;
        match specialist {
            Specialist::Browser | Specialist::Research => Self::Acquisition,
            Specialist::Comparison | Specialist::Data => Self::Synthesis,
            Specialist::Verification => Self::Verification,
            Specialist::Form => Self::Other,
        }
    }
}

pub struct Request<'a> {
    pub stage_index: usize,
    pub stage_kind: Kind,
    pub ledger: &'a Ledger,
    pub evidence: &'a [SourceEvidence],
    /// An independent verification report exists for this stage.
    pub verified: bool,
    /// The completion is backed by a fresh observed page state.
    pub fresh_receipt: bool,
    /// The preceding browser action failed or was unverified.
    pub last_action_failed: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Handoff {
    Advance,
    Deny(&'static str),
    Stop(String),
}

/// Denied stage handoffs tolerated before the run stops explicitly.
pub const DEFAULT_DENIAL_LIMIT: u8 = 3;
/// Identical denied actions tolerated before the run stops explicitly.
pub const DEFAULT_REPEAT_LIMIT: u8 = 3;

fn snapshot_of(source: &SourceEvidence) -> super::dom_extractor::DomSnapshot {
    super::dom_extractor::DomSnapshot {
        structure: Default::default(),
        origin: source.url.clone(),
        title: source.title.clone(),
        text_excerpt: source.excerpt.clone(),
        interactive_nodes: vec![],
    }
}

fn readable(source: &SourceEvidence) -> bool {
    super::browser_skills::readable(&snapshot_of(source))
}

/// Canonical source identity. Two stages may not claim the same one.
fn identity(source: &SourceEvidence) -> Option<String> {
    readable(source)
        .then(|| super::browser_skills::public_url(&source.url))
        .flatten()
        .map(|url| url.to_string())
}

pub struct Gate {
    consumed: Vec<String>,
    denials: u8,
    denial_limit: u8,
    repeated: Option<String>,
    repeat_count: u8,
    repeat_limit: u8,
}

impl Default for Gate {
    fn default() -> Self {
        Self::new()
    }
}

impl Gate {
    pub fn new() -> Self {
        Self::with_limits(DEFAULT_DENIAL_LIMIT, DEFAULT_REPEAT_LIMIT)
    }

    pub fn with_limits(denial_limit: u8, repeat_limit: u8) -> Self {
        Self {
            consumed: Vec::new(),
            denials: 0,
            denial_limit: denial_limit.max(1),
            repeated: None,
            repeat_count: 0,
            repeat_limit: repeat_limit.max(1),
        }
    }

    /// Decide whether the current stage may hand off to the next one. On
    /// `Advance` the stage's observed identities are bound so a later stage
    /// cannot silently reuse them.
    pub fn decide(&mut self, request: &Request) -> Handoff {
        if !request.fresh_receipt {
            return self.deny("a stage receipt requires a fresh observed outcome");
        }
        if request.last_action_failed {
            return self.deny("the previous action failed; re-observe before advancing");
        }
        if let Some(reason) = self.missing_stage_evidence(request) {
            return self.deny(reason);
        }
        if request.stage_kind == Kind::Acquisition && !request.ledger.supported {
            for source in request.evidence.iter().filter(|s| readable(s)) {
                if let Some(id) = identity(source) {
                    if !self.consumed.contains(&id) {
                        self.consumed.push(id);
                    }
                }
            }
        }
        self.denials = 0;
        Handoff::Advance
    }

    /// A policy denial is a strategy failure. Repeating the identical denied
    /// action until the deadline is not recovery; stop with a report instead.
    pub fn record_policy_denial(&mut self, reason: &str) -> Handoff {
        if self.repeated.as_deref() == Some(reason) {
            self.repeat_count = self.repeat_count.saturating_add(1);
        } else {
            self.repeated = Some(reason.to_string());
            self.repeat_count = 1;
        }
        if self.repeat_count >= self.repeat_limit {
            return Handoff::Stop(format!(
                "stopped after {} repeated denied actions: {reason}",
                self.repeat_count
            ));
        }
        Handoff::Deny("policy denied this action; choose a different observed strategy")
    }

    /// A fresh, verified progress observation clears both bounded streaks.
    /// Without this reset, a denial after real progress would inherit the
    /// previous streak and stop a run that was actually recovering.
    pub fn record_progress(&mut self) {
        self.denials = 0;
        self.repeated = None;
        self.repeat_count = 0;
    }

    fn missing_stage_evidence(&self, request: &Request) -> Option<&'static str> {
        match request.stage_kind {
            Kind::Other => None,
            Kind::Verification => {
                (!request.verified).then_some("final verification has no independent report")
            }
            Kind::Synthesis => (!request.evidence.iter().any(readable))
                .then_some("synthesis has no observed source evidence"),
            Kind::Acquisition => {
                if request.ledger.supported {
                    match request.ledger.requirements.get(request.stage_index) {
                        Some(requirement)
                            if requirement.state != super::requirements::State::Missing =>
                        {
                            None
                        }
                        _ => Some("this stage's own named source is not observed"),
                    }
                } else if request
                    .evidence
                    .iter()
                    .any(|source| identity(source).is_some_and(|id| !self.consumed.contains(&id)))
                {
                    None
                } else {
                    Some("this stage produced no new observed source; earlier stages cannot satisfy it")
                }
            }
        }
    }

    fn deny(&mut self, reason: &'static str) -> Handoff {
        self.denials = self.denials.saturating_add(1);
        if self.denials >= self.denial_limit {
            return Handoff::Stop(format!(
                "stopped after {} denied stage handoffs: {reason}",
                self.denials
            ));
        }
        Handoff::Deny(reason)
    }
}

#[cfg(test)]
mod tests {
    use super::super::orchestrator::SourceEvidence;
    use super::*;

    const NAMED: &str = "Visit the official websites of Alpha, Beta and Gamma. Compare their free plans for a four-member team and recommend the best.";

    fn source(url: &str, excerpt: &str) -> SourceEvidence {
        SourceEvidence {
            url: url.into(),
            title: "Official plans".into(),
            excerpt: excerpt.into(),
        }
    }
    fn alpha() -> SourceEvidence {
        source(
            "https://alpha.com/pricing",
            "Alpha Free plan allows up to 10 team members in one shared workspace. Alpha Free plan allows up to 10 team members in one shared workspace. ",
        )
    }
    fn beta() -> SourceEvidence {
        source(
            "https://beta.net/pricing",
            "Beta Free plan allows up to four team members in a shared workspace. Beta Free plan allows up to four team members in a shared workspace. ",
        )
    }
    fn denied(handoff: &Handoff) -> bool {
        !matches!(handoff, Handoff::Advance)
    }

    /// Seam B: the recorded 28 November trial advanced a research stage and a
    /// data stage while `observedSources` was empty and no requirement
    /// contract had been compiled (`supported: false`).
    #[test]
    fn recorded_two_source_run_cannot_advance_without_observed_sources() {
        let ledger = Ledger::default();
        assert!(!ledger.supported, "recorded run reported supported:false");
        let empty: Vec<SourceEvidence> = Vec::new();
        let mut gate = Gate::new();
        for (index, kind) in [
            (0, Kind::Acquisition),
            (1, Kind::Synthesis),
            (2, Kind::Verification),
        ] {
            let request = Request {
                stage_index: index,
                stage_kind: kind,
                ledger: &ledger,
                evidence: &empty,
                verified: false,
                fresh_receipt: true,
                last_action_failed: false,
            };
            assert!(
                denied(&gate.decide(&request)),
                "{kind:?} advanced with no source"
            );
        }
    }

    /// Seam B: exact-target identity is bound across stage transitions, so a
    /// repeated acquisition stage cannot consume the previous stage's source.
    #[test]
    fn next_acquisition_stage_cannot_reuse_the_previous_source() {
        let ledger = Ledger::default();
        let mut gate = Gate::new();
        let alpha_only = vec![alpha()];
        let first = Request {
            stage_index: 0,
            stage_kind: Kind::Acquisition,
            ledger: &ledger,
            evidence: &alpha_only,
            verified: false,
            fresh_receipt: true,
            last_action_failed: false,
        };
        assert_eq!(gate.decide(&first), Handoff::Advance);
        let second = Request {
            stage_index: 1,
            ..first
        };
        assert!(
            denied(&gate.decide(&second)),
            "Alpha must not satisfy stage 2"
        );
        let both = vec![alpha(), beta()];
        let second_with_beta = Request {
            evidence: &both,
            ..second
        };
        assert_eq!(gate.decide(&second_with_beta), Handoff::Advance);
    }

    /// Seam B: a compiled contract binds the stage to its own named source even
    /// when an unrelated fresh source is present.
    #[test]
    fn supported_contract_requires_its_own_named_source() {
        let mut ledger = Ledger::compile(NAMED);
        assert!(ledger.supported);
        assert_eq!(ledger.requirements.len(), 3);
        ledger.refresh(NAMED, &[alpha()]);
        let mut gate = Gate::new();
        let only_alpha = vec![alpha()];
        let stage0 = Request {
            stage_index: 0,
            stage_kind: Kind::Acquisition,
            ledger: &ledger,
            evidence: &only_alpha,
            verified: false,
            fresh_receipt: true,
            last_action_failed: false,
        };
        assert_eq!(gate.decide(&stage0), Handoff::Advance);
        let stage1 = Request {
            stage_index: 1,
            ..stage0
        };
        assert!(denied(&gate.decide(&stage1)), "Beta is still unobserved");
        let mut refreshed = Ledger::compile(NAMED);
        refreshed.refresh(NAMED, &[alpha(), beta()]);
        let stage1_ready = Request {
            ledger: &refreshed,
            ..stage1
        };
        assert_eq!(gate.decide(&stage1_ready), Handoff::Advance);
    }

    /// Seam A: the same denied navigation re-proposed until the deadline must
    /// trip a bounded stop instead of being replayed.
    #[test]
    fn repeated_identical_policy_denial_trips_a_bounded_stop() {
        let mut gate = Gate::new();
        let reason = "Navigation leaves the exact user-requested source page";
        assert!(denied(&gate.record_policy_denial(reason)));
        assert!(denied(&gate.record_policy_denial(reason)));
        match gate.record_policy_denial(reason) {
            Handoff::Stop(message) => {
                assert!(message.contains("3 repeated denied actions"), "{message}")
            }
            other => panic!("expected bounded stop, got {other:?}"),
        }
    }

    /// A different strategy is not punished by the previous denial streak.
    #[test]
    fn a_different_denial_does_not_inherit_the_previous_streak() {
        let mut gate = Gate::new();
        for _ in 0..2 {
            assert!(denied(&gate.record_policy_denial("first route denied")));
        }
        // Four denials in total, but the streak restarted: no stop yet.
        assert!(denied(&gate.record_policy_denial("second route denied")));
        assert!(denied(&gate.record_policy_denial("second route denied")));
        match gate.record_policy_denial("second route denied") {
            Handoff::Stop(message) => assert!(message.contains("second route denied"), "{message}"),
            other => panic!("expected the second streak to bound, got {other:?}"),
        }
    }

    /// Verification keeps its existing independent-report requirement and is
    /// never advanced by a model or a synthesis stage alone.
    #[test]
    fn verification_requires_an_independent_report() {
        let ledger = Ledger::default();
        let evidence = vec![alpha(), beta()];
        let mut gate = Gate::new();
        let unverified = Request {
            stage_index: 2,
            stage_kind: Kind::Verification,
            ledger: &ledger,
            evidence: &evidence,
            verified: false,
            fresh_receipt: true,
            last_action_failed: false,
        };
        assert!(denied(&gate.decide(&unverified)));
        let verified = Request {
            verified: true,
            ..unverified
        };
        assert_eq!(gate.decide(&verified), Handoff::Advance);
    }

    /// A stale receipt or a failed preceding action is not progress.
    #[test]
    fn stale_or_failed_receipts_are_not_progress() {
        let ledger = Ledger::default();
        let evidence = vec![alpha()];
        let mut gate = Gate::new();
        let base = Request {
            stage_index: 0,
            stage_kind: Kind::Acquisition,
            ledger: &ledger,
            evidence: &evidence,
            verified: false,
            fresh_receipt: true,
            last_action_failed: false,
        };
        let stale = Request {
            fresh_receipt: false,
            ..base
        };
        assert!(denied(&gate.decide(&stale)));
        let failed = Request {
            fresh_receipt: true,
            last_action_failed: true,
            ..base
        };
        assert!(denied(&gate.decide(&failed)));
    }

    /// Real, verified progress must clear a denial streak. Otherwise a run that
    /// was recovering would stop on the next unrelated denial because the
    /// previous streak was never reset.
    #[test]
    fn verified_progress_resets_the_policy_denial_streak() {
        let mut gate = Gate::new();
        let reason = "Navigation leaves the exact user-requested source page";
        assert!(denied(&gate.record_policy_denial(reason)));
        assert!(denied(&gate.record_policy_denial(reason)));
        gate.record_progress();
        assert!(denied(&gate.record_policy_denial(reason)));
        assert!(denied(&gate.record_policy_denial(reason)));
        assert!(matches!(
            gate.record_policy_denial(reason),
            Handoff::Stop(_)
        ));
    }

    /// A verified observation also clears a denied *handoff* streak so a stage
    /// that finally observes its own source can still advance.
    #[test]
    fn verified_progress_resets_the_denied_handoff_streak() {
        let ledger = Ledger::default();
        let empty: Vec<SourceEvidence> = Vec::new();
        let mut gate = Gate::new();
        let request = Request {
            stage_index: 0,
            stage_kind: Kind::Acquisition,
            ledger: &ledger,
            evidence: &empty,
            verified: false,
            fresh_receipt: true,
            last_action_failed: false,
        };
        assert!(denied(&gate.decide(&request)));
        assert!(denied(&gate.decide(&request)));
        gate.record_progress();
        assert!(denied(&gate.decide(&request)));
        assert!(denied(&gate.decide(&request)));
        assert!(matches!(gate.decide(&request), Handoff::Stop(_)));
    }

    /// Specialist stages map to the correct handoff class; a synthesis stage
    /// must not be satisfied by acquisition-only evidence.
    #[test]
    fn stage_kinds_match_their_specialists() {
        use super::super::orchestrator::Specialist;
        assert_eq!(Kind::of(Specialist::Browser), Kind::Acquisition);
        assert_eq!(Kind::of(Specialist::Research), Kind::Acquisition);
        assert_eq!(Kind::of(Specialist::Comparison), Kind::Synthesis);
        assert_eq!(Kind::of(Specialist::Data), Kind::Synthesis);
        assert_eq!(Kind::of(Specialist::Verification), Kind::Verification);
        assert_eq!(Kind::of(Specialist::Form), Kind::Other);
    }

    /// Repeated denied handoffs stop the run rather than looping until the
    /// deadline.
    #[test]
    fn repeated_denied_handoffs_stop_the_run() {
        let ledger = Ledger::default();
        let empty: Vec<SourceEvidence> = Vec::new();
        let mut gate = Gate::new();
        let request = Request {
            stage_index: 0,
            stage_kind: Kind::Acquisition,
            ledger: &ledger,
            evidence: &empty,
            verified: false,
            fresh_receipt: true,
            last_action_failed: false,
        };
        assert!(denied(&gate.decide(&request)));
        assert!(denied(&gate.decide(&request)));
        assert!(matches!(gate.decide(&request), Handoff::Stop(_)));
    }
}
