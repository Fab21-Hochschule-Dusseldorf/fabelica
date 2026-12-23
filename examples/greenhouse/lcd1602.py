"""An LCD1602 behind a PCF8574 on I2C (P0 RS, P2 E, P3 the backlight, P4-P7 D4-D7), in 4-bit mode."""
import time


class LCD1602:
    def __init__(self, i2c, address=0x27):
        self.i2c, self.address = i2c, address
        for n in (3, 3, 3, 2):  # into 4-bit mode, as its datasheet's initialization by instruction
            self._nibble(n, 0)
            time.sleep_ms(5)
        for c in (0x28, 0x0C, 0x01, 0x06):  # 2 lines, display on, clear, entry to the right
            self._byte(c, 0)
            time.sleep_ms(2)

    def _nibble(self, n, rs):
        b = (n << 4) | 0x08 | rs  # its backlight on
        self.i2c.writeto(self.address, bytes((b | 0x04, b)))  # E high, then low: taken as it falls

    def _byte(self, v, rs):
        self._nibble(v >> 4, rs)
        self._nibble(v & 0x0F, rs)

    def move(self, col, row):
        self._byte(0x80 | (0x40 * row + col), 0)

    def write(self, text):
        for ch in text:
            self._byte(ord(ch), 1)
