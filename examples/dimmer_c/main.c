// The LED dimmer of the example PicoLedDimmer in C, with the pico-sdk: the potentiometer at GP26
// (ADC0) sets the brightness of the LED at GP15 by PWM (1 kHz), the push button at GP14 (to ground,
// the pin's own pull-up: pressed reads 0) switches it off and on. What it does goes out over USB:
// printf with pico_enable_stdio_usb, in fabelica's Log. Its .uf2 holds the pico-sdk and TinyUSB: LICENSES.txt.
#include <stdio.h>
#include "pico/stdlib.h"
#include "hardware/adc.h"
#include "hardware/pwm.h"

#define KNOB 26
#define BUTTON 14
#define LED 15
#define TOP 49999 // 150 MHz / 3 / 50000: 1 kHz

// A falling edge of the button's pin: pressed (before: the level at the last call)
static bool pressed(bool level, bool *before) {
    bool edge = *before && !level;
    *before = level;
    return edge;
}

int main(void) {
    stdio_init_all();
    adc_init();
    adc_gpio_init(KNOB);
    adc_select_input(0);
    gpio_init(BUTTON);
    gpio_set_dir(BUTTON, GPIO_IN);
    gpio_pull_up(BUTTON);
    gpio_set_function(LED, GPIO_FUNC_PWM);
    uint slice = pwm_gpio_to_slice_num(LED);
    pwm_set_clkdiv(slice, 3.0f);
    pwm_set_wrap(slice, TOP);
    pwm_set_enabled(slice, true);
    printf("dimmer in C: the knob on GP26, the button on GP14, the LED on GP15\n");
    bool on = true;
    bool before = gpio_get(BUTTON);
    while (true) {
        if (pressed(gpio_get(BUTTON), &before)) {
            on = !on;
            printf("LED %s\n", on ? "on" : "off");
        }
        uint32_t knob = adc_read(); // 12 bits
        pwm_set_gpio_level(LED, on ? knob * (TOP + 1) / 4096 : 0);
        sleep_ms(20);
    }
}
