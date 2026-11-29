#include "controller_wire.h"

neume_controller::Decoder decoder;
neume_controller::Lease lease;

void setup() {
  pinMode(LED_BUILTIN, OUTPUT);
  digitalWrite(LED_BUILTIN, LOW);
  Serial.begin(115200);
}

void loop() {
  const uint32_t now = millis();
  lease.poll(now);
  if (!Serial) {
    lease.clear();
    decoder = {};
    digitalWrite(LED_BUILTIN, LOW);
    return;
  }
  for (uint8_t budget = 0; budget < 48 && Serial.available() > 0; ++budget) {
    const int byte = Serial.read();
    neume_controller::Message message = {};
    if (byte < 0 || !decoder.push(static_cast<uint8_t>(byte), message)) continue;
    if (lease.accept(message, now) &&
        Serial.availableForWrite() >= static_cast<int>(neume_controller::packet_size + 1)) {
      uint8_t response[neume_controller::packet_size] = {};
      neume_controller::encode({neume_controller::ack, message.session, message.sequence, message.kind}, response);
      Serial.write(response, sizeof(response));
      Serial.write(static_cast<uint8_t>(0));
      Serial.flush();
    }
  }
  digitalWrite(LED_BUILTIN, lease.lit() ? HIGH : LOW);
}
