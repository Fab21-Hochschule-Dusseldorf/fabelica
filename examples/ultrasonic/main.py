# An ultrasonic sensor's Trig on GP16, its Echo on GP17: every 50 ms a pulse of 10 us, then the echo's
# length in us, 58 a cm; the distance shown on a servo at GP18 as a gauge, 0 to 100 cm over 0 to 180
# degrees (its pulses 1 to 2 ms).
from machine import Pin, PWM, time_pulse_us
import time

trig = Pin(16, Pin.OUT, value=0)
echo = Pin(17, Pin.IN)
gauge = PWM(Pin(18), freq=50, duty_ns=1000000)

while True:
    trig.value(1)
    time.sleep_us(10)
    trig.value(0)
    us = time_pulse_us(echo, 1, 30000)
    cm = us / 58 if us > 0 else 0
    gauge.duty_ns(int(1000000 + min(cm, 100) * 10000))
    print("%.1f cm" % cm)
    time.sleep_ms(50)
