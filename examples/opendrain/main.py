# Two pins on one line, each an open drain: either pulls the line to ground, neither drives it
# high; a 4.7 kOhm pull-up on the board does. The line reads 1 only while both let go: a wired
# AND, as each line of I2C is.
from machine import Pin
import time

a = Pin(14, Pin.OPEN_DRAIN, value=1)
b = Pin(15, Pin.OPEN_DRAIN, value=1)
for va, vb in ((1, 1), (0, 1), (1, 0), (0, 0), (1, 1)):
    a.value(va)
    b.value(vb)
    time.sleep_ms(100)
    print("GP14 %d, GP15 %d: the line reads %d" % (va, vb, a.value()))  # an open drain reads its line
