//! e2e-host: the host side of `scripts/e2e.sh`.
//!
//! The real `zaun-host run` needs a reachable SMP relay, and a community exists only once an
//! owner created it over SimpleX. Neither is possible offline without an smp-server binary.
//! So this driver does what `zaun-host run` does (`cli/run.rs` and `Host::start`), with one
//! change: the SimpleX client runs on `simplex-client`'s in-memory SMP server, as the host's
//! own `tests/in_memory.rs` does. Everything else is the real host library: the config
//! parser, the engine, hosted bots, the registry client and the control socket. The script
//! then drives it with the real `zaun-host` binary (`zaun-host bot …`).
//!
//! On the same in-memory server, an owner connects, creates a community and writes its id
//! to `STATE/community`. The script asks the owner for more by writing one request to
//! `STATE/request` (`bots`, `commands`, `run NAME [OPTIONS-JSON]`, `click MESSAGE CUSTOM-ID
//! [VALUES-JSON]`, `await SECONDS`, `round` or `quit`); the answer is one JSON
//! line in `STATE/answer`. `round` runs one round of the daily update check with
//! `auto_update = "within-grants"` (`EngineBotControl::update_round`, what `UpdateChecks`
//! runs each day), then answers the owner's bot list.
//!
//! Usage: e2e-host --config zaun-host.toml --state DIR

mod owner;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use simplex_client::agent::testing::FakeSmp;
use zaun_community_engine::Engine;
use zaun_community_engine::clock::{Clock, SystemClock};
use zaun_host::bots::{AttachmentPackages, EngineBotControl, UpdateChecks};
use zaun_host::config::{AutoUpdate, FileConfig};
use zaun_host::control::ControlServer;
use zaun_host::files::Files;
use zaun_host::log::{Level, Logger};
use zaun_host::{Host, HostConfig, registry};

fn main() {
    if let Err(e) = run() {
        eprintln!("e2e-host: {e}");
        std::process::exit(1);
    }
}

fn args() -> Result<(PathBuf, PathBuf), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.as_slice() {
        [c, config, s, state] if c == "--config" && s == "--state" => {
            Ok((config.into(), state.into()))
        }
        _ => Err("usage: e2e-host --config zaun-host.toml --state DIR".into()),
    }
}

/// Writes `text` to `path` through a temporary file, so the reader never sees half of it.
fn publish(path: &Path, text: &str) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

fn run() -> Result<(), String> {
    let (config_path, state) = args()?;
    std::fs::create_dir_all(&state).map_err(|e| e.to_string())?;
    let file = FileConfig::load(&config_path).map_err(|e| format!("config: {e}"))?;
    let log = Logger::new(file.log_level);
    let config = HostConfig::from_file(&file).map_err(|e| format!("config: {e}"))?;
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let server = FakeSmp::new();

    // `Host::start`'s engine, as written there.
    let db = config.data_dir.join("host.db");
    let key = config.host_key.clone();
    let engine_config = config.engine_config();
    let packages = Files::new(&config.simplex_dir);
    let seen = file.layout().registry_seen();
    let sources = registry::load(&file.bots, log).map_err(|e| e.to_string())?;
    let sources = registry::OfflineSources::new(sources, &seen, Some(log));
    let engine_clock = Arc::clone(&clock);
    let open = move || {
        let mut engine = Engine::open(&db, key, engine_config, engine_clock)?;
        engine.set_package_files(Box::new(AttachmentPackages(packages)));
        engine.set_source_verifier(Box::new(sources));
        Ok(engine)
    };
    let host_key = config.host_key.public_key();
    let host = Host::start_on(config, Arc::clone(&clock), open, |b| {
        b.start_in_memory(&server)
    })
    .map_err(|e| format!("host: {e}"))?;

    // `cli/run.rs`: the control socket and the update checks.
    let admin = host.bot_admin().ok_or("[bots] enabled must be true")?;
    let quiet = Logger::new(Level::Warn);
    let registries = registry::load(&file.bots, quiet).map_err(|e| e.to_string())?;
    let client = registry::network_client(
        registries,
        file.bots.http_proxy.as_deref(),
        &seen,
        Arc::clone(&clock),
    );
    let policy = HostConfig::from_file(&file)
        .map_err(|e| e.to_string())?
        .engine_config()
        .bots
        .ok_or("[bots] enabled must be true")?;
    let handler = Arc::new(EngineBotControl::new(
        admin,
        file.bots.allow_unsigned,
        host.bot_logs(),
        Some(Arc::new(client)),
        policy,
    ));
    let _checks = if file.bots.allow_update_checks {
        let auto = file.bots.auto_update == AutoUpdate::WithinGrants;
        Some(
            UpdateChecks::start(Arc::clone(&handler), auto, Arc::clone(&clock), log)
                .map_err(|e| e.to_string())?,
        )
    } else {
        None
    };
    let socket = file.layout().control_socket();
    let rounds = Arc::clone(&handler);
    let mut submitted = Vec::new();
    let _control = ControlServer::start(&socket, handler, log).map_err(|e| e.to_string())?;

    let mut owner = owner::Owner::create(&state.join("owner"), &server, host.address(), host_key)?;
    publish(&state.join("community"), &owner.community.to_b64())?;
    eprintln!("e2e-host: community {} ready", owner.community.to_b64());

    let request = state.join("request");
    loop {
        owner.idle();
        let Ok(text) = std::fs::read_to_string(&request) else {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        let _ = std::fs::remove_file(&request);
        let words: Vec<&str> = text.split_whitespace().collect();
        let answer: Result<Value, String> = match words.as_slice() {
            ["bots"] => owner.bots(),
            ["commands"] => owner.commands(),
            ["run", name] => owner.run_command(name, json!([])),
            ["run", name, rest @ ..] => serde_json::from_str(&rest.join(" "))
                .map_err(|e| format!("options: {e}"))
                .and_then(|options| owner.run_command(name, options)),
            ["click", message, custom_id] => owner.click(message, custom_id, json!([])),
            ["click", message, custom_id, rest @ ..] => serde_json::from_str(&rest.join(" "))
                .map_err(|e| format!("values: {e}"))
                .and_then(|values| owner.click(message, custom_id, values)),
            ["await", secs] => secs
                .parse()
                .map_err(|_| format!("await {secs}: not seconds"))
                .and_then(|s| owner.next_message(s)),
            ["round"] => {
                rounds.update_round(true, &mut submitted, log);
                owner.bots()
            }
            ["quit"] => break,
            _ => Err(format!("unknown request {text:?}")),
        };
        let line = match answer {
            Ok(v) => json!({"ok": true, "answer": v}),
            Err(e) => json!({"ok": false, "error": e}),
        };
        publish(&state.join("answer"), &format!("{line}\n"))?;
    }
    drop(_control);
    host.stop();
    Ok(())
}
