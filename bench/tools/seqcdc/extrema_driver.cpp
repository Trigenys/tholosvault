// Pilote de méthodes scalaires originales, compilées depuis le checkout épinglé.
// Le plafond commun est appliqué au tampon, indépendamment de l'algorithme.
#include <algorithm>
#include <cstdint>
#include <cstdlib>
#include <fstream>
#include <iostream>
#include <iterator>
#include <string>
#include <vector>

enum AE_Mode { MAX, MIN };
enum class SIMD_Mode { NONE };
struct AE_Chunking {
    uint64_t window_size;
    AE_Mode extreme_mode;
    uint64_t find_cutpoint_native(char*, uint64_t);
};
struct RAM_Chunking {
    uint64_t window_size, max_block_size;
    SIMD_Mode simd_mode = SIMD_Mode::NONE;
    uint64_t find_cutpoint(char*, uint64_t);
};
struct MAXP_Chunking {
    uint64_t window_size, max_block_size;
    uint64_t find_cutpoint_native(char*, uint64_t);
};
#include "extrema_upstream.inc"

int main(int argc, char** argv) {
    if (argc != 5) return 2;
    std::string algorithm = argv[1];
    uint64_t h = std::stoull(argv[2]), cap = std::stoull(argv[3]);
    if (h == 0 || cap == 0 || cap > (16u << 20) || h >= cap) return 2;
    if (algorithm == "maxp" && h > (cap - 1) / 2) return 2;
    if (algorithm != "ae-max" && algorithm != "ae-min" &&
        algorithm != "ram" && algorithm != "maxp") return 2;
    std::ifstream input(argv[4], std::ios::binary);
    if (!input) return 2;
    std::vector<char> bytes((std::istreambuf_iterator<char>(input)),
                            std::istreambuf_iterator<char>());
    AE_Chunking ae{h, algorithm == "ae-min" ? MIN : MAX};
    RAM_Chunking ram{h, cap};
    MAXP_Chunking maxp{h, cap};
    uint64_t pos = 0;
    while (pos < bytes.size()) {
        auto n = std::min(cap, uint64_t(bytes.size() - pos));
        auto ptr = bytes.data() + pos;
        uint64_t cut;
        if (algorithm == "ae-max" || algorithm == "ae-min")
            cut = ae.find_cutpoint_native(ptr, n);
        else if (algorithm == "ram")
            cut = ram.find_cutpoint(ptr, n);
        else
            cut = maxp.find_cutpoint_native(ptr, n);
        if (!cut || cut > n) return 3;
        pos += cut;
        std::cout << pos << '\n';
    }
}
