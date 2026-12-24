# Two temperature sensors on two buses: a BMP280 on I2C0 (SDA GP4, SCL GP5) and a PT1000 through
# a MAX31865 on SPI1 (SCK GP10, MOSI GP11, MISO GP12, CS GP13), both in the same room. A PI
# controller holds the room at 21 degC by an electric heater's PWM on GP16, on the BMP280's
# temperature; where the two sensors differ by more than 1 K, the heater goes off: one of them
# is wrong (a plausibility check).
from machine import I2C, SPI, PWM, Pin
import time
from bmp280 import BMP280
from max31865 import MAX31865

SETPOINT = 21.0  # degC
KP = 30.0  # % per K
TI = 900.0  # s
DT = 1.0  # s: the control cycle
LIMIT = 1.0  # K: the sensors' largest difference

i2c = I2C(0, sda=Pin(4), scl=Pin(5), freq=400000)
print("I2C devices:", [hex(a) for a in i2c.scan()])
air = BMP280(i2c)
rtd = MAX31865(SPI(1, baudrate=1000000, polarity=0, phase=1, sck=Pin(10), mosi=Pin(11), miso=Pin(12)), Pin(13))
heater = PWM(Pin(16), freq=10)

integral = 0.0
n = 0
while True:
    t, p = air.read()
    t2 = rtd.temperature()
    e = SETPOINT - t
    u = KP * e + integral
    if (u < 100 or e < 0) and (u > 0 or e > 0):  # no wind-up at the limits
        integral += KP / TI * e * DT
    u = min(max(u, 0.0), 100.0)
    plausible = abs(t - t2) <= LIMIT
    heater.duty_u16(int(u / 100 * 65535) if plausible else 0)
    if n % 120 == 0 or not plausible:  # every two minutes, and each time they disagree
        print("BMP280 %.2f degC %.1f hPa, PT1000 %.2f degC, heater %.0f %%%s" % (t, p / 100, t2, u if plausible else 0, "" if plausible else ": sensors disagree, heater off"))
    n += 1
    time.sleep(DT)
