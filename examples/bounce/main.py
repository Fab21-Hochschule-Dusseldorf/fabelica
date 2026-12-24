# A push button that bounces, on GP14 (pulled up, pressed reads 0): what an interrupt on its falling
# edge sees, and what debouncing makes of it. The interrupt toggles the LED on GP15 at each edge;
# the loop counts a press once its level has held 20 ms.
from machine import Pin
import time

button = Pin(14, Pin.IN, Pin.PULL_UP)
led = Pin(15, Pin.OUT, value=0)
edges = 0


def falling(pin):
    global edges
    edges += 1
    led.toggle()  # meant as one toggle a press: a bouncing button toggles it once an edge


button.irq(trigger=Pin.IRQ_FALLING, handler=falling, hard=True)

presses = 0
last = 1
since = None
while True:
    level = button.value()
    if level != last:  # a change: it counts once it holds
        last = level
        since = time.ticks_ms()
    elif level == 0 and since is not None and time.ticks_diff(time.ticks_ms(), since) >= 20:
        presses += 1
        print("press", presses, "- edges the interrupt saw:", edges, "- LED", "on" if led.value() else "off")
        since = None
    time.sleep_ms(1)
