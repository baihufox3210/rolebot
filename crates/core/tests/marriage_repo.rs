//! Exercises the marriage SQL against an in-memory database with the real migrations.

use rolebot_core::repo::MarriageRepo;
use sqlx::sqlite::SqlitePoolOptions;

const GUILD: u64 = 1;

async fn repo() -> MarriageRepo {
    // One connection: each `:memory:` connection would otherwise be its own database.
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("open memory db");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("migrate");
    MarriageRepo::new(pool)
}

#[tokio::test]
async fn each_action_is_claimed_once_per_day() {
    let r = repo().await;
    assert!(r.claim(GUILD, 10, 100, "daily").await.unwrap());
    assert!(!r.claim(GUILD, 10, 100, "daily").await.unwrap());
    // A different action, or the next day, is a fresh claim.
    assert!(r.claim(GUILD, 10, 100, "forced").await.unwrap());
    assert!(r.claim(GUILD, 10, 101, "daily").await.unwrap());
}

#[tokio::test]
async fn affection_accumulates_per_pair() {
    let r = repo().await;
    assert_eq!(r.affection(GUILD, 10, 20).await.unwrap(), 0);
    assert_eq!(r.add_affection(GUILD, 10, 20, 1).await.unwrap(), 1);
    assert_eq!(r.add_affection(GUILD, 10, 20, 1).await.unwrap(), 2);
    assert_eq!(r.affection(GUILD, 10, 30).await.unwrap(), 0);
    assert_eq!(r.affection(GUILD, 20, 10).await.unwrap(), 0);
}

#[tokio::test]
async fn spouse_is_replaced_and_admirers_counted() {
    let r = repo().await;
    r.set_spouse(GUILD, 10, 20, "daily", 0).await.unwrap();
    r.set_spouse(GUILD, 30, 20, "forced", 0).await.unwrap();
    assert_eq!(r.admirers(GUILD, 20).await.unwrap(), 2);

    r.set_spouse(GUILD, 10, 40, "forced", 0).await.unwrap();
    assert_eq!(r.spouse(GUILD, 10).await.unwrap(), Some(40));
    assert_eq!(r.admirers(GUILD, 20).await.unwrap(), 1);
    assert_eq!(r.spouse(GUILD, 99).await.unwrap(), None);
}

#[tokio::test]
async fn active_members_respects_window_and_guild() {
    let r = repo().await;
    r.touch_member(GUILD, 10, 100).await.unwrap();
    r.touch_member(GUILD, 11, 50).await.unwrap();
    r.touch_member(2, 12, 100).await.unwrap(); // another guild
    // Touching again on the same day is a no-op; a later day moves the timestamp.
    r.touch_member(GUILD, 10, 100).await.unwrap();
    r.touch_member(GUILD, 11, 120).await.unwrap();

    let mut since_100 = r.active_members(GUILD, 100).await.unwrap();
    since_100.sort();
    assert_eq!(since_100, vec![10, 11]);

    assert_eq!(r.active_members(GUILD, 101).await.unwrap(), vec![11]);
    assert!(r.active_members(GUILD, 121).await.unwrap().is_empty());

    let mut all = r.active_members(GUILD, 0).await.unwrap();
    all.sort();
    assert_eq!(all, vec![10, 11]);
}
