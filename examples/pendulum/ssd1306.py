"""An SSD1306 OLED on I2C: a framebuf to draw on (text, line, fill_rect, pixel, fill), show() sends it."""
import framebuf


class SSD1306_I2C(framebuf.FrameBuffer):
    def __init__(self, width, height, i2c, addr=0x3C):
        self.i2c, self.addr, self.width, self.height = i2c, addr, width, height
        self.buf = bytearray(width * height // 8)
        super().__init__(self.buf, width, height, framebuf.MONO_VLSB)
        # (off, horizontal addressing, start line 0, segments and COM scan turned: upright as mounted,
        # its height, offset 0, COM pins, clock, precharge, VCOMH, contrast, RAM shown, normal, charge pump, on)
        for c in (0xAE, 0x20, 0x00, 0x40, 0xA1, 0xA8, height - 1, 0xC8, 0xD3, 0x00, 0xDA, 0x12 if height == 64 else 0x02,
                  0xD5, 0x80, 0xD9, 0xF1, 0xDB, 0x30, 0x81, 0xFF, 0xA4, 0xA6, 0x8D, 0x14, 0xAF):
            self.command(c)
        self.fill(0)
        self.show()

    def command(self, c):
        self.i2c.writeto(self.addr, bytes((0x80, c)))

    def show(self):
        for c in (0x21, 0, self.width - 1, 0x22, 0, self.height // 8 - 1):
            self.command(c)
        self.i2c.writevto(self.addr, (b"\x40", self.buf))
