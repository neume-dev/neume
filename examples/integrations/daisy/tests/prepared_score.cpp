#include "../prepared_score.h"
#include "prepared_score_data.h"

#include <cassert>

int main() {
  VoiceBank bank;
  bank.prepare();
  PreparedScore score;
  float left, right;
  score.sample(bank, left, right);
  assert(left == 0 && right == 0);
  assert(!score.admit(score_packets, sizeof(score_packets) - 1, score_handles, score_end));
  assert(!score.admit(score_packets, sizeof(score_packets), score_handles, score_end + 1));
  assert(score.admit(score_packets, sizeof(score_packets), score_handles, score_end));
  bool heard = false;
  for (uint64_t frame = 0; frame < score_end; ++frame) {
    score.sample(bank, left, right);
    heard |= left != 0 || right != 0;
  }
  assert(heard);
  score.sample(bank, left, right);
  assert(left == 0 && right == 0);
}
