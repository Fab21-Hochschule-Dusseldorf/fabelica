// fabelica's MCU block engine (mcu_block.rs): an RP2350 in rp2350js, stepped on a line protocol.
//   node mcu_bridge.js <rp2350js dist/cjs/index.js> <firmware .uf2/.hex> <in pins> <out pins> <script.py|-> <network: nat|->
// pins: GPIO numbers, comma-separated, "-" for none. It answers "ready", then each line
//   step <t_ns> <v_in...>
// runs the chip to t_ns after power-on, the inputs held over the step (an ADC pin's, GP26-GP29,
// its voltage converted; any other's a logic level, above VDD/2 high), and answers the out
// pins' mean voltages over the step. UART0 goes to stderr.
// With a script (MicroPython firmware): a USB host on the chip's port waits for the REPL's
// prompt and runs the script over the raw REPL, as `mpremote run` does; what it prints goes
// to stderr. With the network "nat", a Pico 2 W's WiFi chip (rp2350js's CYW43 model) is on the
// user-mode network of mcu_net.js: 10.0.2.15 by DHCP, the gateway 10.0.2.2 this computer.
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
mcu.uart[0].onByte = (b) => process.stderr.write(String.fromCharCode(b));
if (args[5] === 'nat') {
  const { VNet } = require('./mcu_net.js');
  mcu.cyw43.fakeDhcp = false;
  mcu.cyw43.network = new VNet((frame) => mcu.cyw43.receiveFrame(frame));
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
// bytes for the chip's USB port, fed as its FIFO to the device has room (a host waits so too)
const pending = [];
let cdc = null;
const pump = () => {
  while (pending.length && !cdc.txFIFO.full) cdc.sendSerialByte(pending.shift());
};
if (script) {
  const code = require('fs').readFileSync(script);
  cdc = new USBCDC(mcu.usbCtrl);
  const send = (bytes) => {
    pending.push(...bytes);
    pump();
  };
  let seen = '';
  let state = 'boot'; // boot: until ">>> "; raw: until the raw REPL's ">"; run: its output to stderr
  cdc.onDeviceConnected = () => send([13, 10]);
  cdc.onSerialData = (value, length) => {
    const text = Buffer.from(value.subarray(0, length)).toString('latin1');
    if (state === 'run') {
      // (the raw REPL's frame: "OK", the output, \x04, an exception's text, \x04, ">")
      process.stderr.write(text.replace(/^OK/, '').replace(/\x04+>?/g, ''));
      return;
    }
    seen += text;
    if (state === 'boot' && seen.includes('>>> ')) {
      seen = '';
      state = 'raw';
      send([1]); // Ctrl-A: raw REPL
    } else if (state === 'raw' && seen.includes('CTRL-B to exit\r\n>')) {
      state = 'run';
      send([...code, 4]); // the script, Ctrl-D: run it
    }
  };
}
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
  .on('line', (line) => {
    const w = line.split(' ');
    if (w[0] !== 'step') return;
    ins.forEach((p, k) => {
      const v = Number(w[2 + k]);
      if (p >= 26 && p <= 29) mcu.adc.channelValues[p - 26] = Math.max(0, Math.min(4095, Math.round((v / VDD) * 4095)));
      else mcu.gpio[p].setInputValue(v > VDD / 2);
    });
    const from = mcu.clock.nanos;
    outs.forEach((_, k) => {
      high[k] = 0;
      since[k] = from;
    });
    const target = Number(w[1]);
    while (mcu.clock.nanos < target) {
      if (!idleSkip(target)) mcu.step();
      if (pending.length) pump();
    }
    const now = mcu.clock.nanos;
    const span = now - from;
    const v = outs.map((_, k) => {
      const h = high[k] + (level[k] ? now - since[k] : 0);
      return span > 0 ? (VDD * h) / span : VDD * level[k];
    });
    process.stdout.write(v.join(' ') + '\n');
  });
