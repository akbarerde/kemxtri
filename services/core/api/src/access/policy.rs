//! Effective-permission and MFA decisions for F01-07.
//!
//! The functions here are pure. Callers load every fact from authoritative storage
//! or a trusted adapter, then ask for a decision. A fact that is missing, malformed or
//! unproven must be given in its unproven form (inactive, empty, `None`), and every
//! unproven fact denies. The synthetic matrix in `docs/fixtures/f01-07-policy.json`
//! is run against this module by the tests below.

/// The result of one authorization question.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Decision {
    Allow,
    /// The session or account could not be tied to an active linked identity.
    DenyIdentity,
    /// The account lacks the grant, ownership, membership or assignment.
    DenyScope,
    /// The grant exists but passkey proof (or recovery state) does not allow it.
    DenyMfa,
}

impl Decision {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::DenyIdentity => "deny-identity",
            Self::DenyScope => "deny-scope",
            Self::DenyMfa => "deny-mfa",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    PurchaseRead,
    ConsoleWork,
    StudioWork,
    ActivityDraft,
    ActivityPublish,
    BankChange,
    PayoutRequest,
    GateScan,
}

impl Action {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "purchase.read" => Self::PurchaseRead,
            "console.work" => Self::ConsoleWork,
            "studio.work" => Self::StudioWork,
            "activity.draft" => Self::ActivityDraft,
            "activity.publish" => Self::ActivityPublish,
            "bank.change" => Self::BankChange,
            "payout.request" => Self::PayoutRequest,
            "gate.scan" => Self::GateScan,
            _ => return None,
        })
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::PurchaseRead => "purchase.read",
            Self::ConsoleWork => "console.work",
            Self::StudioWork => "studio.work",
            Self::ActivityDraft => "activity.draft",
            Self::ActivityPublish => "activity.publish",
            Self::BankChange => "bank.change",
            Self::PayoutRequest => "payout.request",
            Self::GateScan => "gate.scan",
        }
    }
}

/// A non-empty identifier without surrounding whitespace.
pub fn valid_id(value: &str) -> bool {
    !value.is_empty() && value == value.trim()
}

#[derive(Clone, Debug)]
pub struct Membership {
    pub approved: bool,
    pub actions: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Assignment {
    pub organizer: String,
    pub activity: String,
    pub gate: String,
    pub actions: Vec<String>,
}

/// Active facts only. Revoked memberships and assignments are simply absent.
#[derive(Clone, Debug, Default)]
pub struct Account {
    pub id: String,
    pub linked: bool,
    pub enabled: bool,
    /// Platform work grants, such as `console.work`.
    pub internal: Vec<String>,
    pub memberships: Vec<(String, Membership)>,
    pub assignments: Vec<Assignment>,
}

#[derive(Clone, Debug, Default)]
pub struct Resource {
    /// Purchase owner.
    pub user: Option<String>,
    pub organizer: Option<String>,
    pub activity: Option<String>,
    pub gate: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase {
    Active,
    VerifyOwner,
    Revoke,
    Enroll,
}

impl Phase {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::VerifyOwner => "verify-owner",
            Self::Revoke => "revoke",
            Self::Enroll => "enroll",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "active" => Self::Active,
            "verify-owner" => Self::VerifyOwner,
            "revoke" => Self::Revoke,
            "enroll" => Self::Enroll,
            _ => return None,
        })
    }
}

/// The account's recovery state. Generation 1 has no case.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccessState {
    pub user: String,
    pub generation: i64,
    pub phase: Phase,
    pub case_ref: Option<String>,
    pub case_generation: Option<i64>,
}

impl AccessState {
    pub fn initial(user: &str) -> Self {
        Self {
            user: user.to_owned(),
            generation: 1,
            phase: Phase::Active,
            case_ref: None,
            case_generation: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecoveryEvent {
    AuthorizeRecovery,
    OwnerVerified,
    SessionsAndFactorsRevoked,
    SeparatePasskeysEnrolled,
}

/// Advances the recovery state. Anything that does not match the current account,
/// case, generation and phase leaves the state unchanged.
pub fn recovery_step(
    state: &AccessState,
    event: RecoveryEvent,
    user: &str,
    case_ref: Option<&str>,
    generation: Option<i64>,
) -> AccessState {
    let (Some(case_ref), Some(generation)) = (case_ref.filter(|id| valid_id(id)), generation)
    else {
        return state.clone();
    };
    if user != state.user || generation < 1 {
        return state.clone();
    }
    let mut next = state.clone();
    if event == RecoveryEvent::AuthorizeRecovery {
        if state.phase == Phase::Active
            && state.case_ref.as_deref() != Some(case_ref)
            && state.generation.checked_add(1) == Some(generation)
        {
            next.phase = Phase::VerifyOwner;
            next.case_ref = Some(case_ref.to_owned());
            next.case_generation = Some(generation);
        }
        return next;
    }
    if state.case_ref.as_deref() != Some(case_ref) || state.case_generation != Some(generation) {
        return next;
    }
    match (state.phase, event) {
        (Phase::VerifyOwner, RecoveryEvent::OwnerVerified) => {
            next.phase = Phase::Revoke;
            next.generation = generation;
        }
        (Phase::Revoke, RecoveryEvent::SessionsAndFactorsRevoked) => next.phase = Phase::Enroll,
        (Phase::Enroll, RecoveryEvent::SeparatePasskeysEnrolled) => next.phase = Phase::Active,
        _ => {}
    }
    next
}

/// What the server knows about the presented session.
#[derive(Clone, Debug)]
pub struct SessionFacts {
    pub valid: bool,
    pub user: String,
    /// Zero when the session carries no valid generation.
    pub generation: i64,
    pub case_ref: Option<String>,
    /// The adapter attested user verification (PIN or biometric) for this login.
    pub user_verified: bool,
    pub factor: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Factor {
    pub id: String,
    pub device: String,
    pub user: String,
    pub generation: i64,
    pub case_ref: Option<String>,
    pub active: bool,
}

/// Session and factor facts, tied to the same account, case and generation.
#[derive(Clone, Debug)]
pub struct Authentication {
    pub session: SessionFacts,
    pub factors: Vec<Factor>,
}

/// A passkey with user verification, in the current generation and case, plus a
/// distinct active credential on another device as backup.
pub fn has_passkey_proof(state: &AccessState, auth: &Authentication) -> bool {
    let case_valid = if state.generation == 1 {
        state.case_ref.is_none()
    } else {
        state.case_ref.as_deref().is_some_and(valid_id)
    };
    let session = &auth.session;
    let Some(used_id) = session.factor.as_deref().filter(|id| valid_id(id)) else {
        return false;
    };
    if !case_valid
        || state.phase != Phase::Active
        || !session.user_verified
        || session.case_ref != state.case_ref
    {
        return false;
    }
    let candidates: Vec<&Factor> = auth
        .factors
        .iter()
        .filter(|factor| {
            factor.active
                && factor.user == state.user
                && factor.generation == state.generation
                && factor.case_ref == state.case_ref
                && valid_id(&factor.id)
                && valid_id(&factor.device)
        })
        .collect();
    let Some(used) = candidates.iter().find(|factor| factor.id == used_id) else {
        return false;
    };
    candidates
        .iter()
        .any(|other| other.id != used.id && other.device != used.device)
}

pub struct Request<'a> {
    pub account: &'a Account,
    pub selected_organizer: Option<&'a str>,
    pub resource: &'a Resource,
    /// `None` is an action this policy does not know. It is denied after identity.
    pub action: Option<Action>,
    pub state: &'a AccessState,
    pub auth: &'a Authentication,
}

/// An enabled, linked account with access state of its own.
fn account_active(account: &Account, state: &AccessState) -> bool {
    valid_id(&account.id)
        && account.linked
        && account.enabled
        && state.user == account.id
        && state.generation >= 1
}

fn has_work_grant(account: &Account, action: Action) -> bool {
    account.internal.iter().any(|grant| grant == action.name())
}

/// The grant alone, for an operation that no live session carries: a reviewed replay
/// runs as the account that first sent the work, long after that session ended. It
/// asks for the same identity and the same grant as `authorize`, but proves no passkey,
/// because there is no session to prove it with. Only Console and Studio work are grants.
pub fn authorize_grant(account: &Account, state: &AccessState, action: Action) -> Decision {
    if !account_active(account, state) {
        return Decision::DenyIdentity;
    }
    if matches!(action, Action::ConsoleWork | Action::StudioWork) && has_work_grant(account, action)
    {
        Decision::Allow
    } else {
        Decision::DenyScope
    }
}

pub fn authorize(request: &Request<'_>) -> Decision {
    let Request {
        account,
        selected_organizer,
        resource,
        action,
        state,
        auth,
    } = request;
    if !account_active(account, state)
        || !auth.session.valid
        || auth.session.user != account.id
        || auth.session.generation != state.generation
    {
        return Decision::DenyIdentity;
    }
    let Some(action) = *action else {
        return Decision::DenyScope;
    };
    let requires_mfa = match action {
        Action::PurchaseRead => {
            return if resource.user.as_deref() == Some(account.id.as_str()) {
                Decision::Allow
            } else {
                Decision::DenyScope
            };
        }
        Action::ConsoleWork | Action::StudioWork => {
            if !has_work_grant(account, action) {
                return Decision::DenyScope;
            }
            true
        }
        _ => match tenant_scope(account, *selected_organizer, resource, action) {
            Ok(requires_mfa) => requires_mfa,
            Err(deny) => return deny,
        },
    };
    if !requires_mfa || has_passkey_proof(state, auth) {
        Decision::Allow
    } else {
        Decision::DenyMfa
    }
}

fn tenant_scope(
    account: &Account,
    selected: Option<&str>,
    resource: &Resource,
    action: Action,
) -> Result<bool, Decision> {
    let selected = selected
        .filter(|id| valid_id(id))
        .ok_or(Decision::DenyScope)?;
    let membership = account
        .memberships
        .iter()
        .find(|(organizer, _)| organizer == selected)
        .map(|(_, membership)| membership)
        .ok_or(Decision::DenyScope)?;
    if resource.organizer.as_deref() != Some(selected) {
        return Err(Decision::DenyScope);
    }
    let activity = resource.activity.as_deref().filter(|id| valid_id(id));
    let activity_required = matches!(
        action,
        Action::ActivityPublish | Action::PayoutRequest | Action::GateScan
    );
    if activity_required && activity.is_none() {
        return Err(Decision::DenyScope);
    }
    if action == Action::GateScan {
        let gate = resource.gate.as_deref().filter(|id| valid_id(id));
        let assigned = gate.is_some()
            && account.assignments.iter().any(|assignment| {
                assignment.organizer == selected
                    && Some(assignment.activity.as_str()) == activity
                    && Some(assignment.gate.as_str()) == gate
                    && assignment.actions.iter().any(|name| name == action.name())
            });
        if !assigned {
            return Err(Decision::DenyScope);
        }
    } else if !membership.actions.iter().any(|name| name == action.name()) {
        return Err(Decision::DenyScope);
    }
    if matches!(
        action,
        Action::ActivityPublish | Action::BankChange | Action::PayoutRequest
    ) && !membership.approved
    {
        return Err(Decision::DenyScope);
    }
    Ok(membership.approved
        && membership
            .actions
            .iter()
            .any(|name| name == "bank.change" || name == "payout.request"))
}

/// Legacy `kind`/`role` are inputs for review. They never grant access.
pub fn legacy_candidate(kind: &str, role: Option<&str>) -> &'static str {
    if !matches!(role, None | Some("owner") | Some("staff")) {
        return "review";
    }
    match kind {
        "internal" => match role {
            Some("owner") => "platform-admin-candidate",
            Some("staff") => "internal-staff-candidate",
            _ => "review",
        },
        "organizer" => "profile-review",
        "organizerStaff" => "assignment-review",
        "attendee" => "customer-candidate",
        _ => "review",
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use serde_json::Value;

    use super::*;

    const FIXTURE: &str = include_str!("../../../../../docs/fixtures/f01-07-policy.json");

    fn id(value: Option<&Value>) -> Option<String> {
        value
            .and_then(Value::as_str)
            .filter(|text| valid_id(text))
            .map(str::to_owned)
    }

    /// Every entry must be a string, otherwise the whole list is unproven.
    fn strings(value: Option<&Value>) -> Vec<String> {
        value
            .and_then(Value::as_array)
            .and_then(|items| {
                items
                    .iter()
                    .map(|item| item.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn generation(value: Option<&Value>) -> i64 {
        value
            .and_then(Value::as_i64)
            .filter(|n| *n >= 1)
            .unwrap_or(0)
    }

    fn account(value: &Value) -> Account {
        let memberships = value
            .get("memberships")
            .and_then(Value::as_object)
            .map(|map| {
                map.iter()
                    .filter_map(|(organizer, membership)| {
                        let active = membership.get("active")?.as_bool()?;
                        let approved = membership.get("approved")?.as_bool()?;
                        let actions: Option<Vec<String>> = membership
                            .get("actions")?
                            .as_array()?
                            .iter()
                            .map(|item| item.as_str().map(str::to_owned))
                            .collect();
                        active.then(|| {
                            (
                                organizer.clone(),
                                Membership {
                                    approved,
                                    actions: actions.unwrap_or_default(),
                                },
                            )
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let assignments = value
            .get("assignments")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(|entry| {
                        if entry.get("active")?.as_bool()? {
                            let actions: Option<Vec<String>> = entry
                                .get("actions")?
                                .as_array()?
                                .iter()
                                .map(|item| item.as_str().map(str::to_owned))
                                .collect();
                            Some(Assignment {
                                organizer: id(entry.get("organizer"))?,
                                activity: id(entry.get("activity"))?,
                                gate: id(entry.get("gate"))?,
                                actions: actions?,
                            })
                        } else {
                            None
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        Account {
            id: value["id"].as_str().unwrap_or_default().to_owned(),
            linked: value["linked"] == true,
            enabled: value["enabled"] == true,
            internal: strings(value.get("internal")),
            memberships,
            assignments,
        }
    }

    fn resource(value: &Value) -> Resource {
        Resource {
            user: id(value.get("user")),
            organizer: id(value.get("organizer")),
            activity: id(value.get("activity")),
            gate: id(value.get("gate")),
        }
    }

    fn authentication(evidence: &Value, user: &str) -> Authentication {
        let session = &evidence["session"];
        Authentication {
            session: SessionFacts {
                valid: session["valid"] == true,
                user: id(session.get("user")).unwrap_or_else(|| user.to_owned()),
                generation: generation(session.get("generation")),
                case_ref: id(session.get("caseId")),
                user_verified: session["uv"] == true,
                factor: id(session.get("factor")),
            },
            factors: evidence
                .get("factors")
                .and_then(Value::as_array)
                .map(|list| {
                    list.iter()
                        .filter_map(|factor| {
                            Some(Factor {
                                id: id(factor.get("id"))?,
                                device: id(factor.get("device"))?,
                                user: id(factor.get("user")).unwrap_or_else(|| user.to_owned()),
                                generation: generation(factor.get("generation")),
                                case_ref: id(factor.get("caseId")),
                                active: factor["active"] == true,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    fn event(name: &str) -> Option<RecoveryEvent> {
        Some(match name {
            "authorize-recovery" => RecoveryEvent::AuthorizeRecovery,
            "owner-verified" => RecoveryEvent::OwnerVerified,
            "sessions-and-factors-revoked" => RecoveryEvent::SessionsAndFactorsRevoked,
            "separate-passkeys-enrolled" => RecoveryEvent::SeparatePasskeysEnrolled,
            _ => return None,
        })
    }

    #[test]
    fn synthetic_matrix_matches_the_shared_fixture() {
        let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
        let actors: HashMap<_, _> = fixture["actors"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, value)| (name.clone(), value))
            .collect();
        let mut seen = std::collections::HashSet::new();
        let mut counts = [0usize; 4];

        for row in fixture["legacy"].as_array().unwrap() {
            let [case, kind, role, expected] = row.as_array().unwrap().as_slice() else {
                panic!("legacy row");
            };
            assert!(seen.insert(case.as_str().unwrap().to_owned()));
            assert_eq!(
                legacy_candidate(kind.as_str().unwrap(), role.as_str()),
                expected.as_str().unwrap(),
                "{case}"
            );
            counts[0] += 1;
        }

        let access = |actor: &str,
                      selected: Option<&str>,
                      resource_name: &str,
                      action: &str,
                      auth_name: &str,
                      state: Option<&AccessState>| {
            let account = account(actors[actor]);
            let evidence = &fixture["authentication"][auth_name];
            let state = state.cloned().unwrap_or(AccessState {
                user: account.id.clone(),
                generation: generation(evidence.get("generation")),
                phase: Phase::Active,
                case_ref: None,
                case_generation: None,
            });
            let auth = authentication(evidence, &account.id);
            let resource = resource(&fixture["resources"][resource_name]);
            authorize(&Request {
                account: &account,
                selected_organizer: selected,
                resource: &resource,
                action: Action::parse(action),
                state: &state,
                auth: &auth,
            })
        };

        for (group, key) in [(1, "access"), (2, "mfa")] {
            for row in fixture[key].as_array().unwrap() {
                let [
                    case,
                    actor,
                    selected,
                    resource_name,
                    action,
                    auth_name,
                    expected,
                ] = row.as_array().unwrap().as_slice()
                else {
                    panic!("access row");
                };
                let case = case.as_str().unwrap();
                assert!(seen.insert(case.to_owned()), "duplicate {case}");
                let decision = access(
                    actor.as_str().unwrap(),
                    selected.as_str(),
                    resource_name.as_str().unwrap(),
                    action.as_str().unwrap(),
                    auth_name.as_str().unwrap(),
                    None,
                );
                assert_eq!(decision.name(), expected.as_str().unwrap(), "{case}");
                counts[group] += 1;
            }
        }

        let mut state = AccessState {
            user: "u5".into(),
            generation: 1,
            phase: Phase::Active,
            case_ref: None,
            case_generation: None,
        };
        for row in fixture["recovery"].as_array().unwrap() {
            let [case, name, user, case_ref, generation_value, expected] =
                row.as_array().unwrap().as_slice()
            else {
                panic!("recovery row");
            };
            let case = case.as_str().unwrap();
            assert!(seen.insert(case.to_owned()), "duplicate {case}");
            let name = name.as_str().unwrap();
            if name == "access" {
                let decision = access(
                    "staff",
                    None,
                    "app",
                    "console.work",
                    expected["auth"].as_str().unwrap(),
                    Some(&state),
                );
                assert_eq!(
                    decision.name(),
                    expected["decision"].as_str().unwrap(),
                    "{case}"
                );
            } else {
                if let Some(step) = event(name) {
                    state = recovery_step(
                        &state,
                        step,
                        user.as_str().unwrap_or_default(),
                        id(Some(case_ref)).as_deref(),
                        generation_value.as_i64(),
                    );
                }
                assert_eq!(
                    format!("{}:{}", state.phase.name(), state.generation),
                    expected.as_str().unwrap(),
                    "{case}"
                );
            }
            counts[3] += 1;
        }
        assert_eq!(counts, [10, 36, 22, 41]);
    }

    #[test]
    fn a_grant_without_a_session_needs_identity_and_that_exact_grant() {
        let state = AccessState::initial("u1");
        let account = |linked: bool, enabled: bool, grants: &[&str]| Account {
            id: "u1".into(),
            linked,
            enabled,
            internal: grants.iter().map(|grant| (*grant).to_owned()).collect(),
            ..Account::default()
        };
        let studio = account(true, true, &["studio.work"]);
        assert_eq!(
            authorize_grant(&studio, &state, Action::StudioWork),
            Decision::Allow
        );
        // The other work grant, a missing grant and a non-work action never count.
        assert_eq!(
            authorize_grant(&studio, &state, Action::ConsoleWork),
            Decision::DenyScope
        );
        assert_eq!(
            authorize_grant(&studio, &state, Action::BankChange),
            Decision::DenyScope
        );
        let none = account(true, true, &[]);
        assert_eq!(
            authorize_grant(&none, &state, Action::StudioWork),
            Decision::DenyScope
        );
        // An unlinked or disabled account, or another account's state, is an identity failure.
        for denied in [
            account(false, true, &["studio.work"]),
            account(true, false, &["studio.work"]),
        ] {
            assert_eq!(
                authorize_grant(&denied, &state, Action::StudioWork),
                Decision::DenyIdentity
            );
        }
        assert_eq!(
            authorize_grant(&studio, &AccessState::initial("u2"), Action::StudioWork),
            Decision::DenyIdentity
        );
    }

    #[test]
    fn legacy_roles_never_authorize_by_themselves() {
        let account = Account {
            id: "u1".into(),
            linked: true,
            enabled: true,
            ..Account::default()
        };
        let state = AccessState::initial("u1");
        let auth = Authentication {
            session: SessionFacts {
                valid: true,
                user: "u1".into(),
                generation: 1,
                case_ref: None,
                user_verified: true,
                factor: Some("f1".into()),
            },
            factors: vec![],
        };
        for action in [
            Action::ConsoleWork,
            Action::StudioWork,
            Action::ActivityDraft,
        ] {
            assert_eq!(
                authorize(&Request {
                    account: &account,
                    selected_organizer: Some("org"),
                    resource: &Resource::default(),
                    action: Some(action),
                    state: &state,
                    auth: &auth,
                }),
                Decision::DenyScope
            );
        }
    }
}
