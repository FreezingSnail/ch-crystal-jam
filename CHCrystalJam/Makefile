# CHGame project Makefile. Targets: `make help`.
#
# Defaults: sketch = the .ino in this folder, board = Rev1, arduino-cli menus at
# their defaults. Override on the command line, e.g. `make build BOARD=rev0`.

.PHONY: help cart release-cart build build-candidate size size-check size-candidate size-test test demo-test emu emu-check emu-baseline gif run upload clean fmt

SKETCH        ?= $(basename $(notdir $(firstword $(wildcard *.ino))))
BOARD         ?= rev1
OPT           ?= oslto
RTLIB         ?= nano
PERIPH        ?= game
USB           ?= serial
FQBN          ?= CHGame:ch32v:$(BOARD):opt=$(OPT),rtlib=$(RTLIB),periph=$(PERIPH),usb=$(USB)
ARDUINO_CLI   ?= arduino-cli

# Area root holds emulator/; this sketch is nested in its repository.
AREA          ?= $(abspath $(dir $(lastword $(MAKEFILE_LIST)))/../..)

BUILD_DIR     ?= build
DIST_DIR      ?= dist/$(BOARD)
BIN           := $(DIST_DIR)/$(SKETCH).ino.bin
ELF           := $(DIST_DIR)/$(SKETCH).ino.elf
CANDIDATE_DIST_DIR  ?= dist/candidate/$(BOARD)
CANDIDATE_BUILD_DIR ?= $(BUILD_DIR)/arduino-candidate-$(BOARD)
CANDIDATE_BIN       := $(CANDIDATE_DIST_DIR)/$(SKETCH).ino.bin
CANDIDATE_ELF       := $(CANDIDATE_DIST_DIR)/$(SKETCH).ino.elf

CHGAME_DATA   ?= $(firstword $(wildcard $(HOME)/Library/Arduino15 $(HOME)/.arduino15))
SIZE_TOOL     ?= $(firstword $(wildcard $(CHGAME_DATA)/packages/CHGame/tools/riscv-none-embed-gcc/*/bin/riscv-none-embed-size))
UPLOADER      ?= $(firstword $(wildcard $(CHGAME_DATA)/packages/CHGame/tools/chgame-upload/*/chgame-upload))
EMULATOR      ?= $(AREA)/emulator/build/CHGame_Emulator
HEADLESS      ?= $(AREA)/emulator/build/chg_headless

FLASH_MAX     := 50944
RAM_MAX       := 18416
BIN_MAX       := 50432
SIZE_CHECK    ?= tst/size-check.sh
SIZE_TEST     ?= tst/size_tests.sh
EMU_SECONDS   ?= 3
EMU_BASELINE  ?= tst/frame-$(BOARD).sha256
EMU_PRESS     ?=
CXX           ?= g++
CXXFLAGS      ?= -std=c++17 -O0 -g3 -Wall -Wextra

build:
	@mkdir -p "$(DIST_DIR)"
	$(ARDUINO_CLI) compile --fqbn "$(FQBN)" \
		--build-path "$(BUILD_DIR)/arduino-$(BOARD)" \
		--output-dir "$(DIST_DIR)" "$(SKETCH).ino"

release-cart:
	$(MAKE) size BOARD=rev0
	$(MAKE) size BOARD=rev1
	$(MAKE) cart

cart:
	python3 ../web/refresh_cart.py
	python3 ../web/verify_cart.py dist/coreward.chgame

size: build
	@sh "$(SIZE_CHECK)" --tool "$(SIZE_TOOL)" --elf "$(ELF)" --bin "$(BIN)" \
		--flash-max $(FLASH_MAX) --ram-max $(RAM_MAX) --bin-max $(BIN_MAX)

size-check:
	@sh "$(SIZE_CHECK)" --tool "$(SIZE_TOOL)" --elf "$(ELF)" --bin "$(BIN)" \
		--flash-max $(FLASH_MAX) --ram-max $(RAM_MAX) --bin-max $(BIN_MAX)

build-candidate:
	@test -f "$(MUSIC_DIR)/generated_scores.hpp" && test -f "$(MUSIC_DIR)/generated_title.hpp" || { echo "build-candidate: missing staged tracker headers; run make music-generate" >&2; exit 1; }
	@mkdir -p "$(CANDIDATE_DIST_DIR)"
	$(ARDUINO_CLI) compile --fqbn "$(FQBN)" \
		--build-path "$(CANDIDATE_BUILD_DIR)" \
		--output-dir "$(CANDIDATE_DIST_DIR)" \
		--build-property "compiler.cpp.extra_flags=-DCH_MUSIC_GENERATED -I$(abspath $(MUSIC_DIR))" \
		"$(SKETCH).ino"

size-candidate: build-candidate
	@sh "$(SIZE_CHECK)" --tool "$(SIZE_TOOL)" --elf "$(CANDIDATE_ELF)" --bin "$(CANDIDATE_BIN)" \
		--flash-max $(FLASH_MAX) --ram-max $(RAM_MAX) --bin-max $(BIN_MAX)

size-test:
	@sh "$(SIZE_TEST)"

test:
	@mkdir -p "$(BUILD_DIR)/tests"
	$(CXX) $(CXXFLAGS) -Isrc tst/main.cpp -o "$(BUILD_DIR)/tests/host"
	./$(BUILD_DIR)/tests/host
	node tst/campaign250.js

demo-test:
	node --test prototypes/rules.test.js prototypes/mine/rules.test.js prototypes/drill/rules.test.js prototypes/expedition/*.test.js ../shared/campaign/*.test.js

emu: build
	@test -x "$(HEADLESS)" || { echo "emu: chg_headless not found at $(HEADLESS); build emulator/ or set HEADLESS" >&2; exit 1; }
	"$(HEADLESS)" "$(BIN)" $(EMU_SECONDS) "$(DIST_DIR)/emu.ppm" \
		--board $(BOARD) $(EMU_PRESS)

.PHONY: emu-audio-check
emu-audio-check:
	@mkdir -p "$(BUILD_DIR)/tests"
	$(CC) -O2 -Wall -Wextra -I"$(AREA)/emulator/src" tst/emulator-audio.c \
		"$(AREA)/emulator/build/libchgame_core.a" -lm -o "$(BUILD_DIR)/tests/emulator-audio"
	"$(BUILD_DIR)/tests/emulator-audio" dist/coreward.chgame rev0
	"$(BUILD_DIR)/tests/emulator-audio" dist/coreward.chgame rev1

emu-check: build
	@test -x "$(HEADLESS)" || { echo "emu-check: chg_headless not found at $(HEADLESS); build emulator/ or set HEADLESS" >&2; exit 1; }
	@"$(HEADLESS)" "$(BIN)" $(EMU_SECONDS) "$(BUILD_DIR)/emu-a.ppm" --board $(BOARD) $(EMU_PRESS) > "$(BUILD_DIR)/emu-a.txt"
	@"$(HEADLESS)" "$(BIN)" $(EMU_SECONDS) "$(BUILD_DIR)/emu-b.ppm" --board $(BOARD) $(EMU_PRESS) > "$(BUILD_DIR)/emu-b.txt"
	@cmp -s "$(BUILD_DIR)/emu-a.ppm" "$(BUILD_DIR)/emu-b.ppm" \
		|| { echo "emu-check: FAIL (runs differ; see build/emu-a.ppm, build/emu-b.ppm)" >&2; exit 1; }
	@test -f "$(EMU_BASELINE)" || { echo "emu-check: missing $(EMU_BASELINE); review a frame and run make emu-baseline" >&2; exit 1; }
	@actual=$$(shasum -a 256 "$(BUILD_DIR)/emu-a.ppm" | cut -d " " -f 1); \
		expected=$$(cat "$(EMU_BASELINE)"); \
		[ "$$actual" = "$$expected" ] || { echo "emu-check: FAIL (frame differs from $(EMU_BASELINE); inspect build/emu-a.ppm)" >&2; exit 1; }; \
		echo "emu-check: PASS (deterministic and matches $(EMU_BASELINE))"

emu-baseline: emu
	@mkdir -p "$$(dirname "$(EMU_BASELINE)")"
	@shasum -a 256 "$(DIST_DIR)/emu.ppm" | cut -d " " -f 1 > "$(EMU_BASELINE)"
	@echo "emu-baseline: saved $(EMU_BASELINE); review and commit this change"

gif: build
	@test -x "$(HEADLESS)" || { echo "gif: chg_headless not found at $(HEADLESS); build emulator/ or set HEADLESS" >&2; exit 1; }
	"$(HEADLESS)" "$(BIN)" $(EMU_SECONDS) "$(DIST_DIR)/last.ppm" \
		--gif "$(DIST_DIR)/gameplay.gif" --board $(BOARD) $(EMU_PRESS)

run: build
	@test -x "$(EMULATOR)" || { echo "run: emulator not found at $(EMULATOR); build emulator/ or set EMULATOR" >&2; exit 1; }
	"$(EMULATOR)" "$(BIN)" --board $(BOARD)

upload: build
	@test -x "$(UPLOADER)" || { echo "upload: chgame-upload not found; set UPLOADER" >&2; exit 1; }
	"$(UPLOADER)" flash "$(BIN)" -run -device $(BOARD)

clean:
	rm -rf "$(BUILD_DIR)" dist

fmt:
	clang-format -i --style=file $(SKETCH).ino src/*.hpp tst/*.cpp

help:
	@printf '%s\n' \
		'Targets:' \
		'  make build      compile the sketch (arduino-cli, BOARD=rev1)' \
		'  make cart       package existing rev0 and rev1 builds with cover art and verify' \
		'  make size       build and enforce flash/RAM/binary size gate' \
		'  make size-check enforce the size gate on existing firmware artifacts' \
		'  make size-test  boundary and missing-input checks for the size gate' \
		'  make music-viewer  render the browser soundtrack and channel traces' \
		'  make music-generate  regenerate optimized tracker headers in build/music' \
		'  make music-promote  regenerate and copy verified scores to src/optimized' \
		'  make music-check  verify staged and firmware scores against clean generation' \
		'  make music-test  verify baseline and generated trackers match' \
		'  make build-candidate  compile candidate firmware into dist/candidate/<board>/' \
		'  make size-candidate  build candidate and enforce the size gate' \
		'  make test       host C++ tests in tst/' \
		'  make demo-test  node tests for prototypes and shared campaign rules' \
		'  make emu        run EMU_SECONDS headless, write dist/<board>/emu.ppm' \
		'  make emu-audio-check  check title music timing in the shipped web cart' \
		'  make emu-check  check determinism and the saved frame hash' \
		'  make emu-baseline  accept the current frame as the baseline' \
		'  make gif        headless GIF into dist/<board>/gameplay.gif' \
		'  make run        build, then open the SDL emulator' \
		'  make upload     flash over USB through the bootloader' \
		'  make clean      remove build/ and dist/' \
		'  make fmt        clang-format the sketch, src/ and tst/' \
		'' \
		'Overrides: SKETCH BOARD OPT RTLIB PERIPH USB FQBN ARDUINO_CLI' \
		'           EMU_SECONDS EMU_PRESS EMU_BASELINE EMULATOR HEADLESS SIZE_TOOL UPLOADER' \
		'           BUILD_DIR DIST_DIR CXX CXXFLAGS' \
		'           BIN_MAX SIZE_CHECK SIZE_TEST ATMFX_HOST'

ATMFX := src/vendor/AtmFx/atmfx
VENDORED_ATMFX := src/vendor/AtmFx
# Only host generation and verification need the sibling optimizer checkout.
ATMFX_HOST ?= $(abspath $(CURDIR)/../../ch-atm-fx)
TRACKER_TOOLS := $(ATMFX_HOST)/tools/tracker
MUSIC_DIR := $(BUILD_DIR)/music
MUSIC_INCLUDE_FLAGS := -Isrc -I$(VENDORED_ATMFX) -I$(ATMFX) -Itst/atmfx
MUSIC_SOURCE_HEADERS := src/music.hpp $(wildcard src/music/*.hpp)
MUSIC_VENDOR_SOURCES := $(wildcard $(VENDORED_ATMFX)/atmfx/*.c $(VENDORED_ATMFX)/atmfx/*.h $(VENDORED_ATMFX)/*.h) \
	tst/atmfx/stub_osc.c tst/atmfx/stub_osc.h
MUSIC_TOOL_SOURCES := $(TRACKER_TOOLS)/NativeOptimizer.h $(TRACKER_TOOLS)/NativeOptimizer.cpp \
	$(TRACKER_TOOLS)/NativeVerifier.h $(TRACKER_TOOLS)/NativeVerifier.cpp
MUSIC_PLAYER_OBJS := $(MUSIC_DIR)/synth.o $(MUSIC_DIR)/osc.o $(MUSIC_DIR)/backend_flash.o
MUSIC_EXPORT := $(MUSIC_DIR)/export_native
MUSIC_GENERATED_HEADERS := $(MUSIC_DIR)/generated_scores.hpp $(MUSIC_DIR)/generated_title.hpp
MUSIC_TEST_BINS := $(MUSIC_DIR)/test $(MUSIC_DIR)/test-candidate $(MUSIC_DIR)/music-compare

$(MUSIC_DIR)/synth.o: $(ATMFX)/atm_synth.c $(MUSIC_VENDOR_SOURCES)
	@mkdir -p "$(MUSIC_DIR)"
	$(CC) -O2 -std=c11 $(MUSIC_INCLUDE_FLAGS) -c $(ATMFX)/atm_synth.c -o $@

$(MUSIC_DIR)/osc.o: tst/atmfx/stub_osc.c tst/atmfx/stub_osc.h $(ATMFX)/osc_iface.h
	@mkdir -p "$(MUSIC_DIR)"
	$(CC) -O2 -std=c11 $(MUSIC_INCLUDE_FLAGS) -c tst/atmfx/stub_osc.c -o $@

$(MUSIC_DIR)/backend_flash.o: $(ATMFX)/backend_flash.cpp $(ATMFX)/backend_flash.h $(ATMFX)/atm_fx_compact.h
	@mkdir -p "$(MUSIC_DIR)"
	$(CXX) -O2 -std=c++17 $(MUSIC_INCLUDE_FLAGS) -c $(ATMFX)/backend_flash.cpp -o $@

$(MUSIC_DIR)/NativeOptimizer.o: $(TRACKER_TOOLS)/NativeOptimizer.cpp $(TRACKER_TOOLS)/NativeOptimizer.h
	@mkdir -p "$(MUSIC_DIR)"
	$(CXX) -O2 -std=c++17 -I$(TRACKER_TOOLS) -c $(TRACKER_TOOLS)/NativeOptimizer.cpp -o $@

$(MUSIC_DIR)/NativeVerifier.o: $(TRACKER_TOOLS)/NativeVerifier.cpp $(TRACKER_TOOLS)/NativeVerifier.h $(MUSIC_VENDOR_SOURCES)
	@mkdir -p "$(MUSIC_DIR)"
	$(CXX) -O2 -std=c++17 $(MUSIC_INCLUDE_FLAGS) -I$(TRACKER_TOOLS) -c $(TRACKER_TOOLS)/NativeVerifier.cpp -o $@

$(MUSIC_EXPORT): Makefile tools/music/export_native.cpp $(MUSIC_SOURCE_HEADERS) tools/music/themes.py \
		$(MUSIC_TOOL_SOURCES) $(MUSIC_VENDOR_SOURCES) \
		$(MUSIC_DIR)/NativeOptimizer.o $(MUSIC_DIR)/NativeVerifier.o $(MUSIC_PLAYER_OBJS)
	@mkdir -p "$(MUSIC_DIR)"
	$(CXX) -O2 -std=c++17 $(MUSIC_INCLUDE_FLAGS) -I$(TRACKER_TOOLS) -DCH_MUSIC_ORIGINAL tools/music/export_native.cpp \
		$(MUSIC_DIR)/NativeOptimizer.o $(MUSIC_DIR)/NativeVerifier.o $(MUSIC_PLAYER_OBJS) -o $@

$(MUSIC_DIR)/test: Makefile tst/music.cpp $(MUSIC_SOURCE_HEADERS) $(MUSIC_PLAYER_OBJS)
	@mkdir -p "$(MUSIC_DIR)"
	$(CXX) -O2 -std=c++17 $(MUSIC_INCLUDE_FLAGS) -DCH_MUSIC_ORIGINAL tst/music.cpp $(MUSIC_PLAYER_OBJS) -o $@

$(MUSIC_DIR)/test-candidate: Makefile tst/music.cpp $(MUSIC_SOURCE_HEADERS) $(MUSIC_GENERATED_HEADERS) $(MUSIC_PLAYER_OBJS)
	@mkdir -p "$(MUSIC_DIR)"
	$(CXX) -O2 -std=c++17 $(MUSIC_INCLUDE_FLAGS) -I"$(MUSIC_DIR)" -DCH_MUSIC_GENERATED \
		-DMUSIC_TRACE_PREFIX='"opt_"' tst/music.cpp $(MUSIC_PLAYER_OBJS) -o $@

$(MUSIC_DIR)/music-compare: tst/music_compare.cpp
	@mkdir -p "$(MUSIC_DIR)"
	$(CXX) -O2 -std=c++17 -Wall -Wextra tst/music_compare.cpp -o $@

.PHONY: music-test music-themes music-generate music-promote music-check
music-themes:
	python3 tools/music/themes.py
	$(MAKE) --no-print-directory music-generate

music-generate: $(MUSIC_EXPORT)
	"$(MUSIC_EXPORT)" --out-dir "$(MUSIC_DIR)"

music-promote: music-generate
	@mkdir -p src/optimized
	cp -f "$(MUSIC_DIR)/generated_scores.hpp" src/optimized/generated_scores.hpp
	cp -f "$(MUSIC_DIR)/generated_title.hpp" src/optimized/generated_title.hpp

music-check: $(MUSIC_EXPORT)
	@mkdir -p "$(MUSIC_DIR)"
	@tmp=$$(mktemp -d "$(MUSIC_DIR)/check.XXXXXX") || exit 1; \
	trap 'rm -rf "$$tmp"' EXIT HUP INT TERM; \
	"$(MUSIC_EXPORT)" --out-dir "$$tmp" || exit 1; \
	for f in generated_scores.hpp generated_title.hpp; do \
		if ! cmp -s "$$tmp/$$f" "$(MUSIC_DIR)/$$f"; then \
			echo "music-check: FAIL: $(MUSIC_DIR)/$$f is missing or stale; run make music-generate" >&2; \
			exit 1; \
		fi; \
		if ! cmp -s "$$tmp/$$f" "src/optimized/$$f"; then \
			echo "music-check: FAIL: src/optimized/$$f is missing or stale; run make music-promote" >&2; \
			exit 1; \
		fi; \
	done; \
	echo "music-check: PASS (staged and firmware headers match clean generation)"

music-test:
	python3 tools/music/themes.py --check
	$(MAKE) --no-print-directory music-generate
	$(MAKE) --no-print-directory music-check
	$(MAKE) --no-print-directory $(MUSIC_TEST_BINS)
	cd "$(MUSIC_DIR)" && ./test
	cd "$(MUSIC_DIR)" && ./test-candidate
	cd "$(MUSIC_DIR)" && ./music-compare

.PHONY: music-viewer
music-viewer: music-test
	python3 tst/music-viewer.py "$(MUSIC_DIR)" prototypes/music/tracks.js
