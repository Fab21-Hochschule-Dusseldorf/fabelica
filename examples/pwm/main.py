# PWM on GP15 into an RC low pass (1 kOhm, 1 uF, its time constant 1 ms), its voltage read back at
# GP26 (ADC0): the ripple shrinks as the PWM's frequency rises against the time constant, the mean
# stays the duty times 3.3 V.
from machine import ADC, PWM, Pin
import time

adc = ADC(26)
pwm = PWM(Pin(15), freq=1000, duty_u16=32768)

for f in (1000, 10000):
    pwm.freq(f)
    pwm.duty_u16(32768)  # 50 %
    time.sleep_ms(250)  # the RC settled
    lo, hi = 3.3, 0.0
    for _ in range(300):
        v = adc.read_u16() * 3.3 / 65535
        lo, hi = min(lo, v), max(hi, v)
    print("PWM %d Hz: the RC's voltage %.2f to %.2f V" % (f, lo, hi))
