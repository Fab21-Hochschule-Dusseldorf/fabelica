"""A BMP280 on I2C: its temperature in degC and its absolute pressure in Pa, worked out from its
raw readings by its own calibration words, as its datasheet's integer formulas do."""
import struct


class BMP280:
    def __init__(self, i2c, address=0x76):
        self.i2c, self.address = i2c, address
        if i2c.readfrom_mem(address, 0xD0, 1)[0] != 0x58:  # its chip id
            raise OSError("no BMP280 at 0x%02x" % address)
        self.cal = struct.unpack("<HhhHhhhhhhhh", i2c.readfrom_mem(address, 0x88, 24))
        i2c.writeto_mem(address, 0xF4, bytes([0x27]))  # normal mode: temperature and pressure, x1

    def read(self):
        """(temperature in degC, pressure in Pa)"""
        T1, T2, T3, P1, P2, P3, P4, P5, P6, P7, P8, P9 = self.cal
        d = self.i2c.readfrom_mem(self.address, 0xF7, 6)  # pressure, then temperature: 20 bits each
        ap = (d[0] << 12) | (d[1] << 4) | (d[2] >> 4)
        at = (d[3] << 12) | (d[4] << 4) | (d[5] >> 4)
        v1 = (((at >> 3) - (T1 << 1)) * T2) >> 11
        v2 = (((((at >> 4) - T1) * ((at >> 4) - T1)) >> 12) * T3) >> 14
        fine = v1 + v2
        v1 = fine - 128000
        v2 = v1 * v1 * P6 + ((v1 * P5) << 17) + (P4 << 35)
        v1 = ((((v1 * v1 * P3) >> 8) + ((v1 * P2) << 12) + (1 << 47)) * P1) >> 33
        p = ((((1048576 - ap) << 31) - v2) * 3125) // v1
        p = ((p + ((P9 * (p >> 13) * (p >> 13)) >> 25) + ((P8 * p) >> 19)) >> 8) + (P7 << 4)
        return ((fine * 5 + 128) >> 8) / 100, p / 256
