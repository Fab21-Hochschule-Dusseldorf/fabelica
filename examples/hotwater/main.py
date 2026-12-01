# Hot water heater: two-point control of a 10 l tank's temperature. A PT1000 in a voltage divider
# (1 kOhm from 3.3 V to GP26, the PT1000 from GP26 to ground) measures it; a relay module on GP16
# switches the 2 kW heater, a LED on GP15 shows it heating. Change SETPOINT, save: the Pico restarts.
from machine import ADC, Pin
import time

SETPOINT = 60.0    # degC
HYSTERESIS = 2.0   # K: on below SETPOINT - 1, off above SETPOINT + 1
R_REF = 1000.0     # the divider's resistor to 3.3 V, in Ohm

sensor = ADC(26)
relay = Pin(16, Pin.OUT)
lamp = Pin(15, Pin.OUT)


def temperature():
    """The PT1000's temperature in degC, from the divider's voltage (IEC 60751, above 0 degC)."""
    v = sensor.read_u16() * 3.3 / 65535
    r = R_REF * v / (3.3 - v)
    a, b = 3.9083e-3, -5.775e-7
    return (-a + (a * a - 4 * b * (1 - r / 1000)) ** 0.5) / (2 * b)


heating = False
n = 0
while True:
    t = temperature()
    if t < SETPOINT - HYSTERESIS / 2:
        heating = True
    elif t > SETPOINT + HYSTERESIS / 2:
        heating = False
    relay.value(heating)
    lamp.value(heating)
    if n % 100 == 0:  # every 10 s
        print("T = %.1f degC, heater %s" % (t, "on" if heating else "off"))
    n += 1
    time.sleep_ms(100)
