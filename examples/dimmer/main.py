# Hello Pico: a LED on GP15, dimmed by a potentiometer on GP26 (ADC0), switched on and off by a
# push button on GP14 (to ground, with the pin's own pull-up: pressed reads 0).
from machine import ADC, PWM, Pin
import time

knob = ADC(26)
button = Pin(14, Pin.IN, Pin.PULL_UP)
led = PWM(Pin(15), freq=1000)  # 1 kHz: the LED's brightness is the duty

on = True
before = button.value()
while True:
    now = button.value()
    if before == 1 and now == 0:  # pressed: a falling edge
        on = not on
        print("LED", "on" if on else "off")
    before = now
    led.duty_u16(knob.read_u16() if on else 0)  # the knob's 0..65535 as the duty
    time.sleep_ms(20)
