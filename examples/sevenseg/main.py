# A seven-segment digit, common cathode, its segments a to g at GP0 to GP6 and its decimal point at
# GP7, each through its resistor: a countdown from 9 to 0, a digit a second, then again. The point is
# a PWM of 1 kHz at a quarter of its duty: it shows a quarter as bright.
from machine import PWM, Pin
import time

# (the digits' segments a to g, a the lowest bit)
DIGITS = (0x3F, 0x06, 0x5B, 0x4F, 0x66, 0x6D, 0x7D, 0x07, 0x7F, 0x6F)
segments = [Pin(n, Pin.OUT, value=0) for n in range(7)]
point = PWM(Pin(7), freq=1000, duty_u16=65535 // 4)


def show(d):
    for k, pin in enumerate(segments):
        pin.value((DIGITS[d] >> k) & 1)


while True:
    for d in range(9, -1, -1):
        show(d)
        time.sleep(1)
