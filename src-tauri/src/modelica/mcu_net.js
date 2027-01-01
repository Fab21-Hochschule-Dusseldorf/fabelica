// A user-mode network for an emulated device's Ethernet frames, as a virtual machine's NAT is:
// the device is 10.0.2.15 (by DHCP) on 10.0.2.0/24, the gateway 10.0.2.2 is this host
// (127.0.0.1), DNS at 10.0.2.3 uses the host's resolver. TCP and UDP the device opens are
// carried on host sockets (NAT); ICMP echo to the gateway is answered. Multicast, broadcast and
// the rest of 10.0.2.0/24 stay inside: they reach no network of the host's.
//   const net = new VNet((frame) => device.receiveFrame(frame)); device.network = net;
// Frames to the device come when host sockets have data, from Node's event loop: whoever runs
// the emulator must let the loop run (no endless synchronous stepping). The link to the device
// loses frames (its driver's queues are short): TCP resends what the device has not
// acknowledged, after its timeout and after three duplicate ACKs. The timeouts are the device's
// time: `opts.now` (ms) is the emulator's clock, and whoever steps it calls `tick()` after a
// step (a paused emulator resets no connection; one faster than real time waits as the device
// would); without it, the real clock on a timer of its own.
// Connections from outside come by a port of the host's forwarded to one of the device's
// (`forward(8080, 80)`, fabelica#17): a client at the host's port is carried to the device as a
// connection from the gateway, which opens it with its SYN.
// A frame that makes no sense is dropped, never thrown on: an exception would end the emulator.
// ponytail: no window scaling, no IP fragments (dropped either way), IPv4 only.
'use strict';
const net = require('net');
const dgram = require('dgram');
const dns = require('dns');

const ip = (s) => Buffer.from(s.split('.').map(Number));
const NET = { device: ip('10.0.2.15'), gateway: ip('10.0.2.2'), dns: ip('10.0.2.3'), mask: ip('255.255.255.0') };
const GW_MAC = Buffer.from([0x52, 0x55, 0x0a, 0x00, 0x02, 0x02]);
const BCAST_MAC = Buffer.alloc(6, 0xff);
const MSS = 1460;
const WINDOW = 65535;
// host data waiting for the device: above this the host socket is paused
const HIGH_WATER = 64 * 1024;
// retransmission timeout (the device's ms): first, at most, and the tries before a connection is reset
const RTO = 300;
const RTO_MAX = 8000;
const TRIES = 10;
// a UDP mapping nobody has used for this long is closed (ms)
const UDP_IDLE = 60000;

function sum16(buf, acc = 0) {
  for (let i = 0; i + 1 < buf.length; i += 2) acc += buf.readUInt16BE(i);
  if (buf.length & 1) acc += buf[buf.length - 1] << 8;
  return acc;
}
function fold(acc) {
  while (acc > 0xffff) acc = (acc & 0xffff) + (acc >>> 16);
  return ~acc & 0xffff;
}
const ipStr = (b) => Array.from(b).join('.');
// the MSS option of a SYN's header (its options from byte 20 to `off`), else TCP's default
const mssOf = (t, off) => {
  let mss = 536;
  for (let i = 20; i < off; ) {
    if (t[i] === 0) break;
    if (t[i] === 1) { i++; continue; }
    if (i + 1 >= off || t[i + 1] < 2) break;
    if (t[i] === 2 && t[i + 1] === 4 && i + 4 <= off) mss = t.readUInt16BE(i + 2);
    i += t[i + 1];
  }
  return Math.max(64, Math.min(mss, MSS));
};
// an address the device may reach outside: the gateway, or one beyond 10.0.2.0/24 that is
// neither multicast nor broadcast
const outside = (dst) => dst.equals(NET.gateway) || (dst[0] < 224 && !(dst[0] === 10 && dst[1] === 0 && dst[2] === 2) && dst[0] !== 0);

// what of ours the device has not acknowledged (the SYN, data, the FIN), and the next sequence number
const inFlight = (c) => (c.una === c.iss ? 1 : c.sent + (c.finSent && !c.finAcked ? 1 : 0));
const sndNxt = (c) => (c.una + inFlight(c)) >>> 0;

class VNet {
  constructor(toDevice, opts = {}) {
    this.toDevice = toDevice;
    this.log = opts.log || (() => {});
    this.deviceMac = null;
    this.tcp = new Map(); // "sport:dst:dport" -> connection
    this.udp = new Map(); // "sport" -> { sock, used }
    this.servers = []; // the host's ports forwarded to the device's
    this.ephemeral = 0; // (the gateway's next port for a forwarded connection)
    this.ipId = 1;
    this.now = opts.now || (() => Date.now());
    this.swept = 0;
    if (!opts.now) {
      this.ticker = setInterval(() => this.tick(), 50);
      this.ticker.unref();
    }
  }

  // the connections' timeouts that are due by now; idle UDP mappings closed (each quarter of
  // UDP_IDLE: on the same clock, so that a paused emulator loses none)
  tick() {
    const now = this.now();
    if (now - this.swept >= UDP_IDLE / 4) {
      this.swept = now;
      this.udpSweep();
    }
    for (const c of [...this.tcp.values()]) {
      if (c.due !== null && now >= c.due) {
        c.due = null;
        this.tcpExpire(c);
      }
    }
  }

  // ---- frames from the device
  onFrame(frame) {
    try {
      const f = Buffer.from(frame);
      if (f.length < 14) return;
      const type = f.readUInt16BE(12);
      this.deviceMac = f.subarray(6, 12);
      if (type === 0x0806) this.arp(f);
      else if (type === 0x0800) this.ipv4(f.subarray(14));
    } catch (e) {
      this.log(`dropped a frame: ${e.message}`);
    }
  }

  arp(f) {
    const a = f.subarray(14);
    if (a.length < 28 || a.readUInt16BE(6) !== 1) return; // request
    const target = a.subarray(24, 28);
    if (!target.equals(NET.gateway) && !target.equals(NET.dns)) return;
    const r = Buffer.alloc(28);
    a.copy(r, 0, 0, 6); // htype, ptype, hlen, plen
    r.writeUInt16BE(2, 6); // reply
    GW_MAC.copy(r, 8);
    target.copy(r, 14);
    a.copy(r, 18, 8, 18); // sender hw + ip -> target
    this.send(f.subarray(6, 12), 0x0806, r);
  }

  ipv4(p) {
    if (p.length < 20 || p[0] >> 4 !== 4) return;
    const ihl = (p[0] & 0x0f) * 4;
    const len = Math.min(p.readUInt16BE(2), p.length);
    if (ihl < 20 || len < ihl) return;
    if (p.readUInt16BE(6) & 0x3fff) return; // a fragment (more to come, or an offset)
    const proto = p[9];
    const src = Buffer.from(p.subarray(12, 16));
    const dst = Buffer.from(p.subarray(16, 20));
    const body = p.subarray(ihl, len);
    if (proto === 17) this.udpIn(src, dst, body);
    else if (proto === 6) this.tcpIn(src, dst, body);
    else if (proto === 1) this.icmpIn(src, dst, body);
  }

  // ---- sending to the device
  send(dstMac, type, payload) {
    const f = Buffer.alloc(14 + payload.length);
    (dstMac || BCAST_MAC).copy(f, 0);
    GW_MAC.copy(f, 6);
    f.writeUInt16BE(type, 12);
    payload.copy(f, 14);
    this.toDevice(new Uint8Array(f));
  }

  sendIp(src, dst, proto, body, dstMac = this.deviceMac) {
    const h = Buffer.alloc(20);
    h[0] = 0x45;
    h.writeUInt16BE(20 + body.length, 2);
    h.writeUInt16BE(this.ipId++ & 0xffff, 4);
    h[8] = 64;
    h[9] = proto;
    src.copy(h, 12);
    dst.copy(h, 16);
    h.writeUInt16BE(fold(sum16(h)), 10);
    this.send(dstMac, 0x0800, Buffer.concat([h, body]));
  }

  // a TCP/UDP header's checksum over the pseudo header
  l4sum(src, dst, proto, seg) {
    const ph = Buffer.alloc(12);
    src.copy(ph, 0);
    dst.copy(ph, 4);
    ph[9] = proto;
    ph.writeUInt16BE(seg.length, 10);
    return fold(sum16(seg, sum16(ph)));
  }

  // ---- ICMP: echo replies for the gateway and DNS addresses
  icmpIn(src, dst, body) {
    if (body.length < 8 || body[0] !== 8 || !(dst.equals(NET.gateway) || dst.equals(NET.dns))) return;
    const r = Buffer.from(body);
    r[0] = 0;
    r.writeUInt16BE(0, 2);
    r.writeUInt16BE(fold(sum16(r)), 2);
    this.sendIp(dst, src, 1, r);
  }

  // ---- UDP: DHCP, DNS, and NAT
  udpIn(src, dst, u) {
    if (u.length < 8) return;
    const sport = u.readUInt16BE(0);
    const dport = u.readUInt16BE(2);
    const data = u.subarray(8, Math.max(8, Math.min(u.readUInt16BE(4), u.length)));
    if (dport === 67) return this.dhcp(data);
    if (dport === 53 && dst.equals(NET.dns)) return this.dnsQuery(sport, data);
    if (!dport || !outside(dst)) return; // (mDNS, SSDP, a broadcast: not onto the host's LAN)
    let m = this.udp.get(sport);
    if (!m) {
      const sock = dgram.createSocket('udp4');
      sock.on('message', (msg, rinfo) => {
        m.used = this.now();
        const from = rinfo.address === '127.0.0.1' ? NET.gateway : ip(rinfo.address);
        // (no IP fragments to the device: a datagram longer than one Ethernet frame is dropped)
        if (msg.length <= 1472) this.sendUdp(from, rinfo.port, sport, msg);
      });
      sock.on('error', () => {});
      m = { sock, used: this.now() };
      this.udp.set(sport, m);
    }
    m.used = this.now();
    m.sock.send(data, dport, dst.equals(NET.gateway) ? '127.0.0.1' : ipStr(dst), () => {});
  }

  udpSweep() {
    const now = this.now();
    for (const [port, m] of this.udp) {
      if (now - m.used > UDP_IDLE) {
        m.sock.close();
        this.udp.delete(port);
      }
    }
  }

  sendUdp(from, fport, dport, data, dstIp = NET.device, dstMac) {
    const u = Buffer.alloc(8 + data.length);
    u.writeUInt16BE(fport, 0);
    u.writeUInt16BE(dport, 2);
    u.writeUInt16BE(u.length, 4);
    Buffer.from(data).copy(u, 8);
    u.writeUInt16BE(this.l4sum(from, dstIp, 17, u) || 0xffff, 6);
    this.sendIp(from, dstIp, 17, u, dstMac);
  }

  dhcp(b) {
    if (b.length < 240 || b[0] !== 1) return;
    let type = 0;
    for (let i = 240; i + 1 < b.length && b[i] !== 255; i += b[i] === 0 ? 1 : 2 + b[i + 1]) if (b[i] === 53 && i + 2 < b.length) type = b[i + 2];
    const reply = type === 1 ? 2 : type === 3 ? 5 : 0; // DISCOVER -> OFFER, REQUEST -> ACK
    if (!reply) return;
    const r = Buffer.alloc(300);
    r[0] = 2;
    r[1] = 1;
    r[2] = 6;
    b.copy(r, 4, 4, 8); // xid
    b.copy(r, 10, 10, 12); // flags
    NET.device.copy(r, 16); // yiaddr
    NET.gateway.copy(r, 20); // siaddr
    b.copy(r, 28, 28, 44); // chaddr
    r.writeUInt32BE(0x63825363, 236);
    const opts = [53, 1, reply, 54, 4, ...NET.gateway, 51, 4, 0, 1, 0x51, 0x80, 1, 4, ...NET.mask, 3, 4, ...NET.gateway, 6, 4, ...NET.dns, 255];
    Buffer.from(opts).copy(r, 240);
    this.sendUdp(NET.gateway, 67, 68, r, ip('255.255.255.255'), BCAST_MAC);
    this.log(`dhcp: ${reply === 2 ? 'offer' : 'ack'} ${ipStr(NET.device)}`);
  }

  dnsQuery(sport, q) {
    if (q.length < 17) return;
    let i = 12;
    const labels = [];
    // (a name of plain labels: a compression pointer or a label past the end is no question here)
    while (i < q.length && q[i]) {
      if (q[i] > 63 || i + 1 + q[i] >= q.length) return;
      labels.push(q.subarray(i + 1, i + 1 + q[i]).toString('latin1'));
      i += 1 + q[i];
    }
    if (i + 5 > q.length) return;
    const qtype = q.readUInt16BE(i + 1);
    const question = q.subarray(12, i + 5);
    const name = labels.join('.');
    const answer = (addr) => {
      const h = Buffer.from(q.subarray(0, 12));
      h.writeUInt16BE(0x8180 | (addr === null ? 3 : 0), 2); // response, RD, RA; NXDOMAIN without an answer
      h.writeUInt16BE(1, 4);
      h.writeUInt16BE(addr ? 1 : 0, 6);
      h.writeUInt32BE(0, 8);
      const parts = [h, question];
      if (addr) {
        const a = Buffer.alloc(16);
        a.writeUInt16BE(0xc00c, 0);
        a.writeUInt16BE(1, 2);
        a.writeUInt16BE(1, 4);
        a.writeUInt32BE(60, 6);
        a.writeUInt16BE(4, 10);
        addr.copy(a, 12);
        parts.push(a);
      }
      this.sendUdp(NET.dns, 53, sport, Buffer.concat(parts));
    };
    if (qtype !== 1) return answer(false); // A records only: none otherwise, not an error
    if (name === 'host.fabelica' || name === 'localhost') return answer(NET.gateway);
    if (!name || /[\0-\x20]/.test(name)) return answer(null);
    const found = (err, address) => {
      this.log(`dns: ${name} -> ${err || !address ? 'none' : address}`);
      if (err || typeof address !== 'string') return answer(null);
      answer(address === '127.0.0.1' ? NET.gateway : ip(address));
    };
    try {
      dns.lookup(name, { family: 4 }, (err, address) => {
        try {
          found(err, address);
        } catch (e) {
          this.log(`dns: ${name}: ${e.message}`);
        }
      });
    } catch (e) {
      found(e);
    }
  }

  // ---- TCP: connections the device opens, ended on host sockets
  // A connection: `iss` our initial sequence number; `una` the oldest byte the device has not
  // acknowledged; `out` the host's bytes from `una` on (sent or not); `sent` how many of them
  // are sent; `fin` the host has ended (a FIN to send after `out`), `finSent` it is sent.
  tcpIn(src, dst, t) {
    if (t.length < 20) return;
    const sport = t.readUInt16BE(0);
    const dport = t.readUInt16BE(2);
    const seq = t.readUInt32BE(4);
    const ack = t.readUInt32BE(8);
    const off = (t[12] >> 4) * 4;
    const flags = t[13];
    const win = t.readUInt16BE(14);
    if (off < 20 || off > t.length) return;
    const data = t.subarray(off);
    const key = `${sport}:${ipStr(dst)}:${dport}`;
    let c = this.tcp.get(key);
    if (flags & 0x04) { // RST
      if (c) this.tcpClose(c);
      return;
    }
    if (flags & 0x02 && !(flags & 0x10)) { // SYN
      // the same SYN again during the handshake: our SYN-ACK was lost (after it, the same port and
      // ISN again are a new connection: the device rebooted, and MicroPython starts with the same)
      if (c && c.una === c.iss && seq === ((c.rcvNxt - 1) >>> 0)) {
        if (c.open) this.tcpSend(c, c.iss, 0x12, Buffer.alloc(0), true);
        return;
      }
      if (c) this.tcpClose(c);
      if (!dport || !outside(dst)) return this.tcpRst(dst, t, data.length, flags);
      c = { key, sport, dport, dst, rcvNxt: (seq + 1) >>> 0, iss: (Math.random() * 2 ** 32) >>> 0, una: 0, out: Buffer.alloc(0),
            sent: 0, win, mss: mssOf(t, off), fin: false, finSent: false, deviceFin: false, sock: null, open: false,
            due: null, rto: RTO, tries: 0, probes: 0, dupAcks: 0, recover: null, paused: false, finAcked: false };
      c.una = c.iss;
      this.tcp.set(key, c);
      const host = dst.equals(NET.gateway) ? '127.0.0.1' : ipStr(dst);
      // (half-open: the host's FIN does not stop what the device still sends)
      c.sock = net.connect({ host, port: dport, allowHalfOpen: true }, () => {
        c.open = true;
        this.tcpSend(c, c.iss, 0x12, Buffer.alloc(0), true); // SYN+ACK
        this.tcpArm(c);
        this.log(`tcp: ${key} open`);
      });
      c.sock.on('data', (d) => {
        c.out = Buffer.concat([c.out, d]);
        if (c.out.length > HIGH_WATER && !c.paused) (c.paused = true), c.sock.pause();
        this.tcpPump(c);
      });
      c.sock.on('end', () => {
        c.fin = true;
        this.tcpPump(c);
      });
      c.sock.on('error', () => {
        if (this.tcp.get(key) !== c) return;
        // refused: RST+ACK to the SYN; reset once open: RST to the device, which else waits
        if (!c.open) this.tcpSend(c, 0, 0x14, Buffer.alloc(0), false, c.rcvNxt);
        else this.tcpSend(c, sndNxt(c), 0x14, Buffer.alloc(0));
        this.tcpClose(c);
      });
      return;
    }
    if (!c) return this.tcpRst(dst, t, data.length, flags);
    // (a forwarded connection's SYN-ACK: the device took it; the ACK back, and the client's data on)
    if (c.active && c.una === c.iss) {
      if ((flags & 0x12) !== 0x12 || ack !== ((c.iss + 1) >>> 0)) return;
      c.rcvNxt = (seq + 1) >>> 0;
      c.una = ack;
      c.win = win;
      c.mss = mssOf(t, off);
      c.rto = RTO;
      c.tries = 0;
      this.tcpSend(c, sndNxt(c), 0x10, Buffer.alloc(0));
      c.sock.resume();
      this.log(`tcp: ${c.key} open`);
      this.tcpRearm(c);
      return this.tcpPump(c);
    }
    // (a duplicate ACK: no data, no FIN, in order; a keepalive or a probe is none)
    if (flags & 0x10) this.tcpAck(c, ack, win, data.length === 0 && !(flags & 0x01) && seq === c.rcvNxt);
    // data or FIN from the device, at rcvNxt (also what of a resent segment is new)
    const skip = (c.rcvNxt - seq) | 0;
    if (skip >= 0 && skip <= data.length) {
      const fresh = data.subarray(skip);
      if (fresh.length && !c.deviceFin) {
        c.sock.write(Buffer.from(fresh));
        c.rcvNxt = (c.rcvNxt + fresh.length) >>> 0;
      }
      if (flags & 0x01 && !c.deviceFin) {
        c.rcvNxt = (c.rcvNxt + 1) >>> 0;
        c.deviceFin = true;
        c.sock.end();
      }
    }
    // (an ACK for whatever the device sent: data, a FIN, one out of order or again, or a
    // keepalive probe, seq rcvNxt - 1)
    if (data.length || flags & 0x01 || seq !== c.rcvNxt) this.tcpSend(c, sndNxt(c), 0x10, Buffer.alloc(0));
    this.tcpPump(c);
    this.tcpDone(c);
  }

  // A port of the host's (`port` on `host`) forwarded to the device's port `to`: each client there a
  // connection to the device from the gateway's port of its own, opened by our SYN, the client's
  // data held until the device has taken it (its SYN-ACK). Before the device is on the network (no
  // DHCP yet) or once it refuses (RST), the client is closed. `said(error)` if the port cannot be had.
  forward(port, to, host = '127.0.0.1', said = () => {}, ready = () => {}) {
    const srv = net.createServer({ allowHalfOpen: true, pauseOnConnect: true }, (sock) => this.tcpOpen(sock, to));
    srv.on('error', said);
    srv.listen(port, host, ready);
    this.servers.push(srv);
  }

  tcpOpen(sock, to) {
    if (!this.deviceMac) return void sock.destroy();
    let port;
    do port = 49152 + (this.ephemeral++ % 16384);
    while (this.tcp.has(`${to}:${ipStr(NET.gateway)}:${port}`));
    const key = `${to}:${ipStr(NET.gateway)}:${port}`;
    const c = { key, sport: to, dport: port, dst: NET.gateway, rcvNxt: 0, iss: (Math.random() * 2 ** 32) >>> 0, una: 0, out: Buffer.alloc(0),
                sent: 0, win: 0, mss: 536, fin: false, finSent: false, deviceFin: false, sock, open: true, active: true,
                due: null, rto: RTO, tries: 0, probes: 0, dupAcks: 0, recover: null, paused: false, finAcked: false };
    c.una = c.iss;
    this.tcp.set(key, c);
    sock.on('data', (d) => {
      c.out = Buffer.concat([c.out, d]);
      if (c.out.length > HIGH_WATER && !c.paused) (c.paused = true), sock.pause();
      this.tcpPump(c);
    });
    sock.on('end', () => {
      c.fin = true;
      this.tcpPump(c);
    });
    sock.on('error', () => {
      if (this.tcp.get(key) !== c) return;
      this.tcpSend(c, sndNxt(c), 0x14, Buffer.alloc(0));
      this.tcpClose(c);
    });
    this.tcpSend(c, c.iss, 0x02, Buffer.alloc(0), true, 0); // SYN
    this.tcpArm(c);
  }

  // what the device acknowledges: the SYN, data, the FIN; three duplicate ACKs resend at once
  tcpAck(c, ack, win, bare) {
    c.probes = 0; // (it answers)
    const update = win !== c.win; // (a window update: no duplicate ACK)
    if (c.win === 0 && win > 0) {
      // (open again: the probes' backoff over, the timeout anew)
      c.rto = RTO;
      c.due = null;
    }
    c.win = win;
    if (!c.open) return;
    if (c.una === c.iss) { // the SYN-ACK
      if (ack !== ((c.iss + 1) >>> 0)) return;
      c.una = ack;
      c.rto = RTO;
      c.tries = 0;
      this.tcpRearm(c);
      return;
    }
    const acked = (ack - c.una) | 0;
    if (acked > 0 && acked <= inFlight(c)) {
      const bytes = Math.min(acked, c.sent);
      c.out = c.out.subarray(bytes);
      c.sent -= bytes;
      c.una = (c.una + acked) >>> 0;
      if (acked > bytes) c.finAcked = true;
      c.rto = RTO;
      c.tries = 0;
      c.dupAcks = 0;
      if (c.recover !== null && ((c.una - c.recover) | 0) >= 0) c.recover = null; // (recovered)
      if (c.paused && c.out.length < HIGH_WATER / 4) (c.paused = false), c.sock.resume();
      this.tcpRearm(c);
    } else if (acked === 0 && bare && !update && inFlight(c) && c.recover === null && ++c.dupAcks === 3) {
      this.tcpFastResend(c);
    }
  }

  // host data to the device, within its window; then FIN once the host has ended
  tcpPump(c) {
    if (!c.open || c.una === c.iss) return; // (data after the SYN-ACK is acknowledged)
    while (c.sent < c.out.length) {
      const room = c.win - c.sent;
      if (room <= 0) break;
      const n = Math.min(room, c.mss, c.out.length - c.sent);
      this.tcpSend(c, (c.una + c.sent) >>> 0, 0x18, c.out.subarray(c.sent, c.sent + n)); // PSH+ACK (una + sent: no FIN sent before data)
      c.sent += n;
    }
    // (the FIN takes a byte of the window: one the device has shut would drop it)
    if (c.fin && !c.finSent && c.sent === c.out.length && c.win - c.sent > 0) {
      this.tcpSend(c, (c.una + c.sent) >>> 0, 0x11, Buffer.alloc(0)); // FIN+ACK
      c.finSent = true;
    }
    this.tcpArm(c);
  }

  // the retransmission timeout: due while something sent is not acknowledged, or data waits for
  // the device's window to open
  tcpArm(c) {
    const waiting = c.open && (inFlight(c) > 0 || c.sent < c.out.length || (c.fin && !c.finSent));
    if (!waiting) c.due = null;
    else if (c.due === null) c.due = this.now() + c.rto;
  }

  // the timeout anew, from now: something was acknowledged
  tcpRearm(c) {
    c.due = null;
    this.tcpArm(c);
  }

  // a timeout: what is not acknowledged sent again, from `una` (given up after TRIES); nothing in
  // flight but data waiting, or the device's window shut (what is in flight then waits for it to
  // open, not resent into it): the device asked for its window again (a keepalive's segment, seq
  // una - 1, which it answers with an ACK: its window update may be lost), given up after TRIES
  // such asks it does not answer
  tcpExpire(c) {
    if (this.tcp.get(c.key) !== c) return;
    if (!inFlight(c) || (c.win === 0 && c.una !== c.iss)) {
      if (++c.probes > TRIES) {
        this.tcpSend(c, sndNxt(c), 0x14, Buffer.alloc(0)); // given up: RST
        return this.tcpClose(c);
      }
      this.tcpSend(c, (c.una - 1) >>> 0, 0x10, Buffer.alloc(0));
      c.rto = Math.min(c.rto * 2, RTO_MAX);
      return this.tcpArm(c);
    }
    if (++c.tries > TRIES) {
      this.tcpSend(c, sndNxt(c), 0x14, Buffer.alloc(0)); // given up: RST
      return this.tcpClose(c);
    }
    c.rto = Math.min(c.rto * 2, RTO_MAX);
    c.dupAcks = 0;
    c.recover = null;
    if (c.una === c.iss) this.tcpSend(c, c.iss, c.active ? 0x02 : 0x12, Buffer.alloc(0), true);
    c.sent = 0;
    if (!c.finAcked) c.finSent = false;
    this.tcpPump(c);
    this.tcpArm(c);
  }

  // three duplicate ACKs: the one segment at `una` again (the device lost it, and holds what came
  // after), and no more duplicate ACKs counted until what was in flight then is acknowledged
  tcpFastResend(c) {
    c.dupAcks = 0;
    c.recover = sndNxt(c);
    if (c.sent > 0) this.tcpSend(c, c.una, 0x18, c.out.subarray(0, Math.min(c.mss, c.sent)));
    else if (c.finSent && !c.finAcked) this.tcpSend(c, c.una, 0x11, Buffer.alloc(0));
    this.tcpRearm(c);
  }

  // both sides ended, all acknowledged: gone
  tcpDone(c) {
    if (c.deviceFin && c.finAcked && this.tcp.get(c.key) === c) this.tcpClose(c);
  }

  tcpSend(c, seq, flags, data, synOpts = false, ackOverride) {
    const optLen = synOpts ? 4 : 0;
    const t = Buffer.alloc(20 + optLen + data.length);
    t.writeUInt16BE(c.dport, 0);
    t.writeUInt16BE(c.sport, 2);
    t.writeUInt32BE(seq >>> 0, 4);
    t.writeUInt32BE((ackOverride ?? c.rcvNxt) >>> 0, 8);
    t[12] = ((20 + optLen) / 4) << 4;
    t[13] = flags;
    t.writeUInt16BE(WINDOW, 14);
    if (synOpts) {
      t[20] = 2;
      t[21] = 4;
      t.writeUInt16BE(MSS, 22);
    }
    Buffer.from(data).copy(t, 20 + optLen);
    t.writeUInt16BE(this.l4sum(c.dst, NET.device, 6, t), 16);
    this.sendIp(c.dst, NET.device, 6, t);
  }

  // a segment for no connection: RST (to a SYN: RST+ACK of it)
  tcpRst(dst, t, len, flags) {
    const c = { dport: t.readUInt16BE(2), sport: t.readUInt16BE(0), dst, rcvNxt: 0 };
    const seq = flags & 0x10 ? t.readUInt32BE(8) : 0;
    const ackNo = (t.readUInt32BE(4) + len + (flags & 0x03 ? 1 : 0)) >>> 0;
    this.tcpSend(c, seq, 0x14, Buffer.alloc(0), false, ackNo);
  }

  tcpClose(c) {
    c.due = null;
    if (c.sock) c.sock.destroy();
    if (this.tcp.get(c.key) === c) this.tcp.delete(c.key);
    this.log(`tcp: ${c.key} closed`);
  }

  close() {
    clearInterval(this.ticker);
    for (const s of this.servers) s.close();
    for (const c of this.tcp.values()) this.tcpClose(c);
    for (const m of this.udp.values()) m.sock.close();
    this.udp.clear();
  }
}

module.exports = { VNet, NET, GW_MAC };
