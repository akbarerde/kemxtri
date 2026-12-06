//! F03-02 checkout hooks on a database that `tests/contract/f03-02-design.mjs`
//! has migrated and filled with synthetic designs. Run only through that script.

use kemxtri_api::design::store::{Caller, Role, approved_for_checkout, open_in_studio};
use kemxtri_api::rpc::{Actor, UserKind};
use kemxtri_postgres::{Pool, run};
use uuid::Uuid;

fn actor(id: &str, kind: UserKind) -> Actor {
    Actor {
        user_id: id.into(),
        kind,
        role: None,
        device_id: None,
        name: id.into(),
        email: format!("{id}@fixture.invalid"),
    }
}

fn var(name: &str) -> String {
    std::env::var(format!("KEMXTRI_F03_02_{name}")).unwrap()
}

#[tokio::test]
#[ignore = "requires the database prepared by tests/contract/f03-02-design.mjs"]
async fn checkout_freezes_the_latest_approved_revision() {
    let url = var("DATABASE_URL");
    let pool = tokio::task::spawn_blocking(move || Pool::connect(&url).unwrap())
        .await
        .unwrap();
    let design = Uuid::parse_str(&var("DESIGN")).unwrap();
    let (r1, r2) = (var("R1"), var("R2"));
    let (preview1, preview2) = (var("PREVIEW1"), var("PREVIEW2"));
    let result = run(&pool, move |tx| {
        let owner = actor("owner-a", UserKind::Organizer);
        let other = actor("owner-b", UserKind::Organizer);
        let studio = actor("studio-staff", UserKind::Internal);
        let organizer = |actor| Caller {
            actor,
            role: Role::Organizer,
        };

        // Newest approved revision, with the binding the item snapshot stores.
        let frozen = approved_for_checkout(tx, &organizer(&owner), design)
            .unwrap()
            .expect("an approved revision");
        assert_eq!(frozen.binding.design_revision_id, r2);
        assert_eq!(frozen.binding.template_revision_id, "paper-art/r2");
        assert_eq!(hex::encode(frozen.binding.preview_sha256), preview2);
        assert_ne!(preview1, preview2);
        assert_eq!(frozen.binding.scope.item_id, design.to_string());

        // Another organizer and Studio cannot take the organizer's approval.
        assert!(approved_for_checkout(tx, &organizer(&other), design).is_err());
        let as_studio = Caller {
            actor: &studio,
            role: Role::Studio,
        };
        assert!(approved_for_checkout(tx, &as_studio, design).is_err());

        // The frozen revision stays openable by id, and an unknown one does not.
        assert!(open_in_studio(tx, &as_studio, design, Uuid::parse_str(&r1).unwrap()).is_ok());
        assert!(open_in_studio(tx, &as_studio, design, Uuid::now_v7()).is_err());
        Ok(())
    })
    .await;
    tokio::task::spawn_blocking(move || drop(pool))
        .await
        .unwrap();
    result.unwrap();
}
