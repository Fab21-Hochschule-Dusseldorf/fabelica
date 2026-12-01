// A user-mode network for an emulated device's Ethernet frames, as QEMU's "slirp" does:
// the device is 10.0.2.15 (by DHCP) on 10.0.2.0/24, the gateway 10.0.2.2 is this host
// (127.0.0.1), DNS at 10.0.2.3 uses the host's resolver. TCP and UDP the device opens are
// carried on host sockets (NAT); ICMP echo to the gateway is answered.
//   const net = new VNet((frame) => device.receiveFrame(frame)); device.network = net;
// Frames to the device come when host sockets have data, from Node's event loop: whoever
// runs the emulator must let the loop run (no endless synchronous stepping).
// ponytail: TCP for a lossless virtual link: no retransmission, no window scaling, no
// inbound connections (port forwarding) yet; IPv4 only.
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

class VNet {
  constructor(toDevice, opts = {}) {
    this.toDevice = toDevice;
    this.log = opts.log || (() => {});
    this.deviceMac = null;
    this.tcp = new Map(); // "sport:dst:dport" -> connection
    this.udp = new Map(); // "sport" -> host socket
    this.ipId = 1;
  }

  // ---- frames from the device
  onFrame(frame) {
    const f = Buffer.from(frame);
    if (f.length < 14) return;
    const type = f.readUInt16BE(12);
    this.deviceMac = f.subarray(6, 12);
    if (type === 0x0806) this.arp(f);
    else if (type === 0x0800) this.ipv4(f.subarray(14));
  }

  arp(f) {
    const a = f.subarray(14);
    if (a.readUInt16BE(6) !== 1) return; // request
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
    const ihl = (p[0] & 0x0f) * 4;
    const len = Math.min(p.readUInt16BE(2), p.length);
    const proto = p[9];
    const src = p.subarray(12, 16);
    const dst = p.subarray(16, 20);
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
    if (body[0] !== 8 || !(dst.equals(NET.gateway) || dst.equals(NET.dns))) return;
    const r = Buffer.from(body);
    r[0] = 0;
    r.writeUInt16BE(0, 2);
    r.writeUInt16BE(fold(sum16(r)), 2);
    this.sendIp(dst, src, 1, r);
  }

  // ---- UDP: DHCP, DNS, and NAT
  udpIn(src, dst, u) {
    const sport = u.readUInt16BE(0);
    const dport = u.readUInt16BE(2);
    const data = u.subarray(8, u.readUInt16BE(4));
    if (dport === 67) return this.dhcp(data);
    if (dport === 53 && dst.equals(NET.dns)) return this.dnsQuery(sport, data);
    let s = this.udp.get(sport);
    if (!s) {
      s = dgram.createSocket('udp4');
      s.on('message', (msg, rinfo) => {
        const from = rinfo.address === '127.0.0.1' ? NET.gateway : ip(rinfo.address);
        this.sendUdp(from, rinfo.port, sport, msg);
      });
      s.on('error', () => {});
      this.udp.set(sport, s);
    }
    s.send(data, dport, dst.equals(NET.gateway) ? '127.0.0.1' : ipStr(dst));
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
    for (let i = 240; i < b.length && b[i] !== 255; i += 2 + b[i + 1]) if (b[i] === 53) type = b[i + 2];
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
    let i = 12;
    const labels = [];
    while (i < q.length && q[i]) {
      labels.push(q.subarray(i + 1, i + 1 + q[i]).toString());
      i += 1 + q[i];
    }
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
    dns.lookup(name, { family: 4 }, (err, address) => {
      this.log(`dns: ${name} -> ${err ? 'none' : address}`);
      answer(err ? null : address === '127.0.0.1' ? NET.gateway : ip(address));
    });
  }

  // ---- TCP: connections the device opens, ended on host sockets
  tcpIn(src, dst, t) {
    const sport = t.readUInt16BE(0);
    const dport = t.readUInt16BE(2);
    const seq = t.readUInt32BE(4);
    const ack = t.readUInt32BE(8);
    const off = (t[12] >> 4) * 4;
    const flags = t[13];
    const win = t.readUInt16BE(14);
    const data = t.subarray(off);
    const key = `${sport}:${ipStr(dst)}:${dport}`;
    let c = this.tcp.get(key);
    if (flags & 0x04) { // RST
      if (c) this.tcpClose(c, true);
      return;
    }
    if (flags & 0x02 && !(flags & 0x10)) { // SYN
      if (c) return; // a retransmitted SYN while the host connects
      let mss = 536;
      for (let i = 20; i < off; ) {
        if (t[i] === 0) break;
        if (t[i] === 1) { i++; continue; }
        if (t[i] === 2) mss = t.readUInt16BE(i + 2);
        i += t[i + 1] || 1;
      }
      c = { key, sport, dport, dst: Buffer.from(dst), rcvNxt: (seq + 1) >>> 0, iss: (Math.random() * 2 ** 32) >>> 0,
            sndNxt: 0, sndUna: 0, win, mss: Math.min(mss, MSS), pending: Buffer.alloc(0), hostEnded: false, finSent: false,
            deviceFin: false, sock: null, open: false };
      c.sndNxt = c.sndUna = (c.iss + 1) >>> 0;
      this.tcp.set(key, c);
      const host = dst.equals(NET.gateway) ? '127.0.0.1' : ipStr(dst);
      c.sock = net.connect({ host, port: dport }, () => {
        c.open = true;
        this.tcpSend(c, c.iss, 0x12, Buffer.alloc(0), true); // SYN+ACK
        this.log(`tcp: ${key} open`);
      });
      c.sock.on('data', (d) => {
        c.pending = Buffer.concat([c.pending, d]);
        this.tcpPump(c);
      });
      c.sock.on('end', () => {
        c.hostEnded = true;
        this.tcpPump(c);
      });
      c.sock.on('error', () => {
        if (!c.open) this.tcpSend(c, 0, 0x14, Buffer.alloc(0), false, (seq + 1) >>> 0); // RST+ACK: refused
        this.tcpClose(c, false);
      });
      return;
    }
    if (!c) {
      if (!(flags & 0x04)) this.tcpRst(src, dst, t, data.length, flags);
      return;
    }
    if (flags & 0x10) { // ACK
      if (((ack - c.sndUna) | 0) > 0 && ((c.sndNxt - ack) | 0) >= 0) {
        const acked = (ack - c.sndUna) | 0;
        c.sndUna = ack >>> 0;
        if (c.finSent && ack === c.sndNxt && c.deviceFin) this.tcpClose(c, false);
        void acked;
      }
      c.win = win;
    }
    if (data.length || flags & 0x01) {
      if (seq === c.rcvNxt) {
        if (data.length) {
          c.sock.write(Buffer.from(data));
          c.rcvNxt = (c.rcvNxt + data.length) >>> 0;
        }
        if (flags & 0x01) { // FIN
          c.rcvNxt = (c.rcvNxt + 1) >>> 0;
          c.deviceFin = true;
          c.sock.end();
        }
      }
      this.tcpSend(c, c.sndNxt, 0x10, Buffer.alloc(0)); // ACK (again, for one out of order)
      if (c.deviceFin && c.finSent && c.sndUna === c.sndNxt) this.tcpClose(c, false);
    }
    this.tcpPump(c);
  }

  // host data to the device, within its window; then FIN once the host has ended
  tcpPump(c) {
    if (!c.open) return;
    while (c.pending.length) {
      const inFlight = (c.sndNxt - c.sndUna) >>> 0;
      const room = c.win - inFlight;
      if (room <= 0) return;
      const n = Math.min(room, c.mss, c.pending.length);
      const chunk = c.pending.subarray(0, n);
      c.pending = c.pending.subarray(n);
      this.tcpSend(c, c.sndNxt, 0x18, chunk); // PSH+ACK
      c.sndNxt = (c.sndNxt + n) >>> 0;
    }
    if (c.hostEnded && !c.finSent) {
      this.tcpSend(c, c.sndNxt, 0x11, Buffer.alloc(0)); // FIN+ACK
      c.sndNxt = (c.sndNxt + 1) >>> 0;
      c.finSent = true;
    }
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

  tcpRst(src, dst, t, len, flags) {
    const c = { dport: t.readUInt16BE(2), sport: t.readUInt16BE(0), dst: Buffer.from(dst), rcvNxt: 0 };
    const seq = flags & 0x10 ? t.readUInt32BE(8) : 0;
    const ackNo = (t.readUInt32BE(4) + len + (flags & 0x03 ? 1 : 0)) >>> 0;
    this.tcpSend(c, seq, 0x14, Buffer.alloc(0), false, ackNo);
  }

  tcpClose(c, destroy) {
    if (destroy || !c.sock.destroyed) c.sock.destroy();
    this.tcp.delete(c.key);
    this.log(`tcp: ${c.key} closed`);
  }

  close() {
    for (const c of this.tcp.values()) c.sock.destroy();
    for (const s of this.udp.values()) s.close();
  }
}

module.exports = { VNet, NET, GW_MAC };
