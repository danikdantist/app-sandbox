//! Rows whose user id is not valid. This is the only test of its binary: it counts the queries by the log of the driver,
//! and tests that run beside it could switch that log off.

mod support;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{TimeZone, Utc};
use dim_auth::UserId;
use module_chat::{Body, ChatStore, Cursor, Message, MessageId, Room, RoomId, Title};
use uuid::Uuid;

use support::on_fresh_database;

#[tokio::test]
async fn damaged_rows_do_not_take_the_others_with_them_when_db_configured() {
    on_fresh_database(verify_damaged_rows).await;
}

/// Stored values that are not user ids. The last one names alice only after trimming, and alice must not get what
/// belongs to it.
fn bad_user_ids() -> [String; 5] {
    ["", " ", "line\nbreak", &"x".repeat(257), " alice "].map(str::to_owned)
}

async fn verify_damaged_rows(url: String) {
    let pool = platform_db::open(&url).await.expect("open test db");
    let store = adapter_chat_pg::PostgresChatStore::new(pool.clone());
    let alice = UserId::parse("alice").unwrap();
    let bob = UserId::parse("bob").unwrap();
    let at = |second: usize| {
        Utc.with_ymd_and_hms(2026, 11, 26, 12, 0, 0).unwrap() + Duration::from_secs(second as u64)
    };
    let new_id = || RoomId::parse(&Uuid::new_v4().to_string()).unwrap();
    let log = Log::default();
    let _capture = log.capture();
    let mut damaged = Vec::new();

    // Rooms: a damaged creator leaves out that room only.
    let first = Room::new_room(new_id(), Title::parse("first").unwrap(), alice.clone(), at(1));
    let last = Room::new_room(new_id(), Title::parse("last").unwrap(), alice.clone(), at(3));
    store.create_room(&first).await.unwrap();
    store.create_room(&last).await.unwrap();
    for bad in bad_user_ids() {
        let id = new_id();
        sqlx::query(
            "INSERT INTO chat_rooms (id, kind, title, created_by, created_at)
             VALUES ($1::uuid, 'room', 'damaged', $2, $3)",
        )
        .bind(id.as_str())
        .bind(bad)
        .bind(at(2))
        .execute(&pool)
        .await
        .unwrap();
        assert!(store.get_room(&id).await.is_err());
        damaged.push(id.as_str().to_owned());
    }
    let rooms = store.list_rooms().await.unwrap();
    log.expect_one_warning(&damaged);
    damaged.clear();
    let titles: Vec<_> = rooms.iter().map(|r| r.title().unwrap().as_str()).collect();
    assert_eq!(titles, ["first", "last"]);

    // DMs: a damaged member or creator gives the DM to nobody.
    let good = Room::new_dm(new_id(), alice.clone(), bob, at(1)).unwrap();
    store.create_dm(&good).await.unwrap();
    for (i, bad) in bad_user_ids().into_iter().enumerate() {
        for (pair_key, created_by, other) in [
            (format!("member-{i}"), "alice", bad.as_str()),
            (format!("creator-{i}"), bad.as_str(), "carol"),
        ] {
            let id = new_id();
            sqlx::query(
                "INSERT INTO chat_rooms (id, kind, pair_key, created_by, created_at)
                 VALUES ($1::uuid, 'dm', $2, $3, $4)",
            )
            .bind(id.as_str())
            .bind(&pair_key)
            .bind(created_by)
            .bind(at(2))
            .execute(&pool)
            .await
            .unwrap();
            for member in ["alice", other] {
                sqlx::query("INSERT INTO chat_dm_members (room_id, user_id) VALUES ($1::uuid, $2)")
                    .bind(id.as_str())
                    .bind(member)
                    .execute(&pool)
                    .await
                    .unwrap();
            }
            assert!(store.get_room(&id).await.is_err(), "{pair_key}");
            assert!(store.find_dm_by_pair(&pair_key).await.is_err(), "{pair_key}");
            damaged.push(id.as_str().to_owned());
        }
    }
    let dms = store.list_dms(&alice).await.unwrap();
    log.expect_one_warning(&damaged);
    damaged.clear();
    assert_eq!(dms.iter().map(Room::id).collect::<Vec<_>>(), [good.id()]);

    // Messages: damaged ones do not count towards the page, so paging by the oldest message reaches all the others.
    let bad = bad_user_ids();
    let is_good = [true, true, false, false, false, false, false, true, false, true, true];
    for (i, is_good) in is_good.into_iter().enumerate() {
        let id = Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO chat_messages (id, room_id, author_id, body, created_at)
             VALUES ($1::uuid, $2::uuid, $3, $4, $5)",
        )
        .bind(&id)
        .bind(first.id().as_str())
        .bind(if is_good { "alice" } else { &bad[i % bad.len()] })
        .bind(format!("m{i}"))
        .bind(at(i))
        .execute(&pool)
        .await
        .unwrap();
        if !is_good {
            damaged.push(id);
        }
    }
    let mut pages = Vec::new();
    let mut before = Cursor::from_newest();
    loop {
        let page = store.list_messages(first.id(), &before, 2).await.unwrap();
        let Some(oldest) = page.first() else { break };
        before = Cursor::parse(oldest.id().as_str()).unwrap();
        pages.push(page.iter().map(|m| m.body().as_str().to_owned()).collect::<Vec<_>>().join(" "));
    }
    assert_eq!(pages, ["m9 m10", "m1 m7", "m0"]);
    log.expect_one_warning(&damaged);

    // A long run of damaged messages is read in blocks also when the page is small.
    let long = Room::new_room(new_id(), Title::parse("long").unwrap(), alice.clone(), at(4));
    store.create_room(&long).await.unwrap();
    let good = Message::new(
        MessageId::parse(&Uuid::new_v4().to_string()).unwrap(),
        long.id().clone(),
        alice,
        Body::parse("good").unwrap(),
        at(0),
    );
    store.insert_message(&good).await.unwrap();
    let damaged: Vec<String> = sqlx::query_scalar(
        "INSERT INTO chat_messages (id, room_id, author_id, body, created_at)
         SELECT gen_random_uuid(), $1::uuid, ' alice ', 'damaged', $2 + n * interval '1 second'
         FROM generate_series(1, 250) n RETURNING id::text",
    )
    .bind(long.id().as_str())
    .bind(at(0))
    .fetch_all(&pool)
    .await
    .unwrap();
    log.take();
    let page = store.list_messages(long.id(), &Cursor::from_newest(), 1).await.unwrap();
    assert_eq!(page.iter().map(Message::id).collect::<Vec<_>>(), [good.id()]);
    let queries = log.text().lines().filter(|line| line.contains("sqlx::query")).count();
    assert!((1..=4).contains(&queries), "the page took {queries} queries");
    log.expect_one_warning(&damaged);
}

/// What the store and the database driver log during a check.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Log {
    fn capture(&self) -> tracing::subscriber::DefaultGuard {
        let writer = self.clone();
        tracing::subscriber::set_default(
            tracing_subscriber::fmt()
                .with_max_level(tracing::Level::DEBUG)
                .with_writer(move || writer.clone())
                .with_ansi(false)
                .finish(),
        )
    }

    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }

    fn take(&self) -> String {
        String::from_utf8(std::mem::take(&mut *self.0.lock().unwrap())).unwrap()
    }

    /// Checks that there is one warning since the last look, which counts the damaged rows, names a few of them and
    /// shows none of the damaged values.
    fn expect_one_warning(&self, damaged: &[String]) {
        let text = self.take();
        let warnings: Vec<_> = text.lines().filter(|line| line.contains(" WARN ")).collect();
        let [warning] = warnings[..] else { panic!("{} warnings, want 1", warnings.len()) };
        assert!(warning.contains(&format!("count={} ", damaged.len())), "{warning}");
        let named = damaged.iter().filter(|id| warning.contains(id.as_str())).count();
        assert_eq!(named, damaged.len().min(5), "{warning}");
        for value in ["line\nbreak", "line\\nbreak", " alice ", &"x".repeat(257)] {
            assert!(!text.contains(value), "the log shows {value:?}");
        }
    }
}

impl std::io::Write for Log {
    fn write(&mut self, text: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(text);
        Ok(text.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
