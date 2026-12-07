use kemxtri_organizer::tenant::{AssignmentTarget, TenantScope};
use kemxtri_postgres::{Tx, error::CommandError};

/// Core actions with their required resource scope. Resolve resource IDs from storage.
pub enum TenantAction<'a> {
    /// List the organizer's Activities.
    ListActivities {
        organizer_id: &'a str,
    },
    /// Read one Activity of the organizer, including its private draft.
    ReadActivity {
        organizer_id: &'a str,
        activity_id: &'a str,
    },
    /// Edit the draft, its ticket types and its media.
    EditActivity {
        organizer_id: &'a str,
        activity_id: &'a str,
    },
    CreateActivity {
        organizer_id: &'a str,
    },
    PublishActivity {
        organizer_id: &'a str,
        activity_id: &'a str,
    },
    ChangePayoutBank {
        organizer_id: &'a str,
    },
    RequestPayout {
        organizer_id: &'a str,
        activity_id: &'a str,
    },
    ScanGate(AssignmentTarget),
}

/// Check current tenant grants. Supply `accounts.users.id` from a verified, linked
/// session. The caller also enforces organizer approval and required MFA.
/// Execute the protected operation in this transaction while the grants are locked.
pub fn require_tenant_permission(
    tx: &Tx<'_>,
    account_id: &str,
    selected_organizer: &str,
    action: TenantAction<'_>,
) -> Result<(), CommandError> {
    let (scope, permission) = match action {
        TenantAction::ListActivities { organizer_id } => (
            organizer(organizer_id),
            kemxtri_activities::permission::READ,
        ),
        TenantAction::ReadActivity {
            organizer_id,
            activity_id,
        } => (
            activity(organizer_id, activity_id),
            kemxtri_activities::permission::READ,
        ),
        TenantAction::EditActivity {
            organizer_id,
            activity_id,
        } => (
            activity(organizer_id, activity_id),
            kemxtri_activities::permission::EDIT,
        ),
        TenantAction::CreateActivity { organizer_id } => (
            organizer(organizer_id),
            kemxtri_activities::permission::CREATE,
        ),
        TenantAction::PublishActivity {
            organizer_id,
            activity_id,
        } => (
            activity(organizer_id, activity_id),
            kemxtri_activities::permission::PUBLISH,
        ),
        TenantAction::ChangePayoutBank { organizer_id } => {
            (organizer(organizer_id), "organizers.bank.change")
        }
        TenantAction::RequestPayout {
            organizer_id,
            activity_id,
        } => (
            activity(organizer_id, activity_id),
            "payments.payouts.request",
        ),
        TenantAction::ScanGate(gate) if gate.scope == "gate" => {
            (TenantScope::Assignment(gate), "access.gates.scan")
        }
        TenantAction::ScanGate(_) => return Err(CommandError::forbidden()),
    };
    scope.require_permission(tx, account_id, selected_organizer, permission)
}

fn organizer(organizer_id: &str) -> TenantScope {
    TenantScope::Organizer {
        organizer_id: organizer_id.to_owned(),
    }
}

fn activity(organizer_id: &str, activity_id: &str) -> TenantScope {
    TenantScope::Activity {
        organizer_id: organizer_id.to_owned(),
        activity_id: activity_id.to_owned(),
    }
}
