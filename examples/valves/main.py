# Two solenoid valves on 24-V outputs: GP16 switches valve 1, whose coil has only the output's
# clamp, GP17 valve 2, with a freewheeling diode across its coil. Their end positions come back
# through 24-V inputs at GP2 and GP3. Both valves on, then off: how long each takes to close.
from machine import Pin
import time

out = [Pin(16, Pin.OUT, value=0), Pin(17, Pin.OUT, value=0)]
end = [Pin(2, Pin.IN), Pin(3, Pin.IN)]

for o in out:
    o.value(1)
time.sleep_ms(40)  # the coils' current settled (L/R 2 ms)
print("on: valve 1 %s, valve 2 %s" % tuple("open" if e.value() else "closed" for e in end))

t0 = time.ticks_us()
for o in out:
    o.value(0)
closed = [None, None]
while None in closed and time.ticks_diff(time.ticks_us(), t0) < 20000:
    for k in (0, 1):
        if closed[k] is None and not end[k].value():
            closed[k] = time.ticks_diff(time.ticks_us(), t0)
took = ["closed after %.1f ms" % (c / 1000) if c is not None else "not closed within 20 ms" for c in closed]
print("off: valve 1 %s (the output's clamp), valve 2 %s (freewheeling diode)" % tuple(took))
