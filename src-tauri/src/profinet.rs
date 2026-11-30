//! The PROFINET coupling: a run's signals are channels of the IO device stations that a
//! pn-device-sim (a PROFINET IO device simulator, run on its own) shows a PLC; fabelica reads and
//! sets them through that simulator's HTTP API (`http://127.0.0.1:8099`). A model's input takes an
//! output channel (the PLC writes it), a model's output an input channel (the PLC reads it).
//!
//! It is a client coupling as the OPC UA client's: one at a time (crate::coupling), ended where
//! that one is, fed the model's values by the same publish.

use crate::coupling::Node;
use crate::modelica::Signal;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// A station's channel as the simulator shows it (its value as the channel's scale gives it).
#[derive(serde::Deserialize, Clone, Default, Debug)]
#[serde(default, rename_all = "camelCase")]
struct Channel {
    id: String,
    name: String,
    dir: String,
    kind: String,
    unit: String,
    lo: f64,
    hi: f64,
    raw_lo: f64,
    raw_hi: f64,
    #[serde(rename = "type")]
    data_type: String,
    on: Option<bool>,
    physical: Option<f64>,
    normalized: Option<f64>,
    raw: Option<f64>,
    /// its bytes, where its value is no number (its data type none, or a Float32's NaN)
    hex: String,
    /// an output the PLC marks valid (in data exchange); inputs always
    good: bool,
}

/// What a channel is coupled as: the simulator's own choice of what to show.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Field {
    /// a digital channel: on or off
    On,
    /// a channel with a unit: its value in it
    Physical,
    Normalized,
    Raw,
}

impl Field {
    /// Its key in the simulator's JSON (`{"physical": 12}`).
    fn key(self) -> &'static str {
        match self {
            Field::On => "on",
            Field::Physical => "physical",
            Field::Normalized => "normalized",
            Field::Raw => "raw",
        }
    }

    /// A channel's value `v` set as this: a digital channel's on, else the number as it is (the
    /// simulator rounds its raw value and holds it within its data type, as a module saturates; an
    /// underrange or overrange, a wire break's 0 mA, reaches the PLC as such).
    fn json(self, v: f64) -> serde_json::Value {
        match self {
            Field::On => serde_json::json!({ "on": v != 0.0 }),
            f => serde_json::json!({ f.key(): v }),
        }
    }
}

impl Channel {
    /// What the simulator takes a value as (its rawOf): physical where it has a unit and a range,
    /// normalized where a raw range, else raw.
    fn field(&self) -> Field {
        if self.kind == "digital" {
            Field::On
        } else if self.kind == "raw" || self.kind == "off" || self.raw_hi == self.raw_lo {
            Field::Raw
        } else if !self.unit.is_empty() && self.hi != self.lo {
            Field::Physical
        } else if self.kind != "temperature" {
            Field::Normalized
        } else {
            Field::Raw
        }
    }

    /// Whether its data type is a number the simulator reads and writes (its readNumber's).
    fn number(&self) -> bool {
        self.digital() || matches!(self.data_type.as_str(), "Unsigned8" | "Integer8" | "Unsigned16" | "Integer16" | "Unsigned32" | "Integer32" | "Float32")
    }

    fn digital(&self) -> bool {
        self.field() == Field::On
    }

    /// Its scale: what it is coupled as, its unit, range and raw range.
    fn scale(&self) -> Scale {
        (self.field(), self.unit.clone(), self.lo, self.hi, self.raw_lo, self.raw_hi)
    }

    /// What it is coupled as, in words: its unit where physical (mA), else normalized, raw, on.
    fn shown(&self) -> String {
        if self.field() == Field::Physical { self.unit.clone() } else { self.field().key().to_string() }
    }

    #[cfg(test)]
    fn value(&self) -> Option<f64> {
        self.value_as(self.field())
    }

    /// Its value as `f` (none: no number, a Float32's NaN; or no such value in its scale).
    fn value_as(&self, f: Field) -> Option<f64> {
        match f {
            Field::On => self.on.map(|b| f64::from(u8::from(b))),
            Field::Physical => self.physical,
            Field::Normalized => self.normalized,
            Field::Raw => self.raw,
        }
    }
}

/// A channel's scale: what it is coupled as, its unit, range, raw range.
type Scale = (Field, String, f64, f64, f64, f64);

/// The HTTP client of the browsing and the couplings, one for all: its connections kept.
fn client() -> Result<reqwest::Client, String> {
    static ONE: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    if let Some(c) = ONE.get() {
        return Ok(c.clone());
    }
    let _ = rustls::crypto::ring::default_provider().install_default(); // (there already: the updater's, the same)
    // (a simulator on this machine or the lab's network: no proxy between, whatever the system's)
    let c = reqwest::Client::builder().timeout(Duration::from_secs(2)).no_proxy().build().map_err(|e| e.to_string())?;
    Ok(ONE.get_or_init(|| c).clone())
}

/// The simulator's address (`127.0.0.1:8099` as http://127.0.0.1:8099) with `path` after it, each
/// segment encoded (`rio 1` a station of its own, not a path).
fn api(url: &str, path: &[&str]) -> Result<reqwest::Url, String> {
    let url = url.trim();
    if url.contains("://") && !url.starts_with("http://") && !url.starts_with("https://") {
        return Err(format!("{url}: a pn-device-sim's address is http://, say http://127.0.0.1:8099"));
    }
    let mut u = reqwest::Url::parse(&if url.contains("://") { url.to_string() } else { format!("http://{url}") }).map_err(|e| format!("{url}: {e}"))?;
    u.path_segments_mut().map_err(|()| format!("{url}: no address of a pn-device-sim"))?.pop_if_empty().extend(path);
    Ok(u)
}

/// A station's channels.
fn channels_of(url: &str, station: &str) -> Result<reqwest::Url, String> {
    api(url, &["api", "stations", station, "channels"])
}

/// The simulator's answer to a GET of `at`.
async fn get<T: serde::de::DeserializeOwned>(http: &reqwest::Client, at: reqwest::Url) -> Result<T, String> {
    let r = http.get(at.clone()).send().await.map_err(|e| unreachable(&at, e))?;
    if !r.status().is_success() {
        return Err(format!("{}: {}", at.path(), r.text().await.unwrap_or_default().trim()));
    }
    r.json().await.map_err(|e| format!("{}: {e}", at.path()))
}

fn unreachable(at: &reqwest::Url, e: reqwest::Error) -> String {
    if e.is_connect() {
        format!("no pn-device-sim answers at {}: start it (its page shows the stations)", at.origin().ascii_serialization())
    } else if e.is_timeout() {
        format!("the pn-device-sim at {} gave no answer within 2 s (busy, or hanging?)", at.origin().ascii_serialization())
    } else {
        e.to_string()
    }
}

/// The stations of the simulator at `url` (folders, their ids their names) and, below `station`,
/// its channels (variables, their ids `station/channel id`; one of a data type that is no number
/// left out, as no signal can take it): the coupling dialog's tree, as an OPC UA server's.
pub async fn browse(url: &str, station: Option<&str>) -> Result<Vec<Node>, String> {
    #[derive(serde::Deserialize)]
    struct Station {
        name: String,
        station: String,
    }
    let http = client()?;
    match station {
        // (a channel, `station/channel id`, has nothing below it)
        Some(st) if st.contains('/') => Ok(vec![]),
        Some(st) => Ok(get::<Vec<Channel>>(&http, channels_of(url, st)?).await?.into_iter().filter(Channel::number).map(|c| Node {
            id: format!("{st}/{}", c.id),
            name: format!("{} {}", c.id, c.name).trim().to_string(),
            parent: st.to_string(),
            variable: true,
            kind: c.shown(),
            digital: c.digital(),
            dir: c.dir,
        }).collect()),
        None => Ok(get::<Vec<Station>>(&http, api(url, &["api", "stations"])?).await?.into_iter()
            .map(|s| Node { name: format!("{} ({})", s.name, s.station), id: s.name, ..Default::default() })
            .collect()),
    }
}

/// What keeps channel `c` from being signal `s`'s, coupled with scale `was` so far (none: the
/// start): its direction (out, the PLC writes it, for the model's input), a data type that is no
/// number (its station's every write refused), digital for a number or analog for a Boolean, a
/// physical one in another unit or none now, one normalized now raw or the other way (raw counts not
/// taken for mA, nor V for mA). One physical now, parameterized since: it fits. None: it fits.
fn misfit(c: &Channel, s: &Signal, was: Option<&Scale>) -> Option<String> {
    Some(if c.dir != "in" && c.dir != "out" {
        format!("its direction, `{}`, neither in nor out", c.dir)
    } else if (c.dir == "out") != s.input {
        format!("an {} channel, the model's {} takes an {} one", c.dir, if s.input { "input" } else { "output" }, if s.input { "out" } else { "in" })
    } else if !c.number() {
        format!("its data type, {}, is no number", c.data_type)
    } else if c.digital() != s.boolean {
        format!("{} channel, the signal is {}", if c.digital() { "a digital" } else { "an analog" }, if s.boolean { "a Boolean" } else { "a number" })
    } else if let Some(w) = was.filter(|w| if w.0 == Field::Physical { c.field() != Field::Physical || c.unit != w.1 } else { c.field() != Field::Physical && c.field() != w.0 }) {
        let then = if w.0 == Field::Physical { w.1.clone() } else { w.0.key().to_string() };
        format!("coupled as its {then} value, {} now (its scale changed): left alone till it is back, or start the run again", c.shown())
    } else {
        return None;
    })
}

/// Couple a run's signals to the channels `channels` gives them (signal → `station/channel id`,
/// say `rio-1/3.1.in.0`; a signal without one is not coupled). Every `cycle_ms` the model's
/// inputs are read from their stations, the outputs that changed are set (and every output once
/// a second), each as its channel's scale had it at the start (its range changed, or physical now
/// as the PLC parameterized it: followed; one gone or no longer fitting, in another unit now: left
/// alone, an error, till it is back). Returns once every channel is found and fits its signal; what goes wrong later is told
/// to `say`.
pub fn connect(url: &str, channels: &HashMap<String, String>, signals: &[Signal], run: u64, cycle_ms: u64, write: impl Fn(&str, f64) + Send + Sync + 'static, say: impl Fn(String) + Send + Sync + 'static) -> Result<(), String> {
    let http = client()?;
    // (signal k, its station, its channel's id; one typed without its station or id: refused, not left out)
    let mut map: Vec<(usize, String, String)> = vec![];
    for (k, s) in signals.iter().enumerate() {
        let Some(c) = channels.get(&s.name).map(|c| c.trim()).filter(|c| !c.is_empty()) else { continue };
        match c.rsplit_once('/') {
            Some((st, id)) if !st.is_empty() && !id.is_empty() => map.push((k, st.to_string(), id.to_string())),
            _ => return Err(format!("PROFINET: {}'s channel `{c}` names no station: station/channel id, say rio-1/3.1.in.0", s.name)),
        }
    }
    if map.is_empty() {
        return Err("PROFINET: no signal has a channel: give the signals theirs in the coupling dialog".into());
    }
    let mut targets: Vec<Option<String>> = vec![None; signals.len()];
    map.iter().for_each(|(k, st, id)| targets[*k] = Some(format!("{st}/{id}")));
    crate::coupling::one_writer(signals, &targets, "an input channel").map_err(|e| format!("PROFINET: {e}"))?;
    let urls: HashMap<String, reqwest::Url> = map.iter().map(|m| channels_of(url, &m.1).map(|u| (m.1.clone(), u))).collect::<Result<_, _>>().map_err(|e| format!("PROFINET: {e}"))?;
    // every channel, once: there, of its signal's direction and kind (the stations at once; the run's
    // start holds its coupling lock meanwhile, as for the OPC UA client's: one timeout at most)
    let found: HashMap<String, Vec<Channel>> = tauri::async_runtime::block_on(futures::future::join_all(urls.iter().map(|(st, at)| {
        let http = http.clone();
        async move { get(&http, at.clone()).await.map(|c| (st.clone(), c)).map_err(|e| format!("PROFINET: {e}")) }
    }))).into_iter().collect::<Result<_, _>>()?;
    // (each one's scale, what it is coupled as)
    let mut scales = vec![];
    let mut bad = vec![];
    for (k, st, id) in &map {
        let s = &signals[*k];
        match found[st].iter().find(|c| c.id == *id).map(|c| (c, misfit(c, s, None))) {
            None => bad.push(format!("{} ({st}/{id}: no such channel)", s.name)),
            Some((_, Some(e))) => bad.push(format!("{} ({st}/{id}: {e})", s.name)),
            Some((c, None)) => scales.push(c.scale()),
        }
    }
    if !bad.is_empty() {
        return Err(format!("PROFINET at {}: {}", url.trim(), bad.join(", ")));
    }
    let signals: Arc<[Signal]> = signals.into();
    let (write, say) = (Arc::new(write), Arc::new(say));
    let on = Arc::new(AtomicBool::new(true));
    crate::coupling::hold(on.clone(), run);
    // (a task of its own for each station: one that hangs holds up no other)
    for (st, at) in urls {
        let chans: Vec<(usize, String, Scale)> = map.iter().zip(&scales).filter(|(m, _)| m.1 == st).map(|((k, _, id), s)| (*k, id.clone(), s.clone())).collect();
        tauri::async_runtime::spawn(station(st, at, chans, signals.clone(), run, cycle_ms, on.clone(), http.clone(), write.clone(), say.clone()));
    }
    Ok(())
}

/// One station's coupling (see [`connect`]) till `on` goes false: its channels `chans` (signal k, the
/// channel's id, its scale at the start) read every `cycle_ms`, the model's outputs on it written as
/// they change, and every value anew once a second.
#[allow(clippy::too_many_arguments)]
async fn station(st: String, at: reqwest::Url, chans: Vec<(usize, String, Scale)>, signals: Arc<[Signal]>, run: u64, cycle_ms: u64, on: Arc<AtomicBool>, http: reqwest::Client, write: Arc<impl Fn(&str, f64)>, say: Arc<impl Fn(String)>) {
    let n = chans.len();
    let mut scales: Vec<Scale> = chans.iter().map(|c| c.2.clone()).collect();
    let (mut got, mut sent): (Vec<Option<f64>>, Vec<Option<f64>>) = (vec![None; n], vec![None; n]);
    // (a channel left alone: gone, or no longer fitting as at the start)
    let mut off = vec![false; n];
    // (whether the PLC's outputs here are valid, as last said: they go into the model either way, as a
    // module's substitute values would; said when that changes)
    let mut valid = true;
    let mut cycles = crate::coupling::Cycles::new(cycle_ms, format!("PROFINET {st}"));
    while on.load(Ordering::SeqCst) {
        let full = cycles.next().await;
        if full {
            sent.fill(None);
            got.fill(None);
        }
        let mut errors = vec![];
        let read = get::<Vec<Channel>>(&http, at.clone()).await;
        // (ended while it read: what it read is no later run's)
        if !on.load(Ordering::SeqCst) {
            return;
        }
        match &read {
            Ok(now) => {
                // (whether the PLC's outputs read are valid; none read, nothing to say)
                let mut good = None;
                for (j, (k, id, _)) in chans.iter().enumerate() {
                    let was_off = off[j];
                    // (a channel gone, or one that no longer fits as at the start (its parameters reset, a
                    // module swapped): left alone till it is back, the station's other writes not refused for
                    // it. Its range changed: followed, its value read and written anew in it)
                    let c = now.iter().find(|c| c.id == *id);
                    let lost = match c {
                        None => Some("no such channel any more (the station's modules changed?)".to_string()),
                        Some(c) => misfit(c, &signals[*k], Some(&scales[j])),
                    };
                    off[j] = lost.is_some();
                    let (Some(c), None) = (c, &lost) else {
                        errors.extend(lost.map(|e| format!("{id}: {e}")));
                        continue;
                    };
                    if c.scale() != scales[j] || was_off {
                        // (parameterized since the start, physical now: so from here on)
                        if c.field() != scales[j].0 {
                            say(format!("PROFINET {st}: {id}: its scale set, coupled as its value in {} now", c.unit));
                        }
                        scales[j] = c.scale();
                        (got[j], sent[j]) = (None, None);
                    }
                    if !signals[*k].input {
                        continue;
                    }
                    good = Some(good.unwrap_or(true) && c.good);
                    // (none while not valid: the PLC has not written its outputs yet; one it marks valid with
                    // none: no number, a Float32's NaN or infinity)
                    let Some(v) = c.value_as(scales[j].0) else {
                        if c.good {
                            errors.push(format!("{id}: its value is no number ({}): a NaN or an infinity the PLC wrote?", c.hex));
                        }
                        continue;
                    };
                    if got[j] != Some(v) {
                        got[j] = Some(v);
                        write(&signals[*k].name, v);
                    }
                }
                // (said once a second at most: a data exchange that comes and goes not said every cycle)
                if let Some(good) = good.filter(|&g| full && g != valid) {
                    valid = good;
                    say(if good { format!("PROFINET {st}: the PLC's outputs valid again") } else { format!("PROFINET {st}: the PLC's outputs not valid (no data exchange, the PLC stopped?): the model takes them as they are") });
                }
            }
            Err(e) => errors.push(e.clone()),
        }
        // (its read failed: not written either, one wait a cycle, not two; the run's values not yet there: none)
        let latest = crate::coupling::latest(run);
        let js: Vec<usize> = if read.is_err() || latest.len() != signals.len() {
            vec![]
        } else {
            // (a value that is no number, the model's NaN: its channel left as it is, said)
            for j in (0..n).filter(|&j| !signals[chans[j].0].input && !latest[chans[j].0].is_finite()) {
                errors.push(format!("{}: {} from the model, not written", chans[j].1, latest[chans[j].0]));
            }
            (0..n).filter(|&j| !signals[chans[j].0].input && !off[j] && latest[chans[j].0].is_finite() && sent[j] != Some(latest[chans[j].0])).collect()
        };
        if !js.is_empty() {
            // (ended meanwhile: the values published now may be the next run's; looked at once the write is
            // counted, so that the next run's start waits for it)
            let Some(_writing) = crate::coupling::writing(&on) else { return };
            let body: serde_json::Map<String, serde_json::Value> = js.iter().map(|&j| (chans[j].1.clone(), scales[j].0.json(latest[chans[j].0]))).collect();
            match http.post(at.clone()).json(&body).send().await {
                Ok(r) if r.status().is_success() => js.iter().for_each(|&j| sent[j] = Some(latest[chans[j].0])),
                Ok(r) => errors.push(r.text().await.unwrap_or_default().trim().to_string()),
                Err(e) => errors.push(unreachable(&at, e)),
            }
        }
        if !on.load(Ordering::SeqCst) {
            return; // (ended meanwhile: nothing more said)
        }
        cycles.report(errors, &*say);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The simulator's address and a station's path, each segment encoded; an address without its
    /// scheme is http's.
    #[test]
    fn a_station_s_path_is_encoded() {
        assert_eq!(channels_of("127.0.0.1:8099/", "rio 1").unwrap().as_str(), "http://127.0.0.1:8099/api/stations/rio%201/channels");
        assert_eq!(channels_of("http://h:1", "a/b").unwrap().as_str(), "http://h:1/api/stations/a%2Fb/channels");
    }

    /// A value is written as it is: an overrange, an underrange (a wire break's 0 mA), a temperature
    /// (its scale 0..1 °C to raw 0..10, tenths of a degree: no range to hold it in) reach the
    /// simulator so, which rounds and holds the raw value within its data type. A unit without a
    /// range is no physical channel.
    #[test]
    fn a_value_is_written_as_it_is() {
        let ma = Channel { kind: "current".into(), unit: "mA".into(), lo: 4.0, hi: 20.0, raw_hi: 27648.0, data_type: "Integer16".into(), ..Default::default() };
        assert_eq!((ma.field().json(22.0), ma.field().json(0.0)), (serde_json::json!({"physical": 22.0}), serde_json::json!({"physical": 0.0})));
        let t = Channel { kind: "temperature".into(), unit: "°C".into(), lo: 0.0, hi: 1.0, raw_hi: 10.0, data_type: "Integer16".into(), ..Default::default() };
        assert_eq!(t.field().json(25.0), serde_json::json!({"physical": 25.0}));
        let no_range = Channel { kind: "current".into(), unit: "mA".into(), raw_hi: 27648.0, data_type: "Integer16".into(), ..Default::default() };
        assert!(no_range.field() == Field::Normalized, "a unit without a range is no physical channel");
    }

    /// A channel's scale may be set after the start (normalized, physical now: followed), not changed
    /// (another unit, physical no more, raw now: left alone).
    #[test]
    fn a_channel_s_scale_may_be_set_not_changed() {
        let ch = |kind: &str, unit: &str, hi: f64, raw_hi: f64| Channel { dir: "in".into(), kind: kind.into(), unit: unit.into(), lo: 0.0, hi, raw_hi, data_type: "Integer16".into(), ..Default::default() };
        let out = Signal { name: "Level".into(), ..Default::default() };
        let (unknown, ma, v, off) = (ch("current", "mA", 0.0, 27648.0), ch("current", "mA", 20.0, 27648.0), ch("voltage", "V", 10.0, 27648.0), ch("off", "", 0.0, 0.0));
        assert_eq!((unknown.field(), ma.field(), off.field()), (Field::Normalized, Field::Physical, Field::Raw));
        assert!(misfit(&ma, &out, Some(&unknown.scale())).is_none(), "parameterized since the start");
        for (now, was) in [(&v, &ma), (&unknown, &ma), (&off, &unknown)] {
            assert!(misfit(now, &out, Some(&was.scale())).is_some_and(|e| e.contains("left alone")), "{now:?} after {was:?}");
        }
    }

    /// Against a pn-device-sim with the example device on its demo network (its demo PLC writes
    /// the outputs): `PNSIM_URL=http://127.0.0.1:8096`, the rig of its TestExampleDevice.
    #[test]
    #[ignore]
    fn couples_a_simulated_station() {
        let _one = crate::opcua::tests::ONE.lock().unwrap_or_else(|e| e.into_inner()); // (one client coupling at a time)
        let url = std::env::var("PNSIM_URL").unwrap_or("http://127.0.0.1:8096".into());
        let sig = |name: &str, input, boolean| Signal { name: name.into(), input, boolean, ..Default::default() };
        let model = [sig("Pump", true, true), sig("Valve", true, false), sig("Level", false, false), sig("Alarm", false, true)];
        let map: HashMap<String, String> = [("Pump", "rio-1/2.1.out.0"), ("Valve", "rio-1/4.1.out.0"), ("Level", "rio-1/3.1.in.1"), ("Alarm", "rio-1/1.1.in.3")]
            .map(|(a, b)| (a.to_string(), b.to_string())).into();
        let stations = tauri::async_runtime::block_on(browse(&url, None)).unwrap();
        let tree = tauri::async_runtime::block_on(browse(&url, Some("rio-1"))).unwrap();
        assert!(tauri::async_runtime::block_on(browse(&url, Some("rio-1/3.1.in.1"))).unwrap().is_empty(), "a channel has nothing below it");
        assert!(stations.iter().any(|n| n.id == "rio-1" && !n.variable) && tree.iter().any(|n| n.id == "rio-1/3.1.in.1" && n.kind == "mA" && n.dir == "in" && !n.digital), "{stations:?} {tree:?}");
        let wrong: HashMap<String, String> = [("Level".to_string(), "rio-1/4.1.out.0".to_string())].into();
        assert!(connect(&url, &wrong, &model, 0, 20, |_, _| {}, |_| {}).unwrap_err().contains("an out channel"));
        let digital: HashMap<String, String> = [("Valve".to_string(), "rio-1/2.1.out.1".to_string())].into();
        assert!(connect(&url, &digital, &model, 0, 20, |_, _| {}, |_| {}).unwrap_err().contains("a digital channel"));
        let two = [sig("Level", false, false), sig("Temp", false, false)];
        let both: HashMap<String, String> = [("Level".to_string(), "rio-1/3.1.in.1".to_string()), ("Temp".to_string(), "rio-1/3.1.in.1".to_string())].into();
        assert!(connect(&url, &both, &two, 0, 20, |_, _| {}, |_| {}).unwrap_err().contains("both on"));
        for typed in ["4.1.out.0", "/4.1.out.0", "rio-1/"] {
            let nameless: HashMap<String, String> = [("Valve".to_string(), typed.to_string())].into();
            assert!(connect(&url, &nameless, &model, 0, 20, |_, _| {}, |_| {}).unwrap_err().contains("names no station"), "{typed}");
        }
        let got = Arc::new(std::sync::Mutex::new(HashMap::new()));
        let g = got.clone();
        connect(&url, &map, &model, 0, 20, move |n, v| _ = g.lock().unwrap().insert(n.to_string(), v), |t| eprintln!("said: {t}")).unwrap();
        crate::coupling::publish(0, &[0.0, 0.0, 12.0, 1.0]);
        std::thread::sleep(Duration::from_millis(300));
        crate::coupling::end();
        let got = got.lock().unwrap().clone();
        assert!(got.contains_key("Pump") && got.get("Valve").is_some_and(|v| (4.0..=20.0).contains(v)), "{got:?}");
        let now: Vec<Channel> = tauri::async_runtime::block_on(get(&client().unwrap(), channels_of(&url, "rio-1").unwrap())).unwrap();
        let at = |id: &str| now.iter().find(|c| c.id == id).and_then(Channel::value);
        assert_eq!((at("3.1.in.1"), at("1.1.in.3")), (Some(12.0), Some(1.0)));
    }
}
