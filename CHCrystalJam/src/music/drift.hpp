#pragma once

namespace music {
// Drift • 165 BPM, six ticks per sixteenth. Dm9, Bbmaj7, Fmaj9, C6/9.
#define DR_V(v) ATM_CMD_M_SET_VOLUME(((v)*7+3)/6)
#define DR_T(t) ATM_CMD_M_DELAY_TICKS(t)
#define DR_P(n,v,s) ATM_CMD_I_NOTE_##n, DR_V(v), DR_T(3), DR_V((v)/2), DR_T(6*(s)-3)
#define DR_R(s) DR_V(0), DR_T(6*(s))
#define DR_LEAD \
    DR_R(2), DR_P(A4,24,3), DR_P(C5,19,1), DR_P(E5,22,5), DR_P(D5,18,3), DR_R(2), \
    DR_P(A4,21,5), DR_R(2), DR_P(F4,18,2), DR_P(A4,20,3), DR_P(C5,17,4), \
    DR_R(2), DR_P(A4,24,3), DR_P(C5,19,1), DR_P(G5,21,4), DR_P(E5,17,3), DR_P(C5,15,3), \
    DR_P(D5,20,5), DR_P(G4,17,2), DR_R(2), DR_P(E4,16,3), DR_P(G4,16,2), DR_R(2)
#define DR_BASS \
    DR_P(D2,48,5), DR_R(1), DR_P(A2,35,3), DR_P(D3,33,2), DR_P(C3,38,5), \
    DR_P(A2_,45,5), DR_P(F2,37,2), DR_R(1), DR_P(A2_,41,5), DR_P(C3,32,3), \
    DR_P(F2,46,5), DR_R(1), DR_P(C3,36,3), DR_P(A2,35,4), DR_P(G2,32,3), \
    DR_P(C2,48,5), DR_P(G2,35,3), DR_R(1), DR_P(C3,39,3), DR_P(G2,34,3), DR_R(1)
// Use the gaps between falling kicks for quiet answering notes.
#define DR_K ATM_CMD_I_NOTE_D4, DR_V(48), DR_T(1), ATM_CMD_I_NOTE_G2, DR_T(2), ATM_CMD_I_NOTE_C2, DR_V(30), DR_T(3)
#define DR_REPLY \
    DR_K, DR_P(F4,10,4), DR_P(E4,9,5), DR_K, DR_P(A4,9,5), \
    DR_K, DR_P(D4,10,5), DR_K, DR_P(C4,8,3), DR_K, DR_P(F4,9,5), \
    DR_K, DR_P(C4,10,5), DR_P(G4,8,3), DR_K, DR_P(A4,9,5), DR_K, \
    DR_K, DR_P(E4,10,5), DR_K, DR_P(G4,8,3), DR_K, DR_P(D4,9,3), DR_K, DR_R(1)
#define DR_H(v) DR_V(v), DR_T(1), DR_V(0), DR_T(5)
#define DR_S DR_V(55), DR_T(2), DR_V(23), DR_T(3), DR_V(6), DR_T(1)
#define DR_BEAT DR_H(16), DR_H(5), DR_H(23), DR_H(8)
#define DR_OPEN \
    DR_BEAT, DR_S, DR_H(6), DR_H(20), DR_H(12), DR_BEAT, DR_S, DR_H(5), DR_H(23), DR_H(10), \
    DR_BEAT, DR_S, DR_H(12), DR_H(18), DR_H(7), DR_BEAT, DR_S, DR_H(7), DR_H(16), DR_H(25)
#define DR_END \
    DR_BEAT, DR_S, DR_H(5), DR_H(20), DR_H(14), DR_BEAT, DR_S, DR_H(9), DR_H(21), DR_H(6), \
    DR_BEAT, DR_S, DR_H(6), DR_H(18), DR_H(13), DR_BEAT, DR_S, DR_H(11), DR_S, DR_H(8)


#define DR_Top ATM_CMD_M_SET_LOOP_PATTERN(0), ATM_CMD_M_SET_TEMPO(66), ATM_CMD_M_SET_MOD(104), \
    ATM_CMD_M_CALL(4), ATM_CMD_M_CALL(4), ATM_CMD_M_CALL(9), DR_V(0), ATM_CMD_M_DELAY_TICKS_2(384), ATM_CMD_M_CALL(9), ATM_CMD_M_CALL(4), ATM_CMD_M_CUE(1), ATM_CMD_I_PATTERN_END
#define DR_Low ATM_CMD_M_SET_LOOP_PATTERN(1), ATM_CMD_M_SET_MOD(128), \
    ATM_CMD_M_CALL(5), ATM_CMD_M_CALL(10), ATM_CMD_M_CALL(5), ATM_CMD_M_CALL(5), ATM_CMD_M_CALL(10), ATM_CMD_M_CALL(10), ATM_CMD_I_PATTERN_END
#define DR_Kick ATM_CMD_M_SET_LOOP_PATTERN(2), ATM_CMD_M_SET_MOD(128), \
    ATM_CMD_M_CALL(6), ATM_CMD_M_CALL(6), ATM_CMD_M_CALL(6), ATM_CMD_M_CALL(11), ATM_CMD_M_CALL(6), ATM_CMD_M_CALL(6), ATM_CMD_I_PATTERN_END
#define DR_Noise ATM_CMD_M_SET_LOOP_PATTERN(3), ATM_CMD_I_NOTE_C4, \
    ATM_CMD_M_CALL(7), ATM_CMD_M_CALL(8), ATM_CMD_M_CALL(7), ATM_CMD_M_CALL(13), ATM_CMD_M_CALL(8), ATM_CMD_M_CALL(7), ATM_CMD_M_CALL(12), ATM_CMD_M_CALL(12), ATM_CMD_M_CALL(7), ATM_CMD_M_CALL(13), ATM_CMD_M_CALL(8), ATM_CMD_M_CALL(13), ATM_CMD_I_PATTERN_END
#define DR_Hook DR_LEAD, ATM_CMD_I_PATTERN_END
#define DR_Roots DR_BASS, ATM_CMD_I_PATTERN_END
#define DR_Answer DR_REPLY, ATM_CMD_I_PATTERN_END
#define DR_A DR_OPEN, ATM_CMD_I_PATTERN_END
#define DR_B DR_END, ATM_CMD_I_PATTERN_END
#define DR_Rise DR_P(F5,24,5), DR_P(E5,17,2), DR_P(C5,19,3), DR_R(1), DR_P(A4,17,5), \
    DR_R(3), DR_P(D5,22,4), DR_P(C5,19,2), DR_P(A4,17,4), DR_P(F4,14,3), \
    DR_P(G4,18,3), DR_P(A4,19,3), DR_P(C5,20,4), DR_P(E5,23,4), DR_P(G5,18,2), \
    DR_P(E5,21,5), DR_R(2), DR_P(D5,18,3), DR_P(C5,15,5), DR_R(1), ATM_CMD_I_PATTERN_END
#define DR_Run DR_P(D2,48,4), DR_P(D3,33,3), DR_R(2), DR_P(A2,40,4), DR_P(C3,34,3), \
    DR_P(A2_,45,4), DR_R(2), DR_P(F2,38,4), DR_P(A2,32,3), DR_P(C3,35,3), \
    DR_P(F2,47,5), DR_P(A2,36,5), DR_P(C3,39,3), DR_P(G2,32,3), \
    DR_P(C2,46,5), DR_R(2), DR_P(G2,35,4), DR_P(C3,37,3), DR_P(E2,32,2), ATM_CMD_I_PATTERN_END
#define DR_Air DR_P(E4,13,4), DR_V(0), ATM_CMD_M_DELAY_TICKS_1(72), DR_P(F4,12,4), DR_V(0), ATM_CMD_M_DELAY_TICKS_1(72), \
    DR_P(A4,12,4), DR_V(0), ATM_CMD_M_DELAY_TICKS_1(72), DR_K, DR_V(0), ATM_CMD_M_DELAY_TICKS_1(84), DR_K, ATM_CMD_I_PATTERN_END
#define DR_Soft DR_BEAT, DR_V(0), DR_T(24), DR_S, DR_V(0), ATM_CMD_M_DELAY_TICKS_1(42), \
    DR_BEAT, DR_V(0), DR_T(24), DR_S, DR_H(5), DR_H(10), DR_H(6), DR_BEAT, ATM_CMD_I_PATTERN_END
#define DR_Fill DR_BEAT, DR_S, DR_H(8), DR_H(21), DR_S, DR_H(8), DR_H(12), DR_H(22), DR_H(7), DR_S, DR_H(7), DR_H(16), DR_H(5), \
    DR_BEAT, DR_S, DR_H(6), DR_H(19), DR_H(9), DR_BEAT, DR_S, DR_H(14), DR_S, DR_S, ATM_CMD_I_PATTERN_END

#define DR_SIZE(...) sizeof((const uint8_t[]){__VA_ARGS__})
#define DR_OFFSET(n) ((n)&255), ((n)>>8)
enum {
    driftTop = 35,
    driftLow = driftTop + DR_SIZE(DR_Top),
    driftKick = driftLow + DR_SIZE(DR_Low),
    driftNoise = driftKick + DR_SIZE(DR_Kick),
    driftHook = driftNoise + DR_SIZE(DR_Noise),
    driftRoots = driftHook + DR_SIZE(DR_Hook),
    driftAnswer = driftRoots + DR_SIZE(DR_Roots),
    driftA = driftAnswer + DR_SIZE(DR_Answer),
    driftB = driftA + DR_SIZE(DR_A),
    driftRise = driftB + DR_SIZE(DR_B),
    driftRun = driftRise + DR_SIZE(DR_Rise),
    driftAir = driftRun + DR_SIZE(DR_Run),
    driftSoft = driftAir + DR_SIZE(DR_Air),
    driftFill = driftSoft + DR_SIZE(DR_Soft)
};
constexpr uint32_t driftTicks = 24u * 96u * (2000u / 66u);
static const uint8_t drift[] = {
    ATM_SCORE_FMT_FULL, 14,
    DR_OFFSET(driftTop), DR_OFFSET(driftLow), DR_OFFSET(driftKick),
    DR_OFFSET(driftNoise), DR_OFFSET(driftHook), DR_OFFSET(driftRoots),
    DR_OFFSET(driftAnswer), DR_OFFSET(driftA), DR_OFFSET(driftB),
    DR_OFFSET(driftRise), DR_OFFSET(driftRun), DR_OFFSET(driftAir),
    DR_OFFSET(driftSoft), DR_OFFSET(driftFill),
    4, 0,1,2,3,
    DR_Top,
    DR_Low,
    DR_Kick,
    DR_Noise,
    DR_Hook,
    DR_Roots,
    DR_Answer,
    DR_A,
    DR_B,
    DR_Rise,
    DR_Run,
    DR_Air,
    DR_Soft,
    DR_Fill
};
#undef DR_OFFSET
#undef DR_SIZE
#undef DR_Fill
#undef DR_Soft
#undef DR_Air
#undef DR_Run
#undef DR_Rise
#undef DR_B
#undef DR_A
#undef DR_Answer
#undef DR_Roots
#undef DR_Hook
#undef DR_Noise
#undef DR_Kick
#undef DR_Low
#undef DR_Top
#undef DR_END
#undef DR_OPEN
#undef DR_BEAT
#undef DR_S
#undef DR_H
#undef DR_REPLY
#undef DR_K
#undef DR_BASS
#undef DR_LEAD
#undef DR_R
#undef DR_P
#undef DR_T
#undef DR_V
}
