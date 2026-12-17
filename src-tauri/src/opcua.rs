//! The OPC UA server coupling: a running model's coupling signals as variables a PLC or an HMI
//! reads, subscribes to and (the inputs) writes. `ns=2;s=<signal>`, under Objects/Signals.
//!
//! And the client coupling to a PLC's server: node ids by template or per signal, browsing.
//! Both with a login or anonymous, signed and encrypted (Basic256Sha256) or not; keys and
//! certificates of fabelica's own in the app's data folder, the other side's trusted as it comes.

use crate::modelica::Signal;
use opcua::server::address_space::VariableBuilder;
use opcua::server::diagnostics::NamespaceMetadata;
use opcua::server::node_manager::memory::{simple_node_manager, SimpleNodeManager};
use opcua::server::{ServerBuilder, ServerHandle};
use opcua::types::{DataTypeId, DataValue, NodeId, StatusCode, UAString, Variant};
use std::sync::{Arc, Mutex};

pub const NAMESPACE: &str = "urn:fabelica:signals";

struct Srv {
    signals: Vec<Signal>,
    ids: Vec<NodeId>,
    handle: ServerHandle,
    manager: Arc<SimpleNodeManager>,
    /// (a virtual PEA's: the POL's writes not yet acknowledged, what sets a run's input)
    pending: Arc<Mutex<Vec<crate::modelica::mtp::Pending>>>,
    write: Arc<dyn Fn(&str, f64) + Send + Sync>,
}
static SRV: Mutex<Option<Srv>> = Mutex::new(None);

/// This machine's address on its network (what a PLC connects to); the loopback without one.
fn host() -> String {
    // (a UDP socket "connected" outward: nothing is sent, the system picks the interface)
    std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| s.connect("192.0.2.1:9").and(s.local_addr())).map_or("127.0.0.1".into(), |a| a.ip().to_string())
}

/// A written value as the model takes it: a number (a Boolean 1 or 0).
fn number(v: &Variant) -> Option<f64> {
    Some(match v {
        Variant::Boolean(b) => f64::from(u8::from(*b)),
        Variant::Double(x) => *x,
        Variant::Float(x) => f64::from(*x),
        Variant::SByte(x) => f64::from(*x),
        Variant::Byte(x) => f64::from(*x),
        Variant::Int16(x) => f64::from(*x),
        Variant::UInt16(x) => f64::from(*x),
        Variant::Int32(x) => f64::from(*x),
        Variant::UInt32(x) => f64::from(*x),
        Variant::Int64(x) => *x as f64,
        Variant::UInt64(x) => *x as f64,
        _ => return None,
    })
}

fn value(sig: &Signal, v: f64) -> DataValue {
    // (an MTP attribute in its own type: a command a DWORD, a value a REAL)
    if let Some(m) = &sig.mtp {
        return match m.ty {
            "BOOL" => DataValue::new_now(v != 0.0),
            "DWORD" => DataValue::new_now(v.max(0.0) as u32),
            "BYTE" => DataValue::new_now(v.clamp(0.0, 255.0) as u8),
            "INT" => DataValue::new_now(v.clamp(-32768.0, 32767.0) as i16),
            "DINT" => DataValue::new_now(v as i32),
            _ => DataValue::new_now(v as f32),
        };
    }
    if sig.boolean { DataValue::new_now(v != 0.0) } else if sig.integer { DataValue::new_now(v.round() as i32) } else { DataValue::new_now(v) }
}

/// Serve these signals on `port` (all interfaces): the endpoint's URL. A server before it is
/// replaced. A written input goes to `write` (the run under way).
///
/// `login`: the user name and password a client must give (None: anonymous). `secure`: only
/// signed and encrypted connections (Basic256Sha256, the server's own certificate; a client's
/// is trusted as it comes).
///
/// `host`: the address its endpoints name, which clients connect to (a PLC on another network
/// than the default route's; None: the default route's interface).
pub fn serve(port: u16, host: Option<&str>, login: Option<(String, String)>, secure: bool, signals: &[Signal], fed: &[bool], texts: &[(String, String, bool)], write: impl Fn(&str, f64) + Send + Sync + Clone + 'static) -> Result<String, String> {
    let mut srv = SRV.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(old) = srv.take() {
        old.handle.cancel();
    }
    let host = host.map(str::trim).filter(|h| !h.is_empty()).map_or_else(self::host, str::to_string);
    let signals = signals.to_vec();
    let pending: Arc<Mutex<Vec<crate::modelica::mtp::Pending>>> = Arc::default();
    let writer: Arc<dyn Fn(&str, f64) + Send + Sync> = Arc::new(write.clone());
    let built = tauri::async_runtime::block_on(async {
        // (bound here: a port in use is said now; the one just closed may take a moment to be free)
        let mut listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await;
        for _ in 0..20 {
            if listener.is_ok() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await;
        }
        let listener = listener.map_err(|e| format!("OPC UA server: port {port}: {e}"))?;
        use opcua::server::{ServerEndpoint, ServerUserToken, ANONYMOUS_USER_TOKEN_ID};
        let token = if login.is_some() { "user" } else { ANONYMOUS_USER_TOKEN_ID };
        let endpoint = if secure { ServerEndpoint::new_basic256sha256_sign_encrypt("/", &[token.to_string()]) } else { ServerEndpoint::new_none("/", &[token.to_string()]) };
        let mut builder = ServerBuilder::new().application_name("fabelica").add_endpoint("signals", endpoint).discovery_urls(vec!["/".to_owned()])
            .create_sample_keypair(secure).trust_client_certs(true);
        if let Some((user, pass)) = &login {
            builder = builder.add_user_token("user", ServerUserToken::user_pass(user.as_str(), pass.as_str()));
        }
        let (server, handle) = builder
            .application_uri("urn:fabelica")
            .product_uri("urn:fabelica")
            .host(host.clone())
            .port(port)
            .pki_dir(pki("server"))
            .with_node_manager(simple_node_manager(NamespaceMetadata { namespace_uri: NAMESPACE.to_owned(), ..Default::default() }, "signals"))
            .build()
            .map_err(|e| format!("OPC UA server: {e}"))?;
        let manager = handle.node_managers().get_of_type::<SimpleNodeManager>().ok_or("OPC UA server: no node manager")?;
        let ns = handle.get_namespace_index(NAMESPACE).ok_or("OPC UA server: no namespace")?;
        // (an MTP attribute's node as its MTP names it: Filling.CommandExt)
        let ids: Vec<NodeId> = signals.iter().map(|s| NodeId::new(ns, s.mtp.as_ref().map_or_else(|| s.name.clone(), |m| m.node.clone()))).collect();
        {
            let address_space = manager.address_space();
            let mut space = address_space.write();
            let folder = NodeId::new(ns, "Signals");
            space.add_folder(&folder, "Signals", "Signals", &NodeId::objects_folder_id());
            for (k, (sig, id)) in signals.iter().zip(&ids).enumerate() {
                let shown = sig.mtp.as_ref().map_or(sig.name.as_str(), |m| m.node.as_str());
                let (ty, zero) = match sig.mtp.as_ref().map(|m| m.ty) {
                    Some("BOOL") => (DataTypeId::Boolean, Variant::from(false)),
                    Some("DWORD") => (DataTypeId::UInt32, Variant::from(0u32)),
                    Some("BYTE") => (DataTypeId::Byte, Variant::from(0u8)),
                    Some("INT") => (DataTypeId::Int16, Variant::from(0i16)),
                    Some("DINT") => (DataTypeId::Int32, Variant::from(0i32)),
                    Some(_) => (DataTypeId::Float, Variant::from(0f32)),
                    None if sig.boolean => (DataTypeId::Boolean, Variant::from(false)),
                    None if sig.integer => (DataTypeId::Int32, Variant::from(0i32)),
                    None => (DataTypeId::Double, Variant::from(0f64)),
                };
                let v = VariableBuilder::new(id, shown, shown).data_type(ty).value(zero).organized_by(folder.clone());
                // (an input a client coupling feeds, fed[k]: shown, not written by the server's clients)
                let v = if sig.input && !fed.get(k).copied().unwrap_or(false) { v.writable() } else { v };
                v.insert(&mut *space);
            }
            // (a virtual PEA's texts: constants, the POL's own where it may write them (kept, the run not told))
            for (node, value, writable) in texts {
                let v = VariableBuilder::new(&NodeId::new(ns, node.as_str()), node.as_str(), node.as_str()).data_type(DataTypeId::String).value(Variant::from(UAString::from(value.as_str()))).organized_by(folder.clone());
                let v = if *writable { v.writable() } else { v };
                v.insert(&mut *space);
            }
        }
        for (k, (sig, id)) in signals.iter().zip(&ids).enumerate().filter(|(k, (s, _))| s.input && !fed.get(*k).copied().unwrap_or(false)) {
            let (name, write, pending) = (sig.name.clone(), write.clone(), pending.clone());
            // (a pulse the POL writes, acknowledged once a cycle has taken it; a procedure chosen, as its service starts)
            let pulse = sig.mtp.as_ref().is_some_and(|m| matches!(m.kind, crate::modelica::mtp::AttrKind::Pulse | crate::modelica::mtp::AttrKind::AckAtStart));
            manager.inner().add_write_callback(id.clone(), move |dv, _| match dv.value.as_ref().and_then(number) {
                Some(v) => {
                    // (under the acknowledgements' lock: a write is all before an acknowledgement's reset, or all
                    // after it, not overwritten by it)
                    let mut p = pending.lock().unwrap_or_else(|e| e.into_inner());
                    write(&name, v);
                    if pulse && v != 0.0 {
                        p.retain(|x| x.sig != k);
                        p.push(crate::modelica::mtp::Pending { sig: k, value: v, due: None, idle_seen: false });
                    }
                    StatusCode::Good
                }
                None => StatusCode::BadTypeMismatch,
            });
        }
        tauri::async_runtime::spawn(async move { _ = server.run_with(listener).await });
        Ok::<_, String>((handle, manager, ids))
    });
    let (handle, manager, ids) = built?;
    let url = format!("opc.tcp://{host}:{port}/");
    *srv = Some(Srv { signals, ids, handle, manager, pending, write: writer });
    Ok(url)
}

/// A virtual PEA's acknowledgements after its run's tick at `t` (its signals' `values`): a pulse the
/// POL wrote back to 0 once a cycle has taken it, a procedure chosen as its service starts
/// (mtp::acknowledged), in the run's input and on its node. Nothing for a server that is no PEA's.
pub fn acknowledge(t: f64, values: &[f64]) {
    let srv = SRV.lock().unwrap_or_else(|e| e.into_inner());
    let Some(s) = srv.as_ref().filter(|s| s.signals.len() == values.len() && s.signals.iter().any(|x| x.mtp.is_some())) else { return };
    // (the lock held until the inputs are reset: a POL's write meanwhile waits, and is not reset with them)
    let mut pending = s.pending.lock().unwrap_or_else(|e| e.into_inner());
    let acks = crate::modelica::mtp::acknowledged(&s.signals, &mut pending, t, values);
    for &k in &acks {
        (s.write)(&s.signals[k].name, 0.0);
    }
    if !acks.is_empty() {
        _ = s.manager.set_values(s.handle.subscriptions(), acks.iter().map(|&k| (&s.ids[k], None, value(&s.signals[k], 0.0))));
    }
}

/// The model's signal values to the server's variables, its subscribers told of changes (the client coupling's: crate::coupling::publish).
pub fn publish(values: &[f64]) {
    let srv = SRV.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(s) = srv.as_ref().filter(|s| s.signals.len() == values.len()) {
        _ = s.manager.set_values(s.handle.subscriptions(), s.signals.iter().zip(&s.ids).zip(values).filter(|(_, v)| v.is_finite()).map(|((sig, id), v)| (id, None, value(sig, *v))));
    }
}

/// Where the server's and the client's certificates and keys are kept: the app's data folder (set
/// at startup: the user's own, not a temp folder others can write), the temp folder in tests.
static PKI: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
pub fn set_pki_dir(dir: std::path::PathBuf) {
    _ = PKI.set(dir);
}
fn pki(of: &str) -> std::path::PathBuf {
    PKI.get().cloned().unwrap_or_else(|| std::env::temp_dir().join("fabelica-pki")).join(of)
}

/// Stop serving.
pub fn stop() {
    if let Some(s) = SRV.lock().unwrap_or_else(|e| e.into_inner()).take() {
        s.handle.cancel();
    }
}

// ------------------------------------------------------------------------------------ client

use opcua::client::{ClientBuilder, IdentityToken, Session};
use opcua::crypto::SecurityPolicy;
use opcua::types::{AttributeId, MessageSecurityMode, ReadValueId, TimestampsToReturn, UserTokenPolicy, WriteValue};
use std::str::FromStr;

/// The node of a signal: the template with `{name}` replaced (`ns=3;s="DB_Sim"."{name}"`).
fn node(template: &str, name: &str) -> Result<NodeId, String> {
    let id = template.replace("{name}", name);
    NodeId::from_str(&id).map_err(|_| format!("OPC UA client: {id} is no node id (ns=3;s=…)"))
}

/// A value's type as the coupling dialog shows it (Double, Int16, String, Int16[] …; "" for none).
fn type_name(v: &Variant) -> String {
    match v.type_id() {
        opcua::types::VariantTypeId::Scalar(t) => format!("{t:?}"),
        opcua::types::VariantTypeId::Array(t, _) => format!("{t:?}[]"),
        opcua::types::VariantTypeId::Empty => String::new(),
    }
}

/// A value of the data type `dt` names (a variable's DataType: of one never written, Empty, whose
/// value tells none); none for one that is no number.
fn of_type(dt: &NodeId) -> Option<Variant> {
    let opcua::types::Identifier::Numeric(n) = dt.identifier else { return None };
    if dt.namespace != 0 {
        return None;
    }
    Some(match DataTypeId::try_from(n).ok()? {
        DataTypeId::Boolean => Variant::Boolean(false),
        DataTypeId::SByte => Variant::SByte(0),
        DataTypeId::Byte => Variant::Byte(0),
        DataTypeId::Int16 => Variant::Int16(0),
        DataTypeId::UInt16 => Variant::UInt16(0),
        DataTypeId::Int32 | DataTypeId::Integer => Variant::Int32(0),
        DataTypeId::UInt32 | DataTypeId::UInteger | DataTypeId::IntegerId | DataTypeId::Counter => Variant::UInt32(0),
        DataTypeId::Int64 => Variant::Int64(0),
        DataTypeId::UInt64 => Variant::UInt64(0),
        DataTypeId::Float => Variant::Float(0.0),
        DataTypeId::Double | DataTypeId::Duration | DataTypeId::Number | DataTypeId::BaseDataType => Variant::Double(0.0),
        _ => return None,
    })
}

/// `v` as a value of the type the PLC's variable has (`like`: a value read from it).
fn typed(like: Option<&Variant>, v: f64) -> Variant {
    match like {
        Some(Variant::Boolean(_)) => Variant::Boolean(v != 0.0),
        Some(Variant::Float(_)) => Variant::Float(v as f32),
        Some(Variant::SByte(_)) => Variant::SByte(v.round() as i8),
        Some(Variant::Byte(_)) => Variant::Byte(v.round() as u8),
        Some(Variant::Int16(_)) => Variant::Int16(v.round() as i16),
        Some(Variant::UInt16(_)) => Variant::UInt16(v.round() as u16),
        Some(Variant::Int32(_)) => Variant::Int32(v.round() as i32),
        Some(Variant::UInt32(_)) => Variant::UInt32(v.round() as u32),
        Some(Variant::Int64(_)) => Variant::Int64(v.round() as i64),
        Some(Variant::UInt64(_)) => Variant::UInt64(v.round() as u64),
        _ => Variant::Double(v),
    }
}

/// A session with the server at `url` (see [`connect`] for `login` and `secure`).
/// `keep`: reconnected as long as it takes once it was there (a coupling: a PLC restarted is coupled
/// again); else a few tries.
fn open(url: &str, login: Option<(String, String)>, secure: bool, keep: bool) -> Result<Arc<Session>, String> {
    // (localhost may be ::1 first, where a server of IPv4 only, as fabelica's, is not)
    let url = url.trim().replacen("://localhost:", "://127.0.0.1:", 1);
    tauri::async_runtime::block_on(async {
        let mut client = ClientBuilder::new().application_name("fabelica").application_uri("urn:fabelica:client").pki_dir(pki("client"))
            .trust_server_certs(true).create_sample_keypair(secure).session_retry_limit(if keep { -1 } else { 3 })
            // (a request answered within 5 s, else given up by both sides: a run's write never lands after the next
            // run's start has waited for it, crate::coupling::hold)
            .request_timeout(std::time::Duration::from_secs(5)).client().map_err(|e| format!("OPC UA client: {e:?}"))?;
        let (policy, mode) = if secure { (SecurityPolicy::Basic256Sha256, MessageSecurityMode::SignAndEncrypt) } else { (SecurityPolicy::None, MessageSecurityMode::None) };
        let (token, identity) = match login.clone() {
            Some((user, password)) => (UserTokenPolicy { token_type: opcua::types::UserTokenType::UserName, ..UserTokenPolicy::anonymous() }, IdentityToken::UserName(user, password.into())),
            None => (UserTokenPolicy::anonymous(), IdentityToken::Anonymous),
        };
        // (8 s in all; not there by then: its session and its tries end)
        let until = tokio::time::Instant::now() + std::time::Duration::from_secs(8);
        let late = || format!("OPC UA client: {url}: no connection within 8 s");
        let (session, event_loop) = tokio::time::timeout_at(until, client.connect_to_matching_endpoint((url.as_str(), policy.to_str(), mode, token), identity))
            .await.map_err(|_| late())?.map_err(|e| format!("OPC UA client: {url}: {e}"))?;
        let run = tauri::async_runtime::spawn(event_loop.run());
        if !tokio::time::timeout_at(until, session.wait_for_connection()).await.unwrap_or(false) {
            _ = tokio::time::timeout(std::time::Duration::from_secs(1), session.disconnect()).await;
            run.abort();
            return Err(late());
        }
        Ok::<_, String>(session)
    })
}

pub use crate::coupling::Node;

/// The browser's session: kept between the requests of one browsing (the same server and login).
static BROWSER: Mutex<Option<(String, Arc<Session>)>> = Mutex::new(None);

/// What is below `node` (None: the server's Objects folder) down to `depth` levels: folders,
/// objects and variables, at most 5000. The session stays for the next request ([`browse_end`]).
pub fn browse(url: &str, login: Option<(String, String)>, secure: bool, node: Option<&str>, depth: u32) -> Result<Vec<Node>, String> {
    use opcua::types::{BrowseDescription, BrowseDirection, BrowseResultMask, NodeClass, NodeClassMask, ReferenceTypeId};
    let key = format!("{}\n{:?}\n{secure}", url.trim(), login);
    let session = {
        let mut b = BROWSER.lock().unwrap_or_else(|e| e.into_inner());
        match b.as_ref().filter(|(k, _)| *k == key) {
            Some((_, s)) => s.clone(),
            None => {
                if let Some((_, old)) = b.take() {
                    tauri::async_runtime::block_on(async { _ = old.disconnect().await });
                }
                let s = open(url, login, secure, false)?;
                *b = Some((key, s.clone()));
                s
            }
        }
    };
    let root = match node {
        Some(id) => NodeId::from_str(id).map_err(|_| format!("{id} is no node id"))?,
        None => NodeId::objects_folder_id(),
    };
    let listed = tauri::async_runtime::block_on(async {
        let (mut out, mut level) = (Vec::<Node>::new(), vec![root]);
        for _ in 0..depth.max(1) {
            let mut next = vec![];
            // (in batches: a server limits the nodes of one request)
            for chunk in level.chunks(50) {
                let descs: Vec<BrowseDescription> = chunk.iter().map(|id| BrowseDescription {
                    node_id: id.clone(),
                    browse_direction: BrowseDirection::Forward,
                    reference_type_id: ReferenceTypeId::HierarchicalReferences.into(),
                    include_subtypes: true,
                    node_class_mask: (NodeClassMask::OBJECT | NodeClassMask::VARIABLE).bits(),
                    result_mask: BrowseResultMask::All as u32,
                }).collect();
                let results = session.browse(&descs, 1000, None).await.map_err(|e| format!("OPC UA browse: {e}"))?;
                for (parent, r) in chunk.iter().zip(results) {
                    // (by name: a server lists in an order of its own)
                    let mut refs = r.references.unwrap_or_default();
                    refs.sort_by_key(|rf| rf.display_name.text.to_string().to_lowercase());
                    for rf in refs {
                        if out.len() >= 5000 {
                            return Ok(out);
                        }
                        let id = rf.node_id.node_id.clone();
                        let name = Some(rf.display_name.text.to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| rf.browse_name.name.to_string());
                        let variable = rf.node_class == NodeClass::Variable;
                        // (a variable may have variables below it: a structure's members)
                        next.push(id.clone());
                        out.push(Node { id: id.to_string(), name, parent: parent.to_string(), variable, ..Default::default() });
                    }
                }
            }
            level = next;
            if level.is_empty() {
                break;
            }
        }
        // the variables' types: by a value read from each
        let vars: Vec<usize> = (0..out.len()).filter(|&k| out[k].variable).collect();
        for chunk in vars.chunks(100) {
            let ids: Vec<ReadValueId> = chunk.iter().filter_map(|&k| NodeId::from_str(&out[k].id).ok()).map(|id| ReadValueId { node_id: id, attribute_id: AttributeId::Value as u32, ..Default::default() }).collect();
            if ids.len() != chunk.len() {
                continue;
            }
            if let Ok(vals) = session.read(&ids, TimestampsToReturn::Neither, 0.0).await {
                for (&k, dv) in chunk.iter().zip(vals) {
                    // (its value's type, a String's too; none where no value could be read)
                    out[k].kind = dv.value.as_ref().filter(|v| !matches!(v, Variant::Empty)).map(type_name).unwrap_or_default();
                }
            }
        }
        Ok::<_, String>(out)
    });
    if listed.is_err() {
        browse_end(); // (a session that failed is not kept)
    }
    listed
}

/// The browsing is over: its session is closed.
pub fn browse_end() {
    if let Some((_, s)) = BROWSER.lock().unwrap_or_else(|e| e.into_inner()).take() {
        tauri::async_runtime::block_on(async { _ = s.disconnect().await });
    }
}

/// Couple the run to a PLC's OPC UA server at `url` (see `login`, `secure` below): every `cycle_ms`
/// the PLC's values of the model's inputs are read and given to `write`, and the model's outputs
/// are written to the PLC (in its variables' types). Returns once connected and every signal's
/// node is found; what goes wrong later is told to `say`. A coupling before it ends.
///
/// `nodes`: the node ids of signals that the template does not give (name → node id).
///
/// `login`: a user name and password (None: anonymous). `secure`: signed and encrypted
/// (Basic256Sha256, with a certificate of fabelica's own; the server's is trusted as it comes).
pub fn connect(url: &str, template: &str, nodes: &std::collections::HashMap<String, String>, coupled: &[bool], login: Option<(String, String)>, secure: bool, signals: &[Signal], run: u64, cycle_ms: u64, write: impl Fn(&str, f64) + Send + 'static, say: impl Fn(String) + Send + 'static) -> Result<(), String> {
    // (the signals it couples, `coupled` (none given: all): another coupling's beside it keep theirs; the
    // run's values published for all of them, each read at its place there)
    let all = signals.len();
    let at: Vec<usize> = (0..all).filter(|&k| coupled.get(k).copied().unwrap_or(true)).collect();
    let mine: Vec<Signal> = at.iter().map(|&k| signals[k].clone()).collect();
    let signals = &mine[..];
    if signals.is_empty() {
        return Err("OPC UA client: the diagram has no signals to couple (top-level inputs and outputs), or another coupling takes them all".into());
    }
    let ids = signals.iter().map(|s| match nodes.get(&s.name).filter(|n| !n.trim().is_empty()) {
        Some(id) => node(id.trim(), &s.name),
        None => node(template, &s.name),
    }).collect::<Result<Vec<_>, _>>()?;
    let targets: Vec<Option<NodeId>> = ids.iter().cloned().map(Some).collect();
    crate::coupling::one_writer(signals, &targets, "a variable").map_err(|e| format!("OPC UA client: {e}"))?;
    let signals = signals.to_vec();
    let url = url.trim().to_string();
    let on = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let session = open(&url, login, secure, true)?;
    let read_all = |ids: &[NodeId]| ids.iter().map(|id| ReadValueId { node_id: id.clone(), attribute_id: AttributeId::Value as u32, ..Default::default() }).collect::<Vec<_>>();
    // every signal's variable, once: it is there, and of which type
    let first = match tauri::async_runtime::block_on(session.read(&read_all(&ids), TimestampsToReturn::Neither, 0.0)) {
        Ok(v) => v,
        Err(e) => {
            tauri::async_runtime::block_on(async { _ = session.disconnect().await }); // (no session left behind)
            return Err(format!("OPC UA client: {e}"));
        }
    };
    let missing: Vec<String> = signals.iter().zip(&ids).zip(&first).filter_map(|((s, id), dv)| dv.status.filter(|s| s.is_bad() && s.sub_code() != StatusCode::BadWaitingForInitialData.sub_code()).map(|st| format!("{} ({id}: {st})", s.name))).collect();
    if !missing.is_empty() {
        tauri::async_runtime::block_on(async { _ = session.disconnect().await });
        return Err(format!("OPC UA client: no such variables at {url}, or none it can read: {}", missing.join(", ")));
    }
    // (one read without a value, never written: Empty)
    let mut types: Vec<Option<Variant>> = first.into_iter().map(|dv| Some(dv.value.unwrap_or(Variant::Empty))).collect();
    // (a variable whose value is no number, a String's: each write of it refused)
    let mut text: Vec<String> = signals.iter().zip(&ids).zip(&types).filter_map(|((s, id), t)| t.as_ref().filter(|v| !matches!(v, Variant::Empty) && number(v).is_none()).map(|v| format!("{} ({id}: {})", s.name, type_name(v)))).collect();
    // (one never written, Empty: of the type its DataType names, read once)
    let empty: Vec<usize> = (0..ids.len()).filter(|&k| matches!(types[k], Some(Variant::Empty))).collect();
    if !empty.is_empty() {
        let dts: Vec<ReadValueId> = empty.iter().map(|&k| ReadValueId { node_id: ids[k].clone(), attribute_id: AttributeId::DataType as u32, ..Default::default() }).collect();
        let read = match tauri::async_runtime::block_on(session.read(&dts, TimestampsToReturn::Neither, 0.0)) {
            Ok(read) => read,
            Err(e) => {
                tauri::async_runtime::block_on(async { _ = session.disconnect().await });
                let names: Vec<&str> = empty.iter().map(|&k| signals[k].name.as_str()).collect();
                return Err(format!("OPC UA client: the data types of {} (never written, no value to tell them) not read: {e}", names.join(", ")));
            }
        };
        for (&k, dv) in empty.iter().zip(read) {
            match dv.value {
                Some(Variant::NodeId(dt)) => match of_type(&dt) {
                    Some(t) => types[k] = Some(t),
                    None if dt.namespace == 0 => text.push(format!("{} ({}: of DataType {dt})", signals[k].name, ids[k])),
                    None => {} // (a type of the server's own, a subtype of a number maybe: tried as a Double)
                },
                _ => text.push(format!("{} ({}: never written, its DataType not readable: {})", signals[k].name, ids[k], dv.status.map_or("no answer".to_string(), |s| s.to_string()))),
            }
        }
    }
    if !text.is_empty() {
        tauri::async_runtime::block_on(async { _ = session.disconnect().await });
        return Err(format!("OPC UA client: variables at {url} that hold no number: {}", text.join(", ")));
    }
    crate::coupling::hold(on.clone(), run);
    tauri::async_runtime::spawn(async move {
        let ins: Vec<usize> = (0..signals.len()).filter(|&k| signals[k].input).collect();
        let in_ids: Vec<NodeId> = ins.iter().map(|&k| ids[k].clone()).collect();
        let (mut got, mut sent): (Vec<Option<f64>>, Vec<Option<f64>>) = (vec![None; ins.len()], vec![None; signals.len()]);
        let mut cycles = crate::coupling::Cycles::new(cycle_ms, "OPC UA client".into());
        while on.load(std::sync::atomic::Ordering::SeqCst) {
            if cycles.next().await {
                sent.fill(None);
                got.fill(None);
            }
            let mut errors = vec![];
            // (a plant of outputs only: nothing to read)
            let read = if in_ids.is_empty() { Ok(vec![]) } else { session.read(&read_all(&in_ids), TimestampsToReturn::Neither, 0.0).await };
            // (ended while it read: what it read is no later run's, nor its outputs this PLC's)
            if !on.load(std::sync::atomic::Ordering::SeqCst) {
                break;
            }
            match read {
                Ok(vals) => for ((j, dv), &k) in vals.iter().enumerate().zip(&ins) {
                    // (a variable gone, one not readable now: its input left as it is, said; one waiting for its
                    // first value, as the start took it: left as it is, unsaid)
                    if let Some(s) = dv.status.filter(|s| s.is_bad() && s.sub_code() != StatusCode::BadWaitingForInitialData.sub_code()) {
                        errors.push(format!("{}: {s}", signals[k].name));
                        continue;
                    }
                    if let Some(v) = dv.value.as_ref().and_then(number).filter(|v| got[j] != Some(*v)) {
                        got[j] = Some(v);
                        write(&signals[k].name, v);
                    }
                },
                Err(e) => errors.push(e.to_string()),
            }
            let latest = crate::coupling::latest(run);
            let latest: Vec<f64> = if latest.len() == all { at.iter().map(|&k| latest[k]).collect() } else { vec![] }; // (not yet this run's)
            let out: Vec<usize> = (0..signals.len()).filter(|&k| !signals[k].input && latest.get(k).is_some_and(|v| v.is_finite() && sent[k] != Some(*v))).collect();
            // (a value that is no number, the model's NaN: its variable left as it is, said)
            for k in (0..signals.len()).filter(|&k| !signals[k].input && latest.get(k).is_some_and(|v| !v.is_finite())) {
                errors.push(format!("{}: {} from the model, not written", signals[k].name, latest[k]));
            }
            // (ended meanwhile: the values published now may be the next run's; looked at once the write is
            // counted, so that the next run's start waits for it)
            let writing = if out.is_empty() { None } else { crate::coupling::writing(&on) };
            if writing.is_some() {
                let w: Vec<WriteValue> = out.iter().map(|&k| WriteValue { node_id: ids[k].clone(), attribute_id: AttributeId::Value as u32, index_range: Default::default(), value: DataValue::value_only(typed(types[k].as_ref(), latest[k])) }).collect();
                match session.write(&w).await {
                    Ok(res) => for (&k, st) in out.iter().zip(&res) {
                        if st.is_good() { sent[k] = Some(latest[k]) } else { errors.push(format!("{}: {st}", signals[k].name)) }
                    },
                    Err(e) => errors.push(e.to_string()),
                }
            }
            drop(writing);
            if !on.load(std::sync::atomic::Ordering::SeqCst) {
                break; // (ended meanwhile: nothing more said)
            }
            cycles.report(errors, &say);
        }
        _ = session.disconnect().await;
    });
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A variable never written takes the type its DataType names; one of no number, none.
    #[test]
    fn a_data_type_gives_a_value_s_type() {
        assert_eq!((of_type(&DataTypeId::Int16.into()), of_type(&DataTypeId::String.into())), (Some(Variant::Int16(0)), None));
        assert_eq!((type_name(&Variant::Float(1.0)), type_name(&Variant::Empty)), ("Float".to_string(), String::new()));
    }
    /// Against a PLC stand-in of another implementation (scratch opc_plc.py on 48420), if one runs.
    #[test]
    #[ignore]
    fn couples_a_foreign_server() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let sig = |name: &str, input, boolean| Signal { name: name.into(), input, boolean, ..Default::default() };
        let model = [sig("P101_ON", true, true), sig("LT101_PV", false, false), sig("P101_RUNNING", false, true)];
        let got = Arc::new(Mutex::new(vec![]));
        let g = got.clone();
        let t = std::time::Instant::now();
        let r = connect("opc.tcp://127.0.0.1:48420/", &format!("ns={};s={{name}}", std::env::var("PLC_NS").unwrap_or("2".into())), &Default::default(), &[], std::env::var("PLC_USER").ok().map(|u| (u, std::env::var("PLC_PASS").unwrap_or_default())), std::env::var("PLC_SECURE").is_ok(), &model, 0, 50, move |n, v| g.lock().unwrap().push((n.to_string(), v)), |t| eprintln!("said: {t}"));
        eprintln!("connect: {r:?} after {:?}", t.elapsed());
        crate::coupling::publish(0, &[1.0, 33.25, 1.0]);
        std::thread::sleep(std::time::Duration::from_millis(1000));
        crate::coupling::end();
        eprintln!("got {:?}", got.lock().unwrap());
    }

    /// A server that wants a login and encryption: our client with both reads it, one without
    /// either does not get in.
    #[test]
    fn a_secured_server() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let sig = Signal { name: "LT101_PV".into(), ..Default::default() };
        serve(48421, None, Some(("hmi".into(), "geheim".into())), true, &[sig.clone()], &[], &[], |_, _| {}).unwrap();
        publish(&[42.0]);
        let model = [Signal { input: true, ..sig }];
        let got = Arc::new(Mutex::new(vec![]));
        let g = got.clone();
        let url = "opc.tcp://127.0.0.1:48421/";
        assert!(connect(url, "ns=2;s={name}", &Default::default(), &[], None, false, &model, 0, 20, |_, _| {}, |_| {}).is_err(), "anonymous, unencrypted: refused");
        assert!(connect(url, "ns=2;s={name}", &Default::default(), &[], Some(("hmi".into(), "falsch".into())), true, &model, 0, 20, |_, _| {}, |_| {}).is_err(), "a wrong password: refused");
        connect(url, "ns=2;s={name}", &Default::default(), &[], Some(("hmi".into(), "geheim".into())), true, &model, 0, 20, move |n, v| g.lock().unwrap().push((n.to_string(), v)), |_| {}).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        crate::coupling::end();
        stop();
        assert_eq!(*got.lock().unwrap(), [("LT101_PV".to_string(), 42.0)]);
    }

    /// One at a time: there is one server, one client coupling.
    pub(crate) static ONE: Mutex<()> = Mutex::new(());

    /// The client coupling against a "PLC" (our own server, its directions the other way round):
    /// the PLC's command reaches the model, the model's level reaches the PLC as a Float.
    #[test]
    fn the_client_couples_a_plc() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let sig = |name: &str, input, boolean| Signal { name: name.into(), input, boolean, ..Default::default() };
        // the PLC: P101_ON is its output (read-only here), LT101_PV its input (written to)
        let plc = Arc::new(Mutex::new(vec![]));
        let p = plc.clone();
        let url = serve(48419, Some("127.0.0.1"), None, false, &[sig("P101_ON", false, true), sig("LT101_PV", true, false)], &[], &[], move |n, v| p.lock().unwrap().push((n.to_string(), v))).unwrap();
        assert!(url.starts_with("opc.tcp://127.0.0.1:48419"), "{url}"); // (the address given: the one its endpoints name)
        publish(&[1.0, 0.0]);
        let model = [sig("P101_ON", true, true), sig("LT101_PV", false, false)];
        let (to_model, said) = (Arc::new(Mutex::new(vec![])), Arc::new(Mutex::new(vec![])));
        let (m, s) = (to_model.clone(), said.clone());
        assert!(connect("opc.tcp://127.0.0.1:48419/", "ns=2;s=Nope_{name}", &Default::default(), &[], None, false, &model, 0, 20, |_, _| {}, |_| {}).unwrap_err().contains("no such variables"));
        // (coupling only P101_ON, beside another coupling that takes LT101_PV: the template's node for it not asked for)
        connect("opc.tcp://127.0.0.1:48419/", "ns=2;s=Nope_{name}", &[("P101_ON".to_string(), "ns=2;s=P101_ON".to_string())].into(), &[true, false], None, false, &model, 0, 20, |_, _| {}, |_| {}).unwrap();
        crate::coupling::end();
        connect("opc.tcp://127.0.0.1:48419/", "ns=2;s=Nope_{name}", &[("P101_ON".to_string(), "ns=2;s=P101_ON".to_string()), ("LT101_PV".to_string(), " ns=2;s=LT101_PV ".to_string())].into(), &[], None, false, &model, 0, 20, move |n, v| m.lock().unwrap().push((n.to_string(), v)), move |t| s.lock().unwrap().push(t)).unwrap();
        crate::coupling::publish(0, &[1.0, 52.5]); // (the model's values: the client's, not the server's, which is the PLC's here)
        std::thread::sleep(std::time::Duration::from_millis(400));
        crate::coupling::end();
        assert_eq!(*to_model.lock().unwrap(), [("P101_ON".to_string(), 1.0)], "{url}");
        // browsing the "PLC": its Signals folder below Objects, the variables in it with their types
        let top = browse("opc.tcp://127.0.0.1:48419/", None, false, None, 1).unwrap();
        let folder = top.iter().find(|n| n.name == "Signals" && !n.variable).expect("the folder");
        let vars = browse("opc.tcp://127.0.0.1:48419/", None, false, Some(&folder.id), 1).unwrap();
        assert_eq!(vars.iter().map(|n| (n.id.as_str(), n.name.as_str(), n.variable, n.kind.as_str())).collect::<Vec<_>>(), [("ns=2;s=LT101_PV", "LT101_PV", true, "Double"), ("ns=2;s=P101_ON", "P101_ON", true, "Boolean")]);
        let deep = browse("opc.tcp://127.0.0.1:48419/", None, false, None, 2).unwrap();
        assert!(deep.iter().any(|n| n.id == "ns=2;s=LT101_PV" && n.parent == folder.id) && browse("opc.tcp://127.0.0.1:1/", None, false, None, 1).is_err());
        browse_end();
        assert_eq!(*plc.lock().unwrap(), [("LT101_PV".to_string(), 52.5)], "{:?}", said.lock().unwrap());
        stop();
    }

    /// A client reads what the model publishes and writes an input, which reaches the model; a virtual
    /// PEA's texts are String nodes, the POL's own writable (kept there, the model not told).
    #[test]
    fn a_client_reads_and_writes() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let sig = |name: &str, input, boolean| Signal { name: name.into(), input, boolean, ..Default::default() };
        // (FIC101_SP an input a client coupling beside the server feeds: shown, not written by the server's clients)
        let signals = [sig("LT101_PV", false, false), sig("P101_ON", true, true), sig("V101_Y", true, false), sig("FIC101_SP", true, false)];
        let written = Arc::new(Mutex::new(vec![]));
        let w = written.clone();
        let texts = [("Feed.VState0".to_string(), "closed".to_string(), false), ("Info.AssetId".to_string(), "A-1".to_string(), true)];
        serve(48417, None, None, false, &signals, &[false, false, false, true], &texts, move |n, v| w.lock().unwrap().push((n.to_string(), v))).unwrap();
        publish(&[52.5, 1.0, 0.25, 3.0]);
        tauri::async_runtime::block_on(async {
            let mut client = ClientBuilder::new().application_name("test").application_uri("urn:test").pki_dir(std::env::temp_dir().join("fabelica-pki-client"))
                .trust_server_certs(true).create_sample_keypair(false).session_retry_limit(1).client().unwrap();
            let (session, event_loop) = client
                .connect_to_matching_endpoint(("opc.tcp://127.0.0.1:48417/", SecurityPolicy::None.to_str(), MessageSecurityMode::None, UserTokenPolicy::anonymous()), IdentityToken::Anonymous)
                .await.unwrap();
            let run = event_loop.spawn();
            session.wait_for_connection().await;
            let node = |n: &str| NodeId::new(2, n.to_string());
            let read = |n: &str| ReadValueId { node_id: node(n), attribute_id: AttributeId::Value as u32, ..Default::default() };
            let got = session.read(&[read("LT101_PV"), read("P101_ON")], TimestampsToReturn::Neither, 0.0).await.unwrap();
            assert_eq!(got[0].value, Some(Variant::Double(52.5)));
            assert_eq!(got[1].value, Some(Variant::Boolean(true)));
            let write = |n: &str, v: Variant| WriteValue { node_id: node(n), attribute_id: AttributeId::Value as u32, index_range: Default::default(), value: DataValue::value_only(v) };
            // (a PLC's REAL is a Float; an output is read-only)
            let res = session.write(&[write("P101_ON", Variant::Boolean(false)), write("V101_Y", Variant::Float(0.5)), write("LT101_PV", Variant::Double(1.0)), write("FIC101_SP", Variant::Double(9.0))]).await.unwrap();
            assert!(res[0].is_good() && res[1].is_good() && !res[2].is_good() && !res[3].is_good(), "{res:?}");
            assert_eq!(session.read(&[read("FIC101_SP")], TimestampsToReturn::Neither, 0.0).await.unwrap()[0].value, Some(Variant::Double(3.0)), "shown as the model has it");
            let text = |v: &str| Variant::String(UAString::from(v));
            let res = session.write(&[write("Info.AssetId", text("B-2")), write("Feed.VState0", text("shut"))]).await.unwrap();
            assert!(res[0].is_good() && !res[1].is_good(), "{res:?}");
            let got = session.read(&[read("Feed.VState0"), read("Info.AssetId")], TimestampsToReturn::Neither, 0.0).await.unwrap();
            assert_eq!((got[0].value.clone(), got[1].value.clone()), (Some(text("closed")), Some(text("B-2"))));
            _ = session.disconnect().await;
            run.abort();
        });
        assert_eq!(*written.lock().unwrap(), [("P101_ON".to_string(), 0.0), ("V101_Y".to_string(), 0.5)]);
        stop();
    }
}

/// A plain client of a server for the APC process: numbers read and written by node id, each
/// written as the type the variable has (its first read tells it), arrays as Doubles.
pub struct Client {
    session: Arc<Session>,
    types: std::collections::HashMap<String, Variant>,
}

impl Client {
    /// A session with `url`, kept up (a PLC restarted is reached again).
    pub fn open(url: &str, login: Option<(String, String)>, secure: bool) -> Result<Self, String> {
        Ok(Client { session: open(url, login, secure, true)?, types: Default::default() })
    }

    /// The numbers of the variables `ids` (`ns=4;s=|var|…`): each one's, or what is wrong.
    pub fn read(&mut self, ids: &[String]) -> Result<Vec<f64>, String> {
        let nodes = ids.iter().map(|id| NodeId::from_str(id.trim()).map_err(|_| format!("{id}: no node id"))).collect::<Result<Vec<_>, _>>()?;
        let ask: Vec<ReadValueId> = nodes.into_iter().map(|node_id| ReadValueId { node_id, attribute_id: AttributeId::Value as u32, ..Default::default() }).collect();
        let got = tauri::async_runtime::block_on(self.session.read(&ask, TimestampsToReturn::Neither, 0.0)).map_err(|e| e.to_string())?;
        ids.iter().zip(got).map(|(id, dv)| {
            if let Some(st) = dv.status.filter(|s| s.is_bad()) {
                return Err(format!("{id}: {st}"));
            }
            let v = dv.value.unwrap_or(Variant::Empty);
            let n = number(&v).ok_or_else(|| format!("{id}: no number ({})", type_name(&v)))?;
            self.types.entry(id.clone()).or_insert(v);
            Ok(n)
        }).collect()
    }

    /// `values` written, each as its variable's type (read first, if it was not).
    pub fn write(&mut self, values: &[(String, f64)]) -> Result<(), String> {
        let unknown: Vec<String> = values.iter().filter(|(id, _)| !self.types.contains_key(id)).map(|(id, _)| id.clone()).collect();
        if !unknown.is_empty() {
            self.read(&unknown)?;
        }
        let w: Vec<WriteValue> = values.iter().map(|(id, v)| Ok(WriteValue { node_id: NodeId::from_str(id.trim()).map_err(|_| format!("{id}: no node id"))?, attribute_id: AttributeId::Value as u32, index_range: Default::default(), value: DataValue::value_only(typed(self.types.get(id), *v)) })).collect::<Result<_, String>>()?;
        self.send(&w, values.iter().map(|v| v.0.as_str()))
    }

    /// An array of Doubles written (a matrix: its rows, `dims` its sizes; a vector: one size).
    pub fn write_array(&mut self, id: &str, values: &[f64], dims: &[u32]) -> Result<(), String> {
        let vs: Vec<Variant> = values.iter().map(|v| Variant::Double(*v)).collect();
        let a = if dims.len() > 1 { opcua::types::Array::new_multi(opcua::types::VariantScalarTypeId::Double, vs, dims.to_vec()) } else { opcua::types::Array::new(opcua::types::VariantScalarTypeId::Double, vs) }.map_err(|e| format!("{id}: {e}"))?;
        let w = WriteValue { node_id: NodeId::from_str(id.trim()).map_err(|_| format!("{id}: no node id"))?, attribute_id: AttributeId::Value as u32, index_range: Default::default(), value: DataValue::value_only(Variant::Array(Box::new(a))) };
        self.send(&[w], std::iter::once(id))
    }

    fn send<'a>(&self, w: &[WriteValue], ids: impl Iterator<Item = &'a str>) -> Result<(), String> {
        let res = tauri::async_runtime::block_on(self.session.write(w)).map_err(|e| e.to_string())?;
        let bad: Vec<String> = ids.zip(res).filter(|(_, st)| !st.is_good()).map(|(id, st)| format!("{id}: {st}")).collect();
        if bad.is_empty() { Ok(()) } else { Err(bad.join(", ")) }
    }
}
