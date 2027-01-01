# The LED dimmer of fabelica's example PicoLedDimmerC, for the Pico 2 (its Arm cores).
# Build it in VS Code with the Raspberry Pi Pico extension (Import Project: this folder), or by hand:
#   cmake -S . -B build -DPICO_SDK_PATH=<pico-sdk 2.x with its submodules> && cmake --build build
# Each build copies dimmer_c.uf2 and dimmer_c.elf beside this file: the MCU block runs the .uf2 and
# restarts its chip with each new one, a debugger takes the symbols from the .elf.
cmake_minimum_required(VERSION 3.13)
set(PICO_BOARD pico2)
include(pico_sdk_import.cmake)
project(dimmer_c C CXX ASM)
pico_sdk_init()
add_executable(dimmer_c main.c)
target_link_libraries(dimmer_c pico_stdlib hardware_adc hardware_pwm)
pico_enable_stdio_usb(dimmer_c 1)
pico_enable_stdio_uart(dimmer_c 0)
# (what it prints at its start waits for the computer's terminal, at most a second: not lost before it)
target_compile_definitions(dimmer_c PRIVATE PICO_STDIO_USB_CONNECT_WAIT_TIMEOUT_MS=1000)
pico_add_extra_outputs(dimmer_c)
add_custom_command(TARGET dimmer_c POST_BUILD
  COMMAND ${CMAKE_COMMAND} -E copy $<TARGET_FILE_DIR:dimmer_c>/dimmer_c.uf2 $<TARGET_FILE:dimmer_c> ${CMAKE_CURRENT_SOURCE_DIR})
