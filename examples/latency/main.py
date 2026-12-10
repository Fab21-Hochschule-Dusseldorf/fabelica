# Latency and jitter of a pin interrupt: one signal at GP14 and GP13 (a pin has one interrupt routine);
# GP15 follows GP14 from a hard interrupt routine, GP16 follows GP13 from a soft one, while the main
# loop makes garbage for the collector. The run records the pins as a logic analyzer does
# (LatencyPico.mcu.json "vcd": true): open pico.vcd in PulseView and measure from each edge of the
# signal to the edge that follows it on GP15 and GP16.
from machine import Pin
import time

hard_in = Pin(14, Pin.IN)
soft_in = Pin(13, Pin.IN)
hard_out = Pin(15, Pin.OUT, value=0)
soft_out = Pin(16, Pin.OUT, value=0)


def hard(pin):
    hard_out.value(pin.value())  # no memory taken: allowed in a hard routine


def soft(pin):
    soft_out.value(pin.value())  # run later, between two steps of the program


hard_in.irq(trigger=Pin.IRQ_RISING | Pin.IRQ_FALLING, handler=hard, hard=True)
soft_in.irq(trigger=Pin.IRQ_RISING | Pin.IRQ_FALLING, handler=soft, hard=False)
print("following the signal")
while True:
    junk = [bytearray(100) for _ in range(50)]  # garbage: now and then the collector runs
