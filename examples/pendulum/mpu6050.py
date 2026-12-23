"""An MPU6050 on I2C: its acceleration in m/s2 and its rates in deg/s, at +-2 g and +-500 deg/s."""
import struct


class MPU6050:
    def __init__(self, i2c, address=0x68):
        self.i2c, self.address = i2c, address
        if i2c.readfrom_mem(address, 0x75, 1)[0] != 0x68:  # WHO_AM_I
            raise OSError("no MPU6050 at 0x%02x" % address)
        i2c.writeto_mem(address, 0x6B, b"\x00")  # awake
        i2c.writeto_mem(address, 0x1B, b"\x08\x00")  # GYRO_CONFIG +-500 deg/s, ACCEL_CONFIG +-2 g

    def read(self):
        """(ax, ay, az in m/s2; gx, gy, gz in deg/s)"""
        ax, ay, az, _, gx, gy, gz = struct.unpack(">hhhhhhh", self.i2c.readfrom_mem(self.address, 0x3B, 14))
        g = 9.80665 / 16384
        return ax * g, ay * g, az * g, gx / 65.5, gy / 65.5, gz / 65.5
