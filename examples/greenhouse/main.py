# A greenhouse monitor: a DHT22 measures the air (temperature and humidity) on GP17, a DS18B20 probe
# the soil on GP16 (1-Wire), an LCD1602 on I2C1 (SDA GP26, SCL GP27) shows both, and eight WS2812
# LEDs on GP18 the air's temperature as a bar, a LED each 5 degC, from blue to red; every 10 s.
from machine import I2C, Pin
import dht
import ds18x20
import neopixel
import onewire
import time
from lcd1602 import LCD1602

air = dht.DHT22(Pin(17))
probe = ds18x20.DS18X20(onewire.OneWire(Pin(16)))
soil = probe.scan()[0]  # its ROM: the one probe on the line
lcd = LCD1602(I2C(1, sda=Pin(26), scl=Pin(27), freq=100000))
bar = neopixel.NeoPixel(Pin(18), 8)
n = 0
while True:
    probe.convert_temp()
    time.sleep_ms(750)  # a conversion of 12 bits
    t_soil = probe.read_temp(soil)
    air.measure()
    t, rh = air.temperature(), air.humidity()
    lcd.move(0, 0)
    lcd.write("Air %5.1f\xdfC %3d%%" % (t, round(rh)))
    lcd.move(0, 1)
    lcd.write("Soil %5.1f\xdfC    " % t_soil)
    lit = max(0, min(8, round(t / 5)))
    for k in range(8):
        bar[k] = (30 + 30 * k, 0, 240 - 30 * k) if k < lit else (0, 0, 0)
    bar.write()
    if n % 6 == 0:  # every minute
        print("air %.1f degC %d %%, soil %.2f degC" % (t, round(rh), t_soil))
    n += 1
    time.sleep_ms(8500)  # the rest of 10 s: the conversion and the DHT22 take some 1.1 s
