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
    """The PT1000's temperature in degC, from the divider's voltage (IEC 60751, above 0 degC);
    None for a voltage no PT1000 gives: shorted (near 0 V) or open (near 3.3 V)."""
    v = sensor.read_u16() * 3.3 / 65535
    if not 0.1 < v < 3.2:
        return None
    r = R_REF * v / (3.3 - v)
    a, b = 3.9083e-3, -5.775e-7
    d = a * a - 4 * b * (1 - r / 1000)
    return (-a + d ** 0.5) / (2 * b) if d >= 0 else None


heating = False
n = 0
while True:
    t = temperature()
    if t is None or not -50 < t < 150:  # the sensor failed: the heater off, never left on
        heating = False
        if n % 100 == 0:
            print("sensor fault: heater off")
    elif t < SETPOINT - HYSTERESIS / 2:
        heating = True
    elif t > SETPOINT + HYSTERESIS / 2:
        heating = False
    relay.value(heating)
    lamp.value(heating)
    if n % 100 == 0 and t is not None:  # every 10 s
        print("T = %.1f degC, heater %s" % (t, "on" if heating else "off"))
    n += 1
    time.sleep_ms(100)
