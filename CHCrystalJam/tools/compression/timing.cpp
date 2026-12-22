// Freestanding emulator entry. Harness supplies stack, slot and return PC.
#include "levels.hpp"
extern "C" __attribute__((section(".text.startup"))) unsigned _start(unsigned slot){
    levels::Info info;
    auto board=reinterpret_cast<uint8_t*>(0x20000200);
    return levels::decode(levels::packData(),levels::packSize(),COUNT,slot,board,900,info)
        ? info.cells : 0;
}
