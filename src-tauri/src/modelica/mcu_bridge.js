// fabelica's MCU block engine (mcu_block.rs): an RP2350 in rp2350js, stepped on a line protocol.
//   node mcu_bridge.js <rp2350js.cjs | rp2350js's dist/cjs/index.js> <firmware .uf2/.hex> <in pins> <out pins> <script.py|-> <network: nat|-> [module.py...]
// pins: GPIO numbers, comma-separated, "-" for none. It answers "ready", then each line
//   step <t_ns> <v_in...>
// runs the chip to t_ns after power-on, the inputs held over the step (an ADC pin's, GP26-GP29,
// its voltage converted; any other's a logic level, above VDD/2 high), and answers the out
// pins' mean voltages over the step. UART0 and the USB port go to stderr (fabelica: the run's log).
// With a script (MicroPython firmware): a USB host on the chip's port waits for the REPL's
// prompt, writes the modules to the chip's file system (as `mpremote cp` would) and runs the
// script over the raw REPL, as `mpremote run` does; what it prints goes to stderr. With the network "nat", a Pico 2 W's WiFi chip (rp2350js's CYW43 model) is on the
// user-mode network of mcu_net.js: 10.0.2.15 by DHCP, the gateway 10.0.2.2 this computer.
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
const { RP2350, USBCDC } = require(lib);
const VDD = 3.3;
const pins = (a) => (a === '-' ? [] : a.split(',').map(Number));
const ins = pins(insArg);
const outs = pins(outsArg);
const mcu = new RP2350({ coreArch: 'arm', loadFirmware: fw });
mcu.logger.currentLogLevel = 3;
// what the chip says, as its bytes (UTF-8 as a program prints it): collected in `said`, written
// once a step; at most 64 KB a step, the rest counted (a chip printing without end in a long
// step holds no memory without end)
const SAID_MAX = 64 * 1024;
let unsaid = 0;
const say = (b) => (said.length < SAID_MAX ? said.push(b) : unsaid++);
const flush = (then) => {
  if (unsaid) said.push(...Buffer.from(`\n(${unsaid} bytes more the chip said in this step are not shown)\n`));
  unsaid = 0;
  const b = Buffer.from(said);
  said = [];
  if (b.length) process.stderr.write(b, then);
  else if (then) then();
};
mcu.uart[0].onByte = say;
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
// The chip's USB port, with a host on it: what the chip sends there is said too (MicroPython's
// REPL; a pico-sdk firmware's stdio over USB does not enumerate in rp2350js yet). Bytes for it are fed as its FIFO has room (a host waits so).
const cdc = new USBCDC(mcu.usbCtrl);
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
// what the raw REPL runs before the program: each module written to the file system's top, in
// pieces of 1 KB (a raw REPL command is held whole in the chip's heap)
const uploads = [];
for (const m of args.slice(6)) {
  const name = JSON.stringify(require('path').basename(m));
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
let seen = '';
let ok = script ? 2 : 0; // (the bytes of "OK" still to drop)
let eot = false; // (a \x04 just came: a ">" after it is the prompt)
if (script) cdc.onDeviceConnected = () => send([13, 10]);
cdc.onSerialData = (value, length) => {
  const bytes = value.subarray(0, length);
  if (state === 'run') {
    for (const b of bytes) {
      if (ok && b === 'OK'.charCodeAt(2 - ok)) ok--;
      else if (script && b === 4) eot = true;
      else if (script && eot && b === 0x3e) eot = false;
      else (ok = 0), (eot = false), say(b);
    }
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
};
// each in pin's level as last told to the chip (none yet: told at the first step)
const level_in = ins.map(() => undefined);
// each out pin: its level, since when, and its time high in the step so far (ns)
const level = outs.map((p) => (mcu.gpio[p].value === 1 ? 1 : 0));
const since = outs.map(() => 0);
const high = outs.map(() => 0);
outs.forEach((p, k) =>
  mcu.gpio[p].addListener((s) => {
    const now = mcu.clock.nanos;
    if (level[k]) high[k] += now - since[k];
    level[k] = s === 1 ? 1 : 0;
    since[k] = now;
  })
);
process.stdout.write('ready\n');
require('readline')
  .createInterface({ input: process.stdin })
  // (one step after the other, each to its end, whenever the lines come; its input closed:
  // fabelica's run is over, and once its last step is done, what the chip said goes out and the
  // process ends, its network's sockets with it)
  .on('close', () => steps.then(() => flush(() => process.exit(0))))
  .on('line', (line) => (steps = steps.then(() => step(line))));
let steps = Promise.resolve();
async function step(line) {
  const w = line.split(' ');
  if (w[0] !== 'step') return;
  ins.forEach((p, k) => {
    const v = Number(w[2 + k]) || 0; // (NaN: 0)
    // (an ADC pin's voltage converted; its digital input sees the level, as any pin's does)
    if (p >= 26 && p <= 29) mcu.adc.channelValues[p - 26] = Math.max(0, Math.min(4095, Math.round((v / VDD) * 4095)));
    // (told only when it changes: the emulator latches an edge's interrupt at each setInputValue by
    // the level, so a pin held high would raise IRQ_RISING every step, fabelica#25)
    const on = v > VDD / 2;
    if (on !== level_in[k]) (level_in[k] = on), mcu.gpio[p].setInputValue(on);
  });
  const from = mcu.clock.nanos;
  outs.forEach((_, k) => {
    high[k] = 0;
    since[k] = from;
  });
  const target = Number(w[1]);
  // (with a network, each millisecond of the chip's: its timeouts, and the event loop's turn,
  // so that the host's answers and a resend reach the chip while a long step goes on; fabelica
  // sends the next step only once this one is answered)
  let tickAt = mcu.clock.nanos + 1e6;
  while (mcu.clock.nanos < target) {
    if (!idleSkip(vnet ? Math.min(target, tickAt) : target)) mcu.step();
    if (head < pending.length) pump();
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
  process.stdout.write(v.join(' ') + '\n');
}
