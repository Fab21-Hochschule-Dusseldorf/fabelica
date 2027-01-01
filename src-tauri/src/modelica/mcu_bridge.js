// fabelica's MCU block engine (mcu_block.rs): an RP2350 in rp2350js, stepped on a line protocol.
//   node mcu_bridge.js <rp2350js.cjs | rp2350js's dist/cjs/index.js> <firmware .uf2/.hex> <in pins> <out pins> <script.py|-> <network: nat|-> [module.py...]
// pins: GPIO numbers, comma-separated, "-" for none. It answers "ready", then each line
//   step <t_ns> <v_in...> <device values...>
// runs the chip to t_ns after power-on (short of it where the program sets an in pin's pull: the
// next step goes on from there), the inputs held over the step (an ADC pin's, GP26-GP29,
// its voltage converted; any other's a logic level, above VDD/2 high), and answers:
// - each out pin's mean voltage over the step;
// - for each in pin its pad as the program has set it, four numbers (fabelica#28, the part at the
//   pin takes them): its pull resistor (0 none, 1 up, 2 down; 4 more where an A2 chip's erratum E9
//   holds the pin), the share of the step the chip drove it high, the share it drove it low (an
//   output, an open drain's low), and its drive strength (0 to 3: 2, 4, 8, 12 mA);
// - for each out pin the width of its last pulse in s, where it ended within the last 30 ms, else 0
//   (fabelica#27, a servo takes it), and how many times it rose since power-on (a stepper's driver
//   counts them).
// A pin nothing in the model is at reads its own pull, as on the board: floating, the mains, 50 Hz.
// UART0 and the USB port go to stderr (fabelica: the run's log).
// With a script (MicroPython firmware): a USB host on the chip's port waits for the REPL's
// prompt, writes the modules to the chip's file system (as `mpremote cp` would) and runs the
// script over the raw REPL, as `mpremote run` does; what it prints goes to stderr. With the network "nat", a Pico 2 W's WiFi chip (rp2350js's CYW43 model) is on the
// user-mode network of mcu_net.js: 10.0.2.15 by DHCP, the gateway 10.0.2.2 this computer.
// The chip's USB serial is served on localhost by RFC 2217 (FABELICA_MCU_PORT, else 2217 or the next
// free port): `pyserial-miniterm --raw rfc2217://localhost:2217` (mpremote's repl needs an fd on POSIX); while a terminal is on it, what the
// chip sends there goes to it, not to stderr. A firmware of two USB serial ports (a debugger's
// build: GHI's, its debug channel the second) has the second served at the next port; a C firmware
// (FABELICA_MCU_GDB) a GDB server there instead, for its source-level debugging. Without a script, a board: its flash is kept in
// FABELICA_MCU_FLASH, the sectors a run changed, and the next run with the same firmware starts with
// them (its file system, a main.py copied on with mpremote).
// (an error ends it with one line, its message and where: fabelica's log shows its last words)
// (what the chip said before it, written out first and at once: process.exit drops what waits)
let said = [];
// (its last 4 KB and the error: written whole, stderr being a pipe that may take a part at a time)
process.on('uncaughtException', (e) => {
  const where = String((e && e.stack) || '').split('\n').find((l) => /^\s+at /.test(l));
  const out = Buffer.concat([Buffer.from(said.slice(-4096)), Buffer.from(`\n${(e && e.message) || e}${where ? ` (${where.trim()})` : ''}\n`)]);
  for (let at = 0, tries = 0; at < out.length && tries < 1000; ) {
    try {
      at += require('fs').writeSync(2, out, at);
    } catch (err) {
      if (err.code !== 'EAGAIN') break;
      tries++;
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 2); // (2 ms for the reader)
    }
  }
  process.exit(1);
});
if (Number(process.versions.node.split('.')[0]) < 18) {
  console.error(`the RP2350 emulator needs Node.js 18 or later, this is ${process.versions.node} (nodejs.org)`);
  process.exit(1);
}
const args = process.argv.slice(2);
const [lib, fw, insArg, outsArg] = args;
const script = args[4] && args[4] !== '-' ? args[4] : null;
// (the board: WIZnet's W5500-EVB-Pico2 has a W5500 at GP16-GP21, its Ethernet)
const W5500 = process.env.FABELICA_MCU_BOARD === 'W5500-EVB-Pico2';
const { RP2350 } = require(lib);
const VDD = 3.3;
const pins = (a) => (a === '-' ? [] : a.split(',').map(Number));
const ins = pins(insArg);
const outs = pins(outsArg);
const mcu = new RP2350({ coreArch: 'arm', loadFirmware: fw });
mcu.logger.currentLogLevel = 3;
// Its flash as the run before left it (fabelica#14): the 4 KB sectors that differed from the
// firmware's image then, kept with the firmware's hash; another firmware's, not taken (its file
// system's place may be another).
const FLASH = process.env.FABELICA_MCU_FLASH || null;
const SECTOR = 4096;
const image = FLASH ? Buffer.from(mcu.flash) : null; // (the flash as the firmware left it)
const fwHash = FLASH ? require('crypto').createHash('sha256').update(require('fs').readFileSync(fw)).digest('hex') : '';
const MAGIC = 'fabelica flash 1\n';
let foreign = false; // (a file there that is no flash of fabelica's: not taken, and left as it is)
let saved = null; // (what was written last: written again only when the flash differs)
let saveFailed = false;
const loadFlash = () => {
  // (what a chip killed while it wrote its flash left there, `<Class>.flash.<pid>.fabelica-tmp`, its
  // process gone: no file of the user's, a backup `Board.flash.2`; one that will not go, left)
  const fs = require('fs'), path = require('path'), base = path.basename(FLASH);
  for (const f of (() => { try { return fs.readdirSync(path.dirname(FLASH)); } catch { return []; } })()) {
    const m = f.startsWith(base + '.') && /^(\d+)\.fabelica-tmp$/.exec(f.slice(base.length + 1));
    if (!m) continue;
    try {
      process.kill(Number(m[1]), 0);
    } catch (e) {
      try {
        if (e.code === 'ESRCH') fs.rmSync(path.join(path.dirname(FLASH), f), { force: true });
      } catch {}
    }
  }
  // (this firmware's flash, kept aside while another one ran: taken back; a file that cannot be
  // read now, a sync or a virus scanner holding it, left as it is, never written over)
  const mine = `${FLASH}.fw-${fwHash.slice(0, 8)}`;
  const read = () => {
    try {
      return fs.readFileSync(FLASH);
    } catch (e) {
      if (e.code !== 'ENOENT') return (foreign = true), e;
      if (!fs.existsSync(mine)) return null;
      fs.renameSync(mine, FLASH);
      return fs.readFileSync(FLASH);
    }
  };
  let b;
  try {
    b = read();
  } catch (e) {
    b = ((foreign = true), e);
  }
  if (b instanceof Error) return `${base} not read (${b.code || b.message}): the chip starts with its file system empty, and the file is left as it is\n`;
  if (!b) return '';
  const head = b.subarray(0, MAGIC.length + 65).toString('latin1');
  if (!head.startsWith(MAGIC)) return (foreign = true), `${FLASH}: no flash of fabelica's, not taken (and left as it is)\n`;
  // (another firmware's flash kept aside, not lost: that firmware's again when it runs; one other
  // kept, beside this one's: a firmware rebuilt twenty times leaves no twenty)
  const other = head.slice(MAGIC.length, MAGIC.length + 64);
  // (a firmware's hash, 64 hex digits, or no flash of fabelica's: a name is made of it)
  if (!/^[0-9a-f]{64}$/.test(other)) return (foreign = true), `${FLASH}: no flash of fabelica's, not taken (and left as it is)\n`;
  let said = '';
  if (other !== fwHash) {
    const aside = `${FLASH}.fw-${other.slice(0, 8)}`;
    try {
      for (const f of fs.readdirSync(path.dirname(FLASH))) if (f.startsWith(base + '.fw-') && f !== path.basename(mine)) fs.rmSync(path.join(path.dirname(FLASH), f), { force: true });
      fs.renameSync(FLASH, aside);
    } catch {
      return (foreign = true), `${base} is of another firmware: the chip starts with its file system empty, and the file is left as it is\n`;
    }
    said = `${base} is of another firmware: kept as ${path.basename(aside)}`;
    try {
      b = read();
    } catch (e) {
      b = e; // (this firmware's not taken back: kept aside as it is, the chip empty)
    }
    if (b instanceof Error || !b) return `${said}; the chip starts with its file system empty\n`;
    // (the one taken back, this firmware's by its header too: else left as it is, the chip empty)
    if (b.subarray(0, MAGIC.length + 64).toString('latin1') !== MAGIC + fwHash) return (foreign = true), `${said}; ${base}, taken back, is no flash of this firmware's: the chip starts with its file system empty\n`;
    said += `; this firmware's, kept before, taken back\n`;
  }
  for (let at = MAGIC.length + 65; at + 4 + SECTOR <= b.length; at += 4 + SECTOR) {
    const k = b.readUInt32LE(at);
    if ((k + 1) * SECTOR <= mcu.flash.length) mcu.flash.set(b.subarray(at + 4, at + 4 + SECTOR), k * SECTOR);
  }
  mcu.invalidateDecodeCache();
  return said;
};
let retryAt = 0; // (after a save that failed: the next not before then, but for the last)
const saveFlash = (last) => {
  if (!FLASH || foreign || (!last && Date.now() < retryAt)) return;
  const parts = [Buffer.from(MAGIC + fwHash + '\n', 'latin1')];
  for (let k = 0; k * SECTOR < mcu.flash.length; k++) {
    const a = mcu.flash.subarray(k * SECTOR, (k + 1) * SECTOR);
    if (Buffer.compare(a, image.subarray(k * SECTOR, (k + 1) * SECTOR)) === 0) continue;
    const at = Buffer.alloc(4);
    at.writeUInt32LE(k);
    parts.push(at, Buffer.from(a));
  }
  const all = Buffer.concat(parts);
  if (saved && all.equals(saved)) return;
  // (written aside and renamed: a run ended while it writes leaves the one before)
  const tmp = `${FLASH}.${process.pid}.fabelica-tmp`;
  try {
    if (parts.length > 1) require('fs').writeFileSync(tmp, all), require('fs').renameSync(tmp, FLASH);
    else require('fs').rmSync(FLASH, { force: true });
    saved = all;
  } catch (e) {
    // (said once; its temporary file gone; tried again in half a minute, unsaid, and at the end: a
    // sync or a scanner holding the file has no file of MBs written each second beside it)
    if (!saveFailed) process.stderr.write(`its flash not kept: ${e.message}\n`);
    saveFailed = true;
    retryAt = Date.now() + 30000;
    try {
      require('fs').rmSync(tmp, { force: true });
    } catch {}
  }
};
// (kept as it changes, once a second, between steps: a chip ended without its input closed, the
// app quit or a watchdog's kill, loses a second of it at most)
if (FLASH) setInterval(() => saveFlash(false), 1000).unref();
// what the chip says, as its bytes (UTF-8 as a program prints it): collected in `said`, written
// once a step; at most 64 KB a step, the rest counted (a chip printing without end in a long
// step holds no memory without end)
const SAID_MAX = 64 * 1024;
let unsaid = 0;
const say = (b) => (said.length < SAID_MAX ? said.push(b) : unsaid++);
// (the bridge's own lines about the chip, a pin that floats: written where the chip's text is at a
// line's end, not into a line its program prints, which its USB sends some time after)
let notes = '';
let atLineEnd = true;
const note = (line) => (notes += line + '\n');
const flush = (then) => {
  if (unsaid) said.push(...Buffer.from(`\n(${unsaid} bytes more the chip said in this step are not shown)\n`));
  unsaid = 0;
  if (notes && (then || (said.length ? said[said.length - 1] === 10 : atLineEnd))) said.push(...Buffer.from(notes)), (notes = '');
  const b = Buffer.from(said);
  said = [];
  if (b.length) (atLineEnd = b[b.length - 1] === 10), process.stderr.write(b, then);
  else if (then) then();
};
mcu.uart[0].onByte = say;
if (FLASH) said.push(...Buffer.from(loadFlash())); // (UTF-8, as the log is read: its file's path may have an Ü)
// (its TCP timeouts on the chip's clock: ticked after each step)
let vnet = null;
if (args[5] === 'nat') {
  const { VNet } = require('./mcu_net.js');
  mcu.cyw43.fakeDhcp = false;
  // (the Pico 2 W's WiFi chip on it, or the W5500-EVB-Pico2's W5500, its cable plugged in)
  // (the W5500's frames 50 µs later on the chip's clock, as over a cable and a switch: an answer the
  // network gives at once came, else, between the chip's SEND and its driver's look for SEND_OK, and
  // MicroPython's interrupt handler, clearing the socket's interrupts, took that SEND_OK away)
  vnet = new VNet((frame) => (W5500 ? later(50_000, () => w5500In(w5500, frame)) : mcu.cyw43.receiveFrame(frame)), { now: () => mcu.clock.nanos / 1e6 });
  if (!W5500) mcu.cyw43.network = vnet;
  else ((open) => (vnet.tcpOpen = (sock, to) => w5500Accept(w5500, sock, to, open)))(vnet.tcpOpen.bind(vnet));
  // (ports of this computer's forwarded to the chip's, FABELICA_MCU_FORWARD "address:port:chip's
  // port,…", fabelica#17: a browser or a PLC reaches a server the chip runs)
  for (const f of (process.env.FABELICA_MCU_FORWARD || '').split(',').filter(Boolean)) {
    const [host, port, to] = [f.slice(0, f.lastIndexOf(':', f.lastIndexOf(':') - 1)), ...f.split(':').slice(-2).map(Number)];
    const shown = host === '127.0.0.1' ? 'localhost' : host;
    vnet.forward(port, to, host, (e) => said.push(...Buffer.from(`port ${port} not forwarded to the chip's ${to}: ${e.code || e.message}\n`)),
      () => said.push(...Buffer.from(`port ${port} on ${shown} forwarded to the chip's port ${to} (10.0.2.15:${to})\n`)));
  }
}
// Both cores asleep (WFI/WFE), no PIO running: nothing happens before the clock's next alarm
// (or an input, which comes at a step's start), so the chip jumps there, at most to the step's
// end, instead of ticking each idle cycle: the same edges, bit for bit, and firmware that waits
// for its timer (C or MicroPython) runs many times faster than real time.
const idleSkip = (until) => {
  const c0 = mcu.armCore0;
  const c1 = mcu.armCore1;
  if (!c0.waiting || !c1.waiting || mcu.pioActiveSmCount) return false;
  if (mcu.clock.nextAlarm) until = Math.min(until, mcu.clock.nanos + mcu.clock.nanosToNextAlarm);
  const cycles = Math.max(1, Math.ceil(((until - mcu.clock.nanos) * mcu.clkSys) / 1e9));
  c0.cycles += cycles;
  c1.executeInstructionsUpTo(c0.cycles);
  mcu.stepThings(cycles);
  return true;
};
// The chip's USB port with a host on it, as a computer's USB port would be: each CDC interface of
// its configuration a serial port, in order, DTR and RTS set on each (a firmware that writes only
// to a port "connected" so, a debugger's channel, does so). MicroPython has one; a debugger's build
// two (the REPL and the debug channel). Enumerated anew each time the chip's USB comes on again: a
// reset, a watchdog's reboot. (rp2350js's USBCDC took one, the last of the configuration's, set
// DTR on interface 0 alone and did not enumerate again.)
class UsbHost {
  constructor(usb) {
    this.usb = usb;
    this.ports = []; // (a CDC each: its endpoints, its bytes for the chip, what it sends)
    this.onConnected = null; // (all ports open)
    usb.onUSBEnabled = () => {
      this.step = 'address';
      this.size = 0;
      this.config = [];
      this.lines = 0;
      for (const p of this.ports) (p.in = -1), (p.out = -1), (p.waiting = 0);
      usb.resetDevice();
    };
    usb.onResetReceived = () => usb.sendSetupPacket(Uint8Array.from([0x00, 5, 1, 0, 0, 0, 0, 0])); // SET_ADDRESS 1
    usb.onEndpointWrite = (ep, buffer, length) => {
      if (ep === 0 && length === 0) return this.done();
      if (ep === 0) return this.descriptor(buffer, length);
      const p = this.ports.find((q) => q.in === ep);
      if (p && p.onData) p.onData(buffer, length);
    };
    usb.onEndpointRead = (ep, size) => {
      const p = this.ports.find((q) => q.out === ep);
      if (!p) return;
      if (p.fifo.length) this.deliver(p, size);
      else p.waiting = size;
    };
  }
  // the port `k` (0 the first CDC): its API as rp2350js's USBCDC had it (txFIFO.full, sendSerialByte,
  // onSerialData), made before the chip enumerates
  port(k) {
    while (this.ports.length <= k) {
      const p = { in: -1, out: -1, waiting: 0, fifo: [], onData: null, comm: 0 };
      p.txFIFO = { get full() { return p.fifo.length >= 512; } };
      p.sendSerialByte = (b) => {
        p.fifo.push(b);
        if (p.waiting > 0 && p.out >= 0) {
          const size = p.waiting;
          p.waiting = 0;
          this.deliver(p, size);
        }
      };
      Object.defineProperty(p, 'onSerialData', { set: (f) => (p.onData = f), get: () => p.onData });
      this.ports.push(p);
    }
    return this.ports[k];
  }
  // how many CDC ports the firmware has (known once it enumerated)
  get count() {
    return this.found || 0;
  }
  deliver(p, size) {
    const n = Math.min(size, p.fifo.length);
    this.usb.endpointReadDone(p.out, Uint8Array.from(p.fifo.splice(0, n)), n);
  }
  // a request without data done (its status stage): the next one
  done() {
    if (this.step === 'address') {
      this.step = 'config9';
      this.usb.sendSetupPacket(Uint8Array.from([0x80, 6, 0, 2, 0, 0, 9, 0])); // GET_DESCRIPTOR configuration, 9 bytes
    } else if (this.step === 'configure' || this.step === 'lines') {
      // (SET_CONTROL_LINE_STATE, DTR | RTS, to each CDC's communication interface; connected as the
      // last is sent, as rp2350js's host had it: a program's start not moved)
      const p = this.ports[this.lines++];
      this.usb.sendSetupPacket(Uint8Array.from([0x21, 0x22, 3, 0, p.comm, 0, 0, 0]));
      this.step = this.lines < this.found ? 'lines' : 'on';
      if (this.step === 'on' && this.onConnected) this.onConnected();
    }
  }
  descriptor(buffer, length) {
    if (this.step === 'config9' && length === 9 && buffer[1] === 2) {
      this.size = buffer[2] | (buffer[3] << 8);
      this.step = 'config';
      this.config = [];
      this.usb.sendSetupPacket(Uint8Array.from([0x80, 6, 0, 2, 0, 0, this.size & 255, this.size >> 8]));
    } else if (this.step === 'config') {
      for (let i = 0; i < length && this.config.length < this.size; i++) this.config.push(buffer[i]);
      if (this.config.length < this.size) return;
      this.found = this.cdcs();
      this.step = 'configure';
      this.usb.sendSetupPacket(Uint8Array.from([0x00, 9, 1, 0, 0, 0, 0, 0])); // SET_CONFIGURATION 1
    }
  }
  // the configuration's CDC data interfaces in order: each one's bulk endpoints, and its
  // communication interface (the one before it) for its control lines
  cdcs() {
    const d = this.config;
    let k = -1, comm = 0, data = false;
    for (let i = 0; i + 1 < d.length && d[i] >= 2; i += d[i]) {
      if (d[i + 1] === 4 && d[i] === 9) {
        if (d[i + 5] === 2) comm = d[i + 2];
        data = d[i + 5] === 10 && d[i + 4] === 2;
        if (data) Object.assign(this.port(++k), { comm, in: -1, out: -1 });
      } else if (data && d[i + 1] === 5 && d[i] === 7 && (d[i + 3] & 3) === 2) {
        if (d[i + 2] & 0x80) this.ports[k].in = d[i + 2] & 15;
        else this.ports[k].out = d[i + 2] & 15;
      }
    }
    return k + 1;
  }
}
// The chip's USB serial (its first CDC): what the chip sends there is said too (MicroPython's REPL;
// a pico-sdk firmware's stdio over USB does not enumerate in rp2350js yet). Bytes for it are fed as
// its FIFO has room (a host waits so).
const host = new UsbHost(mcu.usbCtrl);
const cdc = host.port(0);
let pending = [];
let head = 0;
const pump = () => {
  while (head < pending.length && !cdc.txFIFO.full) cdc.sendSerialByte(pending[head++]);
  if (head === pending.length) (pending = []), (head = 0);
};
const send = (bytes) => {
  for (const b of bytes) pending.push(b);
  pump();
};
let ran = !script; // (the program sent to the REPL: a firmware without one never says so)
// what the raw REPL runs before the program: each module written to the file system at its path from
// the program's folder (a package's folder made first, fabelica#18), in pieces of 1 KB (a raw REPL
// command is held whole in the chip's heap)
const uploads = [], made = new Set();
for (const m of args.slice(6)) {
  const path = require('path'), rel = script ? path.relative(path.dirname(script), m).split(path.sep).join('/') : path.basename(m);
  const parts = rel.split('/');
  for (let k = 1; k < parts.length; k++) {
    const dir = parts.slice(0, k).join('/');
    if (!made.has(dir)) made.add(dir), uploads.push({ name: JSON.stringify(dir), code: Buffer.from(`import os\ntry:\n os.mkdir(${JSON.stringify(dir)})\nexcept OSError:\n pass\n`) });
  }
  const name = JSON.stringify(rel);
  const data = require('fs').readFileSync(m);
  for (let o = 0; o === 0 || o < data.length; o += 1024) {
    const piece = data.subarray(o, o + 1024).toString('hex');
    uploads.push({ name, code: Buffer.from(`f=open(${name},'${o ? 'ab' : 'wb'}')\nf.write(bytes.fromhex('${piece}'))\nf.close()\n`) });
  }
}
// With a program: boot, until MicroPython's prompt ">>> "; raw, until the raw REPL's ">";
// upload, each module's piece run until its frame ends (\x04, its error, \x04, ">"); run: the
// program's output said, without the raw REPL's frame: "OK" before it, \x04 after it and after
// an exception's text, then the prompt ">".
let state = script ? 'boot' : 'run';
let ended = !script; // (its program's raw REPL run over: its prompt after it came)
let over = !script; // (that seen once: what comes after is the terminal's own, mpremote's raw REPL too)
let client = null; // (a terminal on the USB serial, RFC 2217: what the chip sends goes there)
let tty = null; // (the terminal device's side of it, FABELICA_MCU_TTY: what the chip sends goes there too)
const on = () => client && !client.destroyed; // (one on: not one whose close was missed)
let early = []; // (a terminal's bytes before its program runs: sent once it does)
const IAC = 255;
const escaped = (bytes) => Buffer.from(Array.from(bytes).flatMap((b) => (b === IAC ? [IAC, IAC] : [b])));
let seen = '';
let ok = script ? 2 : 0; // (the bytes of "OK" still to drop)
let eot = false; // (a \x04 just came: a ">" after it is the prompt)
// (once it is enumerated: a program's chip woken for its REPL; a second CDC, a debugger's channel, served)
host.onConnected = () => {
  if (script) send([13, 10]);
  if (host.count > 1) serveDebug();
};
cdc.onSerialData = (value, length) => {
  const bytes = value.subarray(0, length);
  if (state === 'run') {
    // (the program's run watched for its end with a terminal on too, a Ctrl-C of its: that its next
    // input leaves the raw REPL first; what goes to the terminal, as the chip sent it)
    for (const b of bytes) {
      if (ok && b === 'OK'.charCodeAt(2 - ok)) ok--;
      else if (script && !over && b === 4) eot = true;
      else if (script && !over && eot && b === 0x3e) (eot = false), (ended = over = true);
      else (ok = 0), (eot = false), on() || say(b);
    }
    // (a terminal that does not read gets no more past 1 MB unread, the chip's memory not this one's)
    if (on() && client.writableLength < 1 << 20) client.write(escaped(bytes));
    if (tty && tty.writableLength < 1 << 20) tty.write(Buffer.from(bytes));
    return;
  }
  seen += Buffer.from(bytes).toString('latin1');
  if (state === 'boot' && seen.includes('>>> ')) {
    seen = '';
    state = 'raw';
    send([1]); // Ctrl-A: raw REPL
  } else if (state === 'raw' && seen.includes('CTRL-B to exit\r\n>')) {
    seen = '';
    next();
  } else if (state === 'upload') {
    const done = /\x04([\s\S]*)\x04>/.exec(seen);
    if (!done) return;
    seen = '';
    if (done[1].trim()) said.push(...Buffer.from(`${current} not written to the chip: ${done[1].trim()}\n`, 'latin1'));
    next();
  }
};
let current = '';
// the next module's piece, or the program, sent to the raw REPL and run (Ctrl-D)
const next = () => {
  const up = uploads.shift();
  if (up) {
    state = 'upload';
    current = up.name;
    send(up.code);
  } else {
    state = 'run';
    ran = true;
    send(require('fs').readFileSync(script));
  }
  send([4]);
  if (state === 'run' && early.length) send(early.splice(0)); // (a Ctrl-C typed meanwhile: to the program)
};
// each in pin's level as last told to the chip (none yet: told at the first step)
const level_in = ins.map(() => undefined);
// A pin's pull resistor as its pads register has it (fabelica#28): 0 none, 1 up, 2 down; both, the
// bus keeper, holding the level the pin has: up while it is high.
const pullOf = (g, high) => (g.pullupEnabled && g.pulldownEnabled ? (high ? 1 : 2) : g.pullupEnabled ? 1 : g.pulldownEnabled ? 2 : 0);
// A logic analyzer's record of the pins (FABELICA_MCU_VCD, fabelica#25): each pin's level as its pad
// has it, the chip's own while it drives the pin, else the outside's, and when it changed, to 10 ns of
// the chip's clock (its cycle is 6.7 ns; a logic analyzer's program takes each 10 ns as a sample); written as a VCD file (PulseView, GTKWave) once the run ends: the
// block's pins, and each other pin that changed. At most a million changes, then said.
const VCD = process.env.FABELICA_MCU_VCD || null;
const vcd = VCD && { first: [], last: [], edges: [], full: false };
if (VCD) note(`its pins are recorded into ${require('path').basename(VCD)} as the run ends, as a logic analyzer does (PulseView, GTKWave)`);
if (vcd) {
  const lvl = (g) => ((g.outputEnable ? g.outputValue : g.rawInputValue) ? 1 : 0);
  for (let p = 0; p < 30; p++) {
    const g = mcu.gpio[p];
    vcd.first[p] = vcd.last[p] = lvl(g);
    const seen = () => {
      const v = lvl(g);
      if (v === vcd.last[p]) return;
      vcd.last[p] = v;
      if (vcd.edges.length < 3e6) vcd.edges.push(Math.round(mcu.clock.nanos / 10), p, v);
      else vcd.full = true;
    };
    g.addListener(seen);
    const set = g.setInputValue.bind(g);
    g.setInputValue = (x) => (set(x), seen());
  }
}
const writeVcd = () => {
  if (!vcd) return;
  const changed = new Set(ins.concat(outs));
  for (let k = 1; k < vcd.edges.length; k += 3) changed.add(vcd.edges[k]);
  const used = [...Array(30).keys()].filter((p) => changed.has(p));
  const id = (p) => `g${p}`; // (no single character a value could be read as)
  const out = ['$timescale 10 ns $end', '$scope module pico $end', ...used.map((p) => `$var wire 1 ${id(p)} GP${p} $end`), '$upscope $end', '$enddefinitions $end', '#0', '$dumpvars', ...used.map((p) => `${vcd.first[p]}${id(p)}`), '$end'];
  let at = -1;
  for (let k = 0; k < vcd.edges.length; k += 3) {
    const [t, p, v] = [vcd.edges[k], vcd.edges[k + 1], vcd.edges[k + 2]];
    if (!changed.has(p)) continue;
    if (t !== at) out.push(`#${(at = t)}`);
    out.push(`${v}${id(p)}`);
  }
  try {
    require('fs').writeFileSync(VCD, out.join('\n') + '\n');
  } catch (e) {
    said.push(...Buffer.from(`its pins not recorded into ${VCD}: ${e.message}\n`));
  }
  if (vcd.full) said.push(...Buffer.from(`its pins recorded into ${VCD} up to a million changes, the rest left out\n`));
};
// The A2 stepping's erratum E9 (FABELICA_MCU_STEPPING): a pin with its input buffer on leaks up to
// 120 uA towards 2.2 V once it was above about 1 V, which holds it there against its pull-down (and
// against any outside one above 8.2 kOhm). An in pin held so, from the voltage the model gives it at
// a step's start until that is below 0.8 V, is told to its part with its pull (4 more), which leaks
// then; a pin nothing is at stays high once it was, but where its pull-up holds it.
const E9 = process.env.FABELICA_MCU_STEPPING === 'A2';
const held_in = ins.map(() => false);
// each in pin driven by the chip (GPIOPinState: 0 low, 1 high, else not driven), since when, and its
// time driven high and low in the step so far (ns): a pin the program makes an output, or an open
// drain, drives its circuit through its part
const drive_in = ins.map((p) => mcu.gpio[p].value);
const since_in = ins.map(() => 0);
const high_in = ins.map(() => 0);
const low_in = ins.map(() => 0);
const driven = (k, now) => {
  if (drive_in[k] === 1) high_in[k] += now - since_in[k];
  else if (drive_in[k] === 0) low_in[k] += now - since_in[k];
  since_in[k] = now;
};
ins.forEach((p, k) => mcu.gpio[p].addListener((st) => (driven(k, mcu.clock.nanos), (drive_in[k] = st))));
// A pull the program sets on an in pin it does not drive ends the step there: the part at the pin
// takes it from the model's step on, and the chip reads the pin's new level when it goes on, as a
// pin's would be within a microsecond (a read right after `Pin(14, Pin.IN, Pin.PULL_UP)`). The
// chip goes on from where it stopped, behind the model by at most 50 ms or two steps: a program
// that sets its pins one after the other has each read at once.
// ponytail: past that lag a pull's read is the level of before, till the chip has caught up (a
// program changing pulls in a loop); and a pull set while the program drives the pin counts with
// the drive's release at the next step, as any change of the output stage (one ending the step
// too would end it at each bit of an open drain)
let repull = false, told = 0;
// (how far the chip's clock is behind the model's: the time GDB held it, fabelica#15)
let behind = 0;
ins.forEach((p, k) => {
  const g = mcu.gpio[p];
  let pad = g.padValue;
  const set = (v) => {
    const was = pullOf(g, level_in[k]);
    pad = v;
    if (!g.outputEnable && pullOf(g, level_in[k]) !== was) repull = true;
  };
  Object.defineProperty(g, 'padValue', { get: () => pad, set, configurable: true });
});
// The pins nothing in the model is at: an input of the program's there reads its pull, as on the
// board, at once when the program sets it; with none it floats and picks up the mains, 50 Hz,
// said once. The board's own pins (GP23-GP25, GP29: the power supply's, VBUS, the LED, VSYS; the
// Pico 2 W's WiFi chip) as the emulator has them; a W5500-EVB-Pico2's GP16-GP21 its W5500's.
const SIO = 5;
const loose = [...Array(30).keys()].filter((p) => !ins.includes(p) && !outs.includes(p) && ![23, 24, 25, 29].includes(p) && !(W5500 && p >= 16 && p <= 21));
const level_loose = new Map();
const floating = new Set();
const loosen = (p) => {
  const g = mcu.gpio[p];
  if (g.functionSelect !== SIO || g.outputEnable || !g.inputEnable) return;
  const pull = pullOf(g, level_loose.get(p));
  if (pull === 0 && !floating.has(p)) {
    floating.add(p);
    note(`GP${p} floats: an input with no pull resistor (Pin.PULL_UP, Pin.PULL_DOWN) and nothing at it in the model; it picks up the mains and reads 50 Hz`);
  }
  const on = pull === 1 || (pull === 0 && Math.sin(2 * Math.PI * 50 * mcu.clock.nanos * 1e-9) > 0) || (E9 && level_loose.get(p) === true);
  if (on !== level_loose.get(p)) level_loose.set(p, on), g.setInputValue(on);
};
for (const p of loose) {
  // (its pads register written: its pull at once, as the pin's would be within a microsecond)
  const g = mcu.gpio[p];
  let pad = g.padValue;
  Object.defineProperty(g, 'padValue', { get: () => pad, set: (v) => ((pad = v), loosen(p)), configurable: true });
}
// each out pin: its level, since when, and its time high in the step so far (ns); and its pulses
// (fabelica#27): when it last rose, when its last pulse ended and how long it was, to the
// nanosecond whatever the model's step (a servo takes each pulse's width)
const level = outs.map((p) => (mcu.gpio[p].value === 1 ? 1 : 0));
const since = outs.map(() => 0);
const high = outs.map(() => 0);
const rose = outs.map(() => null);
const pulse = outs.map(() => ({ width: 0, ended: -Infinity }));
const rises = outs.map(() => 0);
outs.forEach((p, k) =>
  mcu.gpio[p].addListener((s) => {
    const now = mcu.clock.nanos;
    if (level[k]) high[k] += now - since[k];
    const was = level[k];
    level[k] = s === 1 ? 1 : 0;
    if (!was && level[k]) (rose[k] = now), rises[k]++;
    if (was && !level[k] && rose[k] !== null) pulse[k] = { width: now - rose[k], ended: now };
    since[k] = now;
  })
);
// Bus devices (fabelica#16): the model's parts at the chip's I2C or SPI pins, each a device here
// that answers the chip's transfers as the real one would, from its values the model gives each
// step after the in pins' voltages. FABELICA_MCU_DEVICES: [{kind, bus, pins}], in the step's order:
// bus the I2C or SPI block's number, pins an I2C device's SDA and SCL, an SPI device's chip select
// (low: it is selected).
// BMP280 (I2C): pressure and temperature, its values [address, T in degC, p in Pa]; its
// calibration the datasheet's example, its raw readings found for the model's values by the
// datasheet's compensation (in floating point: an integer driver's within 0.01 K and 1 Pa).
const BMP_CAL = [27504, 26435, -1000, 36477, -10685, 3024, 2855, 140, -7, 15500, -14600, 6000]; // dig_T1..T3, P1..P9
const bmpCal = Buffer.alloc(24);
BMP_CAL.forEach((v, k) => (k === 0 || k === 3 ? bmpCal.writeUInt16LE(v, 2 * k) : bmpCal.writeInt16LE(v, 2 * k)));
const bmpFine = (adc) => {
  const [T1, T2, T3] = BMP_CAL, a = adc / 16384 - T1 / 1024, b = adc / 131072 - T1 / 8192;
  return a * T2 + b * b * T3;
};
const bmpP = (adc, fine) => {
  const [, , , P1, P2, P3, P4, P5, P6, P7, P8, P9] = BMP_CAL;
  let v1 = fine / 2 - 64000, v2 = (v1 * v1 * P6) / 32768;
  v2 = (v2 + v1 * P5 * 2) / 4 + P4 * 65536;
  v1 = (1 + (P3 * v1 * v1 / 524288 + P2 * v1) / 524288 / 32768) * P1;
  const p = ((1048576 - adc - v2 / 4096) * 6250) / v1;
  return p + (P9 * p * p / 2147483648 + p * P8 / 32768 + P7) / 16;
};
// (the 20-bit reading whose value is nearest above x: f rising, or falling with `down`)
const raw = (f, x, down) => {
  let lo = 0, hi = 0xfffff;
  while (lo < hi) {
    const m = (lo + hi) >> 1;
    if (down ? f(m) > x : f(m) < x) lo = m + 1;
    else hi = m;
  }
  return lo;
};
const bmpMeasure = (d) => {
  const T = Math.max(-40, Math.min(85, d.v[1] || 0)), p = Math.max(30000, Math.min(110000, d.v[2] || 0));
  d.s.adcT = raw((a) => bmpFine(a) / 5120, T, false);
  const fine = bmpFine(d.s.adcT);
  d.s.adcP = raw((a) => bmpP(a, fine), p, true);
};
const raw3 = (a, k) => [a >> 12, (a >> 4) & 0xff, (a & 0xf) << 4][k];
// MAX31865 (SPI): an RTD's converter, its value [R/RRef]; its 15-bit reading at a 1-shot
// conversion (bias on) or at each read in its auto mode; fault thresholds and status not modelled.
// SSD1306 (I2C): a 128 x 64 OLED, its values [address]. Each write a control byte (Co: one byte, then
// another control byte; D/C: data or commands), its commands with their arguments, its data into its
// RAM's pages at its pointer (horizontal, vertical or page addressing). Its picture (kind 1): on, then
// 64 rows of 16 bytes as it shows them (the leftmost pixel in a byte's top bit): its pages turned by its
// segment remap (A0/A1) and COM scan (C0/C8), inverted (A7), all on (A5); its scrolling not modelled.
const OLED_ARGS = { 0x20: 1, 0x21: 2, 0x22: 2, 0x26: 6, 0x27: 6, 0x29: 5, 0x2a: 5, 0x81: 1, 0x8d: 1, 0xa3: 2, 0xa8: 1, 0xad: 1, 0xd3: 1, 0xd5: 1, 0xd9: 1, 0xda: 1, 0xdb: 1 };
const oledCmd = (s, b) => {
  s.cmd.push(b);
  if (s.cmd.length <= (OLED_ARGS[s.cmd[0]] || 0)) return;
  const [c, x, y] = s.cmd;
  s.cmd = [];
  const seen = (k, v) => s[k] !== v && ((s[k] = v), (s.shown = true));
  if (c === 0xae || c === 0xaf) seen('on', c === 0xaf);
  else if (c === 0xa6 || c === 0xa7) seen('inv', c === 0xa7);
  else if (c === 0xa4 || c === 0xa5) seen('all', c === 0xa5);
  else if (c === 0xa0 || c === 0xa1) seen('remap', c === 0xa1);
  else if (c === 0xc0 || c === 0xc8) seen('com', c === 0xc8);
  else if (c === 0xa8) seen('mux', x & 63);
  else if (c === 0x20) s.mode = x & 3;
  else if (c === 0x21) (s.col = [x & 127, y & 127]), (s.at[1] = x & 127);
  else if (c === 0x22) (s.page = [x & 7, y & 7]), (s.at[0] = x & 7);
  else if (c >= 0xb0 && c <= 0xb7) s.at[0] = c & 7;
  else if (c <= 0x0f) s.at[1] = (s.at[1] & 0xf0) | c;
  else if (c <= 0x1f) s.at[1] = ((c & 7) << 4) | (s.at[1] & 0x0f);
};
const oledData = (s, b) => {
  const [p, c] = s.at;
  if (s.ram[p * 128 + c] !== b) (s.ram[p * 128 + c] = b), (s.shown = true);
  if (s.mode === 0) c < s.col[1] ? s.at[1]++ : ((s.at[1] = s.col[0]), (s.at[0] = p < s.page[1] ? p + 1 : s.page[0]));
  else if (s.mode === 1) p < s.page[1] ? s.at[0]++ : ((s.at[0] = s.page[0]), (s.at[1] = c < s.col[1] ? c + 1 : s.col[0]));
  else s.at[1] = (c + 1) & 127;
};
// LCD1602 (I2C): a 16 x 2 character LCD, an HD44780 behind a PCF8574 (P0 RS, P1 RW, P2 E, P3 the
// backlight, P4-P7 D4-D7), its values [address]: a nibble at each fall of E, 8-bit mode after its reset
// (its high nibble alone) until a function set says 4 bits. Its picture (kind 2): its flags (1 the
// backlight, 2 the display on), its two lines' 16 characters as they show (its display shift), its 8
// characters of its own, 8 rows of 5 bits each (CGRAM); its cursor and blink not drawn.
const lcdNext = (a, up) => (up ? (a === 0x27 ? 0x40 : a === 0x67 ? 0 : a + 1) : a === 0x40 ? 0x27 : a === 0 ? 0x67 : a - 1);
const lcdCmd = (s, v) => {
  if (v & 0x80) (s.addr = v & 0x7f), (s.cg = false);
  else if (v & 0x40) (s.addr = v & 0x3f), (s.cg = true);
  else if (v & 0x20) (s.wide = !!(v & 0x10)), (s.half = -1);
  else if (v & 0x10) v & 8 ? ((s.shift += v & 4 ? -1 : 1), (s.shown = true)) : (s.addr = lcdNext(s.addr, !!(v & 4)));
  else if (v & 8) (s.on = !!(v & 4)), (s.shown = true);
  else if (v & 4) s.inc = !!(v & 2);
  else if (v & 3) {
    if (v & 1) s.ddram.fill(0x20), (s.inc = true);
    (s.addr = 0), (s.shift = 0), (s.cg = false), (s.shown = true);
  }
};
// One-wire lines (fabelica#16): a pin a part pulls low as the chip does, a DS18B20's 1-Wire, a
// DHT22's data line: high where none pulls (pulled up, as on the boards), and what the chip reads
// there. Its parts hear each edge the chip makes, and when (a slot's width), and answer in time by
// the chip's clock (its alarms, which an idle chip's step does not skip).
const wires = new Map();
// (what is the bridge's of a line, not the chip's, made as the chip's pins are after a snapshot's state)
const resumes = [];
const wire = (p) => {
  if (wires.has(p)) return wires.get(p);
  const w = { low: false, pulls: new Set(), set: null, fell: 0, on: [] };
  w.show = () => {
    const v = !w.low && !w.pulls.size;
    if (v !== w.set) (w.set = v), mcu.gpio[p].setInputValue(v);
  };
  mcu.gpio[p].addListener((st) => {
    const was = w.low, now = mcu.clock.nanos;
    w.low = st === 0;
    if (w.low && !was) w.fell = now;
    if (w.low !== was) w.on.forEach((f) => f(w.low, now));
    w.show();
  });
  wires.set(p, w);
  w.show();
  resumes.push(() => ((w.low = mcu.gpio[p].value === 0), w.pulls.clear(), (w.set = null), w.show()));
  return w;
};
const pull = (w, who, on) => (on ? w.pulls.add(who) : w.pulls.delete(who), w.show());
const later = (ns, f) => mcu.clock.createAlarm({ fire: f }).schedule(ns);
const crc8 = (bytes) => bytes.reduce((c, b) => {
  for (let i = 0; i < 8; i++, b >>= 1) c = (c ^ b) & 1 ? (c >> 1) ^ 0x8c : c >> 1;
  return c;
}, 0);
// DS18B20 (1-Wire): a temperature, its values [serial, T in degC]; its ROM 0x28, its serial's 4 bytes and
// two of 0, its CRC. A reset (the chip's low of 400 us and more): its presence pulse, then a ROM
// command (SKIP, READ, MATCH, SEARCH), a function (CONVERT T, READ and WRITE SCRATCHPAD, READ POWER
// SUPPLY). A bit written: the chip's low shorter than 15 us a 1; one read: a 0 held low 30 us from the
// chip's edge. Its temperature taken at a conversion's end (750 ms at 12 bits, 94 at 9), 85 degC
// before the first, as the real one's.
const dsRom = (d) => {
  const n = Math.max(0, Math.round(d.v[0] || 0)), rom = [0x28, n & 0xff, (n >>> 8) & 0xff, (n >>> 16) & 0xff, (n >>> 24) & 0xff, 0, 0];
  return rom.concat(crc8(rom));
};
const dsSend = (s, bytes, then) => Object.assign(s, { mode: 'send', tx: bytes.flatMap((b) => [0, 1, 2, 3, 4, 5, 6, 7].map((i) => (b >> i) & 1)), then });
const dsByte = (d, b) => {
  const s = d.s, rom = dsRom(d);
  if (s.want === 'rom') {
    if (b === 0xcc) s.want = 'fn';
    else if (b === 0x33) dsSend(s, rom, 'fn');
    else if (b === 0x55) (s.want = 'match'), (s.got = []);
    else if (b === 0xf0) Object.assign(s, { mode: 'search', k: 0, phase: 0 });
    else s.mode = 'idle';
  } else if (s.want === 'match') {
    s.got.push(b);
    if (s.got.length === 8) s.got.every((x, i) => x === rom[i]) ? (s.want = 'fn') : (s.mode = 'idle');
  } else if (s.want === 'fn') {
    if (b === 0x44) {
      const res = (s.pad[4] >> 5) & 3;
      s.converting = true;
      later([93.75e6, 187.5e6, 375e6, 750e6][res], () => {
        const raw = Math.round(Math.max(-55, Math.min(125, d.v[1] || 0)) * 16) & ~((1 << (3 - res)) - 1) & 0xffff;
        (s.pad[0] = raw & 0xff), (s.pad[1] = raw >> 8), (s.converting = false);
      });
      s.mode = 'idle';
    } else if (b === 0xbe) dsSend(s, s.pad.concat(crc8(s.pad)), null);
    else if (b === 0x4e) (s.want = 'write'), (s.got = []);
    else if (b === 0xb4) dsSend(s, [0xff], null);
    else s.mode = 'idle';
  } else if (s.want === 'write') {
    s.got.push(b);
    if (s.got.length === 3) (s.pad[2] = s.got[0]), (s.pad[3] = s.got[1]), (s.pad[4] = (s.got[2] & 0x60) | 0x1f), (s.mode = 'idle');
  }
};
const dsEdge = (d, w, low, now) => {
  const s = d.s, rom = () => dsRom(d), bit = (k) => (rom()[k >> 3] >> (k & 7)) & 1;
  const zero = () => (pull(w, d, true), later(30e3, () => pull(w, d, false)));
  // (a slot starts at the chip's low: a bit it reads, a 0, held low; it ends as the chip lets go)
  if (low) {
    if (s.mode === 'send' && !s.tx[0]) zero();
    else if (s.mode === 'search' && s.phase < 2 && (bit(s.k) ^ s.phase) === 0) zero();
    // (a slot read while it converts: 0 until it is done, as a program polling it waits)
    else if (s.mode === 'idle' && s.converting) zero();
    return;
  }
  const width = now - w.fell;
  if (width > 400e3) {
    Object.assign(s, { mode: 'recv', want: 'rom', rx: 0, n: 0, tx: [] });
    return void (later(20e3, () => pull(w, d, true)), later(140e3, () => pull(w, d, false)));
  }
  const one = width < 15e3 ? 1 : 0;
  if (s.mode === 'send') {
    s.tx.shift();
    if (!s.tx.length) Object.assign(s, { mode: s.then ? 'recv' : 'idle', want: s.then, rx: 0, n: 0 });
  } else if (s.mode === 'search') {
    // (its bit and its complement read, then the chip's choice written: on where it is its bit)
    if (s.phase < 2) return void s.phase++;
    if (one !== bit(s.k)) return void (s.mode = 'idle');
    s.phase = 0;
    if (++s.k === 64) Object.assign(s, { mode: 'recv', want: 'fn', rx: 0, n: 0 });
  } else if (s.mode === 'recv') {
    s.rx |= one << s.n;
    if (++s.n === 8) {
      const b = s.rx;
      (s.rx = 0), (s.n = 0);
      dsByte(d, b);
    }
  }
};
// DHT22 (its own one-wire protocol): temperature and humidity, its values [T in degC, RH in %]. The
// chip's low of 800 us and more, then released: 30 us later its answer, low 80 us, high 80 us, then 40
// bits, each low 50 us and high 26 us (0) or 70 us (1), humidity and temperature in tenths (the
// temperature's sign its top bit) and their checksum, then low 50 us.
const dhtAnswer = (d, w) => {
  const rh = Math.round(Math.max(0, Math.min(100, d.v[1] || 0)) * 10), t = Math.round(Math.max(-40, Math.min(80, d.v[0] || 0)) * 10);
  const bytes = [rh >> 8, rh & 0xff, (t < 0 ? 0x80 : 0) | (Math.abs(t) >> 8), Math.abs(t) & 0xff];
  bytes.push(bytes.reduce((a, b) => a + b, 0) & 0xff);
  let at = 30e3;
  const step = (low, ns) => (later(at, () => pull(w, d, low)), (at += ns));
  step(true, 80e3), step(false, 80e3);
  for (const b of bytes) for (let i = 7; i >= 0; i--) step(true, 50e3), step(false, (b >> i) & 1 ? 70e3 : 26e3);
  step(true, 50e3), step(false, 0);
};
// WS2812 (its one-wire protocol, a strip of Count LEDs): each high of the chip's at DIN a bit, longer
// than 550 ns a 1; 24 a LED, green, red, blue, its highest bit first; a low of 50 us and more latches
// them. Its picture (kind 3): the count, then red, green and blue of each LED.
const wsLatch = (d) => {
  const s = d.s, n = Math.max(1, Math.min(64, Math.round(d.v[0] || 1)));
  if (!s.bits.length) return;
  const byte = (k) => s.bits.slice(8 * k, 8 * k + 8).reduce((a, b) => (a << 1) | b, 0);
  for (let k = 0; k < n && 24 * k + 24 <= s.bits.length; k++) [s.leds[3 * k], s.leds[3 * k + 1], s.leds[3 * k + 2]] = [byte(3 * k + 1), byte(3 * k), byte(3 * k + 2)];
  (s.bits = []), (s.shown = true);
};
// WIZnet's W5500 on the W5500-EVB-Pico2 (fabelica#26): SPI0 with its CS at GP17, its interrupt at GP21
// (low while one of its sockets has one unmasked), its reset at GP20. Its registers and its sockets'
// buffers as its datasheet has them, the cable plugged in (100 Mbit/s, full duplex). Socket 0 in
// MACRAW mode, as MicroPython's driver has it (lwIP on the chip), sends and takes Ethernet frames as
// they are: on this bridge's user-mode network. Its own TCP/IP (a socket in TCP or UDP mode, as
// WIZnet's ioLibrary uses it, in C or in a MicroPython without lwIP) on sockets of this computer's,
// with the network "nat" only: a CONNECT a connection from here, a LISTEN reached by a forwarded port,
// UDP on a UDP socket; 10.0.2.2 this computer (localhost). No DHCP or DNS through them: the chip's
// address as its program sets it.
const w16 = (r, a) => (r[a] << 8) | r[a + 1];
const s16 = (r, a, v) => ((r[a] = (v >> 8) & 0xff), (r[a + 1] = v & 0xff));
const w5500Size = (kb) => ([1, 2, 4, 8, 16].includes(kb) ? kb << 10 : 0);
const w5500Reset = (d) => {
  (d.s.sn || []).forEach(w5500Drop);
  // (RTR 200 ms, RCR 8, PTIMER, PMRU; PHYCFGR: link up, 100 Mbit/s, full duplex; VERSIONR 4)
  const c = new Uint8Array(0x40);
  c.set([0x07, 0xd0, 0x08, 0x28], 0x19);
  c[0x26] = c[0x27] = 0xff;
  c[0x2e] = 0xbf;
  c[0x39] = 0x04;
  // (its sockets: no destination MAC, TTL 128, 2 KB buffers each, all interrupts unmasked, DF set)
  const sn = [...Array(8)].map(() => {
    const r = new Uint8Array(0x30);
    r.fill(0xff, 0x06, 0x0c);
    r[0x16] = 0x80;
    r[0x1e] = r[0x1f] = 2;
    r[0x2c] = 0xff;
    r[0x2d] = 0x40;
    return { r, tx: new Uint8Array(0x4000), rx: new Uint8Array(0x4000), conn: null, udp: null, pend: [] };
  });
  Object.assign(d.s, { c, sn });
  w5500Int(d);
};
// (its interrupt line: each socket's interrupts and mask to SIR, SIR and SIMR, IR and IMR to INTn)
const w5500Int = (d) => {
  const s = d.s;
  s.c[0x17] = s.sn.reduce((sir, k, n) => (k.r[2] & k.r[0x2c] ? sir | (1 << n) : sir), 0);
  const high = !(s.c[0x17] & s.c[0x18]) && !(s.c[0x15] & s.c[0x16] & 0xf0);
  if (s.int !== high) mcu.gpio[21].setInputValue((s.int = high));
};
const w5500Read = (d, bsb, a) => {
  if (bsb === 0) return a < 0x40 ? d.s.c[a] : 0;
  const k = d.s.sn[bsb >> 2], r = k.r;
  switch (bsb & 3) {
    case 1: {
      // (TX_FSR and RX_RSR from the pointers)
      const free = w5500Size(r[0x1f]) - ((w16(r, 0x24) - w16(r, 0x22)) & 0xffff), got = (w16(r, 0x2a) - w16(r, 0x28)) & 0xffff;
      return a === 0x20 ? (free >> 8) & 0xff : a === 0x21 ? free & 0xff : a === 0x26 ? got >> 8 : a === 0x27 ? got & 0xff : a < 0x30 ? r[a] : 0;
    }
    case 2: return w5500Size(r[0x1f]) ? k.tx[a & (w5500Size(r[0x1f]) - 1)] : 0;
    case 3: return w5500Size(r[0x1e]) ? k.rx[a & (w5500Size(r[0x1e]) - 1)] : 0;
  }
  return 0;
};
const w5500Write = (d, bsb, a, b) => {
  const s = d.s;
  if (bsb === 0) {
    if (a === 0 && b & 0x80) return w5500Reset(d);
    // (IR: a 1 clears its bit; SIR, the PHY's status, VERSIONR read only)
    if (a === 0x15) s.c[a] &= ~b;
    else if (a < 0x2e && a !== 0x17) s.c[a] = b;
    return w5500Int(d);
  }
  const k = s.sn[bsb >> 2], r = k.r;
  if ((bsb & 3) === 1) {
    if (a === 0x01) w5500Command(d, k, bsb >> 2, b);
    else if (a === 0x02) r[2] &= ~b;
    // (SR, TX_FSR, TX_RD, RX_RSR, RX_WR the chip's)
    else if (a < 0x30 && ![0x03, 0x20, 0x21, 0x22, 0x23, 0x26, 0x27, 0x2a, 0x2b].includes(a)) r[a] = b;
    return w5500Int(d);
  }
  const size = w5500Size((bsb & 3) === 2 ? r[0x1f] : r[0x1e]);
  if (size) ((bsb & 3) === 2 ? k.tx : k.rx)[a & (size - 1)] = b;
};
const w5500Command = (d, k, n, cmd) => {
  const r = k.r;
  if (cmd === 0x01) {
    // OPEN: socket 0 in MACRAW, a TCP socket INIT, a UDP one UDP (on a UDP socket of this computer's,
    // its port the next free one, as behind a NAT); its pointers from 0
    const mode = r[0] & 0x0f;
    w5500Drop(k);
    r[3] = mode === 0x04 && n === 0 ? 0x42 : mode === 0x01 ? 0x13 : mode === 0x02 ? 0x22 : 0;
    r.fill(0, 0x22, 0x2c);
    if (r[3] === 0x22 && vnet) {
      k.udp = require('dgram').createSocket('udp4');
      k.udp.on('error', () => {});
      k.udp.on('message', (m, from) => {
        const ip = from.address === '127.0.0.1' ? [10, 0, 2, 2] : from.address.split('.').map(Number);
        w5500Put(d, k, Buffer.concat([Buffer.from([...ip, from.port >> 8, from.port & 0xff, m.length >> 8, m.length & 0xff]), m]), true);
      });
      k.udp.bind(0);
    }
  } else if (cmd === 0x02 && r[3] === 0x13) r[3] = 0x14; // LISTEN: a forwarded port's client is handed to it
  else if (cmd === 0x04 && r[3] === 0x13) {
    // CONNECT: from this computer to its DIPR and DPORT (10.0.2.2: localhost); none without the network
    if (!vnet) return void ((r[2] |= 0x08), (r[3] = 0), w5500Int(d));
    const c = require('net').connect({ host: w5500Host(r, 0x0c), port: w16(r, 0x10), allowHalfOpen: true });
    w5500Take(d, k, c);
    c.on('connect', () => k.conn === c && ((r[3] = 0x17), (r[2] |= 0x01), w5500Int(d)));
  } else if (cmd === 0x08 || cmd === 0x10) {
    // DISCON (its FIN sent, the socket closed) and CLOSE
    if (cmd === 0x08 && r[3]) r[2] |= 0x02;
    w5500Drop(k);
    r[3] = 0;
  } else if ((cmd === 0x20 || cmd === 0x21) && r[3]) {
    // SEND: from TX_RD to TX_WR: in MACRAW one frame onto the network, in TCP to its connection, in UDP a
    // datagram to its DIPR and DPORT
    const size = w5500Size(r[0x1f]), from = w16(r, 0x22), to = w16(r, 0x24), len = (to - from) & 0xffff;
    if (size && len <= size) {
      const f = Buffer.alloc(len);
      for (let i = 0; i < len; i++) f[i] = k.tx[(from + i) & (size - 1)];
      if (r[3] === 0x42 && vnet) vnet.onFrame(f);
      else if (k.conn && (r[3] === 0x17 || r[3] === 0x1c)) k.conn.write(f);
      else if (k.udp && r[3] === 0x22) k.udp.send(f, w16(r, 0x10), w5500Host(r, 0x0c));
    }
    s16(r, 0x22, to);
    r[2] |= 0x10;
  } else if (cmd === 0x40) {
    // RECV: what waited for room now in; data left, RECV again
    w5500Drain(d, k);
    if (w16(r, 0x2a) !== w16(r, 0x28)) r[2] |= 0x04;
  }
};
// (the address at a socket's register a: 10.0.2.2 this computer's localhost)
const w5500Host = (r, a) => ((ip) => (ip === '10.0.2.2' ? '127.0.0.1' : ip))([...r.subarray(a, a + 4)].join('.'));
// (its connection and UDP socket ended)
const w5500Drop = (k) => {
  if (k.conn) k.conn.destroy();
  if (k.udp) k.udp.close();
  (k.conn = null), (k.udp = null), (k.pend = []);
};
// (bytes into a socket's RX buffer: a datagram whole or not at all (dropped, as the chip drops it);
// TCP's as far as there is room, the rest kept, the connection paused, until a RECV makes room)
const w5500Room = (k) => ((size) => (size ? size - ((w16(k.r, 0x2a) - w16(k.r, 0x28)) & 0xffff) : 0))(w5500Size(k.r[0x1e]));
const w5500Fill = (d, k, b) => {
  const r = k.r, size = w5500Size(r[0x1e]), wr = w16(r, 0x2a);
  for (let i = 0; i < b.length; i++) k.rx[(wr + i) & (size - 1)] = b[i];
  s16(r, 0x2a, wr + b.length);
  r[2] |= 0x04;
  w5500Int(d);
};
const w5500Put = (d, k, b, whole) => {
  if (whole) return void (b.length <= w5500Room(k) && w5500Fill(d, k, b));
  k.pend.push(b);
  w5500Drain(d, k);
};
const w5500Drain = (d, k) => {
  while (k.pend.length) {
    const b = k.pend[0], n = Math.min(w5500Room(k), b.length);
    if (n) w5500Fill(d, k, b.subarray(0, n));
    if (n < b.length) return void ((k.pend[0] = b.subarray(n)), k.conn?.pause());
    k.pend.shift();
  }
  k.conn?.resume();
};
// (a TCP connection as a socket's: what comes in to its RX buffer, its end CLOSE_WAIT, a failure or a
// reset a timeout before it was made, else its socket CLOSED)
const w5500Take = (d, k, c) => {
  const r = k.r;
  k.conn = c;
  c.on('data', (b) => k.conn === c && w5500Put(d, k, b, false));
  c.on('end', () => k.conn === c && r[3] === 0x17 && ((r[3] = 0x1c), (r[2] |= 0x02), w5500Int(d)));
  c.on('error', () => {});
  c.on('close', () => {
    if (k.conn !== c) return;
    r[2] |= r[3] === 0x13 ? 0x08 : 0x02;
    (r[3] = 0), (k.conn = null);
    w5500Int(d);
  });
};
// A forwarded port's client to the socket listening on the chip's port `to` (TCP, LISTEN): the socket's
// connection, from 10.0.2.2; none listening yet, a moment waited for one (MicroPython listens anew after
// each accept). With socket 0 in MACRAW (lwIP on the chip) the user-mode network's, as with the WiFi.
const w5500Accept = (d, sock, to, open, tries = 0) => {
  if (d.s.sn[0].r[3] === 0x42) return open(sock, to);
  const k = d.s.sn.find((k) => k.r[3] === 0x14 && w16(k.r, 0x04) === to);
  if (!k) return void (tries < 250 && !sock.destroyed ? setTimeout(() => w5500Accept(d, sock, to, open, tries + 1), 20) : sock.destroy());
  k.r.set([10, 0, 2, 2], 0x0c);
  s16(k.r, 0x10, sock.remotePort || 0);
  w5500Take(d, k, sock);
  (k.r[3] = 0x17), (k.r[2] |= 0x01);
  sock.resume();
  w5500Int(d);
};
// A frame from the network to socket 0 in MACRAW: its own MAC's, a broadcast, a multicast as its mode
// lets them through (MFEN, BCASTB, MMB, MIP6B), its length (2 bytes, themselves counted) before it in
// the buffer; dropped where the buffer has no room for it, as the chip drops it
const w5500In = (d, frame) => {
  const k = d.s.sn[0], r = k.r, mr = r[0], f = Buffer.from(frame);
  if (r[3] !== 0x42 || f.length < 14) return;
  const bcast = f.subarray(0, 6).every((x) => x === 0xff);
  if (mr & 0x80 && !bcast && !f.subarray(0, 6).equals(d.s.c.subarray(9, 15)) && (!(f[0] & 1) || mr & 0x20)) return;
  if ((bcast && mr & 0x40) || (mr & 0x10 && f.readUInt16BE(12) === 0x86dd)) return;
  const size = w5500Size(r[0x1e]), wr = w16(r, 0x2a), len = f.length + 2;
  if (!size || ((wr - w16(r, 0x28)) & 0xffff) + len > size) return;
  k.rx[wr & (size - 1)] = len >> 8;
  k.rx[(wr + 1) & (size - 1)] = len & 0xff;
  for (let i = 0; i < f.length; i++) k.rx[(wr + 2 + i) & (size - 1)] = f[i];
  s16(r, 0x2a, wr + len);
  r[2] |= 0x04;
  w5500Int(d);
};
const DEVICE = {
  w5500: {
    values: 0, spi: true,
    start: () => ({ ptr: -1, head: [], addr: 0, ctl: 0 }),
    // (a frame: its address (2 bytes) and control byte (block, read or write), then its data from
    // that address on, byte by byte, as long as CS is low)
    xfer: (d, b) => {
      const s = d.s;
      if (s.ptr < 0) (s.ptr = 0), (s.head = []);
      if (s.head.length < 3) {
        s.head.push(b);
        if (s.head.length === 3) (s.addr = w16(s.head, 0)), (s.ctl = b);
        return 0;
      }
      const a = s.addr;
      s.addr = (a + 1) & 0xffff;
      if (!(s.ctl & 4)) return w5500Read(d, s.ctl >> 3, a);
      w5500Write(d, s.ctl >> 3, a, b);
      return 0;
    },
    // (reset by its RST pin low, the chip's GP20)
    setup: (d) => (w5500Reset(d), mcu.gpio[20].addListener((v) => v === 0 && w5500Reset(d))),
  },
  ds18b20: {
    values: 2, pin: true,
    start: () => ({ mode: 'idle', want: null, rx: 0, n: 0, tx: [], then: null, got: [], k: 0, phase: 0, pad: [0x50, 0x05, 0x4b, 0x46, 0x7f, 0xff, 0x0c, 0x10] }),
    setup: (d) => ((w) => w.on.push((low, now) => dsEdge(d, w, low, now)))(wire(d.pins[0])),
  },
  dht22: {
    values: 2, pin: true,
    start: () => ({}),
    setup: (d) => ((w) => w.on.push((low, now) => !low && now - w.fell > 800e3 && dhtAnswer(d, w)))(wire(d.pins[0])),
  },
  ws2812: {
    values: 1, pin: true,
    start: () => ({ shown: true, bits: [], high: false, rose: 0, fell: 0, leds: [] }),
    setup: (d) => mcu.gpio[d.pins[0]].addListener((st) => {
      const s = d.s, now = mcu.clock.nanos, high = st === 1;
      if (high && !s.high) (now - s.fell > 50e3 && wsLatch(d)), (s.rose = now);
      else if (!high && s.high) s.bits.push(now - s.rose > 550 ? 1 : 0), (s.fell = now);
      s.high = high;
    }),
    // (a latch the chip's last low makes, seen at the step's end)
    tick: (d, now) => !d.s.high && now - d.s.fell > 50e3 && wsLatch(d),
    picture: (d) => {
      const n = Math.max(1, Math.min(64, Math.round(d.v[0] || 1)));
      return [3, n, ...Array.from({ length: 3 * n }, (_, k) => d.s.leds[k] || 0)];
    },
  },
  ssd1306: {
    values: 1, i2c: true,
    start: () => ({ shown: true, ram: new Array(1024).fill(0), ctl: -1, co: false, dc: false, cmd: [], mode: 2, col: [0, 127], page: [0, 7], at: [0, 0], on: false, inv: false, all: false, remap: false, com: false, mux: 63 }),
    address: (d) => d.v[0],
    connect: (d) => (d.s.ctl = -1),
    write: (d, b) => {
      const s = d.s;
      if (s.ctl < 0) return void ((s.co = !!(b & 0x80)), (s.dc = !!(b & 0x40)), (s.ctl = 0));
      s.dc ? oledData(s, b) : oledCmd(s, b);
      if (s.co) s.ctl = -1;
    },
    read: () => 0,
    picture: (d) => {
      const s = d.s, out = new Array(2 + 1024).fill(0);
      (out[0] = 1), (out[1] = s.on ? 1 : 0);
      if (s.on) for (let y = 0; y <= s.mux; y++) for (let x = 0; x < 128; x++) {
        const col = s.remap ? x : 127 - x, row = s.com ? y : s.mux - y;
        if ((s.all || (s.ram[(row >> 3) * 128 + col] >> (row & 7)) & 1) ^ s.inv) out[2 + y * 16 + (x >> 3)] |= 0x80 >> (x & 7);
      }
      return out;
    },
  },
  lcd1602: {
    values: 1, i2c: true,
    start: () => ({ shown: true, port: 0, ddram: new Array(128).fill(0x20), cgram: new Array(64).fill(0), wide: true, half: -1, addr: 0, cg: false, inc: true, on: false, shift: 0 }),
    address: (d) => d.v[0],
    connect: () => {},
    write: (d, b) => {
      const s = d.s, fell = s.port & 4 && !(b & 4);
      if ((s.port ^ b) & 8) s.shown = true;
      s.port = b;
      if (!fell || b & 2) return;
      const nib = b >> 4;
      if (s.wide) return void (b & 1 || lcdCmd(s, nib << 4));
      if (s.half < 0) return void (s.half = nib);
      const v = (s.half << 4) | nib;
      s.half = -1;
      if (!(b & 1)) return lcdCmd(s, v);
      if (s.cg) (s.cgram[s.addr & 63] = v & 0x1f), (s.addr = (s.addr + (s.inc ? 1 : -1)) & 63);
      else (s.ddram[s.addr] = v), (s.addr = lcdNext(s.addr, s.inc));
      s.shown = true;
    },
    read: (d) => d.s.port,
    picture: (d) => {
      const s = d.s, out = [2, (s.port & 8 ? 1 : 0) | (s.on ? 2 : 0)];
      for (const base of [0, 0x40]) for (let c = 0; c < 16; c++) out.push(s.ddram[base + ((((c + s.shift) % 40) + 40) % 40)]);
      return out.concat(s.cgram);
    },
  },
  bmp280: {
    values: 3, i2c: true,
    start: () => ({ ptr: 0, reg: false, ctrl: 0, config: 0, adcT: 0x80000, adcP: 0x80000 }),
    address: (d) => d.v[0],
    // (a read in its normal mode: a measurement just made)
    connect: (d, read) => (d.s.reg = !read, read && (d.s.ctrl & 3) === 3 && bmpMeasure(d)),
    // (written: a register, then its value, pairs; a measurement in its forced mode, then it sleeps)
    write: (d, b) => {
      if (d.s.reg) return void ((d.s.ptr = b), (d.s.reg = false));
      d.s.reg = true;
      if (d.s.ptr === 0xf4) {
        d.s.ctrl = b;
        if ((b & 3) === 1 || (b & 3) === 2) bmpMeasure(d), (d.s.ctrl &= ~3);
      }
      if (d.s.ptr === 0xf5) d.s.config = b;
      if (d.s.ptr === 0xe0 && b === 0xb6) Object.assign(d.s, DEVICE.bmp280.start());
    },
    read: (d) => {
      const r = d.s.ptr++;
      if (r >= 0x88 && r < 0xa0) return bmpCal[r - 0x88];
      if (r >= 0xf7 && r <= 0xf9) return raw3(d.s.adcP, r - 0xf7);
      if (r >= 0xfa && r <= 0xfc) return raw3(d.s.adcT, r - 0xfa);
      return { 0xd0: 0x58, 0xf4: d.s.ctrl, 0xf5: d.s.config }[r] ?? 0;
    },
  },
  // MPU6050 (I2C): acceleration and angular velocity, its values [address, ax, ay, az in m/s2 less
  // gravity, wx, wy, wz in rad/s, T in degC]; asleep after its reset (PWR_MGMT_1 0x40), its readings
  // taken at a read's start as its ACCEL_CONFIG and GYRO_CONFIG scale them; written registers in a row
  mpu6050: {
    values: 8, i2c: true,
    start: () => ({ ptr: 0, reg: false, r: Object.assign(new Array(128).fill(0), { 0x6b: 0x40, 0x75: 0x68 }) }),
    address: (d) => d.v[0],
    connect: (d, read) => {
      d.s.reg = !read;
      const r = d.s.r;
      if (!read || r[0x6b] & 0x40) return;
      const put = (at, x) => {
        const v = Math.max(-32768, Math.min(32767, Math.round(x || 0))) & 0xffff;
        (r[at] = v >> 8), (r[at + 1] = v & 0xff);
      };
      const g = 16384 >> ((r[0x1c] >> 3) & 3), w = [131, 65.5, 32.8, 16.4][(r[0x1b] >> 3) & 3];
      for (let k = 0; k < 3; k++) put(0x3b + 2 * k, (d.v[1 + k] / 9.80665) * g), put(0x43 + 2 * k, ((d.v[4 + k] * 180) / Math.PI) * w);
      put(0x41, ((d.v[7] ?? 25) - 36.53) * 340);
    },
    write: (d, b) => {
      if (d.s.reg) return void ((d.s.ptr = b & 0x7f), (d.s.reg = false));
      const at = d.s.ptr;
      d.s.ptr = (at + 1) & 0x7f;
      if (at === 0x6b && b & 0x80) d.s.r = DEVICE.mpu6050.start().r; // (DEVICE_RESET)
      else if (at !== 0x75 && (at < 0x3b || at > 0x60)) d.s.r[at] = b;
    },
    read: (d) => {
      const at = d.s.ptr;
      d.s.ptr = (at + 1) & 0x7f;
      return d.s.r[at];
    },
  },
  max31865: {
    values: 1, spi: true,
    start: () => ({ ptr: -1, write: false, config: 0, rtd: 0, th: [0xff, 0xff, 0, 0] }),
    // (a byte at CS low: the first its address, bit 7 a write, the rest its registers' from there)
    xfer: (d, b) => {
      const s = d.s, convert = () => (s.rtd = Math.max(0, Math.min(32767, Math.round((d.v[0] || 0) * 32768))) << 1);
      if (s.ptr < 0) {
        s.write = !!(b & 0x80);
        s.ptr = b & 0x7f;
        return 0;
      }
      const r = s.ptr++ & 7;
      if (s.write) {
        // (its 1-shot and fault-clear bits clear themselves; a 1-shot with the bias on converts)
        if (r === 0) (s.config = b & ~0x22), (b & 0xa0) === 0xa0 && convert();
        if (r >= 3 && r <= 6) s.th[r - 3] = b;
        return 0;
      }
      if (r === 1 && (s.config & 0xc0) === 0xc0) convert();
      return [s.config, s.rtd >> 8, s.rtd & 0xff, ...s.th, 0][r];
    },
  },
};
const devices = JSON.parse(process.env.FABELICA_MCU_DEVICES || '[]').map((d) => ({ ...d, v: [], s: DEVICE[d.kind].start() }));
// (the W5500-EVB-Pico2's W5500 at SPI0, its CS GP17: after the model's parts, taking none of their values)
const w5500 = W5500 ? { kind: 'w5500', bus: 0, pins: [17], v: [], s: DEVICE.w5500.start() } : null;
if (w5500) devices.push(w5500);
// (each I2C block's device addressed, by its index: kept with the chip's state, a transfer under way going on)
const i2cAt = [-1, -1];
for (const n of [0, 1]) {
  const i2c = mcu.i2c[n], spi = mcu.spi[n];
  if (devices.some((d) => DEVICE[d.kind].i2c && d.bus === n)) {
    i2c.onConnect = (addr, mode) => {
      i2cAt[n] = devices.findIndex((d) => DEVICE[d.kind].i2c && d.bus === n && DEVICE[d.kind].address(d) === addr);
      const at = devices[i2cAt[n]];
      if (at) DEVICE[at.kind].connect(at, mode === 1);
      i2c.completeConnect(!!at);
    };
    // (none addressed, a state kept by another bridge: not acknowledged, as no device would)
    i2c.onWriteByte = (b) => ((at) => (at ? (DEVICE[at.kind].write(at, b), i2c.completeWrite(true)) : i2c.completeWrite(false)))(devices[i2cAt[n]]);
    i2c.onReadByte = () => ((at) => i2c.completeRead(at ? DEVICE[at.kind].read(at) : 0xff))(devices[i2cAt[n]]);
    i2c.onStop = () => ((i2cAt[n] = -1), i2c.completeStop());
  }
  const mine = devices.filter((d) => DEVICE[d.kind].spi && d.bus === n);
  if (mine.length) spi.onTransmit = (b) => {
    const d = mine.find((x) => mcu.gpio[x.pins[0]].value === 0);
    spi.completeTransmit(d ? DEVICE[d.kind].xfer(d, b) : 0);
  };
  // (its CS high: the transfer over, the next byte an address)
  for (const d of mine) mcu.gpio[d.pins[0]].addListener((s) => s === 1 && (d.s.ptr = -1));
}
for (const d of devices) DEVICE[d.kind].setup?.(d);
// An I2C device's lines bit by bit, where the chip's I2C block is not on them: MicroPython's scan()
// (a write of no bytes, which the RP2350's I2C cannot make: bit-banged on the pins), a SoftI2C. Both
// lines pulled up, as on the breakout boards: high but where the chip or the device pulls them low.
// The device answers as over the I2C block: its address acknowledged, its bytes taken, read out.
for (const key of new Set(devices.filter((d) => DEVICE[d.kind].i2c).map((d) => d.pins.join()))) {
  const [sda, scl] = key.split(',').map(Number), bus = devices.find((d) => d.pins.join() === key).bus;
  const line = [1, 1], set = [null, null];
  // (phase: 0 none, 1 its address, 2 written to, 3 read; n: the byte's bits so far, 9 its ACK's clock)
  let phase = 0, n = 0, bits = 0, pull = 0, at = null, read = false, byte = 0, acked = false;
  const show = () => [sda, scl].forEach((p, k) => {
    const v = k === 0 ? line[0] && !pull : line[1];
    if (v !== set[k]) (set[k] = v), mcu.gpio[p].setInputValue(!!v);
  });
  const bit = () => (pull = (byte >> (7 - n)) & 1 ? 0 : 1, n++);
  // (a snapshot's chip: its lines as its pins are now, no transfer under way, the pins told anew)
  resumes.push(() => {
    (phase = pull = n = 0), (at = null), (set[0] = set[1] = null);
    [sda, scl].forEach((p, k) => (line[k] = mcu.gpio[p].value === 0 ? 0 : 1));
    show();
  });
  mcu.gpio[sda].addListener((s) => {
    const was = line[0];
    line[0] = s === 0 ? 0 : 1;
    if (line[1] && was && !line[0]) (phase = 1), (n = bits = pull = 0); // (a START, or a repeated one)
    else if (line[1] && !was && line[0]) (phase = pull = 0), (at = null); // (a STOP)
    show();
  });
  mcu.gpio[scl].addListener((s) => {
    const was = line[1];
    line[1] = s === 0 ? 0 : 1;
    if (!was && line[1]) {
      if ((phase === 1 || phase === 2) && n < 8) (bits = (bits << 1) | line[0]), n++;
      if (phase === 3 && n === 9) acked = !line[0];
    } else if (was && !line[1]) {
      if (phase === 1 && n === 8) {
        at = devices.find((d) => DEVICE[d.kind].i2c && d.bus === bus && DEVICE[d.kind].address(d) === bits >> 1) || null;
        if (!at) phase = 0;
        else (read = !!(bits & 1)), DEVICE[at.kind].connect(at, read), (pull = 1), (n = 9);
      } else if (phase === 2 && n === 8) DEVICE[at.kind].write(at, bits), (pull = 1), (n = 9);
      else if ((phase === 1 || phase === 2) && n === 9) {
        pull = n = bits = 0;
        if (read) (phase = 3), (byte = DEVICE[at.kind].read(at)), bit();
        else phase = 2;
      } else if (phase === 3 && n < 8) bit();
      else if (phase === 3 && n === 8) (pull = 0), (n = 9), (acked = false);
      else if (phase === 3 && n === 9) acked ? ((n = 0), (byte = DEVICE[at.kind].read(at)), bit()) : (phase = pull = 0);
    }
    show();
  });
  show();
}
// The USB serial on localhost by RFC 2217 (fabelica#14): a telnet server that takes the options a
// serial port's client asks for (pyserial's, mpremote's: binary, suppress go ahead, echo, COM port)
// and answers each COM port setting as taken (its code + 100, its value); one terminal at a time.
// The terminal's bytes go to the chip once its program runs; at its first byte after its program's
// raw REPL run, Ctrl-B first: the friendly REPL, as after a board's boot. Not for a client that
// enters the raw REPL itself (Ctrl-A: mpremote's run, cp, exec, its Ctrl-C and Ctrl-A in one write,
// sent before the program's end was seen): a Ctrl-B would throw it out of it.
// (a terminal's bytes to the chip; `term.raw`: it entered the raw REPL itself)
const toChip = (data, term) => {
  if (data.includes(1)) term.raw = true;
  if (state !== 'run') return void early.push(...data);
  if (script && ended) (ended = false), term.raw || send([2]); // (out of the raw REPL, but for a raw REPL's client)
  send(early.splice(0).concat(data));
};
// A client of an RFC 2217 port: its telnet options answered (binary, suppress go ahead, echo, COM
// port), each COM port setting answered as taken (its code + 100, its value), its data to `onData`.
// One that does not open with telnet options, IAC first (a web page's request sent to the port), is
// closed, nothing of it reaching the chip; one that says nothing (a port scanner's, an idle nc) after
// 2 s.
const telnet = (sock, onData) => {
  const WILL = 251, WONT = 252, DO = 253, DONT = 254, SB = 250, SE = 240, COM_PORT = 44;
  const known = new Set([0, 1, 3, COM_PORT]);
  sock.setNoDelay(true);
  const told = new Set();
  const answer = (verb, opt) => told.has(verb * 256 + opt) || (told.add(verb * 256 + opt), sock.write(Buffer.from([IAC, verb, opt])));
  let st = 0, verb = 0, sb = [], opened = false;
  sock.setTimeout(2000, () => opened || sock.destroy());
  sock.on('data', (buf) => {
    if (!opened && buf[0] !== IAC) return void sock.destroy();
    if (!opened) sock.setTimeout(0);
    opened = true;
    const data = [];
    for (const b of buf) {
      if (st === 0) b === IAC ? (st = 1) : data.push(b);
      else if (st === 1) {
        if (b === IAC) (data.push(IAC), (st = 0));
        else if (b >= WILL && b <= DONT) (verb = b), (st = 2);
        else if (b === SB) (sb = []), (st = 3);
        else st = 0; // (NOP, AYT ...)
      } else if (st === 2) {
        const ok = known.has(b);
        answer(verb === WILL ? (ok ? DO : DONT) : verb === DO ? (ok ? WILL : WONT) : verb === WONT ? DONT : WONT, b);
        st = 0;
      } else if (st === 3) b === IAC ? (st = 4) : sb.push(b);
      else if (b === SE) {
        // (a COM port setting, taken as asked: the baud rate, data bits, parity, stop bits, control, purge ...)
        if (sb[0] === COM_PORT && sb.length > 1) sock.write(Buffer.concat([Buffer.from([IAC, SB, COM_PORT, sb[1] + 100]), escaped(sb.slice(2)), Buffer.from([IAC, SE])]));
        st = 0;
      } else (sb.push(b), (st = 3)); // (IAC IAC inside: 255)
    }
    if (data.length) onData(data);
  });
};
let served = 0; // (the port the USB serial is served at, once it is)
const serve = () => {
  const asked = Number(process.env.FABELICA_MCU_PORT) || 0;
  // (the ports other blocks of the run name: not taken by one that names none)
  const avoid = new Set((process.env.FABELICA_MCU_AVOID || '').split(',').filter(Boolean).map(Number));
  const free = (p) => { while (avoid.has(p)) p++; return p; };
  let port = asked || free(2217), tries = 0;
  let term = { raw: false }; // (this client's)
  // (the port is taken, as a serial port's would be; the one before waited for a second first, as
  // its close may not be heard yet: mpremote's next command comes right after the last one's)
  const take = (sock, tries) => {
    if (sock.destroyed) return; // (gone while it waited)
    if (client && !client.destroyed && !client.readableEnded) {
      if (tries > 0) return void setTimeout(() => take(sock, tries - 1), 100);
      return void sock.destroy(); // (turned away: closed, not left half open)
    }
    client = sock;
    const mine = (term = { raw: false });
    early = []; // (what one before it typed: not this one's)
    telnet(sock, (data) => toChip(data, mine));
    // (gone: what it typed before the program ran not sent to it)
    sock.on('close', () => client === sock && ((client = null), (early = [])));
    sock.on('error', () => {});
  };
  // (an error listener from its start: a second one, waiting or turned away, reset meanwhile, does
  // not end the emulator)
  const server = require('net').createServer((sock) => (sock.on('error', () => {}), take(sock, 10)));
  server.on('error', (e) => {
    // (2217 itself waited for a moment, as the chip before may hold it yet; then the next free one)
    if (e.code === 'EADDRINUSE' && !asked && port === free(2217) && tries++ < 10) return void setTimeout(() => server.listen(port, '127.0.0.1'), 200);
    if (e.code === 'EADDRINUSE' && !asked && port < 2217 + 50) return void server.listen((port = free(port + 1)), '127.0.0.1');
    // (its own port held a moment more by the chip before it, one restarted or a run just ended: tried for 5 s)
    if (e.code === 'EADDRINUSE' && asked && tries++ < 20) return void setTimeout(() => server.listen(port, '127.0.0.1'), 250);
    said.push(...Buffer.from(`its USB serial not served on port ${port}: ${e.code || e.message}\n`));
  });
  server.listen(port, '127.0.0.1', () => {
    served = port;
    said.push(...Buffer.from(`USB serial on rfc2217://localhost:${port} (REPL: pyserial-miniterm --raw rfc2217://localhost:${port})\n`));
    if (host.count > 1) serveDebug();
    if (process.env.FABELICA_MCU_GDB) serveGdb();
  });
};
// The chip's second CDC, a debugger's channel (GHI's debugger build of MicroPython: the REPL on the
// first, its debug protocol on the second), served on the next port by RFC 2217 as it is, byte for
// byte: one client at a time, what the chip sends there to it. Served once the USB serial is and the
// chip has enumerated with it (not for a chip whose USB serial is not served).
let debug = null;
const serveDebug = () => {
  if (debug || !served) return;
  const p = host.port(1);
  debug = { pending: [], head: 0, client: null, port: served + 1 };
  debug.pump = () => {
    while (debug.head < debug.pending.length && !p.txFIFO.full) p.sendSerialByte(debug.pending[debug.head++]);
    if (debug.head === debug.pending.length) (debug.pending = []), (debug.head = 0);
  };
  p.onSerialData = (value, length) => {
    const c = debug.client;
    if (c && !c.destroyed && c.writableLength < 1 << 20) c.write(escaped(value.subarray(0, length)));
  };
  const take = (sock, tries) => {
    if (sock.destroyed) return;
    if (debug.client && !debug.client.destroyed && !debug.client.readableEnded) {
      if (tries > 0) return void setTimeout(() => take(sock, tries - 1), 100);
      return void sock.destroy();
    }
    debug.client = sock;
    debug.pending = [];
    debug.head = 0;
    telnet(sock, (data) => (debug.pending.push(...data), debug.pump()));
    sock.on('close', () => debug.client === sock && (debug.client = null));
  };
  const server = require('net').createServer((sock) => (sock.on('error', () => {}), take(sock, 10)));
  server.on('error', (e) => said.push(...Buffer.from(`its debug channel not served on port ${debug.port}: ${e.code || e.message}\n`)));
  server.listen(debug.port, '127.0.0.1', () => said.push(...Buffer.from(`debug channel (USB CDC 2) on rfc2217://localhost:${debug.port}\n`)));
};
// A C firmware's debugger (fabelica#15): rp2350js's GDB server for the Arm cores, on the port after
// the USB serial's, for arm-none-eabi-gdb or VS Code's Cortex-Debug (servertype external):
// breakpoints, single steps, registers and memory of the running firmware. The chip stops when GDB
// connects, as on a debug probe, and runs on once the last one has gone. This bridge's step loop runs
// it, checking the breakpoints at each instruction while there are any. While the chip stands, its
// clock does too (the RP2350's timer pauses while a core is halted, its DBGPAUSE), and the model runs
// on: the plant does not wait for a breakpoint, and the outputs stay as they were.
let gdb = null;
const serveGdb = () => {
  if (gdb || !served) return;
  const { ArmGDBServer, GDBConnection } = require(lib);
  // (run and stop only marked: this bridge's loop runs the chip, not the server's own timer)
  class Server extends ArmGDBServer {
    execute() {
      this.stopped = false;
      this.executing = true;
    }
    stop() {
      this.stopped = true;
      this.executing = false;
    }
  }
  const server = new Server({ rpchip: mcu, executing: false, execute() {}, stop() {} });
  const quiet = () => {};
  server.logger = { debug: quiet, info: quiet, warn: quiet, error: quiet };
  gdb = { server, clients: 0, port: served + 1 };
  const srv = require('net').createServer((sock) => {
    sock.on('error', () => {});
    sock.setNoDelay(true);
    gdb.clients++;
    server.stop();
    server.haltedCore = 0;
    const conn = new GDBConnection(server, (d) => !sock.destroyed && sock.write(d, 'latin1'));
    // (bytes as they are: an X packet's binary data is no UTF-8)
    sock.on('data', (b) => conn.feedData(b.toString('latin1')));
    sock.on('close', () => {
      server.removeConnection(conn);
      if (--gdb.clients > 0) return;
      // (the last one gone: no breakpoint left, a BKPT in the firmware passed over as without a debugger)
      server.breakpoints.clear();
      mcu.core.forEach((c) => (c.onBreak = undefined));
      server.execute();
    });
  });
  srv.on('error', (e) => said.push(...Buffer.from(`its GDB server not served on port ${gdb.port}: ${e.code || e.message}\n`)));
  srv.listen(gdb.port, '127.0.0.1', () => said.push(...Buffer.from(`GDB server on localhost:${gdb.port} (arm-none-eabi-gdb: target extended-remote localhost:${gdb.port})\n`)));
};
const halted = () => gdb !== null && gdb.clients > 0 && gdb.server.stopped;
// One instruction while GDB has breakpoints set, the core it halts at said to it (both cores in
// turn, the one behind first; or the one GDB continued alone)
const gdbStep = () => {
  const s = gdb.server;
  if (s.singleCore < 0) return s.stepLowestCycleCore();
  const core = mcu.core[s.singleCore];
  mcu.currentCore = s.singleCore;
  const elapsed = core.executeInstruction();
  if (s.singleCore === 0) mcu.stepThings(elapsed);
  return s.checkBreakpoints();
};
// (not served: FABELICA_MCU_PORT `-`, a program's block that names no port, a preview's chip)
if (process.env.FABELICA_MCU_PORT !== '-') serve();
// The USB serial on a terminal device of this computer too (macOS, Linux): fabelica's pseudo-terminal,
// its other side a socket of fabelica's this process connects to (FABELICA_MCU_TTY_SOCK), the bytes as
// they are; beside the RFC 2217 client, not in its
// place (a terminal device is there whether a program has it open or not).
if (process.env.FABELICA_MCU_TTY) {
  const mine = { raw: false };
  tty = require('net').connect(process.env.FABELICA_MCU_TTY_SOCK);
  tty.on('data', (buf) => toChip(Array.from(buf), mine));
  tty.on('error', () => {});
}
// A snapshot's chip (fabelica#18): its state, rp2350js's own (serialize: its cores, its peripherals,
// its RAM; its flash and PSRAM where something wrote them), and this bridge's beside it (the USB host's
// enumeration, the REPL's run, the pins' counts), in a file: a JSON line, then the chip's bytes deflated
// (its flash, once MicroPython made its file system there, is 16 MiB, nearly all of it erased).
// `save <file>` writes one between two steps; FABELICA_MCU_STATE starts from one, the chip going on
// where it was (no boot, no upload: its program runs on), its clock its own.
// (the firmware's bytes' hash: a state kept with it, taken only by the same; so the program's and its
// modules', a MicroPython program edited since running as it was in the chip's memory)
const firmwareId = () => require('crypto').createHash('sha256').update(require('fs').readFileSync(fw)).digest('hex');
// (by their places from the program's folder: the folder moved with its snapshots, the same program)
const programId = () => script && [script, ...args.slice(6)].reduce((h, f) => h.update(require('path').relative(require('path').dirname(script), f)).update(require('fs').readFileSync(f)), require('crypto').createHash('sha256')).digest('hex');
// (as this chip took them, at its start: a state kept after they were edited, the chip not restarted yet,
// named by what runs in it)
const started = { fw: firmwareId(), program: programId() };
const bridgeState = () => ({
  state, ended, over, ran, seen, ok, eot, early, pending: pending.slice(head),
  host: { step: host.step, size: host.size, config: host.config, found: host.found, lines: host.lines, ports: host.ports.map((p) => ({ in: p.in, out: p.out, waiting: p.waiting, fifo: p.fifo, comm: p.comm })) },
  level_in, held_in, level_loose: [...level_loose], floating: [...floating], rose, pulse, rises,
  // (ponytail: the W5500's registers and buffers not kept, it starts reset after a snapshot; keep them if a board without network needs it)
  devices: devices.map((d) => (d === w5500 ? null : { kind: d.kind, bus: d.bus, pins: d.pins, s: d.s })), i2cAt, ins, outs,
});
const saveState = (file) => {
  const fs = require('fs');
  try {
    if (vnet) throw new Error("a chip on a network keeps no state: its connections are this computer's");
    const size = mcu.serializeSize();
    const data = new Uint8Array(size);
    if (!mcu.serialize(data, size)) throw new Error('the emulator did not write it');
    const meta = Buffer.from(JSON.stringify({ fabelica: 1, nanos: mcu.clock.nanos, fw: started.fw, program: started.program, bridge: bridgeState() }) + '\n');
    const tmp = `${file}.${process.pid}.fabelica-tmp`;
    fs.writeFileSync(tmp, Buffer.concat([meta, require('zlib').deflateSync(Buffer.from(data.buffer, data.byteOffset, data.byteLength), { level: 1 })]));
    fs.renameSync(tmp, file);
    process.stdout.write('saved\n');
  } catch (e) {
    process.stdout.write(`not saved: ${String(e.message).replace(/\n/g, ' ')}\n`);
  }
};
const restoreState = (file) => {
  const buf = require('fs').readFileSync(file);
  const nl = buf.indexOf(10);
  const meta = JSON.parse(buf.subarray(0, nl).toString());
  if (meta.fabelica !== 1) throw new Error(`${file} is no chip state of this fabelica's`);
  // (a firmware rebuilt since, a C program's: its old cores and memory not run in the new one's code)
  if (meta.fw && meta.fw !== started.fw) throw new Error('its state is of another firmware (rebuilt since the snapshot)');
  // (none, a board's, as named: a board's state not taken where a program is given now, nor the other way)
  if ('program' in meta && (meta.program ?? null) !== (started.program ?? null)) throw new Error('its program or a module of it changed since the snapshot');
  // (its pins as they were: their counts and levels kept by their places in its lists)
  if (meta.bridge.ins && (String(meta.bridge.ins) !== String(ins) || String(meta.bridge.outs) !== String(outs))) throw new Error("its pins (its .mcu.json's in and out) changed since the snapshot");
  // (its own memory, 4-byte aligned from 0: a Buffer may be a slice of a shared one)
  const raw = require('zlib').inflateSync(buf.subarray(nl + 1)), data = new Uint8Array(raw.length);
  data.set(raw);
  if (!mcu.unserialize(data, data.length)) throw new Error('its state was not taken: of another firmware, or of another emulator');
  const b = meta.bridge;
  ({ state, ended, over, ran, seen, ok, eot } = b);
  early = b.early;
  pending = b.pending;
  head = 0;
  Object.assign(host, { step: b.host.step, size: b.host.size, config: b.host.config, found: b.host.found, lines: b.host.lines });
  b.host.ports.forEach((q, k) => Object.assign(host.port(k), q));
  b.level_in.forEach((v, k) => (level_in[k] = v));
  b.held_in.forEach((v, k) => (held_in[k] = v));
  b.level_loose.forEach(([p, v]) => level_loose.set(p, v));
  b.floating.forEach((p) => floating.add(p));
  b.rose.forEach((v, k) => (rose[k] = v));
  b.pulse.forEach((v, k) => (pulse[k] = { width: v.width, ended: v.ended === null ? -Infinity : v.ended }));
  // (its pins' counts of rises not taken: from 0, as a Stepper's and a sensor's counters in the model, whose
  // discrete values a run from a snapshot starts anew)
  (b.i2cAt || []).forEach((k, n) => (i2cAt[n] = k));
  // (a part's state where the part is the same, its kind at its bus and pins: one added, removed or wired
  // anew since starts afresh)
  (b.devices || []).forEach((v, k) => ((d) => d && v && v.kind === d.kind && v.bus === d.bus && String(v.pins) === String(d.pins) && (d.s = v.s))(devices[k]));
  // (its pins as the chip has them now: the counts' levels, the drive of its in pins, the record's start)
  outs.forEach((p, k) => (level[k] = mcu.gpio[p].value === 1 ? 1 : 0));
  ins.forEach((p, k) => (drive_in[k] = mcu.gpio[p].value));
  if (vcd) for (let p = 0; p < 30; p++) { const g = mcu.gpio[p]; vcd.first[p] = vcd.last[p] = (g.outputEnable ? g.outputValue : g.rawInputValue) ? 1 : 0; }
  note(`its chip goes on from its state at ${(meta.nanos / 1e9).toFixed(6)} s of its own (a snapshot's)`);
  // (a board's flash as the snapshot had it, for this run: its file, what was written since (a program
  // copied on), left as it is)
  if (FLASH && !foreign) (foreign = true), note(`its flash this run's from the snapshot; ${require('path').basename(FLASH)} is left as it is`);
  // (its displays' pictures as they are: sent at the first step, a run's record has them from its start)
  for (const d of devices) if (DEVICE[d.kind].picture) d.s.shown = true;
  // (its lines as its pins are now: a transfer under way when it was kept, its answer's timing not kept, ends;
  // a DS18B20 waits for the next reset, a conversion under way not finished)
  resumes.forEach((f) => f());
  for (const d of devices) if (d.kind === 'ds18b20') Object.assign(d.s, { mode: 'idle', tx: [], converting: false });
};
if (process.env.FABELICA_MCU_STATE) restoreState(process.env.FABELICA_MCU_STATE);
process.stdout.write('ready\n');
require('readline')
  .createInterface({ input: process.stdin })
  // (one step after the other, each to its end, whenever the lines come; its input closed:
  // fabelica's run is over, and once its last step is done, what the chip said goes out and the
  // process ends, its network's sockets with it)
  .on('close', () => steps.then(() => (saveFlash(true), writeVcd(), flush(() => process.exit(0)))))
  .on('line', (line) => (steps = steps.then(() => step(line))));
let steps = Promise.resolve();
async function step(line) {
  const w = line.split(' ');
  if (w[0] === 'save') return saveState(line.slice(5));
  if (w[0] !== 'step') return;
  ins.forEach((p, k) => {
    const v = Number(w[2 + k]) || 0; // (NaN: 0)
    // (an ADC pin's voltage converted; its digital input sees the level, as any pin's does)
    if (p >= 26 && p <= 29) mcu.adc.channelValues[p - 26] = Math.max(0, Math.min(4095, Math.round((v / VDD) * 4095)));
    // (told only when it changes: the emulator latches an edge's interrupt at each setInputValue by
    // the level, so a pin held high would raise IRQ_RISING every step, fabelica#25)
    const on = v > VDD / 2;
    if (on !== level_in[k]) (level_in[k] = on), mcu.gpio[p].setInputValue(on);
    held_in[k] = E9 && mcu.gpio[p].inputEnable && (held_in[k] ? v >= 0.8 : v > 1);
  });
  // (then each bus device's values, fabelica#16)
  let next = 2 + ins.length;
  for (const d of devices) d.v = w.slice(next, (next += DEVICE[d.kind].values)).map(Number);
  loose.forEach(loosen);
  const from = mcu.clock.nanos;
  outs.forEach((_, k) => {
    high[k] = 0;
    since[k] = from;
  });
  ins.forEach((_, k) => ((high_in[k] = 0), (low_in[k] = 0), (since_in[k] = from)));
  // (the chip's time: the model's, less the time GDB held it; held still, it is where it stands)
  if (halted()) behind = Number(w[1]) - mcu.clock.nanos;
  const target = Number(w[1]) - behind;
  // (with a network, each millisecond of the chip's: its timeouts, and the event loop's turn,
  // so that the host's answers and a resend reach the chip while a long step goes on; fabelica
  // sends the next step only once this one is answered)
  let tickAt = mcu.clock.nanos + 1e6;
  const lag = Math.max(50e6, 2 * (target - told));
  told = target;
  repull = false;
  while (mcu.clock.nanos < target && !(repull && target - mcu.clock.nanos <= lag) && !halted()) {
    const until = vnet ? Math.min(target, tickAt) : target;
    // (both cores asleep: no breakpoint to reach, the idle jump as without GDB)
    if (gdb && gdb.clients && gdb.server.breakpoints.size && !(mcu.armCore0.waiting && mcu.armCore1.waiting)) gdbStep();
    else if (!idleSkip(until)) mcu.step();
    if (head < pending.length) pump();
    if (debug && debug.head < debug.pending.length) debug.pump();
    if (vnet && mcu.clock.nanos >= tickAt) {
      tickAt = mcu.clock.nanos + 1e6;
      vnet.tick();
      await new Promise((r) => setImmediate(r));
    }
  }
  if (vnet) vnet.tick();
  // (stopped at a breakpoint within the step: the rest of it the chip stands)
  if (halted()) behind += target - mcu.clock.nanos;
  if (!ran && mcu.clock.nanos > 2e9) {
    ran = true; // (said once)
    said.push(...Buffer.from(`no MicroPython prompt after 2 s: ${script} has not run (is ${fw} MicroPython for the Pico 2, RPI_PICO2 or RPI_PICO2_W?)\n`));
  }
  const now = mcu.clock.nanos;
  const span = now - from;
  const v = outs.map((_, k) => {
    const h = high[k] + (level[k] ? now - since[k] : 0);
    return span > 0 ? (VDD * h) / span : VDD * level[k];
  });
  flush();
  const pads = ins.flatMap((p, k) => {
    driven(k, now);
    const g = mcu.gpio[p];
    // (a step of no time: as it is driven now)
    const share = (t, st) => (span > 0 ? t / span : drive_in[k] === st ? 1 : 0);
    return [pullOf(g, level_in[k]) + (held_in[k] ? 4 : 0), share(high_in[k], 1), share(low_in[k], 0), g.driveStrength];
  });
  const pulses = outs.flatMap((_, k) => [now - pulse[k].ended <= 30e6 ? pulse[k].width / 1e9 : 0, rises[k]]);
  devices.forEach((d) => DEVICE[d.kind].tick?.(d, now));
  // (each display's picture where it changed, before the numbers: fabelica#16)
  devices.forEach((d, k) => d.s.shown && DEVICE[d.kind].picture && ((d.s.shown = false), process.stdout.write(`display ${k} ${Buffer.from(DEVICE[d.kind].picture(d)).toString('hex')}\n`)));
  process.stdout.write(v.concat(pads, pulses).join(' ') + '\n');
}
