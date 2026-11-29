#include <MIDIUSB.h>

constexpr uint8_t BUTTON = 2;
constexpr uint8_t BUTTON_NOTE = 60;
constexpr uint8_t STATUS_CC = 80;
constexpr uint8_t KNOB_PINS[] = {A0, A1};
constexpr uint8_t KNOB_CC[] = {74, 71};
constexpr uint32_t SCAN_MS = 5;
constexpr uint32_t DEBOUNCE_MS = 20;
constexpr uint32_t STATUS_LEASE_MS = 250;

uint16_t filtered[] = {0, 0};
uint8_t sent[] = {255, 255};
bool raw_pressed = false;
bool pressed = false;
bool lit = false;
uint32_t raw_since = 0;
uint32_t scanned = 0;
uint32_t status_at = 0;

void send_channel(uint8_t status, uint8_t key, uint8_t value) {
  MidiUSB.sendMIDI({static_cast<uint8_t>(status >> 4), status, key, value});
}

void set_status(bool on, uint32_t now) {
  digitalWrite(LED_BUILTIN, on ? HIGH : LOW);
  lit = on;
  status_at = now;
}

void setup() {
  pinMode(BUTTON, INPUT_PULLUP);
  pinMode(LED_BUILTIN, OUTPUT);
  digitalWrite(LED_BUILTIN, LOW);
  for (uint8_t index = 0; index < 2; ++index) {
    filtered[index] = analogRead(KNOB_PINS[index]);
  }
}

void loop() {
  const uint32_t now = millis();
  for (uint8_t budget = 0; budget < 8; ++budget) {
    const midiEventPacket_t packet = MidiUSB.read();
    if (packet.header == 0) break;
    if (packet.header != 0x0b || packet.byte1 != 0xb0) continue;
    if (packet.byte2 == STATUS_CC && packet.byte3 < 128) {
      set_status(packet.byte3 >= 64, now);
    } else if (packet.byte2 == 120 || packet.byte2 == 123) {
      set_status(false, now);
    }
  }
  if (lit && now - status_at >= STATUS_LEASE_MS) set_status(false, now);

  const bool sample = digitalRead(BUTTON) == LOW;
  if (sample != raw_pressed) {
    raw_pressed = sample;
    raw_since = now;
  }
  bool pending = false;
  if (pressed != raw_pressed && now - raw_since >= DEBOUNCE_MS) {
    pressed = raw_pressed;
    send_channel(pressed ? 0x90 : 0x80, BUTTON_NOTE, pressed ? 100 : 0);
    pending = true;
  }
  if (now - scanned >= SCAN_MS) {
    scanned = now;
    for (uint8_t index = 0; index < 2; ++index) {
      const uint16_t reading = analogRead(KNOB_PINS[index]);
      filtered[index] = (3 * filtered[index] + reading + (reading >= filtered[index] ? 3 : 0)) / 4;
      const uint8_t value = filtered[index] >> 3;
      const int delta = static_cast<int>(value) - sent[index];
      if (value != sent[index] && (value == 0 || value == 127 || delta >= 2 || delta <= -2)) {
        send_channel(0xb0, KNOB_CC[index], value);
        sent[index] = value;
        pending = true;
      }
    }
  }
  if (pending) MidiUSB.flush();
}
