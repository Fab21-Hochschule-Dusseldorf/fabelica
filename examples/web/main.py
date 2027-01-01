# A web page on the Pico 2 W: the knob at GP26 and the LED at GP15 in the browser, at
# http://localhost:8080 while the diagram runs (its block forwards this computer's port 8080 to
# the chip's port 80). The knob dims the LED by PWM, the page switches it on and off.
import network, select, socket, time
from machine import ADC, PWM, Pin

knob = ADC(26)
led = PWM(Pin(15), freq=1000)
on = True

w = network.WLAN(network.STA_IF)
w.active(True)
w.connect("fabelica", "any password")
while not w.isconnected():
    time.sleep_ms(50)
print("on the network as", w.ifconfig()[0])

server = socket.socket()
server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
server.bind(("0.0.0.0", 80))
server.listen(2)
poll = select.poll()
poll.register(server, select.POLLIN)


def page():
    percent = knob.read_u16() * 100 // 65535
    return (
        "<!DOCTYPE html><html><head><meta name='viewport' content='width=device-width'>"
        "<meta http-equiv='refresh' content='2'><title>Pico 2 W</title></head><body>"
        "<h1>Pico 2 W</h1><p>Knob: %d %%</p><p>LED: %s</p>"
        "<p><a href='/on'>on</a> | <a href='/off'>off</a></p></body></html>" % (percent, "on" if on else "off")
    )


while True:
    led.duty_u16(knob.read_u16() if on else 0)
    # (a browser's request, waited for 20 ms at most: the LED follows the knob meanwhile)
    if poll.poll(20):
        client, addr = server.accept()
        request = client.recv(512).split(b" ")
        path = request[1] if len(request) > 2 else b"/"
        if path in (b"/on", b"/off"):
            on = path == b"/on"
            print("LED", "on" if on else "off", "from", addr[0])
        client.send(b"HTTP/1.0 200 OK\r\nContent-Type: text/html\r\n\r\n" + page().encode())
        client.close()
