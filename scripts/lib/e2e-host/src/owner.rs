//! The community owner: a `simplex_client::Client` on the in-memory SMP server and a protocol
//! `Session` to the host, as in the host's own live tests (`tests/e2e/{peer,flow}.rs`).

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};
use simplex_client::agent::testing::FakeSmp;
use simplex_client::{Client, Event};
use zaun_community_engine::clock::{Clock, SystemClock};
use zaun_community_protocol::client::owner::{self, DescriptorContent, HostInfo};
use zaun_community_protocol::client::{
    ClientEvent, ExpectedHost, Response, Session, SessionConfig, SessionState, member,
};
use zaun_community_protocol::command::Body;
use zaun_community_protocol::command::{app, bot, interaction};
use zaun_community_protocol::event::Event as Pushed;
use zaun_community_protocol::ids::{ChannelId, CommunityId, RequestId};
use zaun_community_protocol::keys::PublicKey;
use zaun_host::transport::wire;

/// The store passphrase of the owner's test store.
const STORE_KEY: &str = "e2e-test-only";

pub fn now_ms() -> u64 {
    SystemClock.now_ms()
}

/// The owner, connected to the host, with the community it created.
pub struct Owner {
    client: Client,
    friend: i64,
    session: Session,
    inbox: Vec<ClientEvent>,
    /// Commands seen in `command.list`, by name, kept after they leave it.
    known: Vec<(String, Value)>,
    pub community: CommunityId,
    pub general: ChannelId,
}

impl Owner {
    /// Connects to `address`, says hello and creates a community on the host `host_key`.
    pub fn create(
        dir: &Path,
        server: &std::sync::Arc<FakeSmp>,
        address: &str,
        host_key: PublicKey,
    ) -> Result<Self, String> {
        let client = Client::builder(dir)
            .name("owner")
            .key(STORE_KEY)
            .data_tag(wire::DATA_TAG)
            .log(std::io::sink())
            .timeout(Duration::from_secs(30))
            .start_in_memory(server)
            .map_err(|e| format!("owner client: {e}"))?;
        client
            .connect(address)
            .map_err(|e| format!("connect: {e}"))?;
        let mut friend = None;
        for _ in 0..90 {
            if let Ok(Event::FriendAdd(f)) = client.next_event(Duration::from_secs(1)) {
                friend = Some(f.id());
                break;
            }
        }
        let friend = friend.ok_or("the host did not accept the owner within 90 s")?;
        let mut config = SessionConfig::new(ExpectedHost::Key(host_key.clone()), None);
        config.text_budget = zaun_host::budget::TEXT_BUDGET;
        let root = owner::generate_root_key().map_err(|e| format!("{e:?}"))?;
        let mut me = Self {
            client,
            friend,
            session: Session::new(config),
            inbox: Vec::new(),
            known: Vec::new(),
            community: zaun_community_protocol::crypto::community_id(&root.public_key()),
            general: ChannelId::random().map_err(|e| format!("{e:?}"))?,
        };
        me.session
            .hello(now_ms())
            .map_err(|e| format!("hello: {e:?}"))?;
        me.wait(60, |o| o.session.state() == &SessionState::Ready)?;
        let key = member::generate_member_key().map_err(|e| format!("{e:?}"))?;
        let challenge = me.session.host_challenge().ok_or("no host challenge")?;
        let info = HostInfo::new(host_key, vec![address.to_owned()]);
        let content = DescriptorContent::new("Registry e2e");
        let genesis = owner::genesis(&root, &key.public_key(), content, &info, now_ms())
            .map_err(|e| format!("genesis: {e:?}"))?;
        let body = owner::create_body(&genesis, &key, challenge, "Owner", now_ms())
            .map_err(|e| format!("create: {e:?}"))?;
        me.community = genesis.community_id();
        let created = me.call(&body, None)?;
        let general = created["cursors"]["channels"][0]["channel_id"].clone();
        me.general = serde_json::from_value(general).map_err(|e| format!("general: {e}"))?;
        Ok(me)
    }

    /// Feeds arrived texts to the session, drives its timers and sends what it queued.
    fn pump(&mut self) {
        while let Ok(event) = self.client.next_event(Duration::from_millis(20)) {
            if let Event::Data { tag, json, .. } = event
                && let Some(text) = wire::frame(&tag, &json)
            {
                let events = self.session.receive(text, now_ms());
                self.inbox.extend(events);
            }
        }
        let timed = self.session.poll_timeouts(now_ms());
        self.inbox.extend(timed);
        for text in self.session.drain_transmit() {
            // A failed send is retried by the session.
            let _ = wire::send_frame(&self.client, self.friend, &text);
        }
    }

    /// Pumps until `done` holds, or fails after `secs` seconds.
    fn wait(&mut self, secs: u64, mut done: impl FnMut(&Self) -> bool) -> Result<(), String> {
        let deadline = now_ms() + secs * 1000;
        loop {
            self.pump();
            if let Some(ClientEvent::WelcomeRejected(e)) = self.inbox.first() {
                return Err(format!("welcome rejected: {e:?}"));
            }
            if done(self) {
                return Ok(());
            }
            if now_ms() > deadline {
                return Err(format!("timed out after {secs} s"));
            }
        }
    }

    fn response(&self, id: RequestId) -> Option<&Response> {
        self.inbox.iter().find_map(|e| match e {
            ClientEvent::Response(r) if r.request_id == id => Some(r),
            _ => None,
        })
    }

    /// Sends `body` and waits for its answer, as JSON.
    fn call<B: Body>(&mut self, body: &B, channel: Option<ChannelId>) -> Result<Value, String> {
        let id = self
            .session
            .send(body, Some(self.community), channel, now_ms())
            .map_err(|e| format!("send: {e:?}"))?;
        self.wait(60, |o| o.response(id).is_some())?;
        let r = self.response(id).ok_or("no response")?;
        match &r.result {
            Ok(raw) => serde_json::from_str(raw.get()).map_err(|e| e.to_string()),
            Err(e) => Err(format!(
                "{} refused: {}",
                r.kind,
                serde_json::to_string(e).unwrap_or_else(|_| format!("{e:?}"))
            )),
        }
    }

    /// `bot.list`, as the members see the installed bots.
    pub fn bots(&mut self) -> Result<Value, String> {
        let body: bot::List = serde_json::from_value(json!({})).map_err(|e| e.to_string())?;
        self.call(&body, None)
    }

    /// `command.list`: every bot's registered commands.
    pub fn commands(&mut self) -> Result<Value, String> {
        let body: app::List = serde_json::from_value(json!({})).map_err(|e| e.to_string())?;
        self.call(&body, None)
    }

    /// Runs `/NAME` in the general channel and waits for the bot's answer to it. `listed`
    /// says whether `command.list` still shows the command; when it does not, the command id
    /// seen earlier is used, so the answer shows what members get.
    pub fn run_command(&mut self, name: &str) -> Result<Value, String> {
        let mut listed = Value::Null;
        // The bot registers its commands from its own session when it starts.
        for _ in 0..15 {
            let list = self.commands()?;
            if let Some(c) = list["commands"]
                .as_array()
                .and_then(|c| c.iter().find(|c| c["name"] == name).cloned())
            {
                listed = c;
                break;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        let command = if listed.is_null() {
            let seen = self
                .known
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, c)| c.clone());
            seen.ok_or_else(|| format!("no /{name} command was registered within 15 s"))?
        } else {
            self.known.retain(|(n, _)| n != name);
            self.known.push((name.to_owned(), listed.clone()));
            listed.clone()
        };
        let mut out = json!({"command": name, "listed": !listed.is_null(),
            "bot_id": command["bot_id"], "content": null});
        let create: interaction::Create = serde_json::from_value(
            json!({"type": 2, "data": {"command_id": command["command_id"], "options": []}}),
        )
        .map_err(|e| e.to_string())?;
        let created = match self.call(&create, Some(self.general)) {
            Ok(c) => c,
            Err(e) => {
                out["error"] = json!(e);
                return Ok(out);
            }
        };
        let wanted = created["interaction_id"].clone();
        let answer = |o: &Self| {
            o.inbox.iter().find_map(|e| match e {
                ClientEvent::Event(r) => match &r.event {
                    Pushed::MessageCreated(m) => {
                        let v = serde_json::to_value(m).ok()?;
                        (v["interaction_metadata"]["interaction_id"] == wanted).then_some(v)
                    }
                    _ => None,
                },
                _ => None,
            })
        };
        match self
            .wait(30, |o| answer(o).is_some())
            .ok()
            .and_then(|()| answer(self))
        {
            Some(m) => {
                out["content"] = m["content"].clone();
                out["author_id"] = m["author_id"].clone();
            }
            None => out["error"] = json!("no answer within 30 s"),
        }
        Ok(out)
    }

    /// Keeps the session alive between requests.
    pub fn idle(&mut self) {
        self.pump();
    }
}
