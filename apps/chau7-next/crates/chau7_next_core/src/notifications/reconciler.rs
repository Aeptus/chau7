//! Deterministic session attention transitions, ported from current Swift.
//! Precise sessions sharing a directory remain independent; ambiguous directory
//! evidence never merges their authoritative state.
use super::{
    adapters::AcceptedEvent,
    observation::{Alias, Lifecycle, Observation, SourceClass, State},
};
use crate::ai::event::{AiEvent, AiEventReliability};
use chrono::{DateTime, Duration, Utc};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use uuid::Uuid;

pub const TERMINAL_REPEAT_WINDOW: Duration = Duration::seconds(10);
pub const RECORD_RETENTION: Duration = Duration::minutes(30);
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Emit,
    Drop { reason: String },
}
#[derive(Debug, Clone)]
struct Record {
    aliases: BTreeSet<Alias>,
    state: State,
    pending: BTreeSet<State>,
    strength: u16,
    updated: DateTime<Utc>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawTransition {
    pub ended_wait: bool,
}

#[derive(Debug)]
pub struct Reconciler {
    records: BTreeMap<String, Record>,
    by_alias: BTreeMap<String, BTreeSet<String>>,
    pub stronger_replacement_window: Duration,
    pub terminal_repeat_window: Duration,
    pub retention: Duration,
}
impl Default for Reconciler {
    fn default() -> Self {
        Self {
            records: BTreeMap::new(),
            by_alias: BTreeMap::new(),
            stronger_replacement_window: Duration::milliseconds(250),
            terminal_repeat_window: TERMINAL_REPEAT_WINDOW,
            retention: RECORD_RETENTION,
        }
    }
}
impl Reconciler {
    pub fn reset(&mut self) {
        self.records.clear();
        self.by_alias.clear();
    }
    /// Record activity once and report whether it invalidates a persistent
    /// waiting style. Explicit resolutions require session or tab identity.
    pub fn observe_raw(&mut self, event: &AiEvent, now: DateTime<Utc>) -> Option<RawTransition> {
        let (mut o, lifecycle) = Observation::lifecycle(event, now)?;
        self.prune(now);
        if self.ambiguous(&o) {
            return None;
        }
        let previous = self.matching_record(&o);
        let authoritative = event.reliability == AiEventReliability::Authoritative;
        let resets_session =
            authoritative && matches!(lifecycle, Lifecycle::TurnStarted | Lifecycle::SessionEnded);
        if lifecycle == Lifecycle::SessionEnded && !authoritative {
            return None;
        }
        let resolved = match lifecycle {
            Lifecycle::Resolved(state) => Some(state),
            _ => None,
        };
        if let Some(resolved) = resolved {
            // A late resolution may arrive with no record. If a record exists,
            // it must contain this kind of wait before we change its state.
            if !authoritative
                || previous.is_some_and(|record| {
                    record.state != resolved && !record.pending.contains(&resolved)
                })
            {
                return None;
            }
        } else if previous.is_some_and(|record| {
            let weak_identity = o.aliases.iter().all(|alias| alias.scope >= 2);
            if resets_session {
                weak_identity && !record.pending.is_empty()
            } else {
                !record.pending.is_empty()
                    || record.state.terminal()
                    || (record.state.interactive()
                        && (!authoritative || record.state != State::WaitingForInput))
            }
        }) {
            return None;
        }
        let ended_wait = resolved.is_some()
            || resets_session
            || (authoritative
                && previous.is_some_and(|record| {
                    matches!(record.state, State::WaitingForInput | State::Idle)
                }));
        let key = self.merge(&mut o);
        let mut r = self.records.remove(&key).unwrap_or_else(|| Self::blank(&o));
        r.aliases.extend(o.aliases.clone());
        if let Some(resolved) = resolved {
            r.pending.remove(&resolved);
        } else if resets_session {
            r.pending.clear();
        }
        r.state = r.pending.last().copied().unwrap_or(o.state);
        r.strength = o.strength();
        r.updated = now;
        self.store(key, r);
        Some(RawTransition {
            ended_wait: ended_wait
                && !event
                    .tab_id
                    .is_some_and(|tab| self.has_pending_tab_wait(tab)),
        })
    }

    pub fn reconcile(&mut self, accepted: &AcceptedEvent, now: DateTime<Utc>) -> Decision {
        let Some(mut o) =
            Observation::notification(&accepted.shared_event, accepted.canonical_event.kind, now)
        else {
            return Decision::Emit;
        };
        self.prune(now);
        if self.ambiguous(&o) {
            return Decision::Drop {
                reason: "Ambiguous weak identity spans distinct provider sessions".into(),
            };
        }
        let key = self.merge(&mut o);
        let mut r = self.records.remove(&key).unwrap_or_else(|| Self::blank(&o));
        let (emit, update, reason) = self.transition(&o, &r);
        r.aliases.extend(o.aliases.clone());
        if o.reliability == AiEventReliability::Authoritative && Self::tracked_prompt(o.state) {
            r.pending.insert(o.state);
        }
        if update {
            if o.state.terminal() {
                r.pending.clear();
            }
            r.state = o.state;
            r.strength = o.strength();
            r.updated = now;
        }
        self.store(key, r);
        if emit {
            Decision::Emit
        } else {
            Decision::Drop {
                reason: reason.into(),
            }
        }
    }
    /// Recheck queued/retrying delivery against the current session state.
    /// A prompt superseded by completion, or completion superseded by the next
    /// running turn, cannot apply stale style after its coalescing delay.
    pub fn is_relevant(&self, event: &AiEvent, now: DateTime<Utc>) -> bool {
        let kind = super::delivery::semantic_kind(event);
        let Some(observation) = Observation::notification(event, kind, now) else {
            return true;
        };
        !self.ambiguous(&observation)
            && self.matching_record(&observation).is_none_or(|record| {
                record.pending.contains(&observation.state)
                    || record.state == observation.state
                    || (!Self::retains_pending(record) && now - record.updated > self.retention)
            })
    }

    /// A tab remains highlighted while any of its panes has an open request.
    pub fn has_pending_tab_wait(&self, tab: Uuid) -> bool {
        let tab = tab.to_string();
        self.records.values().any(|record| {
            !record.pending.is_empty()
                && record
                    .aliases
                    .iter()
                    .any(|alias| alias.scope == 1 && alias.value == tab)
        })
    }

    pub fn forget_closed_tabs(&mut self, live_tabs: impl IntoIterator<Item = Uuid>) {
        let live_tabs: HashSet<_> = live_tabs.into_iter().map(|tab| tab.to_string()).collect();
        self.retain_records(|record| {
            let mut tabs = record
                .aliases
                .iter()
                .filter(|alias| alias.scope == 1)
                .peekable();
            tabs.peek().is_none() || tabs.any(|alias| live_tabs.contains(&alias.value))
        });
    }

    fn tracked_prompt(state: State) -> bool {
        matches!(state, State::InputRequested | State::PermissionRequired)
    }

    fn retains_pending(record: &Record) -> bool {
        !record.pending.is_empty() && record.aliases.iter().any(|alias| alias.scope == 1)
    }

    fn matching_record(&self, observation: &Observation) -> Option<&Record> {
        let keys: BTreeSet<_> = observation
            .aliases
            .iter()
            .filter_map(|alias| self.by_alias.get(&alias.key()))
            .flatten()
            .filter(|key| {
                self.records
                    .get(*key)
                    .is_some_and(|record| Self::compatible(observation, record))
            })
            .collect();
        if keys.len() != 1 {
            return None;
        }
        self.records.get(*keys.first()?)
    }

    fn blank(o: &Observation) -> Record {
        Record {
            aliases: o.aliases.clone(),
            state: State::Unknown,
            pending: BTreeSet::new(),
            strength: 0,
            updated: o.timestamp,
        }
    }
    fn transition(&self, o: &Observation, r: &Record) -> (bool, bool, &'static str) {
        if r.state == State::Unknown {
            return (true, true, "first session observation");
        }
        if r.state.terminal() {
            if o.state.interactive()
                && (o.reliability == AiEventReliability::Authoritative
                    || o.timestamp - r.updated > self.terminal_repeat_window)
            {
                return (
                    true,
                    true,
                    "reopened terminal session for interactive attention",
                );
            }
            if o.state.terminal() {
                if o.state == r.state {
                    return self.same(o, r, "duplicate terminal session state");
                }
                if o.state == State::Failed && o.strength() >= r.strength {
                    return (true, true, "failure supersedes reported completion");
                }
                if o.state == State::Finished && o.strength() > r.strength {
                    return (true, true, "stronger terminal session state");
                }
                return (false, false, "stale weaker terminal session state");
            }
            return (false, false, "same-turn post-terminal session state");
        }
        if o.state == r.state {
            return self.same(o, r, "duplicate session state");
        }
        if (r.state == State::InputRequested || r.pending.contains(&State::InputRequested))
            && o.state == State::Finished
        {
            return (false, false, "structured question still awaits an answer");
        }
        if !r.pending.is_empty()
            && (o.state == State::Idle
                || (o.state.terminal() && o.reliability != AiEventReliability::Authoritative))
        {
            return (false, false, "open request still needs an answer");
        }
        if r.state.interactive()
            && o.state.interactive()
            && o.state.specificity() <= r.state.specificity()
            && o.strength() <= r.strength
        {
            return (false, false, "weaker duplicate interactive session state");
        }
        if o.state == State::Idle
            && r.state.interactive()
            && o.reliability != AiEventReliability::Authoritative
        {
            return (
                false,
                false,
                "ignored fallback idle while session still needs attention",
            );
        }
        (true, true, "session state transition")
    }
    fn same(
        &self,
        o: &Observation,
        r: &Record,
        reason: &'static str,
    ) -> (bool, bool, &'static str) {
        if o.strength() == r.strength
            && o.state.terminal()
            && o.reliability == AiEventReliability::Authoritative
            && matches!(o.class, SourceClass::Runtime | SourceClass::ProviderHook)
            && o.timestamp - r.updated > self.terminal_repeat_window
        {
            return (true, true, "repeated terminal session state");
        }
        if o.strength() <= r.strength {
            return (false, false, reason);
        }
        if o.timestamp - r.updated <= self.stronger_replacement_window {
            (true, true, "stronger session state replacement")
        } else {
            (
                false,
                true,
                "updated stronger duplicate without re-notifying",
            )
        }
    }
    fn compatible(o: &Observation, r: &Record) -> bool {
        for scope in [0, 1] {
            let incoming: BTreeSet<_> = o.aliases.iter().filter(|a| a.scope == scope).collect();
            let known: BTreeSet<_> = r.aliases.iter().filter(|a| a.scope == scope).collect();
            if !incoming.is_empty() && !known.is_empty() && incoming.is_disjoint(&known) {
                if scope == 1
                    && o.aliases
                        .iter()
                        .any(|a| a.scope == 0 && r.aliases.contains(a))
                {
                    continue;
                }
                return false;
            }
        }
        true
    }
    fn ambiguous(&self, observation: &Observation) -> bool {
        if observation.aliases.iter().any(|alias| alias.scope == 0) {
            return false;
        }
        let sessions: BTreeSet<_> = observation
            .aliases
            .iter()
            .filter_map(|alias| self.by_alias.get(&alias.key()))
            .flatten()
            .filter_map(|key| self.records.get(key))
            .filter(|record| Self::compatible(observation, record))
            .flat_map(|record| record.aliases.iter().filter(|alias| alias.scope == 0))
            .collect();
        sessions.len() > 1
    }

    fn merge(&mut self, o: &mut Observation) -> String {
        let mut linked: BTreeSet<String> = o
            .aliases
            .iter()
            .filter_map(|a| self.by_alias.get(&a.key()))
            .flatten()
            .filter(|key| {
                self.records
                    .get(*key)
                    .is_some_and(|r| Self::compatible(o, r))
            })
            .cloned()
            .collect();
        if o.aliases.iter().all(|a| a.scope >= 2) && linked.len() > 1 {
            o.aliases.retain(|a| a.scope != 2);
            linked.clear();
            return o.event_key.clone();
        }
        if linked.is_empty() {
            return o.primary_key();
        }
        let mut aliases = o.aliases.clone();
        let mut records = Vec::new();
        let mut pending = BTreeSet::new();
        for key in &linked {
            if let Some(r) = self.records.remove(key) {
                aliases.extend(r.aliases.clone());
                pending.extend(r.pending.iter().copied());
                records.push(r)
            }
        }
        let key = aliases
            .first()
            .map(Alias::key)
            .unwrap_or_else(|| o.event_key.clone());
        let selected = records
            .into_iter()
            .max_by(|a, b| {
                a.updated
                    .cmp(&b.updated)
                    .then(a.strength.cmp(&b.strength))
                    .then_with(|| b.state.name().cmp(a.state.name()))
            })
            .unwrap();
        for mapped in self.by_alias.values_mut() {
            mapped.retain(|k| !linked.contains(k));
        }
        self.store(
            key.clone(),
            Record {
                aliases,
                pending,
                ..selected
            },
        );
        key
    }
    fn store(&mut self, key: String, r: Record) {
        for a in &r.aliases {
            self.by_alias
                .entry(a.key())
                .or_default()
                .insert(key.clone());
        }
        self.records.insert(key, r);
    }
    fn prune(&mut self, now: DateTime<Utc>) {
        let retention = self.retention;
        self.retain_records(|r| now - r.updated <= retention || Self::retains_pending(r));
    }

    fn retain_records(&mut self, mut keep: impl FnMut(&Record) -> bool) {
        self.records.retain(|_, record| keep(record));
        self.by_alias.retain(|_, keys| {
            keys.retain(|k| self.records.contains_key(k));
            !keys.is_empty()
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ai::event::AiEventSource,
        notifications::{
            adapters::{self, IngressDecision},
            canonical::NotificationSemanticKind as K,
        },
    };
    fn base() -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000, 0).unwrap()
    }
    fn event(kind: &str, reliability: AiEventReliability) -> AiEvent {
        let mut e = AiEvent::new(
            AiEventSource::codex(),
            kind,
            "Codex",
            "Completed",
            "old timestamp",
        );
        e.reliability = reliability;
        e.session_id = Some("session".into());
        e.tab_id = Some(uuid::Uuid::nil());
        e
    }
    fn accepted(e: &AiEvent) -> AcceptedEvent {
        match adapters::ingest(e) {
            IngressDecision::Accept(a) => a,
            IngressDecision::Drop { reason } => panic!("{reason}"),
        }
    }
    fn emits(r: &mut Reconciler, e: &AiEvent, seconds: i64) -> bool {
        r.reconcile(&accepted(e), base() + Duration::seconds(seconds)) == Decision::Emit
    }
    fn raw(kind: &str, reliability: AiEventReliability) -> AiEvent {
        let mut e = event(kind, reliability);
        e.raw_type = Some(kind.into());
        e
    }
    #[test]
    fn new_turn_ends_any_wait_and_tool_activity_only_a_wait_for_the_next_message() {
        let mut r = Reconciler::default();
        let authoritative = AiEventReliability::Authoritative;
        assert!(emits(&mut r, &event("waiting_input", authoritative), 0));
        let now = base() + Duration::seconds(1);
        for kind in ["tool_start", "user_prompt", "turn_started"] {
            let mut waiting = Reconciler::default();
            assert!(emits(
                &mut waiting,
                &event("waiting_input", authoritative),
                0
            ));
            assert!(
                waiting
                    .observe_raw(&raw(kind, authoritative), now)
                    .unwrap()
                    .ended_wait
            );
        }
        assert!(
            r.observe_raw(&raw("tool_start", AiEventReliability::Fallback), now)
                .is_none()
        );
        assert!(
            r.observe_raw(&raw("tool_complete", authoritative), now)
                .is_none()
        );

        let mut r = Reconciler::default();
        assert!(emits(&mut r, &event("permission", authoritative), 0));
        assert!(
            r.observe_raw(&raw("tool_start", authoritative), now)
                .is_none()
        );
        assert!(
            r.observe_raw(&raw("user_prompt", authoritative), now)
                .unwrap()
                .ended_wait
        );
    }

    #[test]
    fn exact_approval_resolution_invalidates_queued_badge_and_rejects_unrelated_evidence() {
        let mut r = Reconciler::default();
        let authoritative = AiEventReliability::Authoritative;
        let approval = event("permission", authoritative);
        assert!(emits(&mut r, &approval, 0));
        let now = base() + Duration::seconds(1);
        let resolved = raw("approval_resolved", authoritative);
        let mut directory_only = resolved.clone();
        directory_only.session_id = None;
        directory_only.tab_id = None;
        directory_only.directory = Some("/repo".into());
        assert!(r.observe_raw(&directory_only, now).is_none());
        assert!(
            r.observe_raw(&raw("user_input_resolved", authoritative), now)
                .is_none()
        );
        assert!(
            r.observe_raw(
                &raw("permission_resolved", AiEventReliability::Fallback),
                now
            )
            .is_none()
        );
        assert!(r.is_relevant(&approval, now));
        assert!(r.observe_raw(&resolved, now).unwrap().ended_wait);
        assert!(!r.is_relevant(&approval, now));
    }

    #[test]
    fn approval_resolution_leaves_another_sessions_badge_on_the_same_tab() {
        let mut r = Reconciler::default();
        let authoritative = AiEventReliability::Authoritative;
        let approval = event("permission", authoritative);
        let mut question = raw("user_input_requested", authoritative);
        question.session_id = Some("other-pane".into());
        assert!(emits(&mut r, &approval, 0));
        assert!(emits(&mut r, &question, 1));
        let now = base() + Duration::seconds(2);
        let resolved = raw("approval_resolved", authoritative);
        assert!(!r.observe_raw(&resolved, now).unwrap().ended_wait);
        assert!(!r.is_relevant(&approval, now));
        assert!(r.is_relevant(&question, now));
    }

    #[test]
    fn resolving_overlapping_requests_in_either_order_clears_only_the_last() {
        let authoritative = AiEventReliability::Authoritative;
        let approval = event("permission", authoritative);
        let question = raw("user_input_requested", authoritative);
        for (first, last, remaining) in [
            ("approval_resolved", "user_input_resolved", &question),
            ("user_input_resolved", "approval_resolved", &approval),
        ] {
            let mut r = Reconciler::default();
            assert!(emits(&mut r, &approval, 0));
            // Even a less prominent question remains pending.
            assert!(!emits(&mut r, &question, 1));
            let now = base() + Duration::seconds(2);
            assert!(
                !r.observe_raw(&raw(first, authoritative), now)
                    .unwrap()
                    .ended_wait
            );
            assert!(r.is_relevant(remaining, now));
            assert!(
                r.observe_raw(&raw(last, authoritative), now)
                    .unwrap()
                    .ended_wait
            );
            assert!(!r.has_pending_tab_wait(uuid::Uuid::nil()));
        }
    }

    #[test]
    fn a_new_turn_or_completion_in_another_pane_cannot_clear_a_long_wait() {
        let mut r = Reconciler::default();
        let authoritative = AiEventReliability::Authoritative;
        let question = raw("user_input_requested", authoritative);
        assert!(emits(&mut r, &question, 0));
        let now = base() + RECORD_RETENTION + Duration::seconds(1);
        let mut started = raw("turn_started", authoritative);
        started.session_id = Some("other-pane".into());
        assert!(!r.observe_raw(&started, now).unwrap().ended_wait);
        let mut finished = event("finished", authoritative);
        finished.session_id = started.session_id;
        assert_eq!(r.reconcile(&accepted(&finished), now), Decision::Emit);
        assert!(r.has_pending_tab_wait(uuid::Uuid::nil()));
        r.forget_closed_tabs([]);
        assert!(!r.has_pending_tab_wait(uuid::Uuid::nil()));
    }

    #[test]
    fn exact_session_exit_clears_its_pending_requests() {
        let mut r = Reconciler::default();
        let authoritative = AiEventReliability::Authoritative;
        assert!(emits(
            &mut r,
            &raw("user_input_requested", authoritative),
            0
        ));
        let now = base() + Duration::seconds(1);
        assert!(
            r.observe_raw(&raw("session_end", authoritative), now)
                .unwrap()
                .ended_wait
        );
        assert!(!r.has_pending_tab_wait(uuid::Uuid::nil()));
    }

    #[test]
    fn late_resolution_clears_a_badge_after_the_normal_retention_window() {
        let mut r = Reconciler::default();
        let authoritative = AiEventReliability::Authoritative;
        let question = raw("user_input_requested", authoritative);
        assert!(emits(&mut r, &question, 0));
        let now = base() + RECORD_RETENTION + Duration::seconds(1);
        let answer = raw("user_input_resolved", authoritative);
        assert!(r.observe_raw(&answer, now).unwrap().ended_wait);
        assert!(!r.is_relevant(&question, now));
    }

    #[test]
    fn structured_question_survives_background_work_and_completion_until_answered() {
        let mut r = Reconciler::default();
        let authoritative = AiEventReliability::Authoritative;
        let question = raw("user_input_requested", authoritative);
        let queued = accepted(&question);
        assert!(emits(&mut r, &question, 0));
        let now = base() + Duration::seconds(1);
        let tool = raw("tool_start", authoritative);
        assert!(r.observe_raw(&tool, now).is_none());
        assert!(!emits(&mut r, &event("finished", authoritative), 2));
        assert!(r.is_relevant(&queued.shared_event, now));

        let answer = raw("user_input_resolved", authoritative);
        let now = base() + Duration::seconds(3);
        assert!(r.observe_raw(&answer, now).unwrap().ended_wait);
        assert!(!r.is_relevant(&queued.shared_event, now));
        assert!(r.observe_raw(&answer, now).is_none());
        assert!(emits(&mut r, &event("finished", authoritative), 4));
    }

    #[test]
    fn equal_authority_failure_wins_in_either_terminal_event_order() {
        let authoritative = AiEventReliability::Authoritative;
        let finished = event("finished", authoritative);
        let failed = event("response_failed", authoritative);
        for (first, second, second_emits) in
            [(&finished, &failed, true), (&failed, &finished, false)]
        {
            let mut r = Reconciler::default();
            assert!(emits(&mut r, first, 0));
            assert_eq!(emits(&mut r, second, 1), second_emits);
            let now = base() + Duration::seconds(2);
            assert!(r.is_relevant(&accepted(&failed).shared_event, now));
            assert!(!r.is_relevant(&accepted(&finished).shared_event, now));
            assert!(
                r.observe_raw(&raw("turn_started", authoritative), now)
                    .is_some()
            );
            assert!(emits(&mut r, &finished, 3));
        }
    }

    #[test]
    fn duplicate_terminal_and_later_provider_turn_completion() {
        let mut r = Reconciler::default();
        let e = event("finished", AiEventReliability::Authoritative);
        assert!(emits(&mut r, &e, 0));
        assert!(!emits(&mut r, &e, 10));
        assert!(emits(&mut r, &e, 11));
    }
    #[test]
    fn raw_lifecycle_reopens_without_delivering_and_keeps_processing_clock() {
        let mut r = Reconciler::default();
        let mut e = event("finished", AiEventReliability::Authoritative);
        assert!(emits(&mut r, &e, 0));
        e.raw_type = Some("user-prompt".into());
        assert!(r.observe_raw(&e, base() + Duration::seconds(1)).is_some());
        e.raw_type = None;
        assert!(emits(&mut r, &e, 2));
    }
    #[test]
    fn authoritative_interactive_reopens_but_same_turn_heuristic_does_not() {
        let mut r = Reconciler::default();
        assert!(emits(
            &mut r,
            &event("finished", AiEventReliability::Authoritative),
            0
        ));
        assert!(!emits(
            &mut r,
            &event("waiting_input", AiEventReliability::Heuristic),
            1
        ));
        assert!(emits(
            &mut r,
            &event("permission", AiEventReliability::Authoritative),
            2
        ));
    }
    #[test]
    fn later_interactive_reopens_without_provider_lifecycle() {
        let mut r = Reconciler::default();
        assert!(emits(
            &mut r,
            &event("finished", AiEventReliability::Authoritative),
            0
        ));
        assert!(emits(
            &mut r,
            &event("waiting_input", AiEventReliability::Heuristic),
            11
        ));
    }
    #[test]
    fn specific_attention_survives_weaker_prompt_and_idle() {
        let mut r = Reconciler::default();
        assert!(emits(
            &mut r,
            &event("permission", AiEventReliability::Authoritative),
            0
        ));
        assert!(!emits(
            &mut r,
            &event("waiting_input", AiEventReliability::Heuristic),
            1
        ));
        assert!(!emits(
            &mut r,
            &event("idle", AiEventReliability::Fallback),
            2
        ));
    }
    #[test]
    fn stronger_replacement_within_window_then_update_without_re_notify() {
        let mut r = Reconciler::default();
        let weak = accepted(&event("waiting_input", AiEventReliability::Heuristic));
        let strong = accepted(&event("waiting_input", AiEventReliability::Authoritative));
        assert_eq!(r.reconcile(&weak, base()), Decision::Emit);
        assert_eq!(
            r.reconcile(&strong, base() + Duration::milliseconds(250)),
            Decision::Emit
        );
        let mut r = Reconciler::default();
        r.reconcile(&weak, base());
        assert!(matches!(
            r.reconcile(&strong, base() + Duration::seconds(1)),
            Decision::Drop { .. }
        ));
        assert!(matches!(
            r.reconcile(&weak, base() + Duration::seconds(2)),
            Decision::Drop { .. }
        ));
    }
    #[test]
    fn aliases_bridge_directory_tab_and_session_records() {
        let mut r = Reconciler::default();
        let mut e = event("waiting_input", AiEventReliability::Authoritative);
        e.directory = Some("/repo".into());
        e.session_id = None;
        e.tab_id = None;
        assert!(emits(&mut r, &e, 0));
        e.tab_id = Some(uuid::Uuid::nil());
        assert!(!emits(&mut r, &e, 1));
        e.session_id = Some("session".into());
        assert!(!emits(&mut r, &e, 2));
        e.directory = None;
        e.tab_id = None;
        assert!(!emits(&mut r, &e, 3));
    }
    #[test]
    fn same_repo_distinct_sessions_and_tabs_do_not_merge() {
        let mut r = Reconciler::default();
        let mut e = event("finished", AiEventReliability::Authoritative);
        e.directory = Some("/repo".into());
        assert!(emits(&mut r, &e, 0));
        e.session_id = Some("other-session".into());
        e.tab_id = Some(uuid::Uuid::new_v4());
        assert!(emits(&mut r, &e, 1));
        e.session_id = None;
        e.tab_id = None;
        assert!(!emits(&mut r, &e, 2));
        assert_eq!(r.records.len(), 2);
    }
    #[test]
    fn weak_tab_identity_cannot_merge_sequential_precise_sessions() {
        let mut r = Reconciler::default();
        let mut e = event("finished", AiEventReliability::Authoritative);
        assert!(emits(&mut r, &e, 0));
        e.session_id = Some("next-session".into());
        assert!(emits(&mut r, &e, 1));
        e.session_id = None;
        e.event_type = "waiting_input".into();
        e.reliability = AiEventReliability::Fallback;
        assert!(!emits(&mut r, &e, 2));
        assert!(!r.is_relevant(&e, base() + Duration::seconds(3)));
        e.raw_type = Some("user_prompt".into());
        assert!(r.observe_raw(&e, base() + Duration::seconds(4)).is_none());
        assert_eq!(r.records.len(), 2);
    }

    #[test]
    fn provider_identity_and_retention_are_independent() {
        let mut r = Reconciler::default();
        let mut e = event("finished", AiEventReliability::Authoritative);
        assert!(emits(&mut r, &e, 0));
        e.source = AiEventSource::claude_code();
        e.tool = "Claude".into();
        assert!(emits(&mut r, &e, 1));
        e.source = AiEventSource::codex();
        e.tool = "Codex".into();
        assert!(emits(&mut r, &e, 1801));
    }
    #[test]
    fn tool_failed_is_stateless_between_permission_and_completion() {
        let mut r = Reconciler::default();
        assert!(emits(
            &mut r,
            &event("permission", AiEventReliability::Authoritative),
            0
        ));
        let e = event("tool_failed", AiEventReliability::Authoritative);
        let mut a = accepted(&event("finished", AiEventReliability::Authoritative));
        a.shared_event = e;
        a.canonical_event.kind = K::ToolFailed;
        assert_eq!(
            r.reconcile(&a, base() + Duration::seconds(1)),
            Decision::Emit
        );
        assert!(!emits(
            &mut r,
            &event("permission", AiEventReliability::Authoritative),
            2
        ));
        assert!(emits(
            &mut r,
            &event("finished", AiEventReliability::Authoritative),
            3
        ));
    }
    #[test]
    fn queued_attention_and_previous_turn_completion_cannot_apply_stale_style() {
        let mut r = Reconciler::default();
        let waiting = accepted(&event("permission", AiEventReliability::Authoritative));
        assert_eq!(r.reconcile(&waiting, base()), Decision::Emit);
        let done = accepted(&event("finished", AiEventReliability::Authoritative));
        assert_eq!(
            r.reconcile(&done, base() + Duration::milliseconds(100)),
            Decision::Emit
        );
        assert!(!r.is_relevant(&waiting.shared_event, base() + Duration::milliseconds(250)));
        assert!(r.is_relevant(&done.shared_event, base() + Duration::milliseconds(250)));
        let mut started = done.shared_event.clone();
        started.raw_type = Some("user_prompt".into());
        r.observe_raw(&started, base() + Duration::milliseconds(300));
        assert!(!r.is_relevant(&done.shared_event, base() + Duration::milliseconds(400)));
        assert_eq!(
            r.reconcile(&waiting, base() + Duration::milliseconds(500)),
            Decision::Emit
        );
        assert!(r.is_relevant(&waiting.shared_event, base() + Duration::milliseconds(750)));
    }

    #[test]
    fn provider_attention_scenarios_replay_deterministically() {
        let replays: serde_json::Value =
            serde_json::from_str(include_str!("attention_replays.json")).unwrap();
        assert!(replays.as_array().unwrap().len() >= 12);
        for replay in replays.as_array().unwrap() {
            let mut r = Reconciler::default();
            for fixture in replay["events"].as_array().unwrap() {
                let source = if fixture["source"] == "codex" {
                    AiEventSource::codex()
                } else {
                    AiEventSource::claude_code()
                };
                let raw = fixture["raw_type"].as_str().unwrap();
                let mut e = AiEvent::new(
                    source,
                    raw,
                    if fixture["source"] == "codex" {
                        "Codex"
                    } else {
                        "Claude"
                    },
                    fixture["message"].as_str().unwrap(),
                    "raw timestamp",
                );
                e.raw_type = Some(raw.into());
                e.notification_type = fixture["notification_type"].as_str().map(str::to_string);
                e.tab_id = Some(uuid::Uuid::nil());
                e.session_id = Some("replay-session".into());
                e.reliability = AiEventReliability::Authoritative;
                let now = base()
                    + Duration::milliseconds((fixture["offset"].as_f64().unwrap() * 1000.) as i64);
                r.observe_raw(&e, now);
                let stage = fixture["expected_stage"].as_str().unwrap();
                match adapters::ingest(&e) {
                    IngressDecision::Drop { .. } => {
                        assert_eq!(stage, "ingress_drop", "{}", replay["name"])
                    }
                    IngressDecision::Accept(a) => {
                        assert_eq!(
                            a.canonical_event.kind.raw_value(),
                            fixture["expected_kind"].as_str().unwrap(),
                            "{}",
                            replay["name"]
                        );
                        assert_eq!(
                            r.reconcile(&a, now) == Decision::Emit,
                            stage == "deliver",
                            "{}",
                            replay["name"]
                        );
                        if stage == "deliver" {
                            assert_eq!(
                                super::super::delivery::default_style_action(&a.shared_event)
                                    .and_then(|a| a.config.get("style").cloned())
                                    .as_deref(),
                                fixture["expected_style"].as_str(),
                                "{}",
                                replay["name"]
                            );
                        }
                    }
                }
            }
        }
    }
}
