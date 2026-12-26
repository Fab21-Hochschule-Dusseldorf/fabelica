//! The MQTT side of a run (fabelica#40): the model's Subscribe and Publish blocks over the broker the
//! Coupling names. A message that came is taken at the start of the next step (each one counts, two
//! equal in a row too); a Publish's value is sent at the start of the step after the one it changed in,
//! from the values the step before ended with, never from inside the equations.

use super::cosim::Side;
use super::*;
use rumqttc::{Client, Connection, Event, LastWill, MqttOptions, Outgoing, Packet, QoS, SubscribeReasonCode, TlsConfiguration, Transport};
use std::sync::mpsc::{channel, Receiver, Sender};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum MqttKind {
    Subscribe,
    SubscribeBoolean,
    Publish,
    PublishBoolean,
    Connection,
}

/// The classes the run takes, and what each is.
pub(super) const MQTT_CLASSES: [(&str, MqttKind); 5] = [
    ("Fabelica.Automation.MQTT.Subscribe", MqttKind::Subscribe),
    ("Fabelica.Automation.MQTT.SubscribeBoolean", MqttKind::SubscribeBoolean),
    ("Fabelica.Automation.MQTT.Publish", MqttKind::Publish),
    ("Fabelica.Automation.MQTT.PublishBoolean", MqttKind::PublishBoolean),
    ("Fabelica.Automation.MQTT.Connection", MqttKind::Connection),
];

/// A block of the model's, by its path (`a5.toRobot`), with its parameters as written.
#[derive(Clone, Debug)]
pub(super) struct MqttPart {
    pub inst: String,
    pub kind: MqttKind,
    pub topic: String,
    pub field: String,
    pub qos: u8,
    pub retain: bool,
    /// its Topic or Field not read, why: a run at a broker refuses it
    pub bad: Option<String>,
}

/// The run's input a block's variable comes from: `mqtt__<inst>__<x>`.
pub(super) fn mqtt_signal(inst: &str, x: &str) -> String {
    format!("mqtt__{}__{x}", inst.replace('.', "__").replace(['[', ']', ','], "_"))
}

/// The variables of a block the run sets, each with its input.
pub(super) fn mqtt_outputs(p: &MqttPart) -> Vec<(&'static str, String)> {
    match p.kind {
        MqttKind::Subscribe | MqttKind::SubscribeBoolean => vec![("MqttValue", mqtt_signal(&p.inst, "value")), ("MqttCount", mqtt_signal(&p.inst, "count"))],
        MqttKind::Connection => vec![("MqttConnected", mqtt_signal(&p.inst, "connected"))],
        MqttKind::Publish | MqttKind::PublishBoolean => vec![],
    }
}

/// The broker, as the Coupling's MQTT has it.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct Broker {
    /// `mqtt://host:1883`, `mqtts://host:8883` (TLS, the computer's root certificates), `host`
    pub url: String,
    pub user: String,
    pub password: String,
    /// empty: `fabelica<process><time>`, 23 characters at most
    pub client_id: String,
    /// a topic for `online` (retained, once connected) and `offline` (its last will, and at the run's end)
    pub status: String,
}

/// Host, port and TLS of a broker's address.
fn address(url: &str) -> Result<(String, u16, bool), String> {
    let url = url.trim();
    let (tls, rest) = match url.split_once("://") {
        Some(("mqtt" | "tcp", r)) => (false, r),
        Some(("mqtts" | "ssl", r)) => (true, r),
        Some((s, _)) => return Err(format!("{url}: mqtt:// or mqtts://, not {s}://")),
        None => (false, url),
    };
    let rest = rest.trim_end_matches('/');
    // (an IPv6 address in brackets, `[fd00::5]:1883`: its colons not the port's)
    let (host, port) = match rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
        Some((h, p)) => (h, p.strip_prefix(':')),
        None => match rest.rsplit_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (rest, None),
        },
    };
    let port = match port {
        Some(p) => p.parse::<u16>().map_err(|_| format!("{url}: its port, a number"))?,
        None => if tls { 8883 } else { 1883 },
    };
    if host.is_empty() {
        return Err(format!("{url}: no host"));
    }
    Ok((host.to_string(), port, tls))
}

/// Whether `filter` (`a/+/c`, `a/#`) takes `topic`.
fn matches(filter: &str, topic: &str) -> bool {
    // (a `$` topic, `$SYS/broker/uptime`, not taken by a wildcard first level: MQTT 3.1.1 4.7.2)
    if topic.starts_with('$') && filter.starts_with(['#', '+']) {
        return false;
    }
    let mut t = topic.split('/');
    for f in filter.split('/') {
        match (f, t.next()) {
            ("#", _) => return true,
            ("+", Some(_)) => {}
            (f, Some(x)) if f == x => {}
            _ => return false,
        }
    }
    t.next().is_none()
}

/// Whether filter `a` takes every topic filter `b` takes: `fab/+/cmd` takes `fab/a/cmd`, `a/#` takes `a/+/c` and `a`.
fn covers(a: &str, b: &str) -> bool {
    if b.starts_with('$') && a.starts_with(['#', '+']) {
        return false;
    }
    let mut bs = b.split('/');
    for x in a.split('/') {
        match (x, bs.next()) {
            ("#", _) => return true,
            (_, Some("#")) => return false,
            ("+", Some(_)) => {}
            (x, Some(y)) if x == y && y != "+" => {}
            _ => return false,
        }
    }
    bs.next().is_none()
}

/// A message's value: the payload itself (a number, true/false, on/off), or `field` of a JSON object
/// (`a.b`: b inside a), a number, a Boolean or a string of a number.
fn value(payload: &[u8], field: &str) -> Option<f64> {
    let text = std::str::from_utf8(payload).ok()?.trim();
    let of_text = |t: &str| match t.to_ascii_lowercase().as_str() {
        "true" | "on" => Some(1.0),
        "false" | "off" => Some(0.0),
        t => t.parse::<f64>().ok().filter(|v| v.is_finite()),
    };
    if field.is_empty() {
        return of_text(text);
    }
    let root: serde_json::Value = serde_json::from_str(text).ok()?;
    let v = field.split('.').try_fold(&root, |v, k| v.get(k))?;
    match v {
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        serde_json::Value::String(s) => of_text(s),
        _ => None,
    }
}

/// A value as a message: `true`/`false` of a Boolean, else the number as short as it is (`3`, `0.25`);
/// in a JSON object `{"field": …}` where the block names a field, `{"a": {"b": …}}` of `a.b`.
fn payload(v: f64, boolean: bool, field: &str) -> String {
    let x = if boolean { (v > 0.5).to_string() } else { format!("{v}") };
    if field.is_empty() {
        return x;
    }
    // (`a.b`: b inside a, as a Subscribe's Field reads it)
    field.rsplit('.').fold(x, |inner, k| format!("{{{}: {inner}}}", serde_json::Value::from(k)))
}

enum Msg {
    Up,
    Down(String),
    /// a message: its topic, payload, whether the broker sent it retained (on a subscription, a reconnect's too)
    Got(String, Vec<u8>, bool),
    /// a subscription the broker refused (its access rules), or not sent
    Refused(String),
}

struct Sub {
    inst: String,
    filter: String,
    field: String,
    value: f64,
    count: f64,
    /// the last value of each topic its filter took (`plant/+/level`: each tank's), what a retained one
    /// sent again on a reconnect is compared with
    seen: std::collections::HashMap<String, f64>,
    /// a message it could not read: said once
    misread: bool,
}

struct Pub {
    inst: String,
    topic: String,
    field: String,
    qos: QoS,
    retain: bool,
    boolean: bool,
    last: Option<f64>,
}

/// The messages waiting for the run's next step at most (a run paused, a broker sending faster than it
/// steps): beyond them only each topic's latest and how many came, in [`MqttSide::overflow`].
const WAITING: usize = 10_000;

/// Messages beyond [`WAITING`]: each topic's latest payload, how many came, whether the latest was
/// retained; all of them taken after those in the channel, which are older.
type Overflow = Arc<Mutex<Vec<(String, Vec<u8>, u64, bool)>>>;

/// The run whose MQTT is under way: its client and whether another run took it over. One run at a time
/// is coupled, as with OPC UA and PROFINET: the next one's start lets this one go, a clean disconnect (no
/// last will, no `offline` over the new run's `online`).
static LIVE: Mutex<Option<(Client, Arc<AtomicBool>, Arc<AtomicBool>, String)>> = Mutex::new(None);

pub(super) struct MqttSide {
    client: Option<Client>,
    /// another run's start took MQTT over: nothing sent or taken here any more
    taken: Arc<AtomicBool>,
    /// the messages sent to the run's step and not taken yet
    backlog: Arc<std::sync::atomic::AtomicUsize>,
    overflow: Overflow,
    /// the run's end: its thread lets the connection go once its last messages are out, not connected again
    ended: Arc<AtomicBool>,
    rx: Receiver<Msg>,
    url: String,
    status: String,
    subs: Vec<Sub>,
    pubs: Vec<Pub>,
    /// the Connection blocks' inputs
    connections: Vec<String>,
    up: bool,
    /// the reason of the last lost connection, said once until it is up again
    down: Option<String>,
    /// the subscriptions refused, each said once
    refused: Vec<String>,
    got: u64,
    sent: u64,
    unsent: u64,
    said: Vec<String>,
}

fn qos(q: u8) -> QoS {
    if q >= 1 { QoS::AtLeastOnce } else { QoS::AtMostOnce }
}

impl MqttSide {
    /// Connected to `b` (in the background: the run starts at once, the messages come once it is up).
    pub(super) fn start(parts: &[MqttPart], b: &Broker) -> Result<Self, String> {
        let (host, port, tls) = address(&b.url)?;
        let id = if b.client_id.trim().is_empty() {
            // (23 characters at most, of 0-9a-zA-Z: what MQTT 3.1.1 has every broker take)
            let mut id = format!("fabelica{:x}{:x}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos()));
            id.truncate(23);
            id
        } else {
            b.client_id.trim().to_string()
        };
        let mut o = MqttOptions::new(id, host, port);
        o.set_keep_alive(std::time::Duration::from_secs(5));
        // (a message up to 1 MB, a JSON order list: rumqttc's 10 KB would drop the connection at a larger one)
        o.set_max_packet_size(1 << 20, 1 << 20);
        if !b.user.is_empty() {
            o.set_credentials(b.user.clone(), b.password.clone());
        }
        let status = b.status.trim().to_string();
        if !status.is_empty() {
            o.set_last_will(LastWill::new(status.clone(), "offline", QoS::AtLeastOnce, true));
        }
        if tls {
            let mut roots = rustls::RootCertStore::empty();
            for c in rustls_native_certs::load_native_certs().certs {
                _ = roots.add(c);
            }
            let cfg = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .with_safe_default_protocol_versions()
                .map_err(|e| format!("MQTT: TLS: {e}"))?
                .with_root_certificates(roots)
                .with_no_client_auth();
            o.set_transport(Transport::tls_with_config(TlsConfiguration::Rustls(Arc::new(cfg))));
        }
        let (client, connection) = Client::new(o, 256);
        // (each filter once, at the highest QoS of the blocks that take it)
        let mut filters: Vec<(String, u8)> = vec![];
        for p in parts.iter().filter(|p| matches!(p.kind, MqttKind::Subscribe | MqttKind::SubscribeBoolean)) {
            match filters.iter_mut().find(|x| x.0 == p.topic) {
                Some(x) => x.1 = x.1.max(p.qos),
                None => filters.push((p.topic.clone(), p.qos)),
            }
        }
        // (one a wider one covers, `fab/a/cmd` beside `fab/+/cmd`, not subscribed: the broker would send
        // each message once for each, counted twice; the run hands it to every block whose filter takes it)
        // ponytail: two that overlap without one covering the other (`a/+/c`, `a/b/+`) still may
        let (wide, covered): (Vec<&(String, u8)>, Vec<&(String, u8)>) = filters.iter().partition(|(f, _)| !filters.iter().any(|(g, _)| g != f && covers(g, f)));
        let covered: Vec<(String, QoS)> = covered.into_iter().map(|(f, q)| (f.clone(), qos(*q))).collect();
        let filters: Vec<(String, QoS)> = wide.into_iter().map(|(f, _)| (f.clone(), qos(filters.iter().filter(|(g, _)| covers(f, g)).map(|x| x.1).max().unwrap_or(0)))).collect();
        let (tx, rx) = channel();
        let (c, st, ended) = (client.clone(), status.clone(), Arc::new(AtomicBool::new(false)));
        let taken = Arc::new(AtomicBool::new(false));
        // (the run's before let go: taken over, its thread ending once its disconnect is out)
        let before = LIVE.lock().unwrap_or_else(|e| e.into_inner()).replace((client.clone(), ended.clone(), taken.clone(), status.clone()));
        if let Some((c, ended, taken, was)) = before {
            taken.store(true, Ordering::SeqCst);
            ended.store(true, Ordering::SeqCst);
            // (its status topic `offline` where the new run's is another one: not left `online`)
            // (sent as there is room in its queue, a slow broker's full one too, by a thread of its own: a clean
            // disconnect, no last will `offline` after the new run's `online`)
            let now = status.clone();
            std::thread::spawn(move || {
                if !was.is_empty() && was != now {
                    _ = c.publish(was, QoS::AtLeastOnce, true, "offline");
                }
                _ = c.disconnect();
            });
        }
        let (backlog, overflow): (Arc<std::sync::atomic::AtomicUsize>, Overflow) = Default::default();
        let (end, waiting, over) = (ended.clone(), backlog.clone(), overflow.clone());
        std::thread::spawn(move || listen(connection, c, filters, covered, st, end, tx, waiting, over));
        Ok(MqttSide {
            client: Some(client),
            taken,
            backlog,
            overflow,
            ended,
            rx,
            url: b.url.trim().to_string(),
            status,
            subs: parts.iter().filter(|p| matches!(p.kind, MqttKind::Subscribe | MqttKind::SubscribeBoolean)).map(|p| Sub { inst: p.inst.clone(), filter: p.topic.clone(), field: p.field.clone(), value: 0.0, count: 0.0, seen: Default::default(), misread: false }).collect(),
            pubs: parts.iter().filter(|p| matches!(p.kind, MqttKind::Publish | MqttKind::PublishBoolean)).map(|p| Pub { inst: p.inst.clone(), topic: p.topic.clone(), field: p.field.clone(), qos: qos(p.qos), retain: p.retain, boolean: p.kind == MqttKind::PublishBoolean, last: None }).collect(),
            connections: parts.iter().filter(|p| p.kind == MqttKind::Connection).map(|p| mqtt_signal(&p.inst, "connected")).collect(),
            up: false,
            down: None,
            refused: vec![],
            got: 0,
            sent: 0,
            unsent: 0,
            said: vec![],
        })
    }
}

/// The connection's thread: it connects, subscribes (again after a reconnect: a clean session forgets),
/// and hands on what comes; at the run's end (`ended`) it goes once its disconnect is out, or the
/// connection is not there: never connected again (a retained `online` after the run's `offline`).
#[allow(clippy::too_many_arguments)]
fn listen(mut connection: Connection, client: Client, filters: Vec<(String, QoS)>, covered: Vec<(String, QoS)>, status: String, ended: Arc<AtomicBool>, tx: Sender<Msg>, backlog: Arc<std::sync::atomic::AtomicUsize>, overflow: Overflow) {
    // (the subscriptions asked for, in order, till each goes out with its packet id; those out, by it, till acknowledged)
    let (mut asked, mut out) = (std::collections::VecDeque::<String>::new(), Vec::<(u16, String)>::new());
    // (those not queued yet, the queue full as the connection came back, and the status's `online`: tried
    // again with each event, not taken for refused)
    let (mut retry, mut online): (Vec<(String, QoS)>, bool) = (vec![], false);
    // (those the broker refused: a filter one of them covered subscribed on its own, `fab/a/cmd` where
    // `fab/+/cmd` is not allowed)
    let mut refused: Vec<String> = vec![];
    // (since when the run is over: its disconnect not queued, the queue full, the connection dropped a
    // few seconds later all the same, the broker's last will saying `offline`)
    let mut over_at: Option<std::time::Instant> = None;
    for ev in connection.iter() {
        let over = ended.load(Ordering::SeqCst);
        // (10 s: a disconnect queued behind a slow broker's messages has time to go out, no last will after it)
        if over && over_at.get_or_insert_with(std::time::Instant::now).elapsed() > std::time::Duration::from_secs(10) {
            break;
        }
        if !over {
            retry.retain(|(f, q)| client.try_subscribe(f.clone(), *q).map(|()| asked.push_back(f.clone())).is_err());
            online = online && client.try_publish(status.clone(), QoS::AtLeastOnce, true, "online").is_err();
        }
        let sent = match ev {
            Ok(Event::Outgoing(Outgoing::Disconnect)) | Err(_) if over => break,
            Ok(Event::Incoming(Packet::ConnAck(_))) if !over => {
                (asked.clear(), out.clear());
                retry = filters.clone();
                retry.retain(|(f, q)| client.try_subscribe(f.clone(), *q).map(|()| asked.push_back(f.clone())).is_err());
                online = !status.is_empty() && client.try_publish(status.clone(), QoS::AtLeastOnce, true, "online").is_err();
                tx.send(Msg::Up)
            }
            // (beyond WAITING, the run not stepping: each topic's latest kept and counted, not each one; and
            // so each after it till the step has taken them, none newer through the channel before them)
            Ok(Event::Incoming(Packet::Publish(p))) => {
                let mut o = overflow.lock().unwrap_or_else(|e| e.into_inner());
                if o.is_empty() && backlog.load(Ordering::SeqCst) < WAITING {
                    drop(o);
                    backlog.fetch_add(1, Ordering::SeqCst);
                    tx.send(Msg::Got(p.topic, p.payload.to_vec(), p.retain))
                } else {
                    match o.iter_mut().find(|x| x.0 == p.topic) {
                        Some(x) => (x.1 = p.payload.to_vec(), x.2 += 1, x.3 = p.retain).1,
                        None => o.push((p.topic, p.payload.to_vec(), 1, p.retain)),
                    }
                    Ok(())
                }
            }
            Ok(Event::Outgoing(Outgoing::Subscribe(id))) => {
                out.extend(asked.pop_front().map(|f| (id, f)));
                Ok(())
            }
            Ok(Event::Incoming(Packet::SubAck(a))) => match out.iter().position(|x| x.0 == a.pkid).map(|k| out.remove(k).1) {
                Some(f) if a.return_codes.contains(&SubscribeReasonCode::Failure) => {
                    refused.push(f.clone());
                    // (those it covered that nothing else under way covers, none refused already; of them the
                    // widest only, `a/b/#` not beside `a/b/c`)
                    let live = |h: &String| !refused.contains(h);
                    let alone: Vec<(String, QoS)> = covered.iter().filter(|(g, _)| covers(&f, g) && live(g) && !filters.iter().chain(&retry).any(|(h, _)| live(h) && covers(h, g)) && !asked.contains(g) && !out.iter().any(|x| x.1 == *g)).cloned().collect();
                    let widest: Vec<(String, QoS)> = alone.iter().filter(|(g, _)| !alone.iter().any(|(h, _)| h != g && covers(h, g))).cloned().collect();
                    retry.extend(widest);
                    tx.send(Msg::Refused(f))
                }
                _ => Ok(()),
            },
            Ok(_) => Ok(()),
            Err(rumqttc::ConnectionError::RequestsDone) => break,
            Err(e) => {
                let sent = tx.send(Msg::Down(e.to_string()));
                // (tried again on the next poll: not at once, a broker that is not there is asked once a second)
                std::thread::sleep(std::time::Duration::from_secs(1));
                sent
            }
        };
        if sent.is_err() {
            break; // (the run is over)
        }
    }
}

impl Side for MqttSide {
    fn step(&mut self, s: &mut rumoca_sim::SimulationSession, _to: f64, _live: &Live) -> Result<(), String> {
        // (another run started with MQTT: it couples it now; this one sends nothing more, said once)
        if self.taken.load(Ordering::SeqCst) && self.client.is_some() {
            self.client = None;
            self.up = false;
            self.said.push(format!("MQTT: let go at {} s: a run started after it couples MQTT now (one run at a time, as OPC UA and PROFINET)", num(s.time())));
        }
        let taken = self.client.is_none() && self.taken.load(Ordering::SeqCst);
        while let Ok(m) = self.rx.try_recv() {
            match m {
                // (taken over meanwhile: its connection not this run's any more)
                Msg::Up | Msg::Down(_) if taken => {}
                Msg::Up => {
                    self.up = true;
                    // (each Publish's value sent again once connected: one lost as the connection went, a
                    // broker that lost its retained ones)
                    self.pubs.iter_mut().for_each(|p| p.last = None);
                    self.said.push(format!("MQTT: connected to {} at {} s", self.url, num(s.time())));
                    self.down = None;
                }
                Msg::Down(e) => {
                    self.up = false;
                    if self.down.is_none() {
                        self.said.push(format!("MQTT: no connection to {} at {} s ({e}): tried again each second", self.url, num(s.time())));
                    }
                    self.down = Some(e);
                }
                // (once each: after a reconnect it is refused again)
                Msg::Refused(f) => {
                    let text = format!("MQTT: the broker refused the subscription to {f} (its access rules?): the Subscribe blocks of it get nothing");
                    if !self.refused.contains(&f) {
                        self.said.push(text);
                        self.refused.push(f);
                    }
                }
                Msg::Got(topic, p, retained) => {
                    self.backlog.fetch_sub(1, Ordering::SeqCst);
                    self.take(&topic, &p, retained, 1);
                }
            }
        }
        // (those held back, newer than the channel's: after them, each topic's latest)
        let over = std::mem::take(&mut *self.overflow.lock().unwrap_or_else(|e| e.into_inner()));
        for (topic, p, n, retained) in over {
            self.take(&topic, &p, retained, n);
        }
        let mut set: Vec<(String, f64)> = self.subs.iter().flat_map(|x| [(mqtt_signal(&x.inst, "value"), x.value), (mqtt_signal(&x.inst, "count"), x.count)]).collect();
        set.extend(self.connections.iter().map(|c| (c.clone(), if self.up { 1.0 } else { 0.0 })));
        if !set.is_empty() {
            let batch: Vec<(&str, f64)> = set.iter().map(|(n, v)| (n.as_str(), *v)).collect();
            s.set_inputs(&batch).map_err(|e| format!("MQTT: {e}"))?;
        }
        // (what the Publish blocks have now, the step before's end: sent where it changed; none queued while
        // the connection is down, the queue not filled with what is old by then: the latest sent once it is up)
        if !self.pubs.is_empty() && self.up {
            let names: Vec<String> = self.pubs.iter().map(|p| format!("{}.U", p.inst)).collect();
            // (none at all: each by its name)
            let values = s.selected_values(&names).unwrap_or_else(|_| vec![None; names.len()]);
            let client = self.client.as_ref();
            for (p, v) in self.pubs.iter_mut().zip(values) {
                // (NaN, inf: no number of JSON's, not sent)
                let Some(v) = v.or_else(|| s.get(&format!("{}.U", p.inst)).ok().flatten()).filter(|v| v.is_finite()) else { continue };
                if p.last == Some(v) {
                    continue;
                }
                // (one not queued, the queue full: tried again the next step, not taken for sent)
                match client.map(|c| c.try_publish(p.topic.clone(), p.qos, p.retain, payload(v, p.boolean, &p.field))) {
                    Some(Ok(())) => {
                        p.last = Some(v);
                        self.sent += 1;
                    }
                    _ => self.unsent += 1,
                }
            }
        }
        Ok(())
    }

    fn said(&mut self) -> Vec<String> {
        std::mem::take(&mut self.said)
    }

    fn started(&self, _from_snapshot: bool) -> Vec<String> {
        let list = |v: Vec<&str>| if v.is_empty() { "none".to_string() } else { v.join(", ") };
        let mut subs: Vec<&str> = self.subs.iter().map(|x| x.filter.as_str()).collect();
        subs.sort_unstable();
        subs.dedup();
        vec![format!("MQTT: broker {}, subscribed to {}; publishing {}", self.url, list(subs), list(self.pubs.iter().map(|p| p.topic.as_str()).collect()))]
    }

    fn finish(&mut self) -> Vec<String> {
        self.end();
        let mut said = self.said();
        let lost = if self.unsent > 0 { format!(", {} not sent (its queue full: no connection)", self.unsent) } else { String::new() };
        said.push(format!("MQTT: {} message{} received, {} sent{lost}", self.got, if self.got == 1 { "" } else { "s" }, self.sent));
        said
    }
}

impl MqttSide {
    /// `n` messages on `topic`, the last `p`, taken by the Subscribe blocks whose filter takes it.
    fn take(&mut self, topic: &str, p: &[u8], retained: bool, n: u64) {
        self.got += n;
        for sub in self.subs.iter_mut().filter(|x| matches(&x.filter, topic)) {
            match value(p, &sub.field) {
                // (a retained one sent again as the connection came back, the same as that topic had: no
                // new message, not counted)
                Some(v) if retained && sub.seen.get(topic) == Some(&v) => {}
                Some(v) => {
                    sub.value = v;
                    sub.count += n as f64;
                    sub.seen.insert(topic.to_string(), v);
                }
                None if !sub.misread => {
                    sub.misread = true;
                    let text = String::from_utf8_lossy(p).chars().take(60).collect::<String>();
                    sub.said_misread(topic, &text, &mut self.said);
                }
                None => {}
            }
        }
    }

    /// The connection let go: `offline` and a disconnect sent, its thread ending once they are out.
    fn end(&mut self) {
        self.ended.store(true, Ordering::SeqCst);
        // (the one under way no more: let go)
        let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        if live.as_ref().is_some_and(|l| Arc::ptr_eq(&l.1, &self.ended)) {
            *live = None;
        }
        drop(live);
        // (taken over: its disconnect sent by the run after it, no `offline` over that one's `online`)
        if self.taken.load(Ordering::SeqCst) {
            self.client = None;
        }
        if let Some(c) = self.client.take() {
            if !self.status.is_empty() {
                _ = c.try_publish(self.status.clone(), QoS::AtLeastOnce, true, "offline");
            }
            _ = c.try_disconnect();
        }
    }
}

/// (a run abandoned or panicked never finishes its sides: its connection let go all the same, not
/// kept with its subscriptions and a retained `online` for as long as the app runs)
impl Drop for MqttSide {
    fn drop(&mut self) {
        self.end();
    }
}

impl Sub {
    fn said_misread(&self, topic: &str, text: &str, said: &mut Vec<String>) {
        let what = if self.field.is_empty() { "a number or true/false".to_string() } else { format!("a JSON object with a number or a Boolean at {}", self.field) };
        said.push(format!("MQTT: {}: a message on {topic} not read, \"{text}\": {what} (said once)", self.inst));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_values_and_payloads() {
        assert!(matches("a/b", "a/b") && matches("a/+/c", "a/x/c") && matches("a/#", "a/b/c") && matches("#", "x"));
        assert!(!matches("a/b", "a/b/c") && !matches("a/+", "a/b/c") && !matches("a/b/c", "a/b"));
        assert!(covers("fab/+/cmd", "fab/a/cmd") && covers("a/#", "a/+/c") && covers("a/#", "a") && covers("x", "x"));
        assert!(!covers("fab/a/cmd", "fab/+/cmd") && !covers("a/+", "a/#") && !covers("a/+/c", "a/b/+"));
        assert!(!matches("#", "$SYS/broker/uptime") && !matches("+/broker/uptime", "$SYS/broker/uptime") && matches("$SYS/#", "$SYS/broker/uptime") && !covers("#", "$SYS/#"));
        assert_eq!(value(b" 2.5 ", ""), Some(2.5));
        assert_eq!(value(b"TRUE", ""), Some(1.0));
        assert_eq!(value(br#"{"a": {"b": false}}"#, "a.b"), Some(0.0));
        assert_eq!(value(br#"{"cmd": "7"}"#, "cmd"), Some(7.0));
        assert_eq!(value(br#"{"cmd": "go"}"#, "cmd"), None);
        assert_eq!(value(b"{}", ""), None);
        assert_eq!(payload(3.0, false, ""), "3");
        assert_eq!(payload(0.25, false, "level"), r#"{"level": 0.25}"#);
        assert_eq!(payload(1.0, true, ""), "true");
        assert_eq!(payload(2.0, false, "pv.level"), r#"{"pv": {"level": 2}}"#);
        assert_eq!(value(payload(2.0, false, "pv.level").as_bytes(), "pv.level"), Some(2.0));
        assert_eq!(address("mqtts://broker.lab").unwrap(), ("broker.lab".into(), 8883, true));
        assert_eq!(address("10.0.0.2:1884").unwrap(), ("10.0.0.2".into(), 1884, false));
        assert_eq!(address("mqtt://[fd00::5]:1884").unwrap(), ("fd00::5".into(), 1884, false));
        assert_eq!(address("mqtts://[::1]").unwrap(), ("::1".into(), 8883, true));
        assert!(address("http://x").is_err());
    }

    /// A model that inherits its MQTT blocks (`extends Base`): their inputs bound in its extends clause, it runs.
    #[test]
    fn inherited_blocks_are_bound_in_the_extends_clause() {
        let dir = std::env::temp_dir().join(format!("fabelica-mqtt-base-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("MqttBase.mo"), "model MqttBase\n  Fabelica.Automation.MQTT.Subscribe rx(Topic = \"fab/b/in\");\nend MqttBase;\n").unwrap();
        let text = "model MqttLine\n  extends Modelica.Icons.Example;\n  extends MqttBase;\n  annotation(experiment(StopTime = 0.1, Interval = 0.05));\nend MqttLine;\n";
        let (_, log, said, error) = run_to_end_given(&load(text), Some(&dir), &[], &Given::default()).unwrap_or_else(|e| panic!("{e}"));
        _ = std::fs::remove_dir_all(&dir);
        assert_eq!(error, None);
        assert!(log.iter().chain(&said).any(|l| l.starts_with("MQTT: 1 MQTT block of the model's, MQTT is off")), "{log:?} {said:?}");
        let src = "model L\n  extends B(k = 2) annotation(x);\nend L;\n";
        assert_eq!(super::super::syntax::with_extends_modifiers(src, "rx", &[("MqttValue".into(), "v".into())], &|_| true).unwrap(), "model L\n  extends B(k = 2, rx(MqttValue = v)) annotation(x);\nend L;\n");
        assert_eq!(super::super::syntax::with_extends_modifiers("model L\n  extends A;\n  extends P.B;\nend L;\n", "rx", &[("MqttValue".into(), "v".into())], &|b| b == "P.B").unwrap(), "model L\n  extends A;\n  extends P.B(rx(MqttValue = v));\nend L;\n");
        assert_eq!(super::super::syntax::with_extends_modifiers("model L\n  extends B(rx(Topic = \"a\"));\nend L;\n", "rx", &[("MqttValue".into(), "v".into())], &|_| true).unwrap(), "model L\n  extends B(rx(Topic = \"a\", MqttValue = v));\nend L;\n");
        assert_eq!(super::super::syntax::with_extends_modifiers("model L\n  extends B(a5(k = 1));\nend L;\n", "a5", &[("filler.FlowCount".into(), "c".into()), ("filler.FlowBlocked".into(), "b".into())], &|_| true).unwrap(), "model L\n  extends B(a5(k = 1, filler(FlowCount = c, FlowBlocked = b)));\nend L;\n");
        assert_eq!(super::super::syntax::with_decl_modifiers("model L\n  Station a5(filler(Volume = 2));\nend L;\n", "a5", &[("filler.FlowCount".into(), "c".into())]).unwrap(), "model L\n  Station a5(filler(Volume = 2, FlowCount = c));\nend L;\n");
        assert_eq!(super::super::syntax::with_decl_modifiers("model L\n  Station a5(filler.Volume = 2);\nend L;\n", "a5", &[("filler.FlowCount".into(), "c".into())]).unwrap(), "model L\n  Station a5(filler(Volume = 2, FlowCount = c));\nend L;\n");
        assert_eq!(super::super::syntax::with_decl_modifiers("model L\n  Station st[2](each filler(Volume = 2));\nend L;\n", "st", &[("filler.FlowCount".into(), "{a, b}".into())]).unwrap(), "model L\n  Station st[2](filler(each Volume = 2, FlowCount = {a, b}));\nend L;\n");
        assert_eq!(super::super::syntax::with_decl_modifiers("model L\n  Station st[2](each filler.Volume = 2);\nend L;\n", "st", &[("filler.FlowCount".into(), "{a, b}".into())]).unwrap(), "model L\n  Station st[2](filler(each Volume = 2, FlowCount = {a, b}));\nend L;\n");
        assert_eq!(super::super::syntax::with_extends_modifiers("model L\n  extends P.B;\nend L;\n", "rx", &[("MqttValue".into(), "v".into())], &|_| true).unwrap(), "model L\n  extends P.B(rx(MqttValue = v));\nend L;\n");
    }

    /// A run at a broker (mosquitto, where the computer has one: else said and passed): a message it
    /// subscribed to taken, each one counted, its count published back as it changes, its connection told.
    #[test]
    fn a_run_subscribes_and_publishes() {
        let Ok(probe) = std::process::Command::new("mosquitto").arg("-h").output() else {
            eprintln!("no mosquitto: a_run_subscribes_and_publishes not run");
            return;
        };
        drop(probe);
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let mut broker = std::process::Command::new("mosquitto").args(["-p", &port.to_string()]).stderr(std::process::Stdio::null()).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let url = format!("mqtt://127.0.0.1:{port}");
        // (the other side: a client of its own, what comes on out and status kept)
        let (c, mut conn) = Client::new(MqttOptions::new("test-peer", "127.0.0.1", port), 16);
        c.subscribe("fab/t/#", QoS::AtLeastOnce).unwrap();
        let seen = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
        let to = seen.clone();
        std::thread::spawn(move || for ev in conn.iter() {
            match ev {
                Ok(Event::Incoming(Packet::Publish(p))) => to.lock().unwrap().push((p.topic, String::from_utf8_lossy(&p.payload).into())),
                Err(_) => break,
                _ => {}
            }
        });
        let text = "model MqttEcho\n  Fabelica.Automation.MQTT.Subscribe rx(Topic = \"fab/t/in\", Field = \"v\") annotation(Placement(transformation(origin = {-40, 0}, extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Automation.MQTT.Publish tx(Topic = \"fab/t/out\") annotation(Placement(transformation(origin = {40, 0}, extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Automation.MQTT.Connection link annotation(Placement(transformation(origin = {0, 40}, extent = {{-10, -10}, {10, 10}})));\nequation\n  connect(rx.Count, tx.U);\n  annotation(experiment(StopTime = 2.5, Interval = 0.02));\nend MqttEcho;\n";
        let (end, ended) = channel();
        let log = Arc::new(Mutex::new(vec![]));
        let lg = log.clone();
        let broker_of_run = Broker { url: url.clone(), status: "fab/t/status".into(), ..Default::default() };
        let st = start_coupled(&load(text), None, &[], 1.0, false, None, move |t| {
            lg.lock().unwrap().extend(t.log);
            if t.done {
                void(end.send(t.error));
            }
        }, Arc::new(|_| {}), &Given { mqtt: Some(broker_of_run), ..Default::default() }).unwrap_or_else(|e| panic!("{e}"));
        std::thread::sleep(std::time::Duration::from_millis(1000));
        // (the same message twice: two)
        for _ in 0..2 {
            c.publish("fab/t/in", QoS::AtLeastOnce, false, r#"{"v": 4.5}"#).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        let error = ended.recv().unwrap();
        // (longer than a reconnect's second: no `online` again after the run's `offline`)
        std::thread::sleep(std::time::Duration::from_millis(1500));
        _ = broker.kill();
        let log = log.lock().unwrap().clone();
        assert_eq!(error, None, "{log:?}");
        let last = |n: &str| *trace(n, st.id, None).unwrap().unwrap_or_else(|e| panic!("{e}")).1.last().unwrap();
        assert_eq!((last("rx.Y"), last("rx.Count"), last("link.Connected")), (4.5, 2.0, 1.0), "{log:?}");
        let seen = seen.lock().unwrap().clone();
        let out: Vec<&str> = seen.iter().filter(|x| x.0 == "fab/t/out").map(|x| x.1.as_str()).collect();
        assert_eq!(out, ["0", "1", "2"], "{seen:?}");
        let status: Vec<&str> = seen.iter().filter(|x| x.0 == "fab/t/status").map(|x| x.1.as_str()).collect();
        assert_eq!(status, ["online", "offline"], "{seen:?}");
        assert!(st.log.iter().any(|l| l.starts_with("MQTT: broker mqtt://127.0.0.1") && l.contains("subscribed to fab/t/in; publishing fab/t/out")), "{:?}", st.log);
        assert!(log.iter().any(|l| l == "MQTT: 2 messages received, 3 sent"), "{log:?}");
    }
}
