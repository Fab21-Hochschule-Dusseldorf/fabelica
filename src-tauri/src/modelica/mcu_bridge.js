// fabelica's MCU block engine (mcu_block.rs): an RP2350 in rp2350js, stepped on a line protocol.
//   node mcu_bridge.js <rp2350js.cjs | rp2350js's dist/cjs/index.js> <firmware .uf2/.hex> <in pins> <out pins> <script.py|-> <network: nat|-> [module.py...]
// pins: GPIO numbers, comma-separated, "-" for none. It answers "ready", then each line
//   step <t_ns> <v_in...> <device values...>
// runs the chip to t_ns after power-on, the inputs held over the step (an ADC pin's, GP26-GP29,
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
// build: GHI's, its debug channel the second) has the second served at the next port. Without a script, a board: its flash is kept in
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
  vnet = new VNet((frame) => mcu.cyw43.receiveFrame(frame), { now: () => mcu.clock.nanos / 1e6 });
  mcu.cyw43.network = vnet;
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
// The pins nothing in the model is at: an input of the program's there reads its pull, as on the
// board, at once when the program sets it; with none it floats and picks up the mains, 50 Hz,
// said once. The board's own pins (GP23-GP25, GP29: the power supply's, VBUS, the LED, VSYS; the
// Pico 2 W's WiFi chip) as the emulator has them.
// ponytail: an input pin of the model's takes a pull the program sets one step on, through its part
const SIO = 5;
const loose = [...Array(30).keys()].filter((p) => !ins.includes(p) && !outs.includes(p) && ![23, 24, 25, 29].includes(p));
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
const DEVICE = {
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
  max31865: {
    values: 1, i2c: false,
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
for (const n of [0, 1]) {
  const i2c = mcu.i2c[n], spi = mcu.spi[n];
  let at = null; // (the device addressed)
  if (devices.some((d) => DEVICE[d.kind].i2c && d.bus === n)) {
    i2c.onConnect = (addr, mode) => {
      at = devices.find((d) => DEVICE[d.kind].i2c && d.bus === n && DEVICE[d.kind].address(d) === addr) || null;
      if (at) DEVICE[at.kind].connect(at, mode === 1);
      i2c.completeConnect(!!at);
    };
    i2c.onWriteByte = (b) => (DEVICE[at.kind].write(at, b), i2c.completeWrite(true));
    i2c.onReadByte = () => i2c.completeRead(DEVICE[at.kind].read(at));
    i2c.onStop = () => ((at = null), i2c.completeStop());
  }
  const mine = devices.filter((d) => !DEVICE[d.kind].i2c && d.bus === n);
  if (mine.length) spi.onTransmit = (b) => {
    const d = mine.find((x) => mcu.gpio[x.pins[0]].value === 0);
    spi.completeTransmit(d ? DEVICE[d.kind].xfer(d, b) : 0);
  };
  // (its CS high: the transfer over, the next byte an address)
  for (const d of mine) mcu.gpio[d.pins[0]].addListener((s) => s === 1 && (d.s.ptr = -1));
}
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
const bridgeState = () => ({
  state, ended, over, ran, seen, ok, eot, early, pending: pending.slice(head),
  host: { step: host.step, size: host.size, config: host.config, found: host.found, lines: host.lines, ports: host.ports.map((p) => ({ in: p.in, out: p.out, waiting: p.waiting, fifo: p.fifo, comm: p.comm })) },
  level_in, held_in, level_loose: [...level_loose], floating: [...floating], rose, pulse, rises,
  devices: devices.map((d) => d.s),
});
const saveState = (file) => {
  const fs = require('fs');
  try {
    if (vnet) throw new Error("a chip on a network keeps no state: its connections are this computer's");
    const size = mcu.serializeSize();
    const data = new Uint8Array(size);
    if (!mcu.serialize(data, size)) throw new Error('the emulator did not write it');
    const meta = Buffer.from(JSON.stringify({ fabelica: 1, nanos: mcu.clock.nanos, bridge: bridgeState() }) + '\n');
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
  b.rises.forEach((v, k) => (rises[k] = v));
  (b.devices || []).forEach((v, k) => devices[k] && (devices[k].s = v));
  // (its pins as the chip has them now: the counts' levels, the drive of its in pins, the record's start)
  outs.forEach((p, k) => (level[k] = mcu.gpio[p].value === 1 ? 1 : 0));
  ins.forEach((p, k) => (drive_in[k] = mcu.gpio[p].value));
  if (vcd) for (let p = 0; p < 30; p++) { const g = mcu.gpio[p]; vcd.first[p] = vcd.last[p] = (g.outputEnable ? g.outputValue : g.rawInputValue) ? 1 : 0; }
  note(`its chip goes on from its state at ${(meta.nanos / 1e9).toFixed(6)} s of its own (a snapshot's)`);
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
  const target = Number(w[1]);
  // (with a network, each millisecond of the chip's: its timeouts, and the event loop's turn,
  // so that the host's answers and a resend reach the chip while a long step goes on; fabelica
  // sends the next step only once this one is answered)
  let tickAt = mcu.clock.nanos + 1e6;
  while (mcu.clock.nanos < target) {
    if (!idleSkip(vnet ? Math.min(target, tickAt) : target)) mcu.step();
    if (head < pending.length) pump();
    if (debug && debug.head < debug.pending.length) debug.pump();
    if (vnet && mcu.clock.nanos >= tickAt) {
      tickAt = mcu.clock.nanos + 1e6;
      vnet.tick();
      await new Promise((r) => setImmediate(r));
    }
  }
  if (vnet) vnet.tick();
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
  process.stdout.write(v.concat(pads, pulses).join(' ') + '\n');
}
