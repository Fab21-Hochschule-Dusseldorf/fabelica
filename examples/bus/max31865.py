"""A MAX31865 on SPI: its RTD's resistance by a 1-shot conversion, and its temperature after
IEC 60751 (a PT1000 with a 4300 Ohm reference on its board; a PT100: r0=100, rref=430)."""
import math
import time

A, B = 3.9083e-3, -5.775e-7


class MAX31865:
    def __init__(self, spi, cs, r0=1000.0, rref=4300.0):
        self.spi, self.cs, self.r0, self.rref = spi, cs, r0, rref
        cs.init(cs.OUT, value=1)

    def _write(self, reg, value):
        self.cs(0)
        self.spi.write(bytes([0x80 | reg, value]))
        self.cs(1)

    def _read(self, reg, n):
        self.cs(0)
        self.spi.write(bytes([reg]))
        b = self.spi.read(n)
        self.cs(1)
        return b

    def resistance(self):
        """Its RTD's resistance in Ohm: 15 bits of R/RRef."""
        self._write(0, 0x80)  # the bias on
        time.sleep_ms(10)
        self._write(0, 0xA0)  # a 1-shot conversion
        time.sleep_ms(65)
        b = self._read(1, 2)
        self._write(0, 0x00)  # the bias off: no self-heating
        return (((b[0] << 8) | b[1]) >> 1) / 32768 * self.rref

    def temperature(self):
        """Its RTD's temperature in degC (0 degC and above: Callendar-Van Dusen solved for T)."""
        return (-A + math.sqrt(A * A - 4 * B * (1 - self.resistance() / self.r0))) / (2 * B)
