# Four push buttons, four ways to give their pins a level while released. An interrupt on each
# counts its presses; once a second the program says how many it counted.
#   GP10: to ground, the pin's own pull-up (Pin.PULL_UP): released 1, pressed 0
#   GP11: to ground, the pull-up forgotten: released, the pin floats and picks up the mains
#   GP12: to 3.3 V, the pin's own pull-down (Pin.PULL_DOWN): released 0, pressed 1
#   GP13: to ground, a 10 kOhm pull-up on the board instead of the pin's own
from machine import Pin
import time

buttons = [
    ("GP10", Pin(10, Pin.IN, Pin.PULL_UP), Pin.IRQ_FALLING),
    ("GP11", Pin(11, Pin.IN), Pin.IRQ_FALLING),  # Pin.PULL_UP forgotten
    ("GP12", Pin(12, Pin.IN, Pin.PULL_DOWN), Pin.IRQ_RISING),  # pressed: high
    ("GP13", Pin(13, Pin.IN), Pin.IRQ_FALLING),  # pulled up on the board
]
presses = [0] * len(buttons)


def counter(k):
    def count(pin):
        presses[k] += 1
    return count


for k, (name, pin, edge) in enumerate(buttons):
    pin.irq(trigger=edge, handler=counter(k))

while True:
    time.sleep(1)
    print(", ".join("%s %d" % (b[0], n) for b, n in zip(buttons, presses)), "presses counted")
