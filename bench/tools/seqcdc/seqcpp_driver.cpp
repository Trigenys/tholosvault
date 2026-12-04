// Pilote indépendant : les méthodes de découpage proviennent du checkout amont.
#include <cstdint>
#include <cmath>
#include <fstream>
#include <iostream>
#include <iterator>
#include <stdexcept>
#include <string>
#include <vector>
using std::signbit;

enum Seq_Op_Mode { INCREASING, DECREASING };
class Seq_Chunking {
public:
    uint64_t min_block_size, max_block_size, seq_length_threshold, jump_trigger, jump_size;
    Seq_Op_Mode op_mode;
    uint64_t find_cutpoint(char*, uint64_t);
    uint64_t find_cutpoint_increasing(char*, uint64_t);
    uint64_t find_cutpoint_decreasing(char*, uint64_t);
};
#include "upstream_cutpoints.inc"

int main(int argc, char** argv) {
    if (argc != 8) return 2;
    Seq_Chunking s{std::stoull(argv[1]), std::stoull(argv[2]), std::stoull(argv[3]),
                   std::stoull(argv[4]), std::stoull(argv[5]),
                   std::string(argv[6]) == "inc" ? INCREASING : DECREASING};
    if (!s.min_block_size || s.max_block_size < s.min_block_size ||
        !s.seq_length_threshold || !s.jump_trigger || !s.jump_size) return 2;
    std::ifstream input(argv[7], std::ios::binary);
    if (!input) return 2;
    std::vector<char> bytes((std::istreambuf_iterator<char>(input)),
                            std::istreambuf_iterator<char>());
    uint64_t pos = 0;
    while (pos < bytes.size()) {
        auto n = s.find_cutpoint(bytes.data() + pos, bytes.size() - pos);
        if (!n || n > bytes.size() - pos) return 3;
        pos += n;
        std::cout << pos << '\n';
    }
}
