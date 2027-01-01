# A stepper driver's STEP on GP2 and DIR on GP3: a turn forwards at 400 steps a second; a turn back
# at 2000 a second at once, too fast to start at: the motor loses steps; a turn forwards with a ramp
# from 400 to 2000 a second: it follows.
from machine import Pin
import time

step = Pin(2, Pin.OUT, value=0)
direction = Pin(3, Pin.OUT, value=1)


def turn(forwards, gaps):
    direction.value(1 if forwards else 0)
    time.sleep_us(50)  # DIR set before the first edge, as a driver wants
    for gap in gaps:
        step.value(1)
        time.sleep_us(5)
        step.value(0)
        time.sleep_us(gap)


turn(True, [2500] * 200)
time.sleep_ms(100)
turn(False, [500] * 200)
time.sleep_ms(100)
turn(True, [int(2500 - 2000 * min(k, 100) / 100) for k in range(200)])
print("three turns sent")
