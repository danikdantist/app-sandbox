//! Allocator comparison: the same in-process Hello load against the system allocator and mimalloc.
//!
//! Run (ignored by default, not a correctness test):
//!   cargo test --release --test alloc_bench -- --ignored --nocapture
//!   cargo test --release --features mimalloc --test alloc_bench -- --ignored --nocapture
//! For the musl build, add `--target x86_64-unknown-linux-musl` (and `CC_x86_64_unknown_linux_musl=musl-gcc`).

mod support;

use std::sync::Arc;
use std::time::{Duration, Instant};

use module_hello::HelloModule;
use sandbox_app::ServerOptions;
use sandbox_proto::connect::sandbox::hello::v1::HelloClient;
use sandbox_proto::proto::sandbox::hello::v1::GreetRequest;

use support::{bearer_options, FakeSso, TestServer};

#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

const WORKERS: usize = 32;
const WARMUP: Duration = Duration::from_secs(2);
const MEASURE: Duration = Duration::from_secs(10);

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore]
async fn hello_load_allocator() {
    let sso = FakeSso::new();
    let k1 = sso.publish("k1", 1);
    let hello = Arc::new(HelloModule::new("Rust", None).unwrap());
    let srv = TestServer::start(ServerOptions {
        authenticator: sso.authenticator(),
        hello: Some(hello),
        relay: None,
        notify: None,
        room: None,
        wscommon: None,
        chat: None,
        fast: None,
        ready: None,
    })
    .await;

    let header = format!("Bearer {}", sso.token("k1", &k1, "user-1"));
    let client = HelloClient::new(srv.http_client(), srv.client_config());

    let run = |window: Duration| {
        let client = client.clone();
        let header = header.clone();
        async move {
            let deadline = Instant::now() + window;
            let mut tasks = Vec::new();
            for _ in 0..WORKERS {
                let client = client.clone();
                let header = header.clone();
                tasks.push(tokio::spawn(async move {
                    let mut lat = Vec::new();
                    while Instant::now() < deadline {
                        let started = Instant::now();
                        client
                            .greet_with_options(GreetRequest::default(), bearer_options(&header))
                            .await
                            .expect("greet ok");
                        lat.push(started.elapsed());
                    }
                    lat
                }));
            }
            let mut all = Vec::new();
            for t in tasks {
                all.extend(t.await.unwrap());
            }
            all
        }
    };

    let _ = run(WARMUP).await;
    let started = Instant::now();
    let mut lat = run(MEASURE).await;
    let elapsed = started.elapsed().as_secs_f64();
    lat.sort();

    let pct = |q: f64| lat[((lat.len() - 1) as f64 * q) as usize];
    let rss_kb = std::fs::read_to_string("/proc/self/status")
        .unwrap_or_default()
        .lines()
        .find(|l| l.starts_with("VmHWM:"))
        .map(|l| l.to_string())
        .unwrap_or_default();

    println!(
        "allocator={} requests={} rps={:.0} p50={:?} p99={:?} {}",
        if cfg!(feature = "mimalloc") { "mimalloc" } else { "system" },
        lat.len(),
        lat.len() as f64 / elapsed,
        pct(0.5),
        pct(0.99),
        rss_kb.trim(),
    );
}
