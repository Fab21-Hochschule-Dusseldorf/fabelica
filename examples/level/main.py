# Level control: a PI controller holds a tank's level. A pressure sensor at the tank's bottom
# (ratiometric: 10 % of 3.3 V at 0 bar, 90 % at 0.1 bar) on GP26 measures it, a potentiometer on
# GP27 sets it (0 to 1 m), the pump runs on a MOSFET stage driven by PWM on GP16.
from machine import ADC, PWM, Pin
import time

KP = 300.0  # % per m
TI = 60.0   # s
DT = 0.05   # s: the control cycle

sensor = ADC(26)
knob = ADC(27)
pump = PWM(Pin(16), freq=1000)


def level():
    """The level in m, from the sensor's voltage: 0.1 bar over 80 % of 3.3 V, 0.0979 bar a metre of water."""
    bar = (sensor.read_u16() / 65535 - 0.1) / 0.8 * 0.1
    return bar * 1e5 / (998 * 9.81)


integral = 0.0
n = 0
while True:
    setpoint = knob.read_u16() / 65535  # m
    e = setpoint - level()
    u = KP * e + integral
    if (u < 100 or e < 0) and (u > 0 or e > 0):  # no wind-up at the limits
        integral += KP / TI * e * DT
    u = min(max(u, 0.0), 100.0)
    pump.duty_u16(int(u * 655.35))
    if n % 40 == 0:  # every 2 s
        print("level %.3f m, set point %.3f m, pump %.0f %%" % (level(), setpoint, u))
    n += 1
    time.sleep_ms(int(DT * 1000))
