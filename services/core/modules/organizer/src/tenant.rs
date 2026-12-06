use kemxtri_postgres::{Audit, Pool, Tx, error::CommandError, run};

/// The exact resource boundary selected by the command.
#[derive(Clone)]
pub enum TenantScope {
    Organizer {
        organizer_id: String,
    },
    Activity {
        organizer_id: String,
        activity_id: String,
    },
    Assignment(AssignmentTarget),
}

#[derive(Clone, PartialEq, Eq)]
pub struct AssignmentTarget {
    pub organizer_id: String,
    pub activity_id: String,
    pub assignment_id: String,
    pub scope: String,
    pub point_ref: String,
}

type TenantScopeParts<'a> = (
    &'a str,
    Option<&'a str>,
    Option<&'a str>,
    Option<(&'a str, &'a str)>,
);

impl TenantScope {
    /// Requires an explicit grant for the resolved scope within the selected organizer.
    /// Use the same transaction for the permission check and the protected work.
    pub fn require_permission(
        &self,
        tx: &Tx<'_>,
        actor_id: &str,
        selected_organizer: &str,
        permission: &str,
    ) -> Result<(), CommandError> {
        let (organizer, _, _, _) = self.parts();
        if organizer == selected_organizer
            && self.permitted(tx, actor_id, permission, "FOR SHARE OF s")?
        {
            Ok(())
        } else {
            Err(CommandError::forbidden())
        }
    }

    fn contains(&self, target: &AssignmentTarget) -> bool {
        match self {
            Self::Organizer { organizer_id } => *organizer_id == target.organizer_id,
            Self::Activity {
                organizer_id,
                activity_id,
            } => *organizer_id == target.organizer_id && *activity_id == target.activity_id,
            Self::Assignment(assignment) => assignment == target,
        }
    }

    fn parts(&self) -> TenantScopeParts<'_> {
        match self {
            Self::Organizer { organizer_id } => (organizer_id, None, None, None),
            Self::Activity {
                organizer_id,
                activity_id,
            } => (organizer_id, Some(activity_id), None, None),
            Self::Assignment(AssignmentTarget {
                organizer_id,
                activity_id,
                assignment_id,
                scope,
                point_ref,
            }) => (
                organizer_id,
                Some(activity_id),
                Some(assignment_id),
                Some((scope, point_ref)),
            ),
        }
    }

    fn permitted(
        &self,
        tx: &Tx<'_>,
        actor_id: &str,
        permission: &str,
        assignment_lock: &str,
    ) -> Result<bool, postgres::Error> {
        let (organizer, activity, assignment, duty) = self.parts();
        let (scope, point_ref) = duty.unzip();
        // Keep the proof valid until the command commits, including against
        // concurrent revocation, account disablement and permission removal.
        // Cast the CASE result so planning cannot cast a malformed UUID early.
        let sql = format!(
            "WITH requested AS (
                 SELECT (CASE WHEN pg_input_is_valid($2::text, 'uuid') THEN $2::text END)::uuid AS organizer_id,
                        (CASE WHEN pg_input_is_valid($4::text, 'uuid') THEN $4::text END)::uuid AS activity_id,
                        (CASE WHEN pg_input_is_valid($5::text, 'uuid') THEN $5::text END)::uuid AS assignment_id
             ), member AS (
                 SELECT m.id, m.organizer_id
                 FROM requested q
                 JOIN organizers.memberships m ON m.organizer_id = q.organizer_id
                 JOIN identity.user_refs i ON i.id = m.user_id
                 JOIN accounts.users u ON u.id = i.legacy_user_id
                 WHERE u.id = $1 AND u.verified AND NOT u.disabled AND m.revoked_at IS NULL
                 FOR SHARE OF u, i, m
             ), activity AS (
                 SELECT a.id, a.organizer_id
                 FROM requested q
                 JOIN activities.activities a
                   ON a.organizer_id = q.organizer_id AND a.id = q.activity_id
                 FOR SHARE OF a
             )
             SELECT CASE WHEN $5 IS NULL THEN (
                 ($4 IS NULL OR EXISTS (SELECT FROM activity))
                 AND EXISTS (
                     SELECT FROM member m
                     JOIN organizers.membership_permissions p ON p.membership_id = m.id
                     WHERE p.permission = $3 FOR SHARE OF p
                 )
             ) ELSE EXISTS (
                 SELECT FROM member m
                 JOIN activity a ON a.organizer_id = m.organizer_id
                 JOIN organizers.assignments s
                   ON s.organizer_id = m.organizer_id AND s.activity_id = a.id
                  AND s.membership_id = m.id
                 JOIN requested q ON q.assignment_id = s.id
                 JOIN organizers.assignment_permissions p ON p.assignment_id = s.id
                 WHERE s.revoked_at IS NULL AND s.scope = $6 AND s.point_ref = $7
                   AND p.permission = $3
                 FOR SHARE OF p {assignment_lock}
             ) END"
        );
        tx.query_one(
            &sql,
            &[
                &actor_id,
                &organizer,
                &permission,
                &activity,
                &assignment,
                &scope,
                &point_ref,
            ],
        )?
        .try_get(0)
    }

    fn audit(
        &self,
        tx: &Tx<'_>,
        actor_id: &str,
        permission: &str,
        reason: &str,
        allowed: bool,
    ) -> Result<(), postgres::Error> {
        let (organizer, activity, assignment, _) = self.parts();
        let target_type = if assignment.is_some() {
            "assignment"
        } else if activity.is_some() {
            "activity"
        } else {
            "organizer"
        };
        let outcome = if allowed { "succeeded" } else { "denied" };
        tx.execute(
            "INSERT INTO audit.audit_logs (actor_id, action, target_type, target_ref, reason, outcome)
             VALUES ($1, $2, $3, jsonb_strip_nulls(jsonb_build_object(
                 'organizer_id', CASE WHEN pg_input_is_valid($4::text, 'uuid') THEN $4::text::uuid END,
                 'activity_id', CASE WHEN pg_input_is_valid($5::text, 'uuid') THEN $5::text::uuid END,
                 'assignment_id', CASE WHEN pg_input_is_valid($6::text, 'uuid') THEN $6::text::uuid END
             )), $7, $8)",
            &[&actor_id, &permission, &target_type, &organizer, &activity, &assignment, &reason, &outcome],
        )?;
        Ok(())
    }
}

const ASSIGNMENT_KEY: &str = "
    id = CASE WHEN pg_input_is_valid($1::text, 'uuid') THEN $1::text::uuid END
    AND organizer_id = CASE WHEN pg_input_is_valid($2::text, 'uuid') THEN $2::text::uuid END
    AND activity_id = CASE WHEN pg_input_is_valid($3::text, 'uuid') THEN $3::text::uuid END
    AND scope = $4 AND point_ref = $5";

impl AssignmentTarget {
    fn params(&self) -> [&(dyn postgres::types::ToSql + Sync); 5] {
        [
            &self.assignment_id,
            &self.organizer_id,
            &self.activity_id,
            &self.scope,
            &self.point_ref,
        ]
    }
}

enum AssignmentAccess {
    Read,
    Revoke,
}

/// Reads the revocation status of the exact assignment, if it exists.
pub async fn assignment_is_revoked(
    pool: &Pool,
    actor: Audit,
    scope: TenantScope,
    target: AssignmentTarget,
) -> Result<Option<bool>, CommandError> {
    run_assignment(
        pool,
        actor,
        scope,
        target,
        AssignmentAccess::Read,
        |tx, target| {
            let sql = format!(
                "SELECT revoked_at IS NOT NULL FROM organizers.assignments WHERE {ASSIGNMENT_KEY}"
            );
            Ok(tx
                .query_opt(&sql, &target.params())?
                .map(|row| row.try_get(0))
                .transpose()?)
        },
    )
    .await
}

/// Revokes the exact assignment and returns whether its state changed.
pub async fn revoke_assignment(
    pool: &Pool,
    actor: Audit,
    scope: TenantScope,
    target: AssignmentTarget,
) -> Result<bool, CommandError> {
    run_assignment(
        pool,
        actor,
        scope,
        target,
        AssignmentAccess::Revoke,
        |tx, target| {
            let sql = format!(
                "UPDATE organizers.assignments SET revoked_at = clock_timestamp()
                 WHERE {ASSIGNMENT_KEY} AND revoked_at IS NULL"
            );
            Ok(tx.execute(&sql, &target.params())? == 1)
        },
    )
    .await
}

async fn run_assignment<T: Send + 'static>(
    pool: &Pool,
    actor: Audit,
    scope: TenantScope,
    target: AssignmentTarget,
    access: AssignmentAccess,
    use_case: impl FnOnce(&Tx<'_>, &AssignmentTarget) -> Result<T, CommandError> + Send + 'static,
) -> Result<T, CommandError> {
    run(pool, move |tx| {
        let (permission, reason, assignment_lock) = match access {
            AssignmentAccess::Read => ("assignments.read", "assignment_query", "FOR SHARE OF s"),
            AssignmentAccess::Revoke => (
                "assignments.revoke",
                "assignment_revocation",
                "FOR NO KEY UPDATE OF s",
            ),
        };
        let allowed = scope.contains(&target)
            && scope.permitted(tx, &actor.user_id, permission, assignment_lock)?;
        let audit_target = TenantScope::Assignment(target.clone());
        if !allowed {
            audit_target.audit(tx, &actor.user_id, permission, reason, false)?;
            return Ok(Err(CommandError::forbidden()));
        }
        actor.set_context(tx, reason)?;
        let result = use_case(tx, &target)?;
        audit_target.audit(tx, &actor.user_id, permission, reason, true)?;
        Ok(Ok(result))
    })
    .await?
}
