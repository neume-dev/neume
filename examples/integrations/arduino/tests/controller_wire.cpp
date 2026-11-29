#include "../MinimaController/controller_wire.h"

#include <cassert>

using namespace neume_controller;

int main() {
  const Message command{led, UINT64_C(0xf100006cabef5507), 256, 1};
  uint8_t packet[packet_size];
  encode(command, packet);
  Decoder decoder;
  Message result{};
  for (auto byte : packet) {
    assert(byte != 0);
    assert(!decoder.push(byte, result));
  }
  assert(decoder.push(0, result));
  assert(result.kind == command.kind && result.session == command.session);
  assert(result.sequence == command.sequence && result.value == command.value);

  for (auto byte : packet) assert(!decoder.push(byte, result));
  assert(!decoder.push(42, result));
  assert(!decoder.push(0, result));
  packet[packet_size - 1] ^= 128;
  for (auto byte : packet) assert(!decoder.push(byte, result));
  assert(!decoder.push(0, result));
  encode(command, packet);
  for (auto byte : packet) assert(!decoder.push(byte, result));
  assert(decoder.push(0, result));

  Lease lease;
  assert(!lease.accept({arm, 5, 1, 0}, 0));
  assert(lease.accept({hello, 5, 0, 0}, 0));
  assert(!lease.accept({hello, 6, 0, 0}, 1));
  assert(!lease.accept({led, 5, 1, 1}, 1));
  assert(lease.accept({arm, 5, 1, 0}, 1));
  assert(!lease.accept({led, 5, 3, 1}, 2));
  assert(!lease.accept({led, 6, 2, 1}, 2));
  assert(lease.accept({led, 5, 2, 1}, 2));
  assert(lease.lit());
  assert(!lease.accept({led, 5, 2, 0}, 200));
  assert(lease.accept({led, 5, 2, 1}, 200));
  lease.poll(252);
  assert(!lease.lit());
  assert(!lease.accept({hello, 5, 0, 0}, 253));

  // Elapsed time is valid across a wrap of the hardware tick counter.
  const auto near_wrap = UINT32_MAX - 100;
  assert(lease.accept({hello, 6, 0, 0}, near_wrap));
  assert(lease.accept({arm, 6, 1, 0}, near_wrap));
  assert(lease.accept({led, 6, 2, 1}, near_wrap));
  lease.poll(148);
  assert(lease.lit());
  lease.poll(149);
  assert(!lease.lit());

  assert(lease.accept({hello, 7, 0, 0}, 150));
  assert(lease.accept({arm, 7, 1, 0}, 150));
  assert(lease.accept({led, 7, 2, 1}, 150));
  assert(lease.accept({stop, 7, 3, 0}, 151));
  assert(!lease.lit());
  assert(!lease.accept({led, 7, 4, 1}, 152));
}
