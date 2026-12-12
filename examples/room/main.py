# Room temperature: a PI controller sets a radiator's valve by a hobby servo. A 10 kOhm NTC
# (B 3950) in a divider (10 kOhm from 3.3 V to GP26, the NTC from GP26 to ground) measures the
# room, a potentiometer on GP27 sets the set point (15 to 25 degC), the servo's PWM on GP16 turns
# the valve: 0 degrees closed, 180 open. The outside temperature comes from a 4-20 mA transmitter
# (-20 to 40 degC) across a 150 Ohm shunt on GP28: what the room loses to it is fed forward.
from machine import ADC, PWM, Pin
import math
import time

KP = 25.0   # % per K
TI = 600.0  # s
KFF = 3.0   # % per K the room is above the outside: the valve the loss asks for
DT = 1.0    # s: the control cycle

sensor = ADC(26)
knob = ADC(27)
loop = ADC(28)
servo = PWM(Pin(16), freq=50)  # 20 ms: pulses of 1 ms (0 degrees) to 2 ms (180)


def temperature():
    """The NTC's temperature in degC, from the divider's voltage (the Beta formula)."""
    x = min(max(sensor.read_u16() / 65535, 0.001), 0.999)  # its voltage over 3.3 V (a short or an open: the ends)
    r = 10000 * x / (1 - x)
    return 1 / (math.log(r / 10000) / 3950 + 1 / 298.15) - 273.15


def outside():
    """The outside temperature in degC, from the loop's current: 4 to 20 mA over -20 to 40 degC."""
    ma = loop.read_u16() * 3.3 / 65535 / 150 * 1000
    return -20 + 60 * (ma - 4) / 16


def valve(percent):
    """The valve's opening by the servo: its pulse from 1 to 2 ms over 0 to 100 %."""
    pulse = 0.001 + 0.001 * percent / 100  # s
    servo.duty_u16(int(pulse / 0.020 * 65535))


integral = 0.0
n = 0
while True:
    setpoint = 15 + 10 * knob.read_u16() / 65535
    t = temperature()
    e = setpoint - t
    u = KP * e + integral + KFF * (setpoint - outside())
    if (u < 100 or e < 0) and (u > 0 or e > 0):  # no wind-up at the limits
        integral += KP / TI * e * DT
    u = min(max(u, 0.0), 100.0)
    valve(u)
    if n % 60 == 0:  # every minute
        print("room %.1f degC, set point %.1f degC, outside %.1f degC, valve %.0f %%" % (t, setpoint, outside(), u))
    n += 1
    time.sleep(DT)
