/*
 * music_compare.cpp - framework-free host comparator for Coreward's tracker
 * optimizer acceptance test.
 *
 * Run with build/music as the working directory. Compares each baseline
 * <name>.pcm / <name>.pcm.levels pair with the candidate opt_<name>.pcm /
 * opt_<name>.pcm.levels pair: PCM payload byte-for-byte, levels payload after
 * the first-line score-size byte-for-byte, and requires no score growth.
 */
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <fstream>
#include <string>
#include <vector>

namespace {

struct SongResult {
    std::string name;
    uint64_t originalBytes = 0;
    uint64_t optimizedBytes = 0;
};

bool readFile(const std::string &path, std::vector<uint8_t> &data) {
    std::ifstream in(path, std::ios::binary);
    if (!in) {
        std::fprintf(stderr, "music-compare: cannot open %s\n", path.c_str());
        return false;
    }
    in.seekg(0, std::ios::end);
    const std::streamoff size = in.tellg();
    if (size < 0) {
        std::fprintf(stderr, "music-compare: cannot read %s\n", path.c_str());
        return false;
    }
    in.seekg(0, std::ios::beg);
    data.resize(static_cast<size_t>(size));
    if (!data.empty() &&
        !in.read(reinterpret_cast<char *>(data.data()), size)) {
        std::fprintf(stderr, "music-compare: cannot read %s\n", path.c_str());
        return false;
    }
    return true;
}

bool parseLevels(const std::vector<uint8_t> &levels, const std::string &path,
                 uint64_t &scoreBytes, size_t &payloadOffset) {
    payloadOffset = 0;
    while (payloadOffset < levels.size() && levels[payloadOffset] != '\n') {
        ++payloadOffset;
    }
    if (payloadOffset == levels.size() || payloadOffset == 0) {
        std::fprintf(stderr, "music-compare: malformed levels size line in %s\n",
                     path.c_str());
        return false;
    }
    uint64_t value = 0;
    for (size_t i = 0; i < payloadOffset; ++i) {
        const uint8_t c = levels[i];
        if (c < '0' || c > '9') {
            std::fprintf(stderr,
                         "music-compare: malformed levels size line in %s\n",
                         path.c_str());
            return false;
        }
        value = value * 10 + static_cast<uint64_t>(c - '0');
    }
    scoreBytes = value;
    ++payloadOffset;
    return true;
}

size_t firstDiff(const std::vector<uint8_t> &a, size_t aOffset,
                 const std::vector<uint8_t> &b, size_t bOffset) {
    const size_t aLen = a.size() - aOffset;
    const size_t bLen = b.size() - bOffset;
    const size_t n = aLen < bLen ? aLen : bLen;
    for (size_t i = 0; i < n; ++i) {
        if (a[aOffset + i] != b[bOffset + i]) return i;
    }
    return n;
}

bool compareSong(const std::string &name, SongResult &result) {
    const std::string basePrefix = name;
    const std::string optPrefix = "opt_" + name;

    std::vector<uint8_t> basePcm, optPcm, baseLevels, optLevels;
    if (!readFile(basePrefix + ".pcm", basePcm) ||
        !readFile(basePrefix + ".pcm.levels", baseLevels) ||
        !readFile(optPrefix + ".pcm", optPcm) ||
        !readFile(optPrefix + ".pcm.levels", optLevels)) {
        return false;
    }

    uint64_t baseSize = 0, optSize = 0;
    size_t basePayload = 0, optPayload = 0;
    if (!parseLevels(baseLevels, basePrefix + ".pcm.levels", baseSize,
                     basePayload) ||
        !parseLevels(optLevels, optPrefix + ".pcm.levels", optSize,
                     optPayload)) {
        return false;
    }

    if (basePcm.size() != optPcm.size()) {
        std::fprintf(stderr,
                     "music-compare: %s PCM size mismatch: baseline %zu, "
                     "optimized %zu\n",
                     name.c_str(), basePcm.size(), optPcm.size());
        return false;
    }
    if (firstDiff(basePcm, 0, optPcm, 0) != basePcm.size()) {
        const size_t offset = firstDiff(basePcm, 0, optPcm, 0);
        std::fprintf(stderr,
                     "music-compare: %s PCM mismatch at byte %zu "
                     "(baseline %u, optimized %u)\n",
                     name.c_str(), offset, basePcm[offset], optPcm[offset]);
        return false;
    }

    const size_t basePayloadLen = baseLevels.size() - basePayload;
    const size_t optPayloadLen = optLevels.size() - optPayload;
    if (basePayloadLen != optPayloadLen) {
        std::fprintf(stderr,
                     "music-compare: %s levels payload size mismatch: "
                     "baseline %zu, optimized %zu\n",
                     name.c_str(), basePayloadLen, optPayloadLen);
        return false;
    }
    const size_t levelDiff =
        firstDiff(baseLevels, basePayload, optLevels, optPayload);
    if (levelDiff != basePayloadLen) {
        std::fprintf(stderr,
                     "music-compare: %s levels mismatch at payload byte %zu "
                     "(tick %zu channel %zu: baseline %u, optimized %u)\n",
                     name.c_str(), levelDiff, levelDiff / 4, levelDiff % 4,
                     baseLevels[basePayload + levelDiff],
                     optLevels[optPayload + levelDiff]);
        return false;
    }

    if (optSize > baseSize) {
        std::fprintf(stderr,
                     "music-compare: %s score grew: baseline %llu, "
                     "optimized %llu\n",
                     name.c_str(),
                     static_cast<unsigned long long>(baseSize),
                     static_cast<unsigned long long>(optSize));
        return false;
    }
    result.name = name;
    result.originalBytes = baseSize;
    result.optimizedBytes = optSize;
    return true;
}

}  // namespace

int main() {
    const char *title = "coreward";
    const char *gameplay[] = {
        "drift",  "strata", "shaft",  "cascade", "basalt", "pivot",
        "prism",  "facet",  "auger",  "magma",   "ratchet",
    };

    SongResult titleResult;
    if (!compareSong(title, titleResult)) return 1;
    std::vector<SongResult> gameplayResults;
    for (const char *name : gameplay) {
        SongResult result;
        if (!compareSong(name, result)) return 1;
        gameplayResults.push_back(result);
    }

    uint64_t gameplayOriginal = 0, gameplayOptimized = 0;
    for (const SongResult &result : gameplayResults) {
        std::printf("%s: original=%llu optimized=%llu\n", result.name.c_str(),
                    static_cast<unsigned long long>(result.originalBytes),
                    static_cast<unsigned long long>(result.optimizedBytes));
        gameplayOriginal += result.originalBytes;
        gameplayOptimized += result.optimizedBytes;
    }
    std::printf("%s: original=%llu optimized=%llu\n", titleResult.name.c_str(),
                static_cast<unsigned long long>(titleResult.originalBytes),
                static_cast<unsigned long long>(titleResult.optimizedBytes));
    std::printf("gameplay_total: original=%llu optimized=%llu saved=%lld\n",
                static_cast<unsigned long long>(gameplayOriginal),
                static_cast<unsigned long long>(gameplayOptimized),
                static_cast<long long>(gameplayOriginal - gameplayOptimized));
    std::printf("title_total: original=%llu optimized=%llu saved=%lld\n",
                static_cast<unsigned long long>(titleResult.originalBytes),
                static_cast<unsigned long long>(titleResult.optimizedBytes),
                static_cast<long long>(titleResult.originalBytes -
                                       titleResult.optimizedBytes));
    std::puts("PASS: all 12 tracks match PCM and channel volumes with no score growth");
    return 0;
}
