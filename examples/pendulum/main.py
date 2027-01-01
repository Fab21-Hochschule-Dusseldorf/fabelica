# A pendulum's angle from an MPU6050 at its tip (I2C1: SDA GP6, SCL GP7), drawn on an SSD1306 OLED
# (I2C0: SDA GP4, SCL GP5). The accelerometer alone gives the angle at rest, but not while it swings:
# then it feels the pendulum's own acceleration too. The gyroscope's rate, integrated, follows the
# swing; a complementary filter blends the two (mostly the gyroscope, a little of the accelerometer
# so that it does not drift away).
from machine import I2C, Pin
import math
import time
from mpu6050 import MPU6050
from ssd1306 import SSD1306_I2C

K = 0.99  # the gyroscope's share

imu = MPU6050(I2C(1, sda=Pin(6), scl=Pin(7), freq=400000))
oled = SSD1306_I2C(128, 64, I2C(0, sda=Pin(4), scl=Pin(5), freq=400000))


def tilt(ax, ay):
    """The angle from the vertical in degrees by the accelerometer: right only at rest."""
    return math.degrees(math.atan2(ay, -ax))


ax, ay, az, gx, gy, gz = imu.read()
angle = tilt(ax, ay)
last = time.ticks_us()
n = 0
while True:
    start = time.ticks_ms()
    ax, ay, az, gx, gy, gz = imu.read()
    now = time.ticks_us()
    dt, last = time.ticks_diff(now, last) / 1e6, now  # s: the cycle as it was, a picture's time in it
    acc = tilt(ax, ay)
    angle = K * (angle + gz * dt) + (1 - K) * acc
    if n % 5 == 0:  # 20 pictures a second
        oled.fill(0)
        oled.text("filter %6.1f" % angle, 0, 0)
        oled.text("accel  %6.1f" % acc, 0, 10)
        a = math.radians(angle)
        x, y = 64 + int(36 * math.sin(a)), 24 + int(36 * math.cos(a))
        oled.line(64, 24, x, y, 1)
        oled.fill_rect(x - 2, y - 2, 5, 5, 1)
        oled.show()
    if n % 50 == 0:  # every half second
        print("%.2f s: filter %.1f deg, accelerometer %.1f deg" % (time.ticks_ms() / 1000, angle, acc))
    n += 1
    time.sleep_ms(max(0, 10 - time.ticks_diff(time.ticks_ms(), start)))
