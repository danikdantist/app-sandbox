//! Contract test suite run against both [`MemoryChatStore`] and [`PostgresChatStore`].

use std::time::Duration;

use chrono::{TimeZone, Utc};
use dim_auth::UserId;
use module_chat::{
    Body, ChatError, ChatStore, Cursor, MemoryChatStore, Message, MessageId, Nickname, Room,
    RoomId, Title,
};
use sqlx::{Connection, PgConnection};
use uuid::Uuid;

async fn verify_store_contract(store: &dyn ChatStore) {
    let alice = UserId::parse("alice").unwrap();
    let bob = UserId::parse("bob").unwrap();
    let carol = UserId::parse("carol").unwrap();
    let t0 = Utc.with_ymd_and_hms(2026, 11, 26, 12, 0, 0).unwrap();

    // 1. Rooms: create and list in chronological order.
    let r1 = Room::new_room(
        RoomId::parse(&Uuid::new_v4().to_string()).unwrap(),
        Title::parse("General").unwrap(),
        alice.clone(),
        t0,
    );
    let r2 = Room::new_room(
        RoomId::parse(&Uuid::new_v4().to_string()).unwrap(),
        Title::parse("Rust").unwrap(),
        bob.clone(),
        t0 + Duration::from_secs(10),
    );
    store.create_room(&r1).await.unwrap();
    store.create_room(&r2).await.unwrap();

    let rooms = store.list_rooms().await.unwrap();
    assert!(rooms.iter().any(|r| r.id() == r1.id()));
    assert!(rooms.iter().any(|r| r.id() == r2.id()));
    let loaded = store.get_room(r1.id()).await.unwrap();
    assert_eq!(loaded.title().unwrap().as_str(), "General");

    // 2. DMs: pair key lookup, membership isolation, duplicate pair rejected.
    let dm = Room::new_dm(
        RoomId::parse(&Uuid::new_v4().to_string()).unwrap(),
        bob.clone(),
        alice.clone(),
        t0 + Duration::from_secs(20),
    )
    .unwrap();
    store.create_dm(&dm).await.unwrap();

    let found = store.find_dm_by_pair(dm.pair_key().unwrap()).await.unwrap();
    assert_eq!(found.id(), dm.id());
    assert!(found.open_to(&alice));
    assert!(found.open_to(&bob));
    assert!(!found.open_to(&carol));

    let alice_dms = store.list_dms(&alice).await.unwrap();
    assert!(alice_dms.iter().any(|r| r.id() == dm.id()));
    let carol_dms = store.list_dms(&carol).await.unwrap();
    assert!(!carol_dms.iter().any(|r| r.id() == dm.id()));

    let dup_dm = Room::new_dm(
        RoomId::parse(&Uuid::new_v4().to_string()).unwrap(),
        alice.clone(),
        bob.clone(),
        t0 + Duration::from_secs(25),
    )
    .unwrap();
    assert!(store.create_dm(&dup_dm).await.is_err());

    // 3. Messages: oldest-first order and keyset pagination via `before`.
    let m1 = Message::new(
        MessageId::parse(&Uuid::new_v4().to_string()).unwrap(),
        r1.id().clone(),
        alice.clone(),
        Body::parse("first").unwrap(),
        t0 + Duration::from_secs(1),
    );
    let m2 = Message::new(
        MessageId::parse(&Uuid::new_v4().to_string()).unwrap(),
        r1.id().clone(),
        bob.clone(),
        Body::parse("second").unwrap(),
        t0 + Duration::from_secs(2),
    );
    let m3 = Message::new(
        MessageId::parse(&Uuid::new_v4().to_string()).unwrap(),
        r1.id().clone(),
        alice.clone(),
        Body::parse("third").unwrap(),
        t0 + Duration::from_secs(3),
    );
    store.insert_message(&m1).await.unwrap();
    store.insert_message(&m2).await.unwrap();
    store.insert_message(&m3).await.unwrap();

    let page1 = store
        .list_messages(r1.id(), &Cursor::from_newest(), 2)
        .await
        .unwrap();
    assert_eq!(page1.len(), 2);
    assert_eq!(page1[0].id(), m2.id());
    assert_eq!(page1[1].id(), m3.id());

    let cursor = Cursor::parse(page1[0].id().as_str()).unwrap();
    let page2 = store.list_messages(r1.id(), &cursor, 2).await.unwrap();
    assert_eq!(page2.len(), 1);
    assert_eq!(page2[0].id(), m1.id());

    // 4. Nicknames: set, update, batch lookup.
    store
        .set_nickname(&alice, &Nickname::parse("Alice").unwrap())
        .await
        .unwrap();
    store
        .set_nickname(&alice, &Nickname::parse("Alice Updated").unwrap())
        .await
        .unwrap();
    let map = store
        .nicknames(&[alice.clone(), carol.clone()])
        .await
        .unwrap();
    assert_eq!(map.get(&alice).unwrap().as_str(), "Alice Updated");
    assert!(!map.contains_key(&carol));

    // 5. Unknown room returns NotFound.
    let missing = RoomId::parse(&Uuid::new_v4().to_string()).unwrap();
    assert!(matches!(store.get_room(&missing).await, Err(ChatError::NotFound)));
}

#[tokio::test]
async fn memory_store_satisfies_contract() {
    let store = MemoryChatStore::new();
    verify_store_contract(&store).await;
}

#[tokio::test]
async fn postgres_store_satisfies_contract_when_db_configured() {
    let Ok(url) = std::env::var("SANDBOX_TEST_DATABASE_URL") else {
        return;
    };
    // As in Go, the supplied URL is only for administration. Each run owns its
    // database, including the migration history and the fixed Alice/Bob DM.
    let mut test_url = url::Url::parse(&url).expect("parse admin URL");
    assert!(
        !test_url.query_pairs().any(|(key, _)| key == "dbname"),
        "specify the admin database in the URL path"
    );
    let name = format!("sandbox_test_{}", Uuid::new_v4().simple());
    test_url.set_path(&name);
    let mut admin = PgConnection::connect(&url)
        .await
        .expect("connect to admin db");
    sqlx::query(&format!("CREATE DATABASE {name}"))
        .execute(&mut admin)
        .await
        .expect("create test db");

    // Join before propagating a panic so a failed assertion also runs cleanup.
    let local = tokio::task::LocalSet::new();
    let check = local.spawn_local(async move { verify_postgres(test_url.as_str()).await });
    let result = local.run_until(check).await;
    sqlx::query(&format!("DROP DATABASE {name} WITH (FORCE)"))
        .execute(&mut admin)
        .await
        .expect("drop test db");
    result.expect("Postgres store contract");
}

async fn verify_postgres(url: &str) {
    let pool = platform_db::open(url).await.expect("open test db");
    // Concurrent migration call must succeed cleanly under the shared advisory lock.
    let (r1, r2) = tokio::join!(platform_db::migrate(&pool), platform_db::migrate(&pool));
    r1.expect("migrate 1");
    r2.expect("migrate 2");

    let store = adapter_chat_pg::PostgresChatStore::new(pool);
    verify_store_contract(&store).await;
}
