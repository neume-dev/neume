#include "../voice_bank.h"

#include <cassert>

int main() {
  VoiceBank bank;
  bank.prepare();
  float left, right;
  bank.sample(left, right);
  assert(left == 0 && right == 0);
  bank.note_on(0, 69, 100);
  unsigned crossings = 0;
  float previous = 0;
  for (unsigned i = 0; i < bank.sample_rate; ++i) {
    bank.sample(left, right);
    assert(left == 2 * right);
    if (left > 0 && previous <= 0) ++crossings;
    previous = left;
  }
  assert(crossings == 440);
  bank.note_off(1, 69);
  bank.sample(left, right);
  assert(left != 0);
  bank.note_off(0, 69);
  for (unsigned i = 0; i < bank.sample_rate; ++i) bank.sample(left, right);
  assert(left == 0 && right == 0);
  bank.note_on(1, 69, 100);
  bank.set_brightness(64);
  bank.sample(left, right);
  assert(right != 0 && right == 2 * left);
  bank.all_off();
  bank.sample(left, right);
  assert(left == 0 && right == 0);
  bank.note_on(1, 69, 100);
  for (unsigned i = 0; i < bank.sample_rate * 11; ++i) bank.sample(left, right);
  assert(left == 0 && right == 0);
}
